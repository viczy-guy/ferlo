//! Notes (20/12): the user's Obsidian vault, in the folder picked in
//! Settings. What a note's path may be, its `[[links]]` and who links to
//! it, the search, a quick note's name and the view the island draws. The
//! Markdown is `markdown`'s, the credential check `secrets`', the
//! ObsidianBot `bot`'s, with its `tags`, `moves` and `ops`; the files are
//! `src-tauri/src/notes.rs`'s.

pub mod bot;
pub mod health;
pub mod markdown;
pub mod moves;
pub mod ops;
pub mod secrets;
pub mod tags;
pub mod undo;

use std::collections::HashMap;

use serde::Serialize;

use crate::tasks::words::fold;

/// One note, read or written whole, at most.
pub const MAX_NOTE_BYTES: u64 = 1024 * 1024;
/// Notes listed: past this, the rest of the vault is left out, and said.
pub const MAX_NOTES: usize = 5000;
/// Folders inside folders, at most.
pub const MAX_DEPTH: usize = 16;
/// Read for the index in all: the notes past it are listed, not searched.
pub const MAX_INDEX_BYTES: u64 = 64 * 1024 * 1024;
/// A note's path inside the vault, in bytes.
const MAX_PATH: usize = 1024;
/// What a search looks for, in characters; what it finds, at most.
pub const MAX_QUERY: usize = 200;
const MAX_HITS: usize = 50;
const MAX_RECENT: usize = 12;
/// A note's links kept, at most.
const MAX_LINKS: usize = 500;
/// A found line, in characters.
const MAX_LINE: usize = 140;
/// Where a quick note goes, inside the vault.
pub const INBOX: &str = "Inbox";
/// A quick note's name, in characters.
const MAX_NAME: usize = 60;

/// A name Ferlo never lists, reads nor writes: `.obsidian`, `.trash`,
/// `.git`, any dot-file or dot-folder.
pub fn is_hidden(name: &str) -> bool {
    name.starts_with('.')
}

/// Folders hidden in Settings, at most, a folder's path in bytes, and
/// their file in Ferlo's data folder.
pub const MAX_HIDDEN: usize = 50;
const MAX_HIDDEN_PATH: usize = 512;
pub const MAX_HIDDEN_BYTES: u64 = 64 * 1024;

/// A folder of the vault as Settings keeps it hidden: "Acessos",
/// "Pessoal/Senhas"; inside it, with `/`, no part empty, `..` or hidden.
pub fn is_vault_folder(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= MAX_HIDDEN_PATH
        && !path
            .chars()
            .any(|c| c.is_control() || c == '\\' || c == ':')
        && path.split('/').count() <= MAX_DEPTH
        && path
            .split('/')
            .all(|p| !p.is_empty() && !is_hidden(p) && p == p.trim())
}

/// A path as compared with a hidden folder: lower case, without accents,
/// however the disk composed them, so a folder hides whatever its spelling.
fn folded(path: &str) -> String {
    fold(path)
        .chars()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .collect()
}

/// The hidden folders as Ferlo keeps them, a list of paths; `None` when it
/// is not one Ferlo wrote: then no note is read at all, never "none hidden".
pub fn hidden_from_json(json: &str) -> Option<Vec<String>> {
    let hidden: Vec<String> = serde_json::from_str(json).ok()?;
    (hidden.len() <= MAX_HIDDEN && hidden.iter().all(|f| is_vault_folder(f))).then_some(hidden)
}

/// Why a folder could not be hidden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// Not a folder inside the vault.
    Invalid,
    TooMany,
}

/// `folder` hidden too: free, it only protects more. Already hidden (in
/// itself or in a folder above it), nothing changes.
pub fn hide(hidden: &mut Vec<String>, folder: &str) -> Result<(), Refused> {
    if !is_vault_folder(folder) {
        return Err(Refused::Invalid);
    }
    if in_hidden(folder, hidden) {
        return Ok(());
    }
    if hidden.len() >= MAX_HIDDEN {
        return Err(Refused::TooMany);
    }
    hidden.push(folder.to_owned());
    hidden.sort_by_key(|f| folded(f));
    Ok(())
}

