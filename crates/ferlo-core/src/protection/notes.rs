use super::*;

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

    pub(super) fn holds_something(&self) -> bool {
        self.rules.values().any(|l| *l > Level::Free) || !self.files.is_empty()
    }

    /// Every place written outside the project is in one of the folders it
    /// may still write in; one that cannot be told is not.
    pub(super) fn may_write(&self, places: &[Option<PathBuf>], home: Option<&Path>) -> bool {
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
        self.notes
            .iter()
            .any(|n| (n.is_base() || !n.applies.is_empty()) && n.holds_something())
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
