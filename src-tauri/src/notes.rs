//! Notes (20/12): the Obsidian vault picked in Settings, read and written
//! here. Ferlo's reviewed exception to "never write to the user's files"
//! (the user's decision of 20/12): only `.md` notes inside that folder,
//! never a hidden one (`.obsidian`, `.trash`…), never through a link that
//! could lead out of it; each change written to a temporary file beside
//! the note and renamed over it, and only while the note is still what the
//! island read: changed meanwhile (in Obsidian), it is refused and the
//! island offers to read it again. The folders hidden in Settings (21/12)
//! are never listed, read, searched, linked nor sent to the bot; their list,
//! in a file of Ferlo's own, unreadable means no note is read. What a note
//! is and means is `cortex_core::notes`'s. Only the island calls in here,
//! and Settings for the vault (`capabilities/`). The bot's tags and moves
//! (21/12) are written in `organize.rs`, and the changes it proposes (23/12)
//! in `ops.rs`, through the same checks.

pub(crate) mod bot;
pub(crate) mod health;
mod ops;
mod organize;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use cortex_core::notes::markdown::{self, Doc, Entered};
use cortex_core::notes::secrets::{self, Secret};
use cortex_core::notes::{
    self as core, Indexed, Names, Searched, VaultView, MAX_DEPTH, MAX_INDEX_BYTES, MAX_NOTES,
    MAX_NOTE_BYTES,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

pub use bot::BotState;

/// Why it could not, for the island to word: a code.
/// No vault picked, or its folder is gone.
pub const NO_VAULT: &str = "no-vault";
/// Not a note of the vault, or not one Ferlo may touch.
pub const INVALID: &str = "invalid";
/// The note changed on disk since the island read it.
pub const CHANGED: &str = "changed";
/// Larger than a note may be.
pub const TOO_BIG: &str = "too-big";
/// A quick note's name is taken too many times.
const TAKEN: &str = "taken";
/// The hidden folders' file cannot be read: no note is, until it can.
pub const HIDDEN: &str = "hidden";

/// The folders hidden in Settings, in Ferlo's data folder.
const HIDDEN_FILE: &str = "notes-hidden.json";
/// One change of them at a time.
static HIDING: Mutex<()> = Mutex::new(());

#[derive(Default)]
pub struct NotesState {
    inner: Mutex<Index>,
}

/// The vault as last read: each note's text kept for the search and the
/// bot, read again only when its file changed.
#[derive(Default)]
struct Index {
    root: Option<PathBuf>,
    /// The folders hidden when it was read: none of their notes is in `notes`.
    hidden: Vec<String>,
    notes: Vec<Entry>,
    /// The pictures a note may show, by path (21/12).
    images: Vec<String>,
    truncated: bool,
}

struct Entry {
    path: String,
    modified_ms: u64,
    len: u64,
    /// None past the index's bytes, or when it is no text.
    text: Option<String>,
    links: Vec<String>,
    secret: Option<Secret>,
    empty: Option<core::health::Empty>,
    tagged: bool,
}

impl NotesState {
    fn lock(&self) -> MutexGuard<'_, Index> {
        self.inner.lock().expect("notes mutex poisoned")
    }
}

/// A note named by its place, for a link or a list.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ref {
    pub path: String,
    pub title: String,
    pub folder: String,
}

impl Ref {
    fn of(path: &str) -> Self {
        Self {
            path: path.to_owned(),
            title: core::title_of(path).to_owned(),
            folder: core::folder_of(path).to_owned(),
        }
    }
}

/// A note open in the island: its text, what it was when read, drawn.
#[derive(Debug, Clone, Serialize)]
pub struct NoteView {
    #[serde(flatten)]
    pub at: Ref,
    pub text: String,
    pub stamp: String,
    pub doc: Doc,
    pub backlinks: Vec<Ref>,
    pub secret: Option<Secret>,
}

/// The vault's real folder, as Settings picked it, and the folders hidden
/// in it; `None` when none is picked.
fn picked() -> Result<Option<(PathBuf, Vec<String>)>, String> {
    let Some(vault) = crate::prefs::load().notes_vault else {
        return Ok(None);
    };
    let root = vault_at(&vault)?;
    Ok(Some((root, hidden()?)))
}

fn hidden_file() -> Result<PathBuf, String> {
    Ok(crate::hooks::data_dir()?.join(HIDDEN_FILE))
}

fn hidden() -> Result<Vec<String>, String> {
    hidden_at(&hidden_file()?)
}

/// None hidden until one is; a file that cannot be read is an error, never
/// "none hidden".
fn hidden_at(path: &Path) -> Result<Vec<String>, String> {
    match crate::files::read_bounded(path, core::MAX_HIDDEN_BYTES) {
        Ok(Some(text)) => core::hidden_from_json(&text).ok_or_else(|| HIDDEN.to_owned()),
        Ok(None) if std::fs::symlink_metadata(path).is_err() => Ok(Vec::new()),
        _ => Err(HIDDEN.into()),
    }
}

/// The vault picked at `picked` (its real path then), if it still is that
/// folder and still a vault: a link put in its place, or in a folder on the
/// way, would lead elsewhere, so it is picked again.
fn vault_at(picked: &str) -> Result<PathBuf, String> {
    let real = std::fs::canonicalize(picked).map_err(|_| NO_VAULT.to_owned())?;
    if real != Path::new(picked) || !real.join(".obsidian").is_dir() {
        return Err(NO_VAULT.into());
    }
    Ok(real)
}

fn millis(meta: &std::fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as u64)
}

