//! What a tool call does, as the protection reads it: the kinds of action
//! in it, the words that may name a file, and each simple command of a shell
//! line. On the strict side: a word that may be a path is read as one, and
//! a place that cannot be told (a variable in it) is outside the project.

use super::{Call, Kind};
use crate::approval::{lexical, outside};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod lex;
mod pwsh;
mod tools;

use lex::{command_cost, env_options, inline_script, lex, substitutions, unwrap};

/// How deep `bash -c "…"`, `eval`, `find -exec` and `"$(…)"` are read.
const MAX_DEPTH: usize = 4;
/// The work one call's reading may take, every nested part included: a line,
/// a simple command, a word and a path cost their bytes and a little more.
/// Past it the rest is not read: what was found stands (a fence, not a wall).
const MAX_WORK: usize = 8 << 20;
/// How deeply quotes and `$(…)` nest inside one another when one is looked for its end.
const MAX_NEST: usize = 32;

/// How many characters finding the ends of `$(…)` may look at in a line or a
/// word this long, already paid for by its length: one pass and a few more.
/// Past it, a `$(` not closed yet is read as one never closed.
fn scan_allowance(len: usize) -> usize {
    len.saturating_mul(4).saturating_add(1024)
}

#[derive(Debug, Default)]
pub(super) struct Found {
    pub kinds: BTreeSet<Kind>,
    /// Every word that may name a file: as written, and where it leads (`None`: it cannot be told).
    pub paths: Vec<(String, Option<PathBuf>)>,
    /// Each simple command: its program's name, then its words.
    pub commands: Vec<Vec<String>>,
    /// Where what a command deletes or replaces leads (`rm`, `mv`, `find -delete`).
    pub removed: Vec<PathBuf>,
    /// Where each write outside the project leads (`None`: it cannot be told).
    pub outside: Vec<Option<PathBuf>>,
    /// It runs PowerShell nobody can read here: encoded, or made as it runs.
    pub unread: bool,
}

pub(super) fn look(call: &Call<'_>, home: Option<&Path>) -> Found {
    let mut look = Look {
        home,
        project: call.project.or(call.cwd).map(PathBuf::from),
        found: Found::default(),
        fetch: false,
        shell: false,
        pushed: Vec::new(),
        work: MAX_WORK,
    };
    let cwd = call.cwd.map(PathBuf::from);
    let get = |key: &str| call.input.get(key).and_then(Value::as_str);
    match call.tool {
        "Bash" | "PowerShell" => {
            match get("command") {
                Some(line) if call.tool == "PowerShell" => look.pwsh(line, &mut cwd.clone(), 0),
                Some(line) => look.line(line, cwd, 0),
                None => {}
            }
            if look.fetch && look.shell {
                look.found.kinds.insert(Kind::Install);
            }
        }
        "Read" | "Edit" | "MultiEdit" | "Write" | "NotebookEdit" | "NotebookRead" | "LS" => {
            let key = if call.tool.starts_with("Notebook") {
                "notebook_path"
            } else if call.tool == "LS" {
                "path"
            } else {
                "file_path"
            };
            if let Some(path) = get(key) {
                look.path(path, &cwd);
                if matches!(call.tool, "Edit" | "MultiEdit" | "Write" | "NotebookEdit") {
                    look.write(path, &cwd);
                }
            }
        }
        "Grep" | "Glob" => {
            let pattern = if call.tool == "Glob" {
                "pattern"
            } else {
                "glob"
            };
            for word in [get("path"), get(pattern)].into_iter().flatten() {
                look.path(word, &cwd);
            }
        }
        _ => {}
    }
    look.found
}

/// A word as a path: `~`, `$HOME` and a relative one from `cwd` followed;
/// `None` when a variable or another user's home is in it.
pub(super) fn resolve(word: &str, cwd: Option<&Path>, home: Option<&Path>) -> Option<PathBuf> {
    let homed = ["~", "$HOME", "${HOME}"].iter().find_map(|start| {
        let rest = word.strip_prefix(start)?;
        if !(rest.is_empty() || rest.starts_with(['/', '\\'])) {
            return None;
        }
        // `~//x` is `~/x`: a separator left first would make it the root's.
        Some(home?.join(rest.trim_start_matches(['/', '\\'])))
    });
    let path = match homed {
        Some(path) => path,
        None if word.starts_with('~') || word.contains('$') => return None,
        None => PathBuf::from(word),
    };
    if path.is_absolute() {
        Some(path)
    } else {
        cwd.filter(|c| c.is_absolute()).map(|c| c.join(path))
    }
}

