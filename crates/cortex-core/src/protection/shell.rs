//! What a tool call does, as the protection reads it: the kinds of action
//! in it, the words that may name a file, and each simple command of a shell
//! line. On the strict side: a word that may be a path is read as one, and
//! a place that cannot be told (a variable in it) is outside the project.

use super::{Call, Kind};
use crate::approval::{lexical, outside};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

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
}

pub(super) fn look(call: &Call<'_>, home: Option<&Path>) -> Found {
    let mut look = Look {
        home,
        project: call.project.or(call.cwd).map(PathBuf::from),
        found: Found::default(),
        fetch: false,
        shell: false,
        work: MAX_WORK,
    };
    let cwd = call.cwd.map(PathBuf::from);
    let get = |key: &str| call.input.get(key).and_then(Value::as_str);
    match call.tool {
        "Bash" => {
            if let Some(line) = get("command") {
                look.line(line, cwd, 0);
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
                if positional
                    .iter()
                    .any(|p| ["up", "destroy", "import", "refresh", "cancel"].contains(p))
                {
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

    fn git(&mut self, args: &[String]) {
        let mut at = 0;
        while let Some(arg) = args.get(at) {
            match arg.as_str() {
                "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace" => at += 2,
                a if a.starts_with('-') => at += 1,
                _ => break,
            }
        }
        let Some(sub) = args.get(at) else { return };
        let rest = &args[at + 1..];
        let has = |word: &str| rest.iter().any(|a| a == word);
        let short = |letter: char| {
            rest.iter()
                .any(|a| a.starts_with('-') && !a.starts_with("--") && a.contains(letter))
        };
        let positional = || rest.iter().filter(|a| !a.starts_with('-'));
        match sub.as_str() {
            "push" => {
                self.kind(Kind::Push);
                let forced = rest.iter().any(|a| {
                    a == "--force"
                        || a.starts_with("--force-with-lease")
                        || a == "--force-if-includes"
                        || a == "--mirror"
                });
                if forced || short('f') || positional().any(|p| p.starts_with('+')) {
                    self.kind(Kind::History);
                }
                if has("--delete") || short('d') || positional().any(|p| p.starts_with(':')) {
                    self.kind(Kind::Delete);
                }
            }
            "reset" if has("--hard") => self.kind(Kind::Delete),
            "clean" if has("--force") || short('f') => self.kind(Kind::Delete),
            "checkout" if has("--force") || has("-f") => self.kind(Kind::Delete),
            "restore" if !(has("--staged") || has("-S")) || has("--worktree") || has("-W") => {
                self.kind(Kind::Delete)
            }
            "stash" if rest.first().is_some_and(|a| a == "drop" || a == "clear") => {
                self.kind(Kind::Delete)
            }
            "branch"
                if has("-D")
                    || ((has("-d") || has("--delete")) && (has("-f") || has("--force"))) =>
            {
                self.kind(Kind::Delete)
            }
            "filter-branch" | "filter-repo" => self.kind(Kind::History),
            _ => {}
        }
    }

    fn gh(&mut self, args: &[String], positional: &[&str]) {
        let writes: &[(&str, &[&str])] = &[
            (
                "pr",
                &[
                    "merge", "create", "close", "reopen", "comment", "review", "edit", "ready",
                    "lock", "unlock",
                ],
            ),
            (
                "issue",
                &[
                    "create", "close", "reopen", "comment", "edit", "delete", "transfer", "lock",
                    "unlock", "pin", "unpin",
                ],
            ),
            (
                "release",
                &["create", "upload", "edit", "delete", "delete-asset"],
            ),
            (
                "repo",
                &[
                    "create",
                    "delete",
                    "edit",
                    "rename",
                    "archive",
                    "unarchive",
                    "fork",
                    "sync",
                ],
            ),
        ];
        match (positional.first(), positional.get(1)) {
            (Some(&"auth"), Some(&"token")) => self.kind(Kind::Secrets),
            (Some(&"api"), _) => {
                let mut method = None;
                for (at, arg) in args.iter().enumerate() {
                    if arg == "-X" || arg == "--method" {
                        method = args.get(at + 1).map(|m| m.to_uppercase());
                    } else if let Some(m) = arg
                        .strip_prefix("--method=")
                        .or_else(|| arg.strip_prefix("-X"))
                    {
                        method = Some(m.to_uppercase());
                    }
                }
                let fields = args.iter().any(|a| {
                    ["-f", "-F", "--field", "--raw-field", "--input"].contains(&a.as_str())
                });
                let sends = match method.as_deref() {
                    Some("GET" | "HEAD") => false,
                    Some(_) => true,
                    None => fields,
                };
                if sends {
                    self.kind(Kind::Push);
                }
            }
            (Some(group), Some(verb))
                if writes
                    .iter()
                    .any(|(g, verbs)| g == group && verbs.contains(verb)) =>
            {
                self.kind(Kind::Push);
            }
            _ => {}
        }
    }

    /// `rm` and the like: gone for good when what goes is outside the project,
    /// or cannot be told (`xargs rm` takes its files from elsewhere).
    fn remove(&mut self, args: &[String], cwd: &Option<PathBuf>, xargs: bool) {
        let mut options = true;
        let mut targets = Vec::new();
        for arg in args {
            if options && arg == "--" {
                options = false;
            } else if !(options && arg.starts_with('-')) {
                targets.push(arg.as_str());
            }
        }
        let mut gone = targets.is_empty() && xargs;
        for target in targets {
            gone |= self.leaves(target, cwd);
            self.takes(target, cwd);
        }
        if gone {
            self.kind(Kind::Delete);
        }
    }

    fn find(&mut self, args: &[String], cwd: &mut Option<PathBuf>, depth: usize) {
        let mut starts: Vec<&str> = Vec::new();
        let mut at = 0;
        // Options before the start paths, GNU's and BSD's; BSD's `-f` names one.
        while let Some(option) = args.get(at) {
            match option.as_str() {
                "-H" | "-L" | "-P" | "-E" | "-X" | "-d" | "-s" | "-x" => at += 1,
                "-D" => at += 2,
                "-f" => {
                    starts.extend(args.get(at + 1).map(String::as_str));
                    at += 2;
                }
                o if o.starts_with("-O") => at += 1,
                _ => break,
            }
        }
        starts.extend(
            args.iter()
                .skip(at)
                .map(String::as_str)
                .take_while(|a| !a.starts_with('-') && *a != "(" && *a != "!"),
        );
        if starts.is_empty() {
            starts.push(".");
        }
        if args.iter().any(|a| a == "-delete") {
            let mut gone = false;
            for start in &starts {
                gone |= self.leaves(start, cwd);
                self.takes(start, cwd);
            }
            if gone {
                self.kind(Kind::Delete);
            }
        }
        let execs = ["-exec", "-execdir", "-ok", "-okdir"];
        for (at, _) in args
            .iter()
            .enumerate()
            .filter(|(_, a)| execs.contains(&a.as_str()))
        {
            let run: Vec<&String> = args[at + 1..]
                .iter()
                .take_while(|a| !matches!(a.as_str(), ";" | "+" | "\\;"))
                .collect();
            for start in starts.iter().filter(|_| depth < MAX_DEPTH) {
                // Paid for before it is built: a long start path in many `{}` is large.
                let cost = command_cost(run.iter().map(|w| match w.as_str() {
                    "{}" => start.len(),
                    _ => w.len(),
                }));
                if cost.is_none_or(|cost| cost > self.work) {
                    self.work = 0;
                    return;
                }
                let words: Vec<String> = run
                    .iter()
                    .map(|w| {
                        if w.as_str() == "{}" {
                            (*start).to_owned()
                        } else {
                            (*w).clone()
                        }
                    })
                    .collect();
                self.words(&words, cwd, depth + 1, false);
            }
        }
    }

    fn kube(&mut self, args: &[String]) {
        let valued = [
            "-n",
            "--namespace",
            "--context",
            "--cluster",
            "--kubeconfig",
            "-s",
            "--server",
            "--user",
            "--token",
            "--as",
            "--as-group",
            "-l",
            "--selector",
        ];
        let mut at = 0;
        while let Some(arg) = args.get(at) {
            match arg.as_str() {
                a if valued.contains(&a) => at += 2,
                a if a.starts_with('-') => at += 1,
                _ => break,
            }
        }
        let verb = args.get(at).map(String::as_str);
        let next = args[(at + 1).min(args.len())..]
            .iter()
            .find(|a| !a.starts_with('-'))
            .map(String::as_str);
        let writes = [
            "apply",
            "create",
            "delete",
            "replace",
            "patch",
            "scale",
            "edit",
            "set",
            "drain",
            "cordon",
            "uncordon",
            "taint",
            "label",
            "annotate",
            "autoscale",
            "expose",
            "run",
            "exec",
            "cp",
            "debug",
        ];
        let rollout = verb == Some("rollout")
            && next.is_some_and(|n| ["restart", "undo", "pause", "resume"].contains(&n));
        if verb.is_some_and(|v| writes.contains(&v)) || rollout {
            self.kind(Kind::Production);
        }
    }

    fn aws(&mut self, args: &[String]) {
        let valued = [
            "--profile",
            "--region",
            "--output",
            "--endpoint-url",
            "--query",
            "--color",
            "--ca-bundle",
            "--cli-read-timeout",
            "--cli-connect-timeout",
            "--cli-binary-format",
        ];
        let mut positional = Vec::new();
        let mut at = 0;
        while let Some(arg) = args.get(at) {
            if valued.contains(&arg.as_str()) {
                at += 2;
                continue;
            }
            if !arg.starts_with('-') {
                positional.push(arg.as_str());
            }
            at += 1;
        }
        let (Some(service), op) = (positional.first().copied(), positional.get(1).copied()) else {
            return;
        };
        let reads = [
            "describe",
            "get",
            "list",
            "head",
            "batch-get",
            "scan",
            "query",
            "search",
            "lookup",
            "filter",
            "validate",
            "test",
            "wait",
            "help",
            "select",
            "estimate",
            "preview",
            "simulate",
            "check",
            "detect",
            "download",
            "view",
            "show",
            "ls",
            "tail",
        ];
        match (service, op) {
            ("s3", Some("rm" | "rb" | "mv")) => self.kind(Kind::Production),
            ("s3", Some("cp" | "sync"))
                if positional.last().is_some_and(|p| p.starts_with("s3://")) =>
            {
                self.kind(Kind::Production)
            }
            ("s3", _) => {}
            ("configure", Some("get" | "export-credentials")) => self.kind(Kind::Secrets),
            ("sso" | "configure" | "sts" | "help" | "history" | "cli", _) => {}
            (_, Some(op)) if !reads.iter().any(|r| op.starts_with(r)) => {
                self.kind(Kind::Production)
            }
            _ => {}
        }
    }
}

/// What reading a simple command of words this long costs; `None` past `usize`.
fn command_cost(lengths: impl Iterator<Item = usize>) -> Option<usize> {
    lengths
        .into_iter()
        .try_fold(32usize, |sum, len| sum.checked_add(len)?.checked_add(32))
}

/// `NAME=value`.
fn assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        name.chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// Where the program starts, past `VAR=value`, the shell's own words (`if`,
/// `then`, `!`…), `sudo`, `env`, `xargs` and the like and their options;
/// whether `sudo` or `xargs` came before it.
fn unwrap(words: &[String]) -> (usize, bool, bool) {
    let (mut at, mut sudo, mut xargs) = (0, false, false);
    // The options of each that take a value.
    let valued = |program: &str| -> &'static [&'static str] {
        match program {
            "sudo" | "doas" => &["-u", "-g", "-C", "-h", "-p", "-U", "-r", "-t", "-T", "-D"],
            "nice" => &["-n"],
            "xargs" => &["-I", "-n", "-P", "-L", "-s", "-d", "-E", "-J", "-R", "-S"],
            "timeout" => &["-s", "-k", "--signal", "--kill-after"],
            _ => &[],
        }
    };
    while let Some(word) = words.get(at) {
        let reserved = [
            "if", "then", "else", "elif", "fi", "do", "done", "while", "until", "!", "{", "}",
        ];
        if assignment(word) || reserved.contains(&word.as_str()) {
            at += 1;
            continue;
        }
        let name = program_name(word);
        if !matches!(
            name.as_str(),
            "sudo"
                | "doas"
                | "env"
                | "command"
                | "builtin"
                | "exec"
                | "nohup"
                | "time"
                | "noglob"
                | "nice"
                | "xargs"
                | "timeout"
                | "caffeinate"
                | "stdbuf"
        ) {
            break;
        }
        sudo |= name == "sudo" || name == "doas";
        xargs |= name == "xargs";
        let mut next = at + 1;
        if name == "env" {
            let (used, split) = env_options(&words[next..]);
            // `env -S "…"` runs the line it splits: `env` is the program.
            if split.is_some() {
                break;
            }
            next += used;
        }
        while let Some(option) = words.get(next).filter(|_| name != "env") {
            if option == "--" {
                next += 1;
                break;
            }
            if option.starts_with('-') {
                next += if valued(&name).contains(&option.as_str()) {
                    2
                } else {
                    1
                };
            } else {
                break;
            }
        }
        if name == "timeout" && next < words.len() {
            next += 1;
        }
        // A bare `env` prints the variables: it is the program.
        if next >= words.len() {
            break;
        }
        at = next;
    }
    (at, sudo, xargs)
}

/// `env`'s options, GNU's and BSD's: how many words they take, `NAME=value`
/// included, and with `-S`/`--split-string` the words env goes on with: its
/// operand split, then the words after it as they were.
fn env_options(args: &[String]) -> (usize, Option<Vec<String>>) {
    let split = |value: &str, rest: &[String]| {
        let mut words = split_string(value);
        words.extend(rest.iter().cloned());
        Some(words)
    };
    let mut at = 0;
    while let Some(arg) = args.get(at) {
        if arg == "--" {
            return (at + 1, None);
        }
        at += 1;
        if let Some(long) = arg.strip_prefix("--") {
            let (name, value) = match long.split_once('=') {
                Some((name, value)) => (name, Some(value)),
                None => (long, None),
            };
            let value = match value {
                Some(value) => Some(value),
                None if matches!(name, "split-string" | "unset" | "chdir") => {
                    at += 1;
                    args.get(at - 1).map(String::as_str)
                }
                None => None,
            };
            if name == "split-string" {
                let at = at.min(args.len());
                return (at, split(value.unwrap_or_default(), &args[at..]));
            }
            continue;
        }
        match arg.strip_prefix('-') {
            Some(letters) => {
                // Short options together (`-iu NAME`): the first that takes a value takes the rest.
                if let Some((i, letter)) = letters
                    .char_indices()
                    .find(|(_, l)| matches!(l, 'u' | 'C' | 'S' | 'P'))
                {
                    let rest = &letters[i + letter.len_utf8()..];
                    let value = if rest.is_empty() {
                        at += 1;
                        args.get(at - 1).map_or("", String::as_str)
                    } else {
                        rest
                    };
                    if letter == 'S' {
                        let at = at.min(args.len());
                        return (at, split(value, &args[at..]));
                    }
                }
            }
            None if assignment(arg) => {}
            None => return (at - 1, None),
        }
    }
    (at.min(args.len()), None)
}

/// `env -S`'s operand as the words it gives: split at blanks, quotes and
/// backslashes taken away (GNU's other escapes are left as they are).
fn split_string(value: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut quote: Option<char> = None;
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (None, ' ' | '\t' | '\n') => words.extend(word.take()),
            (None, '\'' | '"') => {
                quote = Some(c);
                word.get_or_insert_with(String::new);
            }
            (Some(q), _) if c == q => quote = None,
            (Some('\''), _) => word.get_or_insert_with(String::new).push(c),
            (_, '\\') => {
                if let Some(next) = chars.next() {
                    word.get_or_insert_with(String::new).push(next);
                }
            }
            _ => word.get_or_insert_with(String::new).push(c),
        }
    }
    words.extend(word);
    words
}

/// The script a shell runs with `-c`: its first word that is not an option,
/// whether the options come before `-c` or after it (`bash -c -e "…"`).
fn inline_script(args: &[String]) -> Option<&str> {
    let mut inline = false;
    let mut at = 0;
    while let Some(arg) = args.get(at) {
        if arg == "--" || arg == "-" {
            at += 1;
            break;
        }
        let Some(letters) = arg.strip_prefix(['-', '+']) else {
            break;
        };
        at += 1;
        if let Some(long) = letters.strip_prefix('-') {
            if matches!(long, "rcfile" | "init-file") {
                at += 1;
            }
            continue;
        }
        // One letter at a time: `o` and `O` take the next word, wherever they
        // sit in the group (`-oc pipefail "…"`).
        for letter in letters.chars() {
            match letter {
                'c' if arg.starts_with('-') => inline = true,
                'o' | 'O' => at += 1,
                _ => {}
            }
        }
    }
    args.get(at).filter(|_| inline).map(String::as_str)
}

/// The inside of each `$(…)` and backticks of a word, in turn; one not
/// closed runs to the end of the word (a `$(` to its last `)`, as before).
fn substitutions(word: &str) -> Vec<String> {
    if !word.contains("$(") && !word.contains('`') {
        return Vec::new();
    }
    let work = &mut scan_allowance(word.len());
    let chars: Vec<char> = word.chars().collect();
    let mut found = Vec::new();
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        let (start, end) = match (c, chars.get(i + 1)) {
            ('$', Some('(')) => (i + 2, close_paren(&chars, i + 2, 0, work)),
            ('`', _) => (i + 1, close_tick(&chars, i + 1, work)),
            _ => {
                i += 1;
                continue;
            }
        };
        let Some(end) = end else {
            let end = match c {
                '$' => chars
                    .iter()
                    .rposition(|c| *c == ')')
                    .filter(|e| *e >= start),
                _ => None,
            };
            found.push(chars[start..end.unwrap_or(chars.len())].iter().collect());
            break;
        };
        found.push(chars[start..end].iter().collect());
        i = end + 1;
    }
    found
}

