//! Protection (the plan's 14, decisions 42 and 43): security notes, each a
//! choice per kind of action (free, ask, block), the files never read, the
//! user's own commands and the instructions that go along, applied to the
//! agents and the bots. The relay decides with [`verdict`] before a tool
//! runs, with Ferlo open or not; nothing here reads a file, a clock or the
//! environment: Ferlo's folder, the home and the time are arguments.
//!
//! A fence, not a wall: it reads what a call says (a path, a shell line) and
//! catches mistakes and carelessness; another command can reach the same place.

mod log;
mod notes;
mod shell;
#[cfg(test)]
mod tests;

use crate::approval::lexical;
use crate::session::truncate;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub use log::{blocked_from_log, digest, is_once_name, once_name, Blocked, Once};
pub use notes::{Kind, Level, Note, Protection, Target, KINDS, TARGETS};

/// The notes, in Ferlo's data folder: written by the app, read by the relay.
pub const FILE: &str = "ferlo-protection.json";
/// "Allow once": one file per exception, which the relay takes away as it uses it.
pub const ONCE_DIR: &str = "ferlo-protection-once";
/// What was blocked, a line each, written by the relay.
pub const LOG: &str = "ferlo-protection-blocked.log";
/// The log before it was put aside, past [`MAX_LOG_BYTES`].
pub const LOG_OLD: &str = "ferlo-protection-blocked.log.1";
/// Past this the notes are not Ferlo's: full, they take a few kilobytes.
pub const MAX_BYTES: u64 = 256 * 1024;
/// The log is put aside past this; one before it is kept.
pub const MAX_LOG_BYTES: u64 = 256 * 1024;
/// An exception's file, at most.
pub const MAX_ONCE_BYTES: u64 = 32 * 1024;
/// How long "allow once" waits for the agent to try again.
pub const ONCE_MS: u64 = 10 * 60_000;
/// What a blocked call keeps of its command or path.
pub const MAX_DETAIL: usize = 4_000;
/// What the system's question shows of a call, whole; a longer one cannot be allowed once.
pub const MAX_RELEASE: usize = 1_000;
/// What the page lists of the log, the newest first.
pub const MAX_SHOWN: usize = 100;

const VERSION: u32 = 1;
const BASE: &str = "base";
const MAX_NOTES: usize = 20;
const MAX_ID: usize = 24;
const MAX_NAME: usize = 60;
const MAX_WHY: usize = 200;
/// Files never read, and commands of yours, per note.
const MAX_ENTRIES: usize = 32;
const MAX_ENTRY: usize = 200;
const MAX_INSTRUCTIONS: usize = 2_000;
const MAX_SESSION: usize = 128;
const MAX_CWD: usize = 1_000;
const MAX_TOOL: usize = 64;

/// Why a call was held.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    Kind(Kind),
    /// A file never read, as the note says it.
    File(String),
    /// A command of yours, as the note says it.
    Command(String),
    /// PowerShell that runs what nobody can read here: asked about, never blocked.
    Unread,
    /// Ferlo's own rules and connection: always, and not an option.
    Ferlo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    pub level: Level,
    pub why: Option<Why>,
    /// The note that decided; none for Ferlo's own guard.
    pub note: Option<String>,
}

/// A tool call, as its `PreToolUse` gives it.
pub struct Call<'a> {
    pub tool: &'a str,
    pub input: &'a Value,
    pub cwd: Option<&'a str>,
    /// Claude Code's project (`CLAUDE_PROJECT_DIR`); the working directory without it.
    pub project: Option<&'a str>,
}

/// Where the call runs: the home `~` stands for, and what is Ferlo's.
pub struct Place {
    home: Option<PathBuf>,
    data: PathBuf,
    guarded: Vec<PathBuf>,
    names: Vec<String>,
}

impl Place {
    /// `data`: Ferlo's data folder; `socket`: where the relay reaches it.
    pub fn new(home: Option<&str>, data: &Path, socket: &str) -> Self {
        let ours = [FILE, ONCE_DIR, LOG, LOG_OLD];
        let mut guarded: Vec<PathBuf> = ours.iter().map(|name| data.join(name)).collect();
        guarded.extend([data.join("bin"), PathBuf::from(socket)]);
        let mut names: Vec<String> = ours.iter().map(|n| n.to_lowercase()).collect();
        if let Some(name) = socket.rsplit(['/', '\\']).next().filter(|n| !n.is_empty()) {
            names.push(name.to_lowercase());
        }
        Self {
            home: home.filter(|h| !h.is_empty()).map(PathBuf::from),
            data: data.to_path_buf(),
            guarded,
            names,
        }
    }