/// The vault's notes, by path: never a hidden name nor in a hidden folder,
/// never through a link, no deeper than [`MAX_DEPTH`], [`MAX_NOTES`] at
/// most (and whether more were left); and its pictures, as many as
/// [`core::MAX_IMAGES`].
fn walk(root: &Path, hidden: &[String]) -> (Vec<(String, u64, u64)>, bool, Vec<String>) {
    let mut found = Vec::new();
    let mut images = Vec::new();
    let mut folders = vec![(root.to_path_buf(), String::new(), 0usize)];
    while let Some((dir, prefix, depth)) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            // Its type as it is, a link not followed.
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if core::is_hidden(&name) || kind.is_symlink() {
                continue;
            }
            let path = format!("{prefix}{name}");
            if core::in_hidden(&path, hidden) {
                continue;
            }
            if kind.is_dir() && depth < MAX_DEPTH {
                folders.push((entry.path(), format!("{path}/"), depth + 1));
            } else if kind.is_file() && core::is_note_path(&path) {
                if found.len() == MAX_NOTES {
                    return (found, true, images);
                }
                let Ok(meta) = entry.metadata() else { continue };
                found.push((path, millis(&meta), meta.len()));
            } else if kind.is_file()
                && core::is_image_path(&path)
                && images.len() < core::MAX_IMAGES
            {
                images.push(path);
            }
        }
    }
    (found, false, images)
}

/// The vault read again where it changed; an error when it is gone.
fn refresh(index: &mut Index) -> Result<(), String> {
    refresh_at(index, picked()?, MAX_INDEX_BYTES);
    Ok(())
}

/// `budget`: the notes' text kept, in bytes, at most; past it, a note is
/// listed without its text.
fn refresh_at(index: &mut Index, picked: Option<(PathBuf, Vec<String>)>, mut budget: u64) {
    let Some((root, hidden)) = picked else {
        *index = Index::default();
        return;
    };
    if index.root.as_ref() != Some(&root) {
        *index = Index {
            root: Some(root.clone()),
            ..Index::default()
        };
    }
    let (mut found, truncated, mut images) = walk(&root, &hidden);
    index.hidden = hidden;
    // Shortest first: a name alone is the picture nearest the top, as in Obsidian.
    images.sort_by(|a, b| (a.len(), a).cmp(&(b.len(), b)));
    index.images = images;
    found.sort();
    let mut old: std::collections::HashMap<String, Entry> =
        index.notes.drain(..).map(|e| (e.path.clone(), e)).collect();
    for (path, modified_ms, len) in found {
        let fits = len <= MAX_NOTE_BYTES && len <= budget;
        let entry = match old.remove(&path) {
            // Kept as it was only while its text still fits, or it had none.
            Some(kept)
                if kept.modified_ms == modified_ms
                    && kept.len == len
                    && kept.text.is_some() == fits =>
            {
                kept
            }
            _ => {
                let text = if fits {
                    crate::files::read_bounded(&root.join(&path), MAX_NOTE_BYTES)
                        .ok()
                        .flatten()
                } else {
                    None
                };
                let links = text.as_deref().map(core::links).unwrap_or_default();
                let secret = secrets::in_note(&path, text.as_deref().unwrap_or_default());
                let empty = text
                    .as_deref()
                    .and_then(|t| core::health::emptiness(&path, t));
                // One not read is not counted among those without tags.
                let tagged = text.as_deref().is_none_or(core::health::is_tagged);
                Entry {
                    path,
                    modified_ms,
                    len,
                    text,
                    links,
                    secret,
                    empty,
                    tagged,
                }
            }
        };
        if entry.text.is_some() {
            budget = budget.saturating_sub(entry.len);
        }
        index.notes.push(entry);
    }
    index.truncated = truncated;
}

fn view_of(index: &Index) -> VaultView {
    let Some(root) = &index.root else {
        return VaultView::default();
    };
    let indexed: Vec<Indexed> = index
        .notes
        .iter()
        .map(|e| Indexed {
            path: e.path.clone(),
            modified_ms: e.modified_ms,
            links: e.links.clone(),
            secret: e.secret,
            empty: e.empty,
            tagged: e.tagged,
        })
        .collect();
    let name = root
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    VaultView {
        hidden: index.hidden.clone(),
        ..core::vault_view(&name, &indexed, index.truncated)
    }
}

/// Its blocking work off the runtime that serves the agents' socket.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| e.to_string())?
}

/// The vault as the island shows it; read again where it changed.
#[tauri::command]
pub async fn notes_view(app: AppHandle) -> Result<VaultView, String> {
    blocking(move || {
        let state = app.state::<NotesState>();
        let mut index = state.lock();
        match refresh(&mut index) {
            Ok(()) => Ok(view_of(&index)),
            Err(error) => Ok(VaultView {
                error: Some(error),
                ..VaultView::default()
            }),
        }
    })
    .await
}

/// The note at `path` inside the vault as it is on disk. Refused when the
/// path is not a note's, is in a hidden folder, or when a folder on the
/// way, or the note itself, is a link (it could lead out of the vault);
/// `new`, the note must not exist yet.
fn real(root: &Path, hidden: &[String], path: &str, new: bool) -> Result<PathBuf, String> {
    if !core::is_note_path(path) {
        return Err(INVALID.into());
    }
    real_file(root, hidden, path, new)
}

/// Where a file of the vault really is, a note's or a picture's: the same
/// checks, from the path's shape on.
fn real_file(root: &Path, hidden: &[String], path: &str, new: bool) -> Result<PathBuf, String> {
    if core::in_hidden(path, hidden) {
        return Err(INVALID.into());
    }
    let parts: Vec<&str> = path.split('/').collect();
    let mut at = root.to_path_buf();
    for (i, part) in parts.iter().enumerate() {
        at.push(part);
        let last = i + 1 == parts.len();
        match std::fs::symlink_metadata(&at) {
            Ok(meta) if meta.file_type().is_symlink() => return Err(INVALID.into()),
            Ok(meta) if last && (new || !meta.is_file()) => return Err(INVALID.into()),
            Ok(meta) if !last && !meta.is_dir() => return Err(INVALID.into()),
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && last && new => {}
            Err(_) => return Err(INVALID.into()),
        }
    }
    // Once more, where its folder really is: inside the vault, and not a
    // hidden folder written another way (the system's own spelling of it).
    let folder = at.parent().and_then(|f| std::fs::canonicalize(f).ok());
    let inside = folder
        .as_deref()
        .and_then(|f| f.strip_prefix(root).ok())
        .and_then(Path::to_str)
        .map(|f| f.replace(std::path::MAIN_SEPARATOR, "/"));
    match inside {
        Some(folder) if !core::in_hidden(&folder, hidden) => Ok(at),
        _ => Err(INVALID.into()),
    }
}