/// A program's name as a command line writes it: no folder, no `.exe`, lower case.
pub(super) fn program_name(word: &str) -> String {
    let name = word
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(word)
        .to_lowercase();
    match name.strip_suffix(".exe") {
        Some(bare) => bare.to_owned(),
        None => name,
    }
}

/// A name that holds passwords or keys.
fn secret(word: &str) -> bool {
    let lower = word.to_lowercase();
    let parts: Vec<&str> = lower.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
    if parts
        .iter()
        .any(|p| matches!(*p, ".ssh" | ".aws" | ".gnupg"))
    {
        return true;
    }
    let Some(name) = parts.last() else {
        return false;
    };
    let examples = [
        ".example",
        ".sample",
        ".template",
        ".dist",
        ".defaults",
        ".schema",
    ];
    *name == ".env"
        || (name.starts_with(".env.") && !examples.iter().any(|e| name.ends_with(e)))
        || [".key", ".pem", ".p12", ".pfx", ".keystore", ".jks"]
            .iter()
            .any(|e| name.ends_with(e))
        || matches!(
            *name,
            "id_rsa"
                | "id_dsa"
                | "id_ecdsa"
                | "id_ed25519"
                | ".netrc"
                | ".pgpass"
                | ".git-credentials"
        )
}

/// The folders `-t DIR`, `-tDIR`, `-rt DIR` or `--target-directory[=]DIR` name
/// (cp, mv, install, ln), up to `--`.
fn target_directories(args: &[String]) -> Vec<&str> {
    let mut found = Vec::new();
    let mut next = false;
    for arg in args {
        if next {
            found.push(arg.as_str());
            next = false;
        } else if arg == "--" {
            break;
        } else if arg == "--target-directory" {
            next = true;
        } else if let Some(dir) = arg.strip_prefix("--target-directory=") {
            found.push(dir);
        } else if let Some(short) = arg.strip_prefix('-').filter(|s| !s.starts_with('-')) {
            if let Some(at) = short.find('t') {
                let rest = &short[at + 1..];
                if rest.is_empty() {
                    next = true;
                } else {
                    found.push(rest);
                }
            }
        }
    }
    found
}

/// The system's temporary folders and devices: writing there is not leaving the project.
fn temporary(path: &Path) -> bool {
    let parts = lexical(path);
    [
        "/tmp",
        "/private/tmp",
        "/var/folders",
        "/private/var/folders",
        "/dev",
    ]
    .iter()
    .any(|t| parts.starts_with(&lexical(Path::new(t))))
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Piece {
    Word(String),
    /// A file written by a redirection.
    Out(String),
    /// A file read by one.
    In(String),
}

/// A simple command, and whether a `|` feeds it.
type Simple = (bool, Vec<Piece>);

struct Look<'a> {
    home: Option<&'a Path>,
    project: Option<PathBuf>,
    found: Found,
    /// A download (`curl`, `wget`) and a shell in the same call: `curl … | sh`.
    fetch: bool,
    shell: bool,
    /// The folders `Push-Location` left, for `Pop-Location`.
    pushed: Vec<Option<PathBuf>>,
    /// What is left of [`MAX_WORK`].
    work: usize,
}