    /// A word that names one of Ferlo's own files: by its name, by where it
    /// leads, or as a pattern in its folder.
    fn guards(&self, raw: &str, at: Option<&Path>) -> bool {
        let name = raw
            .trim_end_matches(['/', '\\'])
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or_default()
            .to_lowercase();
        if self.names.contains(&name) {
            return true;
        }
        let Some(at) = at else { return false };
        let pattern = name.contains(['*', '?', '[']);
        self.guarded.iter().any(|g| within(at, g))
            || (pattern
                && at
                    .parent()
                    .is_some_and(|p| lexical(p) == lexical(&self.data)))
    }

    /// One of Ferlo's own files, or a folder they are in: deleting or
    /// replacing it takes them too.
    fn holds(&self, at: &Path) -> bool {
        self.guarded.iter().any(|g| within(g, at))
    }
}

/// `path` is `folder` or inside it, both absolute.
fn within(path: &Path, folder: &Path) -> bool {
    path.is_absolute() && folder.is_absolute() && lexical(path).starts_with(&lexical(folder))
}

/// What the notes say of a call by `target`: the strictest level of every
/// note that applies to it, with the first reason found at that level.
pub fn verdict(protection: &Protection, target: Target, call: &Call<'_>, place: &Place) -> Verdict {
    let found = shell::look(call, place.home.as_deref());
    let mut best = Verdict {
        level: Level::Free,
        why: None,
        note: None,
    };
    if protection.in_use()
        && (found
            .paths
            .iter()
            .any(|(raw, at)| place.guards(raw, at.as_deref()))
            || found.removed.iter().any(|at| place.holds(at)))
    {
        return Verdict {
            level: Level::Block,
            why: Some(Why::Ferlo),
            note: None,
        };
    }
    for note in protection.notes.iter().filter(|n| n.applies_to(target)) {
        let mut consider = |level: Level, why: Why| {
            if level > best.level {
                best = Verdict {
                    level,
                    why: Some(why),
                    note: Some(note.id.clone()),
                };
            }
        };
        for entry in &note.files {
            let home = place.home.as_deref();
            if found
                .paths
                .iter()
                .any(|(raw, at)| never_read(entry, raw, at.as_deref(), home))
            {
                consider(Level::Block, Why::File(entry.clone()));
            }
        }
        for kind in &found.kinds {
            if *kind == Kind::Outside && note.may_write(&found.outside, place.home.as_deref()) {
                continue;
            }
            consider(note.level(*kind), Why::Kind(*kind));
        }
        if found.unread && note.holds_something() {
            consider(Level::Ask, Why::Unread);
        }
        let mine = note.level(Kind::Mine);
        for entry in note.commands.iter().filter(|_| mine > Level::Free) {
            if found.commands.iter().any(|c| runs(c, entry)) {
                consider(mine, Why::Command(entry.clone()));
            }
        }
    }
    best
}

/// Whether the call sends something to GitHub, whatever the notes say of it.
pub fn sends(call: &Call<'_>, place: &Place) -> bool {
    shell::look(call, place.home.as_deref())
        .kinds
        .contains(&Kind::Push)
}

