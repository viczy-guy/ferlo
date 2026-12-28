//! Protection (the plan's 14, decisions 42 and 43): security notes, each a
//! choice per kind of action (free, ask, block), the files never read, the
//! user's own commands and the instructions that go along, applied to the
//! agents and the bots. The relay decides with [`verdict`] before a tool
//! runs, with Ferlo open or not; nothing here reads a file, a clock or the
//! environment: Ferlo's folder, the home and the time are arguments.
//!
//! A fence, not a wall: it reads what a call says (a path, a shell line) and
//! catches mistakes and carelessness; another command can reach the same place.

mod shell;
#[cfg(test)]
mod tests;

use crate::approval::lexical;
use crate::session::truncate;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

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

/// What happens when an agent wants to do something: the strictest of the notes wins.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// Goes on as without Ferlo.
    #[default]
    Free,
    /// The agent's own permission prompt, and Ferlo's card, every time.
    Ask,
    /// Never runs; the agent is told why.
    Block,
}

/// The kinds of action a note decides on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Read passwords and keys: `.env`, `*.key`, `~/.ssh`, `~/.aws`, the keychain.
    Secrets,
    /// Rewrite the history: `git push --force`.
    History,
    /// Change production: `terraform apply`, `kubectl delete`, `aws … delete-…`.
    Production,
    /// Delete for good: `rm` outside the project, `git reset --hard`, `git clean -f`.
    Delete,
    /// Install programs: `brew install`, `npm -g`, `curl … | sh`.
    Install,
    /// Write outside the project's folder (the system's temporary folders aside).
    Outside,
    /// Send to GitHub: `git push`, a pull request merged.
    Push,
    /// The commands the note lists.
    Mine,
    /// One a newer Ferlo wrote: dropped.
    #[serde(other)]
    Unknown,
}

pub const KINDS: [Kind; 8] = [
    Kind::Secrets,
    Kind::History,
    Kind::Production,
    Kind::Delete,
    Kind::Install,
    Kind::Outside,
    Kind::Push,
    Kind::Mine,
];

/// Who a note applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Target {
    #[serde(rename = "todos")]
    All,
    #[serde(rename = "claude-code")]
    ClaudeCode,
    #[serde(rename = "codex")]
    Codex,
    #[serde(rename = "jira")]
    Jira,
    #[serde(rename = "obsidian")]
    Obsidian,
    #[serde(rename = "reviewer")]
    Reviewer,
    #[serde(other)]
    Unknown,
}

/// Every one a note may apply to, "all" aside.
pub const TARGETS: [Target; 5] = [
    Target::ClaudeCode,
    Target::Codex,
    Target::Jira,
    Target::Obsidian,
    Target::Reviewer,
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    /// `base`, the note always on for everyone, or one of yours.
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub why: String,
    /// A kind not here is free.
    #[serde(default)]
    pub rules: BTreeMap<Kind, Level>,
    /// Files and folders never read: blocked, whatever the kind.
    #[serde(default)]
    pub files: Vec<String>,
    /// Your own commands ("terragrunt destroy"), at the level of [`Kind::Mine`].
    #[serde(default)]
    pub commands: Vec<String>,
    /// Folders outside the project it may still write in (`~/…` or absolute):
    /// writing there is not [`Kind::Outside`] for this note.
    #[serde(default)]
    pub write: Vec<String>,
    /// Advice that goes along with what is asked: kept, not enforced.
    #[serde(default)]
    pub instructions: String,
    #[serde(default)]
    pub applies: Vec<Target>,
}

impl Note {
    pub fn is_base(&self) -> bool {
        self.id == BASE
    }

    pub fn level(&self, kind: Kind) -> Level {
        self.rules.get(&kind).copied().unwrap_or_default()
    }

    pub fn applies_to(&self, target: Target) -> bool {
        self.is_base() || self.applies.contains(&Target::All) || self.applies.contains(&target)
    }

    /// Every place written outside the project is in one of the folders it
    /// may still write in; one that cannot be told is not.
    fn may_write(&self, places: &[Option<PathBuf>], home: Option<&Path>) -> bool {
        let folders: Vec<PathBuf> = self
            .write
            .iter()
            .filter_map(|w| shell::resolve(w, None, home))
            .collect();
        !places.is_empty()
            && places.iter().all(|at| {
                at.as_deref()
                    .is_some_and(|at| folders.iter().any(|f| within(at, f)))
            })
    }