/// The whole note as bytes, never more than a note may be.
fn read_note(file: &Path) -> Result<Vec<u8>, String> {
    match crate::files::read_bounded_bytes(file, MAX_NOTE_BYTES) {
        Ok(Some(bytes)) => Ok(bytes),
        Ok(None) if file.exists() => Err(TOO_BIG.into()),
        _ => Err(INVALID.into()),
    }
}

/// A temporary file's name beside the note at `file`: hidden, so Obsidian
/// lists it not.
fn temp_beside(file: &Path) -> PathBuf {
    let name = file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    file.with_file_name(format!(
        ".{name}.ferlo-{:016x}",
        crate::requests::random_u128() as u64
    ))
}

/// `text` written whole to the new file `temp`, on disk before it is used;
/// `private`, readable by you alone from the start.
fn write_temp(temp: &Path, text: &str, private: bool) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    if private {
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    }
    #[cfg(not(unix))]
    let _ = private;
    let mut out = options.open(temp)?;
    out.write_all(text.as_bytes())?;
    out.sync_all()
}

/// `text` over the note at `file`, if it still is `stamp`: written to a
/// temporary file beside it, given the note's permissions, and renamed
/// over it.
fn write_over(file: &Path, text: &str, stamp: &str) -> Result<(), String> {
    if text.len() as u64 > MAX_NOTE_BYTES {
        return Err(TOO_BIG.into());
    }
    if core::stamp(&read_note(file)?) != stamp {
        return Err(CHANGED.into());
    }
    let meta = std::fs::metadata(file).map_err(|e| e.to_string())?;
    let temp = temp_beside(file);
    let written = (|| -> Result<(), String> {
        let io = |e: std::io::Error| e.to_string();
        write_temp(&temp, text, true).map_err(io)?;
        std::fs::set_permissions(&temp, meta.permissions()).map_err(io)?;
        // shortcut: Obsidian can still save between this read and the rename; no portable compare-and-swap rename closes it.
        if core::stamp(&read_note(file)?) != stamp {
            return Err(CHANGED.into());
        }
        std::fs::rename(&temp, file).map_err(io)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written
}

/// A new note at `file`, never over one that is there: written whole to a
/// temporary file beside it, then linked in under its name, which fails
/// when the name is taken, so no half note is ever seen.
fn write_new(file: &Path, text: &str) -> Result<(), String> {
    if text.len() as u64 > MAX_NOTE_BYTES {
        return Err(TOO_BIG.into());
    }
    let temp = temp_beside(file);
    let written = write_temp(&temp, text, false).and_then(|()| {
        match std::fs::hard_link(&temp, file) {
            // A disk without hard links (exFAT, some network drives): in place, as before.
            Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => write_in_place(file, text),
            linked => linked,
        }
    });
    let _ = std::fs::remove_file(&temp);
    written.map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            TAKEN.to_owned()
        } else {
            e.to_string()
        }
    })
}

/// A new note straight into its name, never over one there; taken away if
/// the write fails, so no half note is left.
fn write_in_place(file: &Path, text: &str) -> std::io::Result<()> {
    let mut out = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(file)?;
    let written = out.write_all(text.as_bytes()).and_then(|()| out.sync_all());
    if written.is_err() {
        let _ = std::fs::remove_file(file);
    }
    written
}

/// What a link points to, in the vault as last read: a note, or the
/// picture a `![[…]]` shows.
fn resolver(index: &Index) -> impl Fn(&str) -> Option<String> + '_ {
    let names = Names::new(index.notes.iter().map(|e| e.path.as_str()));
    let pictures = Names::new(index.images.iter().map(String::as_str));
    move |target: &str| {
        if core::is_image_name(target) {
            pictures.resolve(target).map(|at| index.images[at].clone())
        } else {
            names.resolve(target).map(|at| index.notes[at].path.clone())
        }
    }
}

/// The note at `path`, read now, with who links to it.
fn open_note(index: &mut Index, path: &str) -> Result<NoteView, String> {
    refresh(index)?;
    note_view(index, path)
}

fn note_view(index: &Index, path: &str) -> Result<NoteView, String> {
    let root = index.root.as_ref().ok_or(NO_VAULT)?;
    let bytes = read_note(&real(root, &index.hidden, path, false)?)?;
    let text = String::from_utf8(bytes).map_err(|_| INVALID.to_owned())?;
    let view = view_of(index);
    let at = view.notes.iter().position(|n| n.path == path);
    let backlinks = at
        .map(|at| {
            core::backlinks(&view, at)
                .into_iter()
                .map(|i| Ref::of(&view.notes[i].path))
                .collect()
        })
        .unwrap_or_default();
    let doc = markdown::render(&text, &resolver(index));
    Ok(NoteView {
        at: Ref::of(path),
        stamp: core::stamp(text.as_bytes()),
        secret: secrets::in_note(path, &text),
        doc,
        backlinks,
        text,
    })
}

/// Text drawn with the vault's links as last read: the bot's answer.
pub(crate) fn render(app: &AppHandle, text: &str) -> Doc {
    with_index(app, |index| Ok(markdown::render(text, &resolver(index)))).unwrap_or_default()
}