/// A program that deletes where no kind of action says so: `rm` in the
/// project is free for the notes, and a container is none of their kinds.
fn deletes(program: &str, words: &[String]) -> bool {
    // Options that take a value, which would pass for the verb.
    let valued = [
        "-R",
        "--repo",
        "-H",
        "--host",
        "-c",
        "--context",
        "--config",
        "-l",
        "--log-level",
        "-f",
        "--file",
        "-p",
        "--project-name",
        "-C",
        "--git-dir",
        "--work-tree",
    ];
    let mut plain: Vec<&str> = Vec::new();
    let mut value = false;
    for word in words {
        if std::mem::take(&mut value) {
            continue;
        }
        // Git's `-p` is `--paginate`, and takes none.
        value = valued.contains(&word.as_str()) && !(program == "git" && word == "-p");
        if !word.starts_with('-') {
            plain.push(word);
        }
    }
    let verb = plain.first().copied().unwrap_or_default();
    let then = plain.get(1).copied().unwrap_or_default();
    let has = |word: &str| words.iter().any(|w| w.eq_ignore_ascii_case(word));
    // Anywhere in the line: an option of compose's not known here may hide the verb.
    let compose =
        || plain.contains(&"rm") || (plain.contains(&"down") && (has("-v") || has("--volumes")));
    match program {
        "rm" | "rmdir" | "unlink" | "remove-item" => true,
        "find" => has("-delete"),
        "rsync" => words
            .iter()
            .any(|w| w.starts_with("--del") || w == "--remove-source-files"),
        "git" => match verb {
            "rm" => !has("--cached"),
            // Files given back as they were: what was not committed is gone.
            "checkout" => {
                let branch = ["-b", "-B", "-t", "--track", "--orphan"]
                    .into_iter()
                    .any(has);
                has("--") || plain.contains(&".") || (plain.len() > 2 && !branch)
            }
            "switch" => ["-f", "--force", "--discard-changes"].into_iter().any(has),
            _ => false,
        },
        "gh" if verb == "api" => ["DELETE", "-XDELETE", "-X=DELETE", "--method=DELETE"]
            .into_iter()
            .any(has),
        "gh" => then.starts_with("delete") || then.ends_with("-delete"),
        "docker-compose" | "podman-compose" => compose(),
        "docker" | "podman" => match verb {
            "rm" | "rmi" => true,
            "compose" => compose(),
            "run" | "exec" | "logs" | "start" | "stop" | "build" | "pull" | "push" | "inspect" => {
                false
            }
            _ => ["rm", "remove", "prune"].contains(&then),
        },
        _ => false,
    }
}

/// Whether the call deletes, rewrites the history GitHub has or changes
/// production, whatever the notes say of it (#89): "Always" never covers it.
pub fn destroys(call: &Call<'_>) -> bool {
    let found = shell::look(call, None);
    [Kind::Delete, Kind::History, Kind::Production]
        .iter()
        .any(|kind| found.kinds.contains(kind))
        || found
            .commands
            .iter()
            .filter_map(|command| command.split_first())
            .any(|(program, words)| deletes(program, words))
}

/// A path picked in the system's window, as a note lists it: `~` for the
/// home, and a folder ending in `/` (what is inside goes with it).
pub fn picked(path: &Path, home: Option<&Path>, folder: bool) -> String {
    let shown = match home.and_then(|h| path.strip_prefix(h).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    };
    if folder && !shown.ends_with('/') {
        format!("{shown}/")
    } else {
        shown
    }
}

/// A word that leads to `entry`, a file or folder never read: `~/.aws` and
/// `/etc/x` by where they lead; `*.key` by the end of a name; `.env` or
/// `Acessos/` as a name or names anywhere in the path.
fn never_read(entry: &str, raw: &str, at: Option<&Path>, home: Option<&Path>) -> bool {
    let trimmed = entry.trim_end_matches(['/', '\\']);
    // `/` picked as a folder is the root, not nothing.
    let entry = match trimmed {
        "" if entry.starts_with('/') => "/",
        "" => return false,
        _ => trimmed,
    };
    if entry.starts_with('~') || Path::new(entry).is_absolute() {
        let folder = shell::resolve(entry, None, home);
        return matches!((at, folder), (Some(at), Some(folder)) if within(at, &folder));
    }
    let parts: Vec<String> = match at {
        Some(at) => lexical(at),
        None => raw.split(['/', '\\']).map(str::to_lowercase).collect(),
    };
    let parts: Vec<String> = parts.iter().map(|p| p.to_lowercase()).collect();
    let entry = entry.to_lowercase();
    if let Some(end) = entry.strip_prefix('*').filter(|e| !e.contains(['/', '\\'])) {
        return parts.last().is_some_and(|name| name.ends_with(end));
    }
    let wanted: Vec<&str> = entry.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
    !wanted.is_empty()
        && parts
            .windows(wanted.len())
            .any(|w| w.iter().zip(&wanted).all(|(a, b)| a == b))
}

/// A simple command (its program's name, then its words) runs `entry`, a
/// command of yours: the same program, and the entry's other words among
/// its own, in order ("terragrunt destroy" holds `terragrunt run-all destroy`).
fn runs(command: &[String], entry: &str) -> bool {
    let mut want = entry.split_whitespace();
    let (Some(first), Some(program)) = (want.next(), command.first()) else {
        return false;
    };
    if shell::program_name(first) != *program {
        return false;
    }
    let mut words = command[1..].iter();
    want.all(|w| words.any(|a| a == w))
}