/// In a folder hidden in Settings (the folder itself too): never listed,
/// read, searched, linked, counted nor sent to the bot.
pub fn in_hidden(path: &str, hidden: &[String]) -> bool {
    let path = folded(path);
    hidden.iter().any(|folder| {
        let folder = folded(folder);
        path.strip_prefix(folder.as_str())
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    })
}

/// "Folder/Name.md": inside the vault, with `/`, no part empty, `..` or
/// hidden, a Markdown file. What the island may name; the app still checks
/// where it really leads.
pub fn is_note_path(path: &str) -> bool {
    is_vault_file(path)
        && path.rsplit('/').next().is_some_and(|name| name.len() > 3)
        && path.ends_with(".md")
}

/// A note's path as the ObsidianBot names it (23/12), `.md` added when
/// missing and a leading `/` dropped; none when it is no note's place in
/// the vault, a name too long too (never cut: a cut name could be another
/// note's). The one check for the notes it reads and the ones it changes.
pub fn note_named(raw: &str) -> Option<String> {
    let path = raw.trim().trim_start_matches('/');
    let path = if path.ends_with(".md") {
        path.to_owned()
    } else {
        format!("{path}.md")
    };
    is_note_path(&path).then_some(path)
}

/// A picture a note shows, the most read of it, and how many are listed.
pub const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_IMAGES: usize = 5000;

/// A picture's name Ferlo shows in a note (21/12): PNG, JPEG or GIF, as
/// `photos::data_url` reads them.
pub fn is_image_name(name: &str) -> bool {
    let name = name.to_lowercase();
    [".png", ".jpg", ".jpeg", ".gif"]
        .iter()
        .any(|ext| name.len() > ext.len() && name.ends_with(ext))
}

/// "Folder/Pasted image 1.png": inside the vault as a note's path is, a
/// picture. The app still checks where it really leads.
pub fn is_image_path(path: &str) -> bool {
    is_vault_file(path) && is_image_name(path)
}

/// Inside the vault, with `/`, no part empty, `..` or hidden.
fn is_vault_file(path: &str) -> bool {
    // `\` and `:` would be other places on Windows (a drive, a stream).
    if path.is_empty()
        || path.len() > MAX_PATH
        || path
            .chars()
            .any(|c| c.is_control() || c == '\\' || c == ':')
    {
        return false;
    }
    let parts: Vec<&str> = path.split('/').collect();
    parts.len() <= MAX_DEPTH + 1
        && parts
            .iter()
            .all(|p| !p.is_empty() && !is_hidden(p) && *p == p.trim())
}

/// Its name, as Obsidian shows it: the file's, without `.md`.
pub fn title_of(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.strip_suffix(".md").unwrap_or(name)
}

/// The folder it is in, "" at the top of the vault.
pub fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// Where a `[[link]]` points, without its `#heading`, `^block` or `|alias`.
fn link_target(inner: &str) -> &str {
    let target = inner.split('|').next().unwrap_or("");
    target.split(['#', '^']).next().unwrap_or("").trim()
}

/// The notes a text links to (`[[…]]` and `![[…]]`), once each, outside
/// code blocks.
pub fn links(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut fenced = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let mut rest = line;
        while let Some(start) = rest.find("[[") {
            let after = &rest[start + 2..];
            let Some(end) = after.find("]]") else { break };
            let target = link_target(&after[..end]);
            if !target.is_empty() && !found.iter().any(|t| t == target) {
                if found.len() == MAX_LINKS {
                    return found;
                }
                found.push(target.to_owned());
            }
            rest = &after[end + 2..];
        }
    }
    found
}

/// The vault's notes by name and by path, to find where a link points as
/// Obsidian does: a name alone is the note of that name anywhere; with a
/// folder, that one. Case does not matter.
pub struct Names {
    by_path: HashMap<String, usize>,
    by_title: HashMap<String, usize>,
}