/// The index, once the hidden folders are read again: a list that cannot be
/// read stops every read, search and link, and a changed one drops what was
/// indexed with the one before.
fn with_index<T>(
    app: &AppHandle,
    work: impl FnOnce(&mut Index) -> Result<T, String>,
) -> Result<T, String> {
    let hidden = hidden()?;
    let state = app.state::<NotesState>();
    let mut index = state.lock();
    if index.root.is_some() && index.hidden != hidden {
        *index = Index::default();
    }
    work(&mut index)
}

#[tauri::command]
pub async fn notes_read(app: AppHandle, path: String) -> Result<NoteView, String> {
    blocking(move || with_index(&app, |index| open_note(index, &path))).await
}

/// A picture a note shows (21/12): a PNG, JPEG or GIF inside the vault,
/// never a hidden one nor through a link out of it, of
/// [`core::MAX_IMAGE_BYTES`] at most, as a `data:` URL.
#[tauri::command]
pub async fn notes_image(app: AppHandle, path: String) -> Result<String, String> {
    blocking(move || with_index(&app, |index| image_at(index, &path))).await
}

fn image_at(index: &Index, path: &str) -> Result<String, String> {
    let root = index.root.as_ref().ok_or(NO_VAULT)?;
    if !core::is_image_path(path) {
        return Err(INVALID.into());
    }
    let file = real_file(root, &index.hidden, path, false)?;
    let bytes = match crate::files::read_bounded_bytes(&file, core::MAX_IMAGE_BYTES as u64) {
        Ok(Some(bytes)) => bytes,
        Ok(None) if file.exists() => return Err(TOO_BIG.into()),
        _ => return Err(INVALID.into()),
    };
    cortex_core::photos::data_url(&bytes, core::MAX_IMAGE_BYTES).ok_or_else(|| INVALID.to_owned())
}

/// What is being written, drawn: the links found in the vault as last read.
#[tauri::command]
pub async fn notes_render(app: AppHandle, text: String) -> Result<Doc, String> {
    if text.len() as u64 > MAX_NOTE_BYTES {
        return Err(TOO_BIG.into());
    }
    blocking(move || with_index(&app, |index| Ok(markdown::render(&text, &resolver(index))))).await
}

/// ↵ in a list being written.
#[tauri::command]
pub fn notes_enter(text: String, caret: usize) -> Result<Entered, String> {
    if text.len() as u64 > MAX_NOTE_BYTES {
        return Err(TOO_BIG.into());
    }
    Ok(markdown::enter(&text, caret))
}

/// "Guardar": `text` over the note, if it is still `stamp`.
#[tauri::command]
pub async fn notes_save(
    app: AppHandle,
    path: String,
    text: String,
    stamp: String,
) -> Result<NoteView, String> {
    blocking(move || {
        with_index(&app, |index| {
            let (root, hidden) = picked()?.ok_or(NO_VAULT)?;
            write_over(&real(&root, &hidden, &path, false)?, &text, &stamp)?;
            open_note(index, &path)
        })
    })
    .await
}

/// A click on a checkbox: its line changed in the note, if it is still `stamp`.
#[tauri::command]
pub async fn notes_check(
    app: AppHandle,
    path: String,
    line: usize,
    stamp: String,
) -> Result<NoteView, String> {
    blocking(move || {
        with_index(&app, |index| {
            let (root, hidden) = picked()?.ok_or(NO_VAULT)?;
            let file = real(&root, &hidden, &path, false)?;
            let was = String::from_utf8(read_note(&file)?).map_err(|_| INVALID.to_owned())?;
            if core::stamp(was.as_bytes()) != stamp {
                return Err(CHANGED.into());
            }
            let text = markdown::toggle_task(&was, line).ok_or(INVALID)?;
            write_over(&file, &text, &stamp)?;
            open_note(index, &path)
        })
    })
    .await
}

/// A note found, and its first line with what was looked for.
#[derive(Debug, Clone, Serialize)]
pub struct Found {
    #[serde(flatten)]
    pub at: Ref,
    pub line: Option<String>,
}

/// Names and text, in the vault as last read.
#[tauri::command]
pub async fn notes_search(app: AppHandle, query: String) -> Result<Vec<Found>, String> {
    blocking(move || {
        with_index(&app, |index| {
            let searched: Vec<Searched> = index
                .notes
                .iter()
                .map(|e| Searched {
                    title: core::title_of(&e.path),
                    text: e.text.as_deref(),
                    secret: e.secret.is_some(),
                })
                .collect();
            Ok(core::search(&query, &searched)
                .into_iter()
                .filter(|hit| !core::in_hidden(&index.notes[hit.at].path, &index.hidden))
                .map(|hit| Found {
                    at: Ref::of(&index.notes[hit.at].path),
                    line: hit.line,
                })
                .collect())
        })
    })
    .await
}

/// "Nota rápida": a new note in the vault's Inbox, named by its first line.
/// `now`, where you are, as "2026-12-20T15:30".
#[tauri::command]
pub async fn notes_quick(app: AppHandle, text: String, now: String) -> Result<NoteView, String> {
    blocking(move || {
        with_index(&app, |index| {
            let (root, hidden) = picked()?.ok_or(NO_VAULT)?;
            let inbox = root.join(core::INBOX);
            match std::fs::symlink_metadata(&inbox) {
                Ok(meta) if meta.is_dir() => {}
                Ok(_) => return Err(INVALID.into()),
                Err(_) => std::fs::create_dir(&inbox).map_err(|e| e.to_string())?,
            }
            let body = format!("{}\n", text.trim_end());
            for n in 1..=50 {
                let path = core::quick_path(&text, &now, n).ok_or(INVALID)?;
                let Ok(file) = real(&root, &hidden, &path, true) else {
                    continue;
                };
                match write_new(&file, &body) {
                    Ok(()) => return open_note(index, &path),
                    Err(error) if error == TAKEN => continue,
                    Err(error) => return Err(error),
                }
            }
            Err(TAKEN.into())
        })
    })
    .await
}