    fn base() -> Self {
        Self {
            id: BASE.into(),
            name: "Base".into(),
            why: String::new(),
            rules: BTreeMap::new(),
            files: Vec::new(),
            commands: Vec::new(),
            write: Vec::new(),
            instructions: String::new(),
            applies: vec![Target::All],
        }
    }

    /// Cut to what is used, or `None` when something is out of bounds.
    fn checked(mut self) -> Option<Self> {
        let id_ok = !self.id.is_empty()
            && self.id.len() <= MAX_ID
            && self
                .id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        self.name = self.name.trim().to_owned();
        let sizes_ok = !self.name.is_empty()
            && self.name.chars().count() <= MAX_NAME
            && self.why.chars().count() <= MAX_WHY
            && self.instructions.chars().count() <= MAX_INSTRUCTIONS
            && !self.name.chars().any(char::is_control);
        if !id_ok || !sizes_ok {
            return None;
        }
        self.rules
            .retain(|kind, level| *kind != Kind::Unknown && *level != Level::Free);
        self.files = entries(self.files)?;
        self.commands = entries(self.commands)?;
        self.write = entries(self.write)?;
        // A folder is said from the home or the root: a bare name would free a write anywhere.
        if !self
            .write
            .iter()
            .all(|w| w.starts_with('~') || Path::new(w).is_absolute())
        {
            return None;
        }
        self.applies.retain(|t| *t != Target::Unknown);
        self.applies.sort();
        self.applies.dedup();
        if self.is_base() || self.applies.contains(&Target::All) {
            self.applies = vec![Target::All];
        }
        Some(self)
    }
}