impl Names {
    pub fn new<'a>(paths: impl IntoIterator<Item = &'a str>) -> Self {
        let mut by_path = HashMap::new();
        let mut by_title = HashMap::new();
        for (at, path) in paths.into_iter().enumerate() {
            let bare = path.strip_suffix(".md").unwrap_or(path).to_lowercase();
            by_path.entry(bare).or_insert(at);
            by_title.entry(title_of(path).to_lowercase()).or_insert(at);
        }
        Self { by_path, by_title }
    }

    pub fn resolve(&self, target: &str) -> Option<usize> {
        let target = link_target(target);
        let bare = target.strip_suffix(".md").unwrap_or(target).to_lowercase();
        let bare = bare.trim_start_matches('/');
        if bare.contains('/') {
            return self.by_path.get(bare).copied();
        }
        self.by_title
            .get(bare)
            .or_else(|| self.by_path.get(bare))
            .copied()
    }
}

/// A note as the app read it, for the view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Indexed {
    pub path: String,
    pub modified_ms: u64,
    /// Its `[[links]]`, as written.
    pub links: Vec<String>,
    /// What looks like a credential in it: it never goes to an AI.
    pub secret: Option<secrets::Secret>,
    /// Nothing written in it, and why (21/12, the vault's health).
    pub empty: Option<health::Empty>,
    /// It has tags; one not read has, for the count of the ones without.
    pub tagged: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Listed {
    pub path: String,
    pub title: String,
    pub folder: String,
    pub modified_ms: u64,
    /// The notes it links to, by their place in the list.
    pub links: Vec<usize>,
    pub secret: bool,
    /// Which credential and where (21/12, the vault's health): never its value.
    pub credential: Option<secrets::Secret>,
    pub empty: Option<health::Empty>,
    pub tagged: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Folder {
    /// "" at the top of the vault.
    pub name: String,
    /// Its notes, by name.
    pub notes: Vec<usize>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct VaultView {
    /// The vault's folder name; `None` until one is picked in Settings.
    pub vault: Option<String>,
    pub notes: Vec<Listed>,
    pub folders: Vec<Folder>,
    /// The last changed first.
    pub recent: Vec<usize>,
    /// More than [`MAX_NOTES`]: some are left out.
    pub truncated: bool,
    /// Why the vault could not be read, for the island to word.
    pub error: Option<String>,
    /// The folders hidden in Settings, for the island to say which.
    pub hidden: Vec<String>,
}

/// The vault as the island shows it: `notes` sorted by path.
pub fn vault_view(name: &str, notes: &[Indexed], truncated: bool) -> VaultView {
    let names = Names::new(notes.iter().map(|n| n.path.as_str()));
    let listed: Vec<Listed> = notes
        .iter()
        .enumerate()
        .map(|(at, n)| {
            let mut links: Vec<usize> = n
                .links
                .iter()
                .filter_map(|t| names.resolve(t))
                .filter(|&to| to != at)
                .collect();
            links.sort_unstable();
            links.dedup();
            Listed {
                path: n.path.clone(),
                title: title_of(&n.path).to_owned(),
                folder: folder_of(&n.path).to_owned(),
                modified_ms: n.modified_ms,
                links,
                secret: n.secret.is_some(),
                credential: n.secret,
                empty: n.empty,
                tagged: n.tagged,
            }
        })
        .collect();
    let mut folders: Vec<Folder> = Vec::new();
    for (at, note) in listed.iter().enumerate() {
        match folders.iter_mut().find(|f| f.name == note.folder) {
            Some(folder) => folder.notes.push(at),
            None => folders.push(Folder {
                name: note.folder.clone(),
                notes: vec![at],
            }),
        }
    }
    folders.sort_by_key(|f| f.name.to_lowercase());
    for folder in &mut folders {
        folder
            .notes
            .sort_by_key(|&at| listed[at].title.to_lowercase());
    }
    let mut recent: Vec<usize> = (0..listed.len()).collect();
    recent.sort_by_key(|&at| std::cmp::Reverse(listed[at].modified_ms));
    recent.truncate(MAX_RECENT);
    VaultView {
        vault: Some(name.to_owned()),
        notes: listed,
        folders,
        recent,
        truncated,
        error: None,
        hidden: Vec::new(),
    }
}

/// Who links to the note at `at`, by name.
pub fn backlinks(view: &VaultView, at: usize) -> Vec<usize> {
    let mut found: Vec<usize> = (0..view.notes.len())
        .filter(|&i| view.notes[i].links.contains(&at))
        .collect();
    found.sort_by_key(|&i| view.notes[i].title.to_lowercase());
    found
}

/// A note to search: its name, its text when it was read, and whether it
/// has what looks like a credential (its lines are then never shown).
pub struct Searched<'a> {
    pub title: &'a str,
    pub text: Option<&'a str>,
    pub secret: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hit {
    pub at: usize,
    /// The first line with what was looked for; none when only the name has it.
    pub line: Option<String>,
}

/// The words looked for, folded: lower case, no accents.
fn words_of(query: &str) -> Vec<String> {
    let query: String = query.chars().take(MAX_QUERY).collect();
    fold(&query)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Notes with every word of `query`, in their name or text: the ones whose
/// name has them all first, then by how often.
pub fn search(query: &str, notes: &[Searched]) -> Vec<Hit> {
    let words = words_of(query);
    if words.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(bool, usize, usize, Option<String>)> = Vec::new();
    for (at, note) in notes.iter().enumerate() {
        let title = fold(note.title);
        let text = note.text.map(fold).unwrap_or_default();
        if !words
            .iter()
            .all(|w| title.contains(w.as_str()) || text.contains(w.as_str()))
        {
            continue;
        }
        let named = words.iter().all(|w| title.contains(w.as_str()));
        let often: usize = words.iter().map(|w| text.matches(w.as_str()).count()).sum();
        let line = match note.text {
            Some(text) if !note.secret => found_line(text, &words),
            _ => None,
        };
        found.push((named, often, at, line));
    }
    found.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)));
    found
        .into_iter()
        .take(MAX_HITS)
        .map(|(_, _, at, line)| Hit { at, line })
        .collect()
}