/// "Abrir no Obsidian": the note, by Obsidian's own link; `url`, an
/// address written in the note, clicked: only a web one, and only if the
/// note has it.
#[tauri::command]
pub async fn notes_open(path: String, url: Option<String>) -> Result<(), String> {
    blocking(move || {
        let (root, hidden) = picked()?.ok_or(NO_VAULT)?;
        let file = real(&root, &hidden, &path, false)?;
        if let Some(url) = url {
            let text = String::from_utf8(read_note(&file)?).map_err(|_| INVALID.to_owned())?;
            if !core::is_web_url(&url) || !text.contains(url.as_str()) {
                return Err(INVALID.into());
            }
            return crate::github::open_in_browser(&url);
        }
        let vault = root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        crate::github::open_in_browser(&core::obsidian_url(&vault, &path))
    })
    .await
}

/// Settings › Notas: the vault, picked in the system's own window; none
/// when it was closed. A folder with Obsidian's own inside it, not the
/// home folder itself.
#[tauri::command]
pub async fn notes_pick_vault(app: AppHandle) -> Result<Option<String>, String> {
    blocking(move || {
        use tauri_plugin_dialog::DialogExt;
        let Some(picked) = app.dialog().file().blocking_pick_folder() else {
            return Ok(None);
        };
        let picked = picked.into_path().map_err(|e| e.to_string())?;
        let real = std::fs::canonicalize(&picked).map_err(|e| e.to_string())?;
        let home = crate::hooks::home()
            .ok()
            .and_then(|h| std::fs::canonicalize(h).ok());
        if home.as_ref() == Some(&real) || real.parent().is_none() {
            return Err("Pick your vault's own folder, not the whole home.".into());
        }
        if !real.join(".obsidian").is_dir() {
            return Err(
                "That folder is not an Obsidian vault (it has no .obsidian inside).".into(),
            );
        }
        let path = real.to_string_lossy().into_owned();
        if !cortex_core::prefs::is_folder_path(&path) {
            return Err("That folder's path is too long.".into());
        }
        let prefs = crate::prefs::update(|p| p.notes_vault = Some(path.clone()))?;
        crate::prefs::emit(&app, crate::prefs::IslandPrefs::from(&prefs));
        bot::vault_changed(&app);
        Ok(Some(path))
    })
    .await
}

/// Settings › Notas: no vault any more; Ferlo forgets it, the notes stay.
#[tauri::command]
pub fn notes_forget_vault(app: AppHandle) -> Result<(), String> {
    let prefs = crate::prefs::update(|p| p.notes_vault = None)?;
    *app.state::<NotesState>().lock() = Index::default();
    crate::prefs::emit(&app, crate::prefs::IslandPrefs::from(&prefs));
    bot::vault_changed(&app);
    Ok(())
}

/// Settings › Notas: a note clicked opens in Obsidian, or here.
#[tauri::command]
pub fn notes_set_obsidian(app: AppHandle, on: bool) -> Result<(), String> {
    let prefs = crate::prefs::update(|p| p.notes_obsidian = Some(on))?;
    crate::prefs::emit(&app, crate::prefs::IslandPrefs::from(&prefs));
    Ok(())
}

/// Settings › Notas: the ObsidianBot on or off; off, it reads nothing.
#[tauri::command]
pub fn notes_set_bot(app: AppHandle, on: bool) -> Result<(), String> {
    let prefs = crate::prefs::update(|p| p.notes_bot = Some(on))?;
    crate::prefs::emit(&app, crate::prefs::IslandPrefs::from(&prefs));
    Ok(())
}

/// Too many folders hidden already.
const TOO_MANY: &str = "too-many";

/// Settings › Notas: the folders hidden in the vault.
#[tauri::command]
pub fn notes_hidden() -> Result<Vec<String>, String> {
    hidden()
}