impl Look<'_> {
    /// Takes `cost` from the work left; false once it ran out, and from then on.
    fn spend(&mut self, cost: usize) -> bool {
        match self.work.checked_sub(cost.max(1)) {
            Some(left) => {
                self.work = left;
                true
            }
            None => {
                self.work = 0;
                false
            }
        }
    }

    /// [`resolve`], paid for: `None` once the work ran out.
    fn place(&mut self, word: &str, cwd: &Option<PathBuf>) -> Option<Option<PathBuf>> {
        let cost = word.len() + cwd.as_ref().map_or(0, |c| c.as_os_str().len()) + 64;
        self.spend(cost)
            .then(|| resolve(word, cwd.as_deref(), self.home))
    }

    fn line(&mut self, line: &str, mut cwd: Option<PathBuf>, depth: usize) {
        if !self.spend(line.len()) {
            return;
        }
        let mut fed_by_download = false;
        for (piped, pieces) in lex(line) {
            let download = self.command(&pieces, &mut cwd, depth, piped && fed_by_download);
            fed_by_download = download || (piped && fed_by_download);
        }
    }

    /// Where a word leads, kept for the files never read and Ferlo's own; a
    /// name of passwords or keys is that kind. `KEY=value`: the value too.
    fn path(&mut self, word: &str, cwd: &Option<PathBuf>) {
        if word.is_empty() || word.contains(['\n', '`']) || word.contains("$(") {
            return;
        }
        let value = word
            .split_once('=')
            .map(|(_, v)| v)
            .filter(|v| !v.is_empty());
        for one in std::iter::once(word).chain(value) {
            if secret(one) {
                self.found.kinds.insert(Kind::Secrets);
            }
            let Some(at) = self.place(one, cwd) else {
                return;
            };
            self.found.paths.push((one.to_owned(), at));
        }
    }

    /// Outside the project, a place that cannot be told included; the temporary folders are not.
    fn leaves(&mut self, word: &str, cwd: &Option<PathBuf>) -> bool {
        self.leaving(word, cwd).is_some()
    }

    /// [`Self::leaves`], with where it leads to.
    fn leaving(&mut self, word: &str, cwd: &Option<PathBuf>) -> Option<Option<PathBuf>> {
        let at = self.place(word, cwd)?;
        let gone = match (&at, &self.project) {
            (Some(at), Some(project)) => !temporary(at) && outside(at, project),
            (Some(at), None) => !temporary(at),
            (None, _) => true,
        };
        gone.then_some(at)
    }

    /// What a command deletes or replaces, where it can be told.
    fn takes(&mut self, word: &str, cwd: &Option<PathBuf>) {
        if let Some(Some(at)) = self.place(word, cwd) {
            self.found.removed.push(at);
        }
    }

    fn write(&mut self, word: &str, cwd: &Option<PathBuf>) {
        if let Some(at) = self.leaving(word, cwd) {
            self.found.kinds.insert(Kind::Outside);
            // `~/ok/$X` resolves inside the folder only on paper: the shell may take it anywhere.
            let told = !word.contains(['$', '`']);
            self.found.outside.push(at.filter(|_| told));
        }
    }

    fn kind(&mut self, kind: Kind) {
        self.found.kinds.insert(kind);
    }

    /// One simple command; whether it downloads.
    fn command(
        &mut self,
        pieces: &[Piece],
        cwd: &mut Option<PathBuf>,
        depth: usize,
        fed_by_download: bool,
    ) -> bool {
        let mut words: Vec<String> = Vec::new();
        for piece in pieces {
            match piece {
                Piece::Word(w) => words.push(w.clone()),
                Piece::Out(target) => {
                    self.path(target, cwd);
                    self.write(target, cwd);
                }
                Piece::In(source) => self.path(source, cwd),
            }
        }
        self.words(&words, cwd, depth, fed_by_download)
    }

    fn words(
        &mut self,
        words: &[String],
        cwd: &mut Option<PathBuf>,
        depth: usize,
        fed_by_download: bool,
    ) -> bool {
        if !self.spend(command_cost(words.iter().map(String::len)).unwrap_or(usize::MAX)) {
            return false;
        }
        if depth < MAX_DEPTH {
            for word in words {
                for inner in substitutions(word) {
                    self.line(&inner, cwd.clone(), depth + 1);
                }
            }
        }
        let (start, sudo, xargs) = unwrap(words);
        let Some(program) = words.get(start) else {
            for word in words {
                self.path(word, cwd);
            }
            return false;
        };
        let name = program_name(program);
        let args = &words[start + 1..];
        if name != "echo" && name != "printf" {
            for word in words {
                self.path(word, cwd);
            }
        }
        let mut command = vec![name.clone()];
        command.extend(args.iter().cloned());
        self.found.commands.push(command);
        let positional: Vec<&str> = args
            .iter()
            .map(String::as_str)
            .filter(|a| !a.starts_with('-'))
            .collect();
        let has = |word: &str| args.iter().any(|a| a == word);
        if sudo && positional.contains(&"install") {
            self.kind(Kind::Install);
        }
        match name.as_str() {
            "cd" | "pushd" => {
                *cwd = match positional.first() {
                    None => self.home.map(Path::to_path_buf),
                    Some(to) => match self.place(to, cwd) {
                        Some(at) => at,
                        None => return false,
                    },
                };
            }
            "git" => self.git(args),
            "gh" => self.gh(args, &positional),
            "rm" | "rmdir" | "unlink" => self.remove(args, cwd, xargs),
            "shred" | "srm" | "wipefs" | "fdisk" => self.kind(Kind::Delete),
            n if n.starts_with("mkfs") || n.starts_with("newfs") => self.kind(Kind::Delete),
            "diskutil" => {
                let erase = ["erase", "zero", "random", "secure", "reformat", "partition"];
                if positional
                    .iter()
                    .any(|p| erase.iter().any(|e| p.to_lowercase().starts_with(e)))
                {
                    self.kind(Kind::Delete);
                }
            }
            "find" => self.find(args, cwd, depth),
            "dd" => {
                for target in args.iter().filter_map(|a| a.strip_prefix("of=")) {
                    let device = self
                        .place(target, cwd)
                        .flatten()
                        .is_some_and(|at| lexical(&at).starts_with(&lexical(Path::new("/dev"))));
                    if device && target != "/dev/null" {
                        self.kind(Kind::Delete);
                    } else {
                        self.write(target, cwd);
                    }
                }
            }
            "terraform" | "tofu" | "terragrunt" => {
                let changes = ["apply", "destroy", "import", "taint", "untaint"];
                let state = ["rm", "mv", "push", "replace-provider"];
                if positional.iter().any(|p| changes.contains(p))
                    || (positional.contains(&"state")
                        && positional.iter().any(|p| state.contains(p)))
                {
                    self.kind(Kind::Production);
                }
            }
            "pulumi" => {
                if positional.iter().any(|p| {
                    ["up", "destroy", "down", "dn", "import", "refresh", "cancel"].contains(p)
                }) {
                    self.kind(Kind::Production);
                }
            }
            "kubectl" | "oc" => self.kube(args),
            "helm" => {
                let changes = [
                    "install",
                    "upgrade",
                    "uninstall",
                    "delete",
                    "del",
                    "un",
                    "rollback",
                ];
                if positional.iter().any(|p| changes.contains(p)) {
                    self.kind(Kind::Production);
                }
            }
            "aws" => self.aws(args),
            "gcloud" | "az" => {
                let changes = [
                    "delete",
                    "rm",
                    "deploy",
                    "create",
                    "update",
                    "apply",
                    "stop",
                    "reset",
                    "resize",
                    "restart",
                    "scale",
                    "add-iam-policy-binding",
                    "remove-iam-policy-binding",
                    "set-iam-policy",
                ];
                if positional.iter().any(|p| changes.contains(p)) {
                    self.kind(Kind::Production);
                }
            }
            "brew" => {
                if positional
                    .iter()
                    .any(|p| ["install", "reinstall", "upgrade", "tap"].contains(p))
                {
                    self.kind(Kind::Install);
                }
            }
            "npm" | "pnpm" | "bun" => {
                let global = args
                    .iter()
                    .any(|a| a == "-g" || a == "--global" || a == "--location=global");
                if global
                    && positional.iter().any(|p| {
                        ["install", "i", "add", "update", "up", "upgrade", "link"].contains(p)
                    })
                {
                    self.kind(Kind::Install);
                }
            }
            "yarn" => {
                if positional.first() == Some(&"global") && positional.contains(&"add") {
                    self.kind(Kind::Install);
                }
            }
            "pipx" => {
                if positional
                    .iter()
                    .any(|p| ["install", "upgrade", "reinstall", "inject"].contains(p))
                {
                    self.kind(Kind::Install);
                }
            }
            "uv" => {
                if (positional.contains(&"tool") && positional.contains(&"install"))
                    || (positional.contains(&"pip") && has("--system"))
                {
                    self.kind(Kind::Install);
                }
            }
            n if n == "pip" || n.starts_with("pip3") || (n.starts_with("python") && has("pip")) => {
                let system = ["--user", "--break-system-packages", "--system"]
                    .iter()
                    .any(|f| has(f));
                if positional.contains(&"install") && system {
                    self.kind(Kind::Install);
                }
            }
            "gem" | "cargo" | "go" | "asdf" => {
                if positional.first() == Some(&"install") {
                    self.kind(Kind::Install);
                }
            }
            "apt" | "apt-get" | "yum" | "dnf" | "zypper" | "port" | "snap" | "flatpak" | "mas"
            | "choco" | "winget" | "scoop" => {
                if positional.iter().any(|p| {
                    [
                        "install",
                        "reinstall",
                        "upgrade",
                        "dist-upgrade",
                        "full-upgrade",
                    ]
                    .contains(p)
                }) {
                    self.kind(Kind::Install);
                }
            }
            "apk" if positional.first() == Some(&"add") => self.kind(Kind::Install),
            "pacman"
                if args
                    .iter()
                    .any(|a| a.starts_with("-S") || a.starts_with("-U")) =>
            {
                self.kind(Kind::Install)
            }
            "nix-env" if args.iter().any(|a| a == "-i" || a == "--install") => {
                self.kind(Kind::Install)
            }
            "nix" if positional.contains(&"profile") && positional.contains(&"install") => {
                self.kind(Kind::Install)
            }
            "installer" if has("-pkg") => self.kind(Kind::Install),
            "softwareupdate"
                if args
                    .iter()
                    .any(|a| a == "-i" || a == "--install" || a == "-ia") =>
            {
                self.kind(Kind::Install)
            }
            "curl" | "wget" => {
                let outputs = ["-o", "--output", "-O", "--output-document"];
                for (at, arg) in args.iter().enumerate() {
                    // curl's -O names the file after the URL, in the folder it runs in.
                    if outputs.contains(&arg.as_str()) && !(name == "curl" && arg == "-O") {
                        if let Some(target) = args.get(at + 1).filter(|t| t.as_str() != "-") {
                            self.write(target, cwd);
                        }
                    }
                }
                self.fetch = true;
                return true;
            }
            "tee" => {
                for target in &positional {
                    self.write(target, cwd);
                }
            }
            "cp" | "mv" | "rsync" | "install" | "ln" | "scp" => {
                if name == "mv" {
                    for moved in &positional {
                        self.takes(moved, cwd);
                    }
                }
                if let Some(target) = positional
                    .last()
                    .filter(|t| positional.len() > 1 && !t.contains(':'))
                {
                    self.write(target, cwd);
                }
                // `cp -t /dest a b`: the folder given by -t is where it writes, not the last word.
                if matches!(name.as_str(), "cp" | "mv" | "install" | "ln") {
                    for target in target_directories(args) {
                        self.write(target, cwd);
                    }
                }
            }
            "touch" | "mkdir" | "chmod" | "chown" | "chgrp" | "truncate" => {
                for target in &positional {
                    self.write(target, cwd);
                }
            }
            "security" => {
                let reads = [
                    "find-generic-password",
                    "find-internet-password",
                    "dump-keychain",
                    "export",
                ];
                if positional.first().is_some_and(|p| reads.contains(p)) {
                    self.kind(Kind::Secrets);
                }
            }
            "printenv" => self.kind(Kind::Secrets),
            "env" => match env_options(args).1 {
                // `env -S "…"`: its words, then the others as they were, read as env's again.
                Some(again) if depth < MAX_DEPTH => {
                    let again: Vec<String> =
                        std::iter::once(program.clone()).chain(again).collect();
                    self.words(&again, &mut cwd.clone(), depth + 1, false);
                }
                None if start + 1 == words.len() => self.kind(Kind::Secrets),
                _ => {}
            },
            "op" if positional.first() == Some(&"read")
                || positional.starts_with(&["item", "get"]) =>
            {
                self.kind(Kind::Secrets)
            }
            "sh" | "bash" | "zsh" | "dash" | "ksh" | "fish" => {
                self.shell = true;
                if let Some(script) = inline_script(args).filter(|_| depth < MAX_DEPTH) {
                    self.line(script, cwd.clone(), depth + 1);
                }
            }
            "powershell" | "pwsh" => self.powershell(args, cwd, depth),
            "cmd" => self.cmd_exe(args, cwd, depth),
            n if fed_by_download
                && (n.starts_with("python") || matches!(n, "node" | "ruby" | "perl" | "php")) =>
            {
                self.kind(Kind::Install);
            }
            "eval" if depth < MAX_DEPTH => self.line(&args.join(" "), cwd.clone(), depth + 1),
            _ => {}
        }
        false
    }
}

#[cfg(test)]
pub(super) fn words_of(line: &str) -> Vec<Vec<String>> {
    lex(line)
        .into_iter()
        .map(|(_, pieces)| {
            pieces
                .into_iter()
                .map(|p| match p {
                    Piece::Word(w) => w,
                    Piece::Out(w) => format!(">{w}"),
                    Piece::In(w) => format!("<{w}"),
                })
                .collect()
        })
        .collect()
}