fn found_line(text: &str, words: &[String]) -> Option<String> {
    let line = text
        .lines()
        .find(|l| words.iter().any(|w| fold(l).contains(w.as_str())))?
        .trim();
    let shown: String = line.chars().take(MAX_LINE).collect();
    (!shown.is_empty()).then_some(shown)
}

/// The notes worth reading for a question, the best first: its words of
/// three letters or more in their name (five times) and text.
pub fn pick(question: &str, notes: &[Searched], most: usize) -> Vec<usize> {
    const SKIP: [&str; 24] = [
        "que", "the", "and", "para", "com", "uma", "sobre", "what", "minhas", "meus", "notas",
        "nota", "anotei", "eu", "about", "did", "write", "notes", "como", "qual", "onde", "quais",
        "how", "this",
    ];
    let words: Vec<String> = words_of(question)
        .into_iter()
        .filter(|w| w.chars().count() >= 3 && !SKIP.contains(&w.as_str()))
        .collect();
    let mut scored: Vec<(usize, usize)> = notes
        .iter()
        .enumerate()
        .filter_map(|(at, note)| {
            let title = fold(note.title);
            let text = note.text.map(fold).unwrap_or_default();
            let score: usize = words
                .iter()
                .map(|w| {
                    5 * usize::from(title.contains(w.as_str()))
                        + text.matches(w.as_str()).count().min(10)
                })
                .sum();
            (score > 0).then_some((score, at))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().take(most).map(|(_, at)| at).collect()
}

/// "2026-12-20T15:30", as the island says where you are.
fn is_now(now: &str) -> bool {
    now.len() == 16
        && now.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            10 => b == b'T',
            13 => b == b':',
            _ => b.is_ascii_digit(),
        })
}