/// The list changed, then written whole beside Ferlo's other files.
fn change_hidden(
    path: &Path,
    with: impl FnOnce(&mut Vec<String>) -> Result<(), String>,
) -> Result<Vec<String>, String> {
    let _one = HIDING.lock().expect("hidden folders poisoned");
    let mut hidden = hidden_at(path)?;
    let before = hidden.clone();
    with(&mut hidden)?;
    if hidden != before {
        let json = serde_json::to_string(&hidden).map_err(|e| e.to_string())?;
        crate::files::write_private(path, json.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(hidden)
}

/// What the island had of the vault goes, so a note now hidden is not
/// searched or linked before it is read again.
fn hidden_changed(app: &AppHandle) {
    *app.state::<NotesState>().lock() = Index::default();
    // Both windows read the vault and the list again.
    crate::prefs::emit(app, crate::prefs::IslandPrefs::from(&crate::prefs::load()));
}

/// Settings › Notas: a folder of the vault hidden, picked in the system's own
/// window; free, as it only protects more. None when the window was closed.
#[tauri::command]
pub async fn notes_hide_folder(app: AppHandle) -> Result<Option<Vec<String>>, String> {
    blocking(move || {
        use tauri_plugin_dialog::DialogExt;
        let (root, _) = picked()?.ok_or(NO_VAULT)?;
        let picker = app.dialog().file().set_directory(&root);
        let Some(chosen) = picker.blocking_pick_folder() else {
            return Ok(None);
        };
        let chosen = chosen.into_path().map_err(|e| e.to_string())?;
        let real = std::fs::canonicalize(&chosen).map_err(|_| INVALID.to_owned())?;
        let folder = real
            .strip_prefix(&root)
            .ok()
            .and_then(|inside| inside.to_str())
            .map(|inside| inside.replace(std::path::MAIN_SEPARATOR, "/"))
            .ok_or(INVALID)?;
        let hidden = change_hidden(&hidden_file()?, |hidden| {
            core::hide(hidden, &folder).map_err(|refused| match refused {
                core::Refused::Invalid => INVALID.to_owned(),
                core::Refused::TooMany => TOO_MANY.to_owned(),
            })?;
            // The bot's conversations go before the list is written: a
            // question it sends after reading the old list finds them gone.
            bot::vault_changed(&app);
            Ok(())
        })?;
        hidden_changed(&app);
        Ok(Some(hidden))
    })
    .await
}

/// Settings › Notas: a hidden folder shown again. It leaves the notes less
/// protected, so the system asks first; none when you said no.
#[tauri::command]
pub async fn notes_show_folder(
    app: AppHandle,
    folder: String,
) -> Result<Option<Vec<String>>, String> {
    if !hidden()?.contains(&folder) {
        return Ok(Some(hidden()?));
    }
    if !crate::question::ask(&app, crate::question::Question::ShowNotes(&folder)).await {
        return Ok(None);
    }
    blocking(move || {
        let hidden = change_hidden(&hidden_file()?, |hidden| {
            hidden.retain(|one| *one != folder);
            Ok(())
        })?;
        hidden_changed(&app);
        Ok(Some(hidden))
    })
    .await
}

/// The notes the bot may read for a question: the one open (`focus`), or
/// the best found; one with a credential is left out, and said.
pub(crate) struct Gathered {
    pub notes: Vec<(Ref, String)>,
    pub skipped: Vec<Ref>,
    /// The open note, and what it was when read.
    pub focus: Option<(Ref, String, String)>,
    /// The vault's notes, as the bot is told them (23/12).
    pub index: String,
}

/// The vault's notes as the bot is told them: never a hidden one.
fn listed(index: &Index) -> String {
    let all: Vec<(&str, u64, bool)> = index
        .notes
        .iter()
        .filter(|e| !core::in_hidden(&e.path, &index.hidden))
        .map(|e| (e.path.as_str(), e.len, e.secret.is_some()))
        .collect();
    core::bot::index_text(&all)
}

/// A credential in the note you asked about: it never goes to an AI.
pub const SECRET: &str = "secret";

/// `review`: the notes of the folder the question names, when it names one.
pub(crate) fn gather(
    app: &AppHandle,
    ask: &str,
    focus: Option<&str>,
    review: bool,
) -> Result<Gathered, String> {
    with_index(app, |index| {
        if let Some(path) = focus {
            let note = open_note(index, path)?;
            if note.secret.is_some() {
                return Err(SECRET.into());
            }
            return Ok(Gathered {
                notes: vec![(note.at.clone(), note.text.clone())],
                skipped: Vec::new(),
                focus: Some((note.at, note.text, note.stamp)),
                index: listed(index),
            });
        }
        refresh(index)?;
        if index.root.is_none() {
            return Err(NO_VAULT.into());
        }
        let searched: Vec<Searched> = index
            .notes
            .iter()
            .map(|e| Searched {
                title: core::title_of(&e.path),
                text: e.text.as_deref(),
                secret: e.secret.is_some(),
            })
            .collect();
        let mut gathered = Gathered {
            notes: Vec::new(),
            skipped: Vec::new(),
            focus: None,
            index: listed(index),
        };
        let paths: Vec<&str> = index.notes.iter().map(|e| e.path.as_str()).collect();
        let named = if review {
            core::moves::review_notes(ask, &paths)
        } else {
            Vec::new()
        };
        let found = if named.is_empty() {
            core::pick(ask, &searched, 3 * core::bot::MAX_READ)
        } else {
            named
        };
        for at in found.into_iter().take(3 * core::bot::MAX_READ) {
            let entry = &index.notes[at];
            if core::in_hidden(&entry.path, &index.hidden) {
                continue;
            }
            match (&entry.text, entry.secret) {
                (_, Some(_)) => gathered.skipped.push(Ref::of(&entry.path)),
                (Some(text), None) if gathered.notes.len() < core::bot::MAX_READ => {
                    gathered.notes.push((Ref::of(&entry.path), text.clone()))
                }
                _ => {}
            }
        }
        Ok(gathered)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn vault(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ferlo-notes-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".obsidian")).unwrap();
        std::fs::create_dir_all(dir.join("Infra")).unwrap();
        std::fs::write(
            dir.join("Infra/Runbook.md"),
            "# Runbook\n- [ ] ver [[Alertas]]\n",
        )
        .unwrap();
        std::fs::write(dir.join("Alertas.md"), "Ver o Grafana.\n").unwrap();
        std::fs::write(dir.join(".obsidian/escondida.md"), "nunca").unwrap();
        std::fs::write(dir.join("notas.txt"), "não é nota").unwrap();
        std::fs::canonicalize(dir).unwrap()
    }

    #[test]
    fn only_notes_are_listed_never_hidden_ones() {
        let root = vault("walk");
        let (mut found, more, _) = walk(&root, &[]);
        found.sort();
        let paths: Vec<&str> = found.iter().map(|(p, _, _)| p.as_str()).collect();
        assert_eq!(
            (paths, more),
            (vec!["Alertas.md", "Infra/Runbook.md"], false)
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_picture_is_read_inside_the_vault_only_and_a_note_shows_it() {
        let root = vault("image");
        std::fs::create_dir_all(root.join("Anexos")).unwrap();
        let png = b"\x89PNG\r\n\x1a\nresto";
        std::fs::write(root.join("Anexos/Pasted image 1.png"), png).unwrap();
        std::fs::write(root.join(".obsidian/x.png"), png).unwrap();
        std::fs::write(root.join("Anexos/falso.png"), "não é png").unwrap();
        std::fs::write(root.join("Alertas.md"), "![[Pasted image 1.png|200]]\n").unwrap();
        let mut index = Index::default();
        refresh_at(
            &mut index,
            Some((root.clone(), Vec::new())),
            MAX_INDEX_BYTES,
        );
        assert_eq!(
            index.images,
            ["Anexos/falso.png", "Anexos/Pasted image 1.png"]
        );
        let doc = note_view(&index, "Alertas.md").unwrap().doc;
        assert_eq!(
            doc.blocks[0].block,
            markdown::Block::Image {
                target: "Pasted image 1.png".into(),
                to: Some("Anexos/Pasted image 1.png".into())
            }
        );
        assert!(image_at(&index, "Anexos/Pasted image 1.png")
            .unwrap()
            .starts_with("data:image/png;base64,"));
        for bad in [
            ".obsidian/x.png",
            "../x.png",
            "Anexos/falso.png",
            "Alertas.md",
            "Falta.png",
        ] {
            assert!(image_at(&index, bad).is_err(), "{bad}");
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.join(".obsidian/x.png"), root.join("Link.png"))
                .unwrap();
            assert_eq!(image_at(&index, "Link.png"), Err(INVALID.into()));
        }
        index.hidden = vec!["Anexos".into()];
        assert_eq!(
            image_at(&index, "Anexos/Pasted image 1.png"),
            Err(INVALID.into())
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_path_out_of_the_vault_or_into_a_hidden_folder_is_refused() {
        let root = vault("real");
        assert!(real(&root, &[], "Infra/Runbook.md", false).is_ok());
        for bad in [
            "../x.md",
            ".obsidian/escondida.md",
            "notas.txt",
            "Infra",
            "Nada.md",
        ] {
            assert_eq!(real(&root, &[], bad, false), Err(INVALID.into()), "{bad}");
        }
        assert!(real(&root, &[], "Nova.md", true).is_ok());
        assert!(
            real(&root, &[], "Alertas.md", true).is_err(),
            "a new note never over one"
        );
        assert!(real(&root, &[], "Falta/Nova.md", true).is_err());
        #[cfg(unix)]
        {
            let outside = root.with_extension("fora");
            std::fs::create_dir_all(&outside).unwrap();
            std::fs::write(outside.join("x.md"), "fora").unwrap();
            std::os::unix::fs::symlink(&outside, root.join("Atalho")).unwrap();
            std::os::unix::fs::symlink(outside.join("x.md"), root.join("Link.md")).unwrap();
            assert_eq!(real(&root, &[], "Atalho/x.md", false), Err(INVALID.into()));
            assert_eq!(real(&root, &[], "Link.md", false), Err(INVALID.into()));
            let (found, _, _) = walk(&root, &[]);
            assert!(found
                .iter()
                .all(|(p, _, _)| !p.starts_with("Atalho") && p != "Link.md"));
            std::fs::remove_dir_all(outside).unwrap();
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_change_is_written_only_over_what_was_read() {
        let root = vault("write");
        let file = real(&root, &[], "Alertas.md", false).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o640)).unwrap();
        }
        let read = core::stamp(&std::fs::read(&file).unwrap());
        write_over(&file, "Ver o Grafana e o Loki.\n", &read).unwrap();
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "Ver o Grafana e o Loki.\n"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o640, "the note's permissions kept");
        }
        // Changed meanwhile, in Obsidian: refused, and the file stays theirs.
        assert_eq!(write_over(&file, "minha", &read), Err(CHANGED.into()));
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "Ver o Grafana e o Loki.\n"
        );
        let now = core::stamp(&std::fs::read(&file).unwrap());
        let big = "a".repeat(MAX_NOTE_BYTES as usize + 1);
        assert_eq!(write_over(&file, &big, &now), Err(TOO_BIG.into()));
        let new = real(&root, &[], "Nova.md", true).unwrap();
        write_new(&new, "nova\n").unwrap();
        // A new note never over one that is there: the first stays whole.
        assert_eq!(write_new(&new, "outra"), Err(TAKEN.into()));
        assert_eq!(std::fs::read_to_string(&new).unwrap(), "nova\n");
        // Where a disk has no hard links, written in place: never over one there either.
        let other = real(&root, &[], "Outra.md", true).unwrap();
        write_in_place(&other, "dela\n").unwrap();
        assert_eq!(
            write_in_place(&other, "por cima").map_err(|e| e.kind()),
            Err(std::io::ErrorKind::AlreadyExists)
        );
        assert_eq!(std::fs::read_to_string(&other).unwrap(), "dela\n");
        // No temporary file left beside them.
        assert_eq!(
            std::fs::read_dir(&root)
                .unwrap()
                .flatten()
                .filter(|e| e.file_name().to_string_lossy().contains("ferlo"))
                .count(),
            0
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_index_reads_links_and_credentials_and_who_links_where() {
        let root = vault("index");
        std::fs::write(root.join("Acessos.md"), "senha: hunter22\n").unwrap();
        let mut index = Index::default();
        refresh_at(
            &mut index,
            Some((root.clone(), Vec::new())),
            MAX_INDEX_BYTES,
        );
        let view = view_of(&index);
        let shown: Vec<(&str, bool)> = view
            .notes
            .iter()
            .map(|n| (n.title.as_str(), n.secret))
            .collect();
        assert_eq!(
            shown,
            [("Acessos", true), ("Alertas", false), ("Runbook", false)]
        );
        assert_eq!(view.notes[2].links, [1]);
        assert!(note_view(&index, "Infra/Runbook.md")
            .unwrap()
            .backlinks
            .is_empty());
        let note = note_view(&index, "Alertas.md").unwrap();
        assert_eq!(
            (note.backlinks[0].title.as_str(), note.secret),
            ("Runbook", None)
        );
        assert!(note_view(&index, "Acessos.md").unwrap().secret.is_some());
        // Changed on disk: read again at the next look.
        std::fs::write(root.join("Alertas.md"), "Ver [[Runbook]].\n").unwrap();
        refresh_at(
            &mut index,
            Some((root.clone(), Vec::new())),
            MAX_INDEX_BYTES,
        );
        assert_eq!(view_of(&index).notes[1].links, [2]);
        // A credential in a note's name counts as one in its text.
        let named = format!("ghp_{}.md", "a1".repeat(18));
        std::fs::write(root.join(&named), "Só um lembrete.\n").unwrap();
        refresh_at(
            &mut index,
            Some((root.clone(), Vec::new())),
            MAX_INDEX_BYTES,
        );
        let view = view_of(&index);
        assert!(view.notes.iter().any(|n| n.path == named && n.secret));
        assert!(note_view(&index, &named).unwrap().secret.is_some());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_hidden_folder_is_never_listed_read_searched_nor_linked() {
        let root = vault("hidden");
        std::fs::create_dir_all(root.join("Acessos/AWS")).unwrap();
        std::fs::write(root.join("Acessos/AWS/Conta.md"), "Grafana da conta\n").unwrap();
        std::fs::write(root.join("Alertas.md"), "Ver o Grafana em [[Conta]].\n").unwrap();
        let hidden = vec!["acessos".to_owned()];
        let mut index = Index::default();
        refresh_at(
            &mut index,
            Some((root.clone(), hidden.clone())),
            MAX_INDEX_BYTES,
        );
        let view = view_of(&index);
        let paths: Vec<&str> = view.notes.iter().map(|n| n.path.as_str()).collect();
        assert_eq!(paths, ["Alertas.md", "Infra/Runbook.md"]);
        assert_eq!(view.hidden, hidden);
        assert!(view.folders.iter().all(|f| !f.name.starts_with("Acessos")));
        assert!(
            view.notes[0].links.is_empty(),
            "a link into it leads nowhere"
        );
        assert_eq!(
            note_view(&index, "Acessos/AWS/Conta.md").map(|n| n.text),
            Err(INVALID.into())
        );
        assert_eq!(
            real(&root, &hidden, "Acessos/AWS/Conta.md", false),
            Err(INVALID.into())
        );
        assert_eq!(
            real(&root, &hidden, "Acessos/Nova.md", true),
            Err(INVALID.into()),
            "nor written"
        );
        // Shown again, it is read as any other.
        refresh_at(
            &mut index,
            Some((root.clone(), Vec::new())),
            MAX_INDEX_BYTES,
        );
        assert!(note_view(&index, "Acessos/AWS/Conta.md").is_ok());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_hidden_folder_written_another_way_is_still_hidden() {
        let root = vault("spelled");
        std::fs::create_dir_all(root.join("Ni\u{f1}o")).unwrap();
        std::fs::write(root.join("Ni\u{f1}o/Conta.md"), "senha\n").unwrap();
        let hidden = vec!["Ni\u{f1}o".to_owned()];
        // Decomposed, as some systems write it: the same folder on macOS,
        // none elsewhere; read on neither.
        for path in ["NI\u{d1}O/Conta.md", "Nin\u{303}o/Conta.md"] {
            assert_eq!(
                real(&root, &hidden, path, false),
                Err(INVALID.into()),
                "{path}"
            );
        }
        assert!(real(&root, &[], "Ni\u{f1}o/Conta.md", false).is_ok());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_hidden_list_that_cannot_be_read_is_an_error_never_none_hidden() {
        let dir = std::env::temp_dir().join(format!("ferlo-hidden-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(HIDDEN_FILE);
        assert_eq!(hidden_at(&path), Ok(Vec::new()), "none hidden at first");
        let kept = change_hidden(&path, |h| {
            core::hide(h, "Senhas").map_err(|_| INVALID.to_owned())
        })
        .unwrap();
        assert_eq!(hidden_at(&path), Ok(kept));
        for odd in ["[\"../fora\"]", "nada", "{}"] {
            std::fs::write(&path, odd).unwrap();
            assert_eq!(hidden_at(&path), Err(HIDDEN.into()), "{odd}");
            assert!(change_hidden(&path, |_| Ok(())).is_err());
            assert_eq!(
                std::fs::read_to_string(&path).unwrap(),
                odd,
                "never written over"
            );
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_index_keeps_no_more_text_than_its_budget_even_from_before() {
        let root = vault("budget");
        let mut index = Index::default();
        let kept = |index: &Index| -> Vec<(String, bool, usize)> {
            index
                .notes
                .iter()
                .map(|e| (e.path.clone(), e.text.is_some(), e.links.len()))
                .collect()
        };
        // Alertas (15 bytes) and the Runbook (32) fit in 60.
        refresh_at(&mut index, Some((root.clone(), Vec::new())), 60);
        assert_eq!(
            kept(&index),
            [
                ("Alertas.md".into(), true, 0),
                ("Infra/Runbook.md".into(), true, 1)
            ]
        );
        // A note that comes first takes the room: the Runbook kept from
        // before loses its text, and what came from it.
        std::fs::write(root.join("0 Antes.md"), "a".repeat(30)).unwrap();
        refresh_at(&mut index, Some((root.clone(), Vec::new())), 60);
        assert_eq!(
            kept(&index),
            [
                ("0 Antes.md".into(), true, 0),
                ("Alertas.md".into(), true, 0),
                ("Infra/Runbook.md".into(), false, 0)
            ]
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_vault_moved_or_no_longer_one_is_picked_again() {
        let root = vault("root");
        let picked = root.to_string_lossy().into_owned();
        assert_eq!(vault_at(&picked), Ok(root.clone()));
        #[cfg(unix)]
        {
            // Moved away, and a link to another vault put in its place.
            let moved = root.with_extension("movido");
            let other = vault("root-outro");
            std::fs::rename(&root, &moved).unwrap();
            std::os::unix::fs::symlink(&other, &root).unwrap();
            assert_eq!(vault_at(&picked), Err(NO_VAULT.into()));
            std::fs::remove_file(&root).unwrap();
            std::fs::rename(&moved, &root).unwrap();
            std::fs::remove_dir_all(other).unwrap();
        }
        std::fs::remove_dir_all(root.join(".obsidian")).unwrap();
        assert_eq!(vault_at(&picked), Err(NO_VAULT.into()));
        std::fs::remove_dir_all(root).unwrap();
    }
}