/// The `)` that closes a `$(` whose inside starts at `i`: quotes, escapes,
/// parentheses and other substitutions in it skipped. `None` when it is not
/// closed, nested past [`MAX_NEST`], or past its [`scan_allowance`]: a scan
/// that fails may be started again further on.
fn close_paren(chars: &[char], mut i: usize, nest: usize, work: &mut usize) -> Option<usize> {
    if nest > MAX_NEST {
        return None;
    }
    let mut open = 0usize;
    while let Some(&c) = chars.get(i) {
        *work = work.checked_sub(1)?;
        match c {
            '\\' => i += 1,
            '\'' => {
                i += 1;
                while *chars.get(i)? != '\'' {
                    *work = work.checked_sub(1)?;
                    i += 1;
                }
            }
            '"' => i = close_quote(chars, i + 1, nest + 1, work)?,
            '`' => i = close_tick(chars, i + 1, work)?,
            '$' if chars.get(i + 1) == Some(&'(') => i = close_paren(chars, i + 2, nest + 1, work)?,
            '(' => open += 1,
            ')' if open == 0 => return Some(i),
            ')' => open -= 1,
            _ => {}
        }
        i += 1;
    }
    None
}

/// The `"` that closes a string whose inside starts at `i`.
fn close_quote(chars: &[char], mut i: usize, nest: usize, work: &mut usize) -> Option<usize> {
    while let Some(&c) = chars.get(i) {
        *work = work.checked_sub(1)?;
        match c {
            '\\' => i += 1,
            '"' => return Some(i),
            '`' => i = close_tick(chars, i + 1, work)?,
            '$' if chars.get(i + 1) == Some(&'(') => i = close_paren(chars, i + 2, nest + 1, work)?,
            _ => {}
        }
        i += 1;
    }
    None
}