/// A quick note's place: [`INBOX`], named by its first line (or the time,
/// when it has none worth a name); `n` past the first, a number after it.
pub fn quick_path(text: &str, now: &str, n: usize) -> Option<String> {
    if !is_now(now) {
        return None;
    }
    let first = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    let cleaned: String = first
        .trim_start_matches(['#', '-', '*', '>', ' '])
        .chars()
        .map(|c| {
            if c.is_control() || "\\/:*?\"<>|#^[]".contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let mut name: String = cleaned
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_start_matches('.')
        .chars()
        .take(MAX_NAME)
        .collect();
    name = name.trim().to_owned();
    if name.is_empty() {
        name = format!("{} {}", &now[..10], now[11..].replace(':', ""));
    }
    if n > 1 {
        name = format!("{name} {n}");
    }
    let path = format!("{INBOX}/{name}.md");
    is_note_path(&path).then_some(path)
}

/// An address a note's link may open: `http(s)://`, nothing that is not
/// printed, not too long.
pub fn is_web_url(url: &str) -> bool {
    (url.starts_with("https://") || url.starts_with("http://"))
        && url.len() <= 2048
        && url.len() > "https://".len()
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// `obsidian://open` for a note of the vault named `vault`: Obsidian opens it.
pub fn obsidian_url(vault: &str, path: &str) -> String {
    let file = path.strip_suffix(".md").unwrap_or(path);
    format!(
        "obsidian://open?vault={}&file={}",
        encode(vault),
        encode(file)
    )
}

/// Percent-encoded, all but the letters, digits and `-_.~`.
fn encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// What a note was when read, to tell whether it changed since: its size
/// and a hash of its bytes (FNV-1a), never its text.
pub fn stamp(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}-{}", bytes.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_path_stays_inside_the_vault_and_off_hidden_folders() {
        for good in [
            "Nota.md",
            "Infra/AWS/Runbook EKS.md",
            "Inbox/2026-12-20 1530.md",
        ] {
            assert!(is_note_path(good), "{good}");
        }
        for bad in [
            "",
            ".md",
            "../x.md",
            "a/../b.md",
            "/etc/x.md",
            ".obsidian/app.md",
            "a/.trash/b.md",
            "a//b.md",
            "nota.txt",
            "a\\b.md",
            "C:/x.md",
            "a/ b.md",
            "nota.md\n",
        ] {
            assert!(!is_note_path(bad), "{bad:?}");
        }
        assert!(!is_note_path(&format!(
            "{}x.md",
            "a/".repeat(MAX_DEPTH + 1)
        )));
        assert_eq!(title_of("Infra/Runbook EKS.md"), "Runbook EKS");
        assert_eq!(folder_of("Infra/AWS/x.md"), "Infra/AWS");
        // As the bot names a note: `.md` and a leading `/` forgiven, never cut.
        assert_eq!(
            note_named(" /Infra/Runbook "),
            Some("Infra/Runbook.md".into())
        );
        assert_eq!(note_named("Nota.md"), Some("Nota.md".into()));
        let long = format!("{}.md", "n".repeat(MAX_PATH));
        assert_eq!(note_named(&long), None, "too long: refused, never cut");
        for bad in ["", "../x", ".obsidian/app", "a\\b"] {
            assert_eq!(note_named(bad), None, "{bad:?}");
        }
        assert_eq!(folder_of("x.md"), "");
    }

    #[test]
    fn a_hidden_folder_hides_what_is_inside_it_however_it_is_spelled() {
        let hidden = vec!["Acessos".to_owned(), "Pessoal/Segurança".to_owned()];
        for inside in [
            "Acessos",
            "Acessos/AWS.md",
            "acessos/Banco/x.md",
            "Pessoal/Segurança/Chaves.md",
            // The same name as the disk may write it: "c" and a combining cedilla.
            "Pessoal/Seguranc\u{327}a/Chaves.md",
            "PESSOAL/SEGURANCA/x.md",
        ] {
            assert!(in_hidden(inside, &hidden), "{inside}");
        }
        for outside in [
            "Acessos rápidos.md",
            "Acessos2/x.md",
            "Infra/Acessos/x.md",
            "Pessoal/x.md",
            "Pessoal",
        ] {
            assert!(!in_hidden(outside, &hidden), "{outside}");
        }
        assert!(!in_hidden("Acessos/x.md", &[]), "none hidden by default");
    }

    #[test]
    fn a_folder_is_hidden_once_and_a_list_ferlo_did_not_write_is_refused() {
        let mut hidden = Vec::new();
        hide(&mut hidden, "Senhas").unwrap();
        hide(&mut hidden, "Acessos").unwrap();
        hide(&mut hidden, "acessos/AWS").unwrap();
        hide(&mut hidden, "ACESSOS").unwrap();
        assert_eq!(hidden, ["Acessos", "Senhas"]);
        assert_eq!(hide(&mut hidden, "../fora"), Err(Refused::Invalid));
        let json = serde_json::to_string(&hidden).unwrap();
        assert_eq!(hidden_from_json(&json), Some(hidden));
        assert_eq!(hidden_from_json("[]"), Some(Vec::new()));
        let many = serde_json::to_string(&vec!["a"; MAX_HIDDEN + 1]).unwrap();
        for odd in [
            "",
            "{}",
            "\"Acessos\"",
            "[\"..\"]",
            "[\"a\", 3]",
            many.as_str(),
        ] {
            assert_eq!(hidden_from_json(odd), None, "{odd}");
        }
        let mut full: Vec<String> = (0..MAX_HIDDEN).map(|i| format!("p{i}")).collect();
        assert_eq!(hide(&mut full, "outra"), Err(Refused::TooMany));
    }

    #[test]
    fn only_a_folder_inside_the_vault_can_be_kept_hidden() {
        for good in ["Acessos", "Pessoal/Senhas", "Cofre 2º"] {
            assert!(is_vault_folder(good), "{good}");
        }
        for bad in [
            "",
            "/Acessos",
            "Acessos/",
            "../fora",
            "a/../b",
            ".obsidian",
            "a//b",
            " a",
            "a\\b",
            "C:",
            "a\nb",
        ] {
            assert!(!is_vault_folder(bad), "{bad:?}");
        }
        assert!(!is_vault_folder(&"a".repeat(MAX_HIDDEN_PATH + 1)));
        assert!(!is_vault_folder(&vec!["a"; MAX_DEPTH + 1].join("/")));
    }

    #[test]
    fn links_are_read_once_without_alias_heading_or_code() {
        let text = "Ver [[Runbook EKS|o runbook]] e [[Alertas#Grafana]].\n![[Diagrama]]\n```\n[[Dentro do código]]\n```\nDe novo [[Runbook EKS]] [[]]";
        assert_eq!(links(text), ["Runbook EKS", "Alertas", "Diagrama"]);
    }

    #[test]
    fn a_link_finds_its_note_by_name_or_by_folder() {
        let names = Names::new([
            "Infra/Runbook EKS.md",
            "Pessoal/Runbook EKS.md",
            "Ideias.md",
        ]);
        assert_eq!(names.resolve("runbook eks"), Some(0));
        assert_eq!(names.resolve("Pessoal/Runbook EKS"), Some(1));
        assert_eq!(names.resolve("Ideias.md"), Some(2));
        assert_eq!(names.resolve("Ideias#Hoje|aqui"), Some(2));
        assert_eq!(names.resolve("Nenhuma"), None);
    }

    fn indexed(path: &str, at: u64, links: &[&str]) -> Indexed {
        Indexed {
            path: path.into(),
            modified_ms: at,
            links: links.iter().map(|&l| l.into()).collect(),
            secret: None,
            empty: None,
            tagged: true,
        }
    }

    #[test]
    fn the_view_has_folders_recent_notes_and_resolved_links() {
        let notes = [
            indexed("Ideias.md", 5, &["Runbook EKS", "Nenhuma"]),
            indexed("Infra/Alertas.md", 9, &["Runbook EKS"]),
            indexed("Infra/Runbook EKS.md", 1, &["Alertas", "Runbook EKS"]),
        ];
        let view = vault_view("Cofre", &notes, false);
        assert_eq!(view.vault.as_deref(), Some("Cofre"));
        assert_eq!(view.notes[0].links, [2]);
        assert_eq!(view.notes[2].links, [1], "a link to itself is no link");
        assert_eq!(view.folders.len(), 2);
        assert_eq!(
            (view.folders[0].name.as_str(), &view.folders[0].notes),
            ("", &vec![0])
        );
        assert_eq!(view.folders[1].notes, [1, 2]);
        assert_eq!(view.recent, [1, 0, 2]);
        assert_eq!(backlinks(&view, 2), [1, 0]);
    }

    #[test]
    fn the_search_finds_every_word_in_the_name_or_text_without_accents() {
        let notes = [
            Searched {
                title: "Karpenter",
                text: Some("Nós do cluster\nescala sozinho"),
                secret: false,
            },
            Searched {
                title: "Runbook",
                text: Some("Quando o nó cai, ver o Karpenter."),
                secret: false,
            },
            Searched {
                title: "Acessos",
                text: Some("karpenter senha: hunter22"),
                secret: true,
            },
            Searched {
                title: "Outra",
                text: None,
                secret: false,
            },
        ];
        let hits = search("KARPENTER", &notes);
        assert_eq!(hits.iter().map(|h| h.at).collect::<Vec<_>>(), [0, 1, 2]);
        assert_eq!(
            hits[1].line.as_deref(),
            Some("Quando o nó cai, ver o Karpenter.")
        );
        assert_eq!(
            hits[2].line, None,
            "a line of a note with a credential is never shown"
        );
        assert_eq!(search("no karpenter", &notes)[0].at, 1);
        assert_eq!(search("nos cluster", &notes)[0].at, 0, "no accent needed");
        assert!(search("  ", &notes).is_empty());
        assert_eq!(pick("o que eu anotei sobre karpenter?", &notes, 2), [0, 1]);
    }

    #[test]
    fn a_quick_note_is_named_by_its_first_line_in_the_inbox() {
        let now = "2026-12-20T15:30";
        assert_eq!(
            quick_path("\n# Ideia: cache/CDN?\nmais", now, 1).as_deref(),
            Some("Inbox/Ideia cache CDN.md")
        );
        assert_eq!(
            quick_path("...", now, 1).as_deref(),
            Some("Inbox/2026-12-20 1530.md")
        );
        assert_eq!(
            quick_path("comprar pão", now, 2).as_deref(),
            Some("Inbox/comprar pão 2.md")
        );
        assert_eq!(quick_path("   ", now, 1), None);
        assert_eq!(quick_path("x", "ontem", 1), None);
    }

    #[test]
    fn only_a_web_address_may_open() {
        assert!(is_web_url("https://grafana.example.com/d/abc?x=1"));
        for bad in [
            "file:///etc/passwd",
            "obsidian://open",
            "https://",
            "https://a b",
            "javascript:alert(1)",
        ] {
            assert!(!is_web_url(bad), "{bad}");
        }
    }

    #[test]
    fn obsidian_opens_the_note_by_its_vault_and_path() {
        assert_eq!(
            obsidian_url("Anotações", "Infra/Runbook EKS.md"),
            "obsidian://open?vault=Anota%C3%A7%C3%B5es&file=Infra%2FRunbook%20EKS"
        );
    }

    #[test]
    fn a_stamp_changes_with_the_text() {
        assert_eq!(stamp(b"abc"), stamp(b"abc"));
        assert_ne!(stamp(b"abc"), stamp(b"abd"));
        assert!(stamp(b"").ends_with("-0"));
    }
}