/// A list of files or commands, trimmed, each once; `None` when too many or too long.
fn entries(list: Vec<String>) -> Option<Vec<String>> {
    let mut kept: Vec<String> = Vec::new();
    for one in list {
        let one = one.trim().to_owned();
        if one.chars().count() > MAX_ENTRY || one.chars().any(char::is_control) {
            return None;
        }
        if !one.is_empty() && !kept.contains(&one) {
            kept.push(one);
        }
    }
    (kept.len() <= MAX_ENTRIES).then_some(kept)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Protection {
    pub notes: Vec<Note>,
    /// "Use the recommended" was answered, yes or no: it is offered once.
    #[serde(default)]
    pub offered: bool,
    /// The language of what an agent is told: the app's, when it last wrote.
    #[serde(default)]
    pub language: String,
}

impl Default for Protection {
    /// Everything free (decision 43): an update stops nobody's work.
    fn default() -> Self {
        Self {
            notes: vec![Note::base()],
            offered: false,
            language: "en".into(),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct OnDisk {
    version: u32,
    #[serde(flatten)]
    protection: Protection,
}

/// The plan's suggestion (14), for the base note.
const RECOMMENDED: [(Kind, Level); 8] = [
    (Kind::Secrets, Level::Block),
    (Kind::History, Level::Block),
    (Kind::Production, Level::Ask),
    (Kind::Delete, Level::Ask),
    (Kind::Install, Level::Ask),
    (Kind::Outside, Level::Ask),
    (Kind::Push, Level::Free),
    (Kind::Mine, Level::Block),
];

/// What one agent gets from every note that applies to it.
#[derive(Default)]
struct Effective {
    kinds: BTreeMap<Kind, Level>,
    files: BTreeSet<String>,
    commands: BTreeMap<String, Level>,
    /// Each note's folders it may still write in: by note, as each frees only its own rule.
    write: BTreeSet<(String, String)>,
}

impl Protection {
    /// The notes a file holds, or `None` when it is not this version's or
    /// anything in it is out of bounds: then nothing is enforced, and the app
    /// says so instead of writing over it.
    pub fn from_json(text: &str) -> Option<Self> {
        let disk: OnDisk = serde_json::from_str(text).ok()?;
        (disk.version == VERSION).then_some(())?;
        disk.protection.checked()
    }

    pub fn to_json(&self) -> String {
        let disk = OnDisk {
            version: VERSION,
            protection: self.clone(),
        };
        serde_json::to_string_pretty(&disk).unwrap_or_default()
    }

    /// The same notes, the base first and on for everyone, each cut to what
    /// is used; `None` when one is out of bounds or two share an id.
    pub fn checked(self) -> Option<Self> {
        if self.notes.len() > MAX_NOTES {
            return None;
        }
        let mut notes: Vec<Note> = Vec::new();
        for note in self.notes {
            let note = note.checked()?;
            if notes.iter().any(|n| n.id == note.id) {
                return None;
            }
            notes.push(note);
        }
        let base = match notes.iter().position(Note::is_base) {
            Some(at) => notes.remove(at),
            None => Note::base(),
        };
        notes.insert(0, base);
        // Counted with the base back: more would not read again.
        if notes.len() > MAX_NOTES {
            return None;
        }
        Some(Self {
            notes,
            offered: self.offered,
            language: if self.language == "pt" { "pt" } else { "en" }.into(),
        })
    }

    /// "Use the recommended": the base note gets the plan's suggestion, never
    /// less than it already had.
    pub fn recommended(&self) -> Self {
        let mut next = self.clone();
        next.offered = true;
        if let Some(base) = next.notes.iter_mut().find(|n| n.is_base()) {
            for (kind, level) in RECOMMENDED {
                if level > base.level(kind) {
                    base.rules.insert(kind, level);
                }
            }
        }
        next
    }

    /// Something is not free: then Ferlo's own files are guarded too.
    pub fn in_use(&self) -> bool {
        self.notes.iter().any(|n| {
            (n.is_base() || !n.applies.is_empty())
                && (n.rules.values().any(|l| *l > Level::Free) || !n.files.is_empty())
        })
    }

    /// Some agent or bot would be less protected with `after`: a kind looser,
    /// a file it may now read, a command of yours looser. That is asked by
    /// the system, never only by a page.
    pub fn loosens(&self, after: &Self) -> bool {
        // Ferlo's own guard going off is less protection too, whatever turned it off.
        if self.in_use() && !after.in_use() {
            return true;
        }
        TARGETS.iter().any(|target| {
            if self.unfences(after, *target) {
                return true;
            }
            let (before, after) = (self.effective(*target), after.effective(*target));
            let level = |e: &Effective, k: &Kind| e.kinds.get(k).copied().unwrap_or_default();
            KINDS
                .iter()
                .filter(|k| **k != Kind::Mine)
                .any(|k| level(&after, k) < level(&before, k))
                || before.files.iter().any(|f| !after.files.contains(f))
                || before
                    .commands
                    .iter()
                    .any(|(c, l)| after.commands.get(c).copied().unwrap_or_default() < *l)
                || after.write.iter().any(|w| !before.write.contains(w))
        })
    }

    /// Writing outside, where `after` frees a folder: each note that held it
    /// for `target` still does, as strictly, freeing no more. Otherwise a
    /// folder freed by one note may lose the other note that still held it.
    fn unfences(&self, after: &Self, target: Target) -> bool {
        let held = |p: &Self| -> Vec<Note> {
            p.notes
                .iter()
                .filter(|n| n.applies_to(target) && n.level(Kind::Outside) > Level::Free)
                .cloned()
                .collect()
        };
        let (was, now) = (held(self), held(after));
        now.iter().any(|n| !n.write.is_empty())
            && was.iter().any(|b| {
                !now.iter().any(|a| {
                    a.id == b.id
                        && a.level(Kind::Outside) >= b.level(Kind::Outside)
                        && a.write.iter().all(|w| b.write.contains(w))
                })
            })
    }

    fn effective(&self, target: Target) -> Effective {
        let mut all = Effective::default();
        for note in self.notes.iter().filter(|n| n.applies_to(target)) {
            for (kind, level) in &note.rules {
                let was = all.kinds.entry(*kind).or_default();
                *was = (*was).max(*level);
            }
            all.files.extend(note.files.iter().cloned());
            all.write
                .extend(note.write.iter().map(|w| (note.id.clone(), w.clone())));
            for command in &note.commands {
                let was = all.commands.entry(command.clone()).or_default();
                *was = (*was).max(note.level(Kind::Mine));
            }
        }
        all
    }
}

/// Why a call was held.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    Kind(Kind),
    /// A file never read, as the note says it.
    File(String),
    /// A command of yours, as the note says it.
    Command(String),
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

/// One call the relay blocked: a line of the log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blocked {
    pub at_ms: u64,
    pub agent: String,
    pub session: String,
    #[serde(default)]
    pub cwd: String,
    pub tool: String,
    pub detail: String,
    /// Too long to keep whole: it cannot be allowed once.
    #[serde(default)]
    pub cut: bool,
    pub why: Why,
    #[serde(default)]
    pub note: Option<String>,
    /// The whole call, as [`digest`] gives it; a line without one cannot be allowed once.
    #[serde(default)]
    pub digest: String,
}

impl Blocked {
    /// The log's line for a block; `None` without a session to tie it to.
    pub fn new(
        at_ms: u64,
        agent: &str,
        session: &str,
        call: &Call<'_>,
        verdict: &Verdict,
    ) -> Option<Self> {
        let why = verdict
            .why
            .clone()
            .filter(|_| verdict.level == Level::Block)?;
        if session.is_empty() || session.chars().count() > MAX_SESSION {
            return None;
        }
        let (detail, cut) = detail(call.tool, call.input);
        let (cwd, tool) = (call.cwd.unwrap_or_default(), call.tool);
        Some(Self {
            at_ms,
            agent: truncate(agent, MAX_ID),
            session: session.to_owned(),
            cwd: truncate(cwd, MAX_CWD),
            tool: truncate(tool, MAX_TOOL),
            detail,
            cut: cut || cwd.chars().count() > MAX_CWD || tool.chars().count() > MAX_TOOL,
            why,
            note: verdict.note.clone(),
            digest: digest(call.tool, call.input, call.cwd),
        })
    }

    pub fn line(&self) -> String {
        let mut line = serde_json::to_string(self).unwrap_or_default();
        line.push('\n');
        line
    }

    /// Ferlo's own guard is never allowed once, nor a call not kept whole,
    /// longer than the system's question shows, or logged without its digest.
    pub fn releasable(&self) -> bool {
        !self.cut
            && self.why != Why::Ferlo
            && !self.digest.is_empty()
            && self.detail.chars().count() <= MAX_RELEASE
    }
}

/// The log's lines, the newest first, at most [`MAX_SHOWN`]; a line that
/// does not read as one is left out.
pub fn blocked_from_log(text: &str) -> Vec<Blocked> {
    let mut all: Vec<Blocked> = text
        .lines()
        .filter_map(|line| serde_json::from_str::<Blocked>(line).ok())
        .filter(|b| !b.session.is_empty() && b.detail.chars().count() <= MAX_DETAIL)
        .collect();
    all.sort_by_key(|b| std::cmp::Reverse(b.at_ms));
    all.truncate(MAX_SHOWN);
    all
}

/// "Allow once": this exact call, in this conversation, until `until_ms`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Once {
    pub session: String,
    pub tool: String,
    pub detail: String,
    /// The whole call: its input and its folder ([`digest`]).
    pub digest: String,
    pub until_ms: u64,
}

impl Once {
    pub fn of(blocked: &Blocked, now_ms: u64) -> Option<Self> {
        blocked.releasable().then(|| Self {
            session: blocked.session.clone(),
            tool: blocked.tool.clone(),
            detail: blocked.detail.clone(),
            digest: blocked.digest.clone(),
            until_ms: now_ms + ONCE_MS,
        })
    }

    pub fn file_name(&self) -> String {
        once_name(&self.session, &self.tool, &self.digest)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn from_json(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
    }

    /// This call, before its time; one that would last longer than Ferlo
    /// ever gives was not written by Ferlo.
    pub fn allows(
        &self,
        session: &str,
        tool: &str,
        detail: &str,
        digest: &str,
        now_ms: u64,
    ) -> bool {
        self.session == session
            && self.tool == tool
            && self.detail == detail
            && !self.digest.is_empty()
            && self.digest == digest
            && now_ms < self.until_ms
            && self.until_ms <= now_ms.saturating_add(ONCE_MS)
    }
}

/// The whole call an exception stands for: its input, keys in order, and
/// the folder it runs in. Written by the relay into the log, compared by it.
/// Bash's `description` is only shown, and an agent words it again when it
/// tries once more: it is not part of the call. Any other tool's is.
pub fn digest(tool: &str, input: &Value, cwd: Option<&str>) -> String {
    let mut input = input.clone();
    if let Some(fields) = input.as_object_mut().filter(|_| tool == "Bash") {
        fields.remove("description");
    }
    input.sort_all_objects();
    format!(
        "{:016x}",
        fnv(&[&input.to_string(), cwd.unwrap_or_default()])
    )
}

/// The file an exception for this call is kept in: its name only says where
/// to look; what it holds is compared whole.
pub fn once_name(session: &str, tool: &str, digest: &str) -> String {
    format!("{:016x}.json", fnv(&[session, tool, digest]))
}

/// A name [`once_name`] gives: the only files the app clears in [`ONCE_DIR`].
pub fn is_once_name(name: &str) -> bool {
    name.strip_suffix(".json").is_some_and(|hex| {
        hex.len() == 16
            && hex
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

/// FNV-1a 64 of the parts, a 0 between them: the same in the app and the
/// relay, whatever the Rust version. Not a signature: it only tells calls apart.
fn fnv(parts: &[&str]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for (at, part) in parts.iter().enumerate() {
        let gap: &[u8] = if at == 0 { b"" } else { b"\0" };
        for byte in gap.iter().chain(part.as_bytes()) {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    hash
}