/// The backtick that closes one whose inside starts at `i`.
fn close_tick(chars: &[char], mut i: usize, work: &mut usize) -> Option<usize> {
    while let Some(&c) = chars.get(i) {
        *work = work.checked_sub(1)?;
        match c {
            '\\' => i += 1,
            '`' => return Some(i),
            _ => {}
        }
        i += 1;
    }
    None
}

/// The word `$'…'` gives, from its first character on, read as bash reads
/// it: escapes are bytes (UTF-8 after, a broken one replaced) and a NUL ends
/// the value (`$'git\0x'` is `git`); where it ends.
fn ansi_c(chars: &[char], mut i: usize, word: &mut String) -> usize {
    let mut bytes: Vec<u8> = Vec::new();
    let mut utf8 = [0u8; 4];
    while let Some(&c) = chars.get(i) {
        i += 1;
        if c == '\'' {
            break;
        }
        if c != '\\' {
            bytes.extend_from_slice(c.encode_utf8(&mut utf8).as_bytes());
            continue;
        }
        let Some(&e) = chars.get(i) else { break };
        i += 1;
        let (radix, most) = match e {
            'x' => (16, 2),
            'u' => (16, 4),
            'U' => (16, 8),
            '0'..='7' => (8, 3),
            _ => (0, 0),
        };
        if radix > 0 {
            // An octal escape's first digit is `e` itself.
            let mut j = if radix == 8 { i - 1 } else { i };
            let mut value = 0u32;
            while j < i + most - usize::from(radix == 8) {
                let Some(digit) = chars.get(j).and_then(|d| d.to_digit(radix)) else {
                    break;
                };
                value = value * radix + digit;
                j += 1;
            }
            if j > i || radix == 8 {
                if matches!(e, 'u' | 'U') {
                    let one = char::from_u32(value).unwrap_or(char::REPLACEMENT_CHARACTER);
                    bytes.extend_from_slice(one.encode_utf8(&mut utf8).as_bytes());
                } else {
                    // A byte, as bash keeps it: `\547` is `g`.
                    bytes.push(value as u8);
                }
                i = j;
                continue;
            }
        }
        let byte = match e {
            'a' => 0x07,
            'b' => 0x08,
            'e' | 'E' => 0x1b,
            'f' => 0x0c,
            'n' => b'\n',
            'r' => b'\r',
            't' => b'\t',
            'v' => 0x0b,
            '\\' => b'\\',
            '\'' => b'\'',
            '"' => b'"',
            '?' => b'?',
            _ => {
                bytes.push(b'\\');
                bytes.extend_from_slice(e.encode_utf8(&mut utf8).as_bytes());
                continue;
            }
        };
        bytes.push(byte);
    }
    let value = bytes.split(|b| *b == 0).next().unwrap_or_default();
    word.push_str(&String::from_utf8_lossy(value));
    i
}