/// What the agent is told, in the notes' language: why, by which note, and,
/// for a block, that another way around it is not wanted.
pub fn reason(protection: &Protection, verdict: &Verdict) -> String {
    let pt = protection.language == "pt";
    let what = match &verdict.why {
        Some(Why::Kind(kind)) => kind_words(*kind, pt).to_owned(),
        Some(Why::File(file)) if pt => format!("um arquivo que ele nunca lê ({file})"),
        Some(Why::File(file)) => format!("a file it never reads ({file})"),
        Some(Why::Command(c)) if pt => format!("um comando barrado ({c})"),
        Some(Why::Command(c)) => format!("a command held back ({c})"),
        Some(Why::Unread) if pt => {
            "um comando do PowerShell codificado, ou montado na hora, que ele não consegue ler"
                .to_owned()
        }
        Some(Why::Unread) => {
            "a PowerShell command encoded, or made as it runs, which it cannot read".to_owned()
        }
        Some(Why::Ferlo) if pt => "mexer nas regras e na ligação do próprio Ferlo".to_owned(),
        Some(Why::Ferlo) => "touching Ferlo's own rules and connection".to_owned(),
        None => String::new(),
    };
    let name = verdict
        .note
        .as_ref()
        .and_then(|id| protection.notes.iter().find(|n| &n.id == id))
        .map(|n| match pt {
            true => format!(" (nota {})", n.name),
            false => format!(" (note {})", n.name),
        })
        .unwrap_or_default();
    let ferlo = verdict.why == Some(Why::Ferlo);
    match (verdict.level, pt) {
        (Level::Block, true) if ferlo => format!("O Ferlo bloqueou: {what}. Não tente outro caminho para isso."),
        (Level::Block, false) if ferlo => format!("Ferlo blocked this: {what}. Do not look for another way to do it."),
        (Level::Block, true) => format!("O Ferlo bloqueou: {what}{name}. Não tente outro caminho para isso; se for preciso, peça à pessoa, que pode liberar uma vez no Ferlo."),
        (Level::Block, false) => format!("Ferlo blocked this: {what}{name}. Do not look for another way to do it; if it is needed, ask the user, who can allow it once in Ferlo."),
        (_, true) => format!("O Ferlo pede a sua confirmação: {what}{name}."),
        (_, false) => format!("Ferlo asks you to confirm: {what}{name}."),
    }
}

fn kind_words(kind: Kind, pt: bool) -> &'static str {
    match (kind, pt) {
        (Kind::Secrets, true) => "ler senhas e chaves",
        (Kind::Secrets, false) => "reading passwords and keys",
        (Kind::History, true) => "reescrever o histórico do git",
        (Kind::History, false) => "rewriting git history",
        (Kind::Production, true) => "mexer em produção",
        (Kind::Production, false) => "changing production",
        (Kind::Delete, true) => "apagar de vez",
        (Kind::Delete, false) => "deleting for good",
        (Kind::Install, true) => "instalar programas",
        (Kind::Install, false) => "installing programs",
        (Kind::Outside, true) => "escrever fora do projeto",
        (Kind::Outside, false) => "writing outside the project",
        (Kind::Push, true) => "mandar para o GitHub",
        (Kind::Push, false) => "sending to GitHub",
        (Kind::Mine | Kind::Unknown, true) => "um comando barrado",
        (Kind::Mine | Kind::Unknown, false) => "a command held back",
    }
}

/// What a call is about, as the log keeps it and the system's question shows
/// it: what the protection read of it (its command or path; a search's
/// pattern and path, each on a line), and whether it was cut to [`MAX_DETAIL`].
/// A credential in it is masked: the log and the island never hold its value.
pub fn detail(tool: &str, input: &Value) -> (String, bool) {
    let get = |key: &str| input.get(key).and_then(Value::as_str);
    let text = match tool {
        "Glob" | "Grep" => ["pattern", "glob", "path"]
            .iter()
            .filter_map(|key| get(key).map(|value| format!("{key}: {value}")))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => ["command", "file_path", "notebook_path", "path", "pattern"]
            .iter()
            .find_map(|key| get(key))
            .unwrap_or_default()
            .to_owned(),
    };
    let text = crate::notes::secrets::mask(&text);
    let cut = text.chars().count() > MAX_DETAIL;
    (
        if cut {
            truncate(&text, MAX_DETAIL)
        } else {
            text
        },
        cut,
    )
}