#[derive(Default)]
struct Lexer {
    commands: Vec<Simple>,
    current: Vec<Piece>,
    piped: bool,
    word: String,
    started: bool,
    /// The next word is a redirection's file: true for one written.
    redirect: Option<bool>,
    /// The next word ends a here-document (`<<-`: its lines may start with tabs).
    delimiter: Option<bool>,
    heredocs: Vec<(String, bool)>,
}

impl Lexer {
    fn end_word(&mut self) {
        if !self.started {
            return;
        }
        self.started = false;
        let word = std::mem::take(&mut self.word);
        if let Some(tabs) = self.delimiter.take() {
            self.heredocs.push((word, tabs));
            return;
        }
        self.current.push(match self.redirect.take() {
            Some(true) => Piece::Out(word),
            Some(false) => Piece::In(word),
            None => Piece::Word(word),
        });
    }

    fn end_command(&mut self, next_piped: bool) {
        self.end_word();
        self.redirect = None;
        if !self.current.is_empty() {
            self.commands
                .push((self.piped, std::mem::take(&mut self.current)));
        }
        self.piped = next_piped;
    }
}

/// A shell line's simple commands: split at `;`, `&`, `|`, `&&`, `||`, new
/// lines, `(`, `)`, `$(` and backticks, quotes and escapes taken away; a
/// redirection's file apart; a here-document's lines are its data and a
/// comment is skipped.
fn lex(line: &str) -> Vec<Simple> {
    let work = &mut scan_allowance(line.len());
    let chars: Vec<char> = line.chars().collect();
    let mut lx = Lexer::default();
    let mut i = 0;
    let at = |i: usize| chars.get(i).copied();
    while let Some(c) = at(i) {
        match c {
            '\\' => {
                if let Some(next) = at(i + 1).filter(|n| *n != '\n') {
                    lx.word.push(next);
                    lx.started = true;
                }
                i += 2;
            }
            '\'' => {
                lx.started = true;
                i += 1;
                while let Some(q) = at(i).filter(|q| *q != '\'') {
                    lx.word.push(q);
                    i += 1;
                }
                i += 1;
            }
            '$' if at(i + 1) == Some('\'') => {
                lx.started = true;
                i = ansi_c(&chars, i + 2, &mut lx.word);
            }
            // `$"…"`, a string to translate: read as "…".
            '$' if at(i + 1) == Some('"') => i += 1,
            '"' => {
                lx.started = true;
                i += 1;
                while let Some(q) = at(i).filter(|q| *q != '"') {
                    // A substitution is a line of its own: kept whole, its quotes too.
                    let end = match (q, at(i + 1)) {
                        ('$', Some('(')) => close_paren(&chars, i + 2, 0, work),
                        ('`', _) => close_tick(&chars, i + 1, work),
                        _ => None,
                    };
                    if let Some(end) = end {
                        lx.word.extend(&chars[i..=end]);
                        i = end + 1;
                        continue;
                    }
                    match (q, at(i + 1)) {
                        ('\\', Some(n @ ('"' | '\\' | '$' | '`'))) => {
                            lx.word.push(n);
                            i += 2;
                        }
                        ('\\', Some('\n')) => i += 2,
                        _ => {
                            lx.word.push(q);
                            i += 1;
                        }
                    }
                }
                i += 1;
            }
            ' ' | '\t' | '\r' => {
                lx.end_word();
                i += 1;
            }
            '\n' => {
                lx.end_command(false);
                i += 1;
                for (end, tabs) in std::mem::take(&mut lx.heredocs) {
                    while i < chars.len() {
                        let stop = chars[i..]
                            .iter()
                            .position(|c| *c == '\n')
                            .map_or(chars.len(), |p| i + p);
                        let text: String = chars[i..stop].iter().collect();
                        i = stop + 1;
                        let text = if tabs {
                            text.trim_start_matches('\t')
                        } else {
                            text.as_str()
                        };
                        if text == end {
                            break;
                        }
                    }
                }
            }
            ';' | '(' | ')' | '`' => {
                lx.end_command(false);
                i += 1;
            }
            '$' if at(i + 1) == Some('(') => {
                lx.end_command(false);
                i += 2;
            }
            '&' if at(i + 1) == Some('>') => {
                lx.end_word();
                lx.redirect = Some(true);
                i += if at(i + 2) == Some('>') { 3 } else { 2 };
            }
            '&' => {
                lx.end_command(false);
                i += if at(i + 1) == Some('&') { 2 } else { 1 };
            }
            '|' => {
                let pipe = !matches!(at(i + 1), Some('|'));
                lx.end_command(pipe);
                i += if matches!(at(i + 1), Some('|' | '&')) {
                    2
                } else {
                    1
                };
            }
            '>' | '<' => {
                // A number right before is the descriptor, not a word.
                if lx.started && !lx.word.is_empty() && lx.word.chars().all(|d| d.is_ascii_digit())
                {
                    lx.word.clear();
                    lx.started = false;
                } else {
                    lx.end_word();
                }
                let next = at(i + 1);
                if c == '<' && next == Some('<') {
                    if at(i + 2) == Some('<') {
                        i += 3;
                    } else {
                        let tabs = at(i + 2) == Some('-');
                        lx.delimiter = Some(tabs);
                        i += if tabs { 3 } else { 2 };
                    }
                    continue;
                }
                if next == Some('(') {
                    lx.end_command(false);
                    i += 2;
                    continue;
                }
                i += 1;
                if c == '>' && matches!(at(i), Some('>' | '|')) {
                    i += 1;
                }
                if at(i) == Some('&') {
                    i += 1;
                    while at(i).is_some_and(|d| d.is_ascii_digit() || d == '-') {
                        i += 1;
                    }
                    continue;
                }
                lx.redirect = Some(c == '>');
            }
            '#' if !lx.started => {
                while at(i).is_some_and(|n| n != '\n') {
                    i += 1;
                }
            }
            _ => {
                lx.word.push(c);
                lx.started = true;
                i += 1;
            }
        }
    }
    lx.end_command(false);
    lx.commands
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
