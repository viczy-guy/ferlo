//! What you attach in a chat (23/12), kept in Ferlo's own folder, readable
//! by you only: a folder for each file, `<data>/attachments/<id>/<name>`.
//! The island only knows the id. One leaves with its conversation
//! (`cortex_core::attach::goes`).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use cortex_core::attach::{self as core, Attached, Kind, Loaded, MAX_BYTES, MAX_FILES, MAX_SENT};
use serde::Serialize;
use tauri::ipc::{InvokeBody, Request};
use tauri::AppHandle;

use crate::state::now_ms;

const FOLDER: &str = "attachments";
/// Not a picture, a PDF nor text.
const KIND: &str = "kind";
const TOO_BIG: &str = "too-big";
/// Together, more than a message takes.
const TOO_MUCH: &str = "too-much";
/// It is no longer there.
const GONE: &str = "gone";

static NTH: AtomicU64 = AtomicU64::new(0);

fn root() -> Result<PathBuf, String> {
    Ok(crate::hooks::data_dir()?.join(FOLDER))
}

/// The one file of `id`, by its bytes as they are now.
fn path_at(root: &Path, id: &str) -> Result<PathBuf, String> {
    core::came_ms(id).ok_or(GONE)?;
    let dir = root.join(id);
    // Ours is a folder, never a link to another.
    if !std::fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
        return Err(GONE.into());
    }
    std::fs::read_dir(dir)
        .map_err(|_| GONE)?
        .filter_map(Result::ok)
        .find(|e| e.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|e| e.path())
        .ok_or_else(|| GONE.into())
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    match crate::files::read_bounded_bytes(path, MAX_BYTES as u64) {
        Ok(Some(bytes)) => Ok(bytes),
        Ok(None) if path.exists() => Err(TOO_BIG.into()),
        _ => Err(GONE.into()),
    }
}

fn add_at(root: &Path, agent: bool, name: &str, bytes: Vec<u8>) -> Result<Attached, String> {
    if bytes.len() > MAX_BYTES {
        return Err(TOO_BIG.into());
    }
    let kind = core::kind_of(&bytes).ok_or(KIND)?;
    let id = core::new_id(agent, now_ms(), NTH.fetch_add(1, Ordering::Relaxed));
    let name = core::kept_name(name);
    crate::files::write_private(&root.join(&id).join(&name), &core::kept(kind, bytes))
        .map_err(|e| e.to_string())?;
    Ok(Attached { id, name, kind })
}

/// One pasted or dropped: its bytes are the request's body, its name a
/// header (percent-encoded); `x-agent`, for Claude Code or Codex.
#[tauri::command(async)]
pub fn attach_add(request: Request<'_>) -> Result<Attached, String> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(KIND.into());
    };
    let header = |name: &str| request.headers().get(name).and_then(|v| v.to_str().ok());
    let name = percent_decoded(header("x-name").unwrap_or_default());
    add_at(
        &root()?,
        header("x-agent").is_some(),
        &name,
        bytes.to_owned(),
    )
}

fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = (bytes[at] == b'%')
            .then(|| text.get(at + 1..at + 3))
            .flatten()
            .and_then(|two| u8::from_str_radix(two, 16).ok());
        out.push(hex.unwrap_or(bytes[at]));
        at += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// What "+" brought: the files attached, the paths an agent gets as they
/// are (it opens them itself), and why the first one refused was.
#[derive(Default, Serialize)]
pub struct Picked {
    added: Vec<Attached>,
    paths: Vec<String>,
    error: Option<String>,
}

/// A picture or a PDF, by its first bytes, whatever its size.
fn is_seen(path: &Path) -> bool {
    use std::io::Read;
    let mut start = Vec::new();
    let read = std::fs::File::open(path).and_then(|f| f.take(64).read_to_end(&mut start));
    read.is_ok() && matches!(core::kind_of(&start), Some(Kind::Image | Kind::Pdf))
}

/// "+": the system's file picker, `room` files at most. For an agent only
/// pictures and PDFs are copied: a text or anything else goes as its path,
/// the real file, which it may be asked to change.
#[tauri::command]
pub async fn attach_pick(app: AppHandle, agent: bool, room: usize) -> Result<Picked, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri_plugin_dialog::DialogExt;
        let files = app.dialog().file().blocking_pick_files();
        let root = root()?;
        let mut picked = Picked::default();
        for file in files.unwrap_or_default() {
            let Ok(path) = file.into_path() else { continue };
            if picked.added.len() + picked.paths.len() >= room.min(MAX_FILES) {
                picked.error.get_or_insert("many".into());
                break;
            }
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let bytes = read(&path);
            // By its beginning: one too big is refused, never sent as its path.
            if agent && path.is_file() && !is_seen(&path) {
                picked.paths.push(path.to_string_lossy().into_owned());
                continue;
            }
            match bytes.and_then(|bytes| add_at(&root, agent, &name, bytes)) {
                Ok(one) => picked.added.push(one),
                Err(why) => _ = picked.error.get_or_insert(why),
            }
        }
        Ok(picked)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// A picture as a `data:` URL, for the island to make its thumbnail.
#[tauri::command(async)]
pub fn attach_image(id: String) -> Result<String, String> {
    core::data_url(&read(&path_at(&root()?, &id)?)?).ok_or_else(|| KIND.into())
}

/// "×" before it was sent.
#[tauri::command(async)]
pub fn attach_remove(id: String) -> Result<(), String> {
    core::came_ms(&id).ok_or(GONE)?;
    std::fs::remove_dir_all(root()?.join(id)).map_err(|e| e.to_string())
}

/// What the island sent, as it may be.
pub(crate) fn clean(files: Vec<Attached>) -> Vec<Attached> {
    files
        .into_iter()
        .filter(|f| core::came_ms(&f.id).is_some())
        .take(MAX_FILES)
        .map(|f| Attached {
            name: core::kept_name(&f.name),
            ..f
        })
        .collect()
}

/// The files that go with a message: its own, each there and together
/// within what a message takes; the earlier ones while they fit.
pub(crate) fn load<'a>(
    own: &'a [Attached],
    earlier: impl DoubleEndedIterator<Item = &'a Attached>,
) -> Result<Vec<Loaded>, String> {
    load_at(&root()?, own, earlier)
}

fn load_at<'a>(
    root: &Path,
    own: &'a [Attached],
    earlier: impl DoubleEndedIterator<Item = &'a Attached>,
) -> Result<Vec<Loaded>, String> {
    let mut all = Vec::new();
    let mut sent = 0;
    for (nth, file) in core::with_earlier(own, earlier).into_iter().enumerate() {
        let mine = nth < own.len();
        let bytes = match path_at(root, &file.id).and_then(|path| read(&path)) {
            Ok(bytes) => bytes,
            Err(why) if mine => return Err(why),
            Err(_) => continue,
        };
        if sent + bytes.len() > MAX_SENT {
            if mine {
                return Err(TOO_MUCH.into());
            }
            continue;
        }
        let Some(kind) = core::kind_of(&bytes) else {
            continue;
        };
        sent += bytes.len();
        all.push(Loaded {
            name: file.name.clone(),
            kind,
            bytes,
        });
    }
    Ok(all)
}

/// For an agent: where each file is, and whether it is a picture.
pub(crate) fn paths(files: &[Attached]) -> Result<Vec<(PathBuf, bool)>, String> {
    let root = root()?;
    files
        .iter()
        .map(|file| {
            let path = path_at(&root, &file.id)?;
            let image = core::kind_of(&read(&path)?) == Some(Kind::Image);
            Ok((path, image))
        })
        .collect()
}

/// Every one of Ferlo's and the bots' chats, with their conversations.
pub(crate) fn forget() {
    if let Ok(root) = root() {
        leave(&root, |id| id.starts_with('b'));
    }
}

/// The ones whose conversation is gone. A file of conversations that cannot
/// be read says nothing of what it has: then all stay.
pub(crate) fn tidy() {
    let tidied = || -> Result<(), String> {
        let dir = crate::hooks::data_dir()?;
        if !crate::chats::on_disk() {
            return Err("a conversation could not be read or kept".into());
        }
        let mut chats = Vec::new();
        for file in [crate::chats::JIRA, crate::chats::NOTES, crate::talk::FILE] {
            let path = dir.join(file);
            match crate::files::read_bounded(&path, cortex_core::kept::MAX_BYTES) {
                Ok(Some(text)) if serde_json::from_str::<serde_json::Value>(&text).is_ok() => {
                    chats.push(text);
                }
                Ok(None) if std::fs::symlink_metadata(&path).is_err() => {}
                _ => return Err(format!("{file} cannot be read")),
            }
        }
        let (days, now) = (crate::chats::days(), now_ms());
        leave(&dir.join(FOLDER), |id| core::goes(id, &chats, days, now));
        Ok(())
    };
    if let Err(error) = tidied() {
        eprintln!("cortex: attachments kept: {error}");
    }
}

fn leave(root: &Path, goes: impl Fn(&str) -> bool) {
    let Ok(all) = std::fs::read_dir(root) else {
        return;
    };
    for entry in all.filter_map(Result::ok) {
        let id = entry.file_name().to_string_lossy().into_owned();
        if core::came_ms(&id).is_some() && goes(&id) {
            if let Err(error) = std::fs::remove_dir_all(entry.path()) {
                eprintln!("cortex: cannot delete an attachment: {error}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_kept_by_its_id_goes_in_the_message_and_leaves_alone() {
        let root = std::env::temp_dir().join(format!("ferlo-attach-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let png = b"\x89PNG\r\n\x1a\nx".to_vec();
        let image = add_at(&root, false, "../a,b.png", png.clone()).unwrap();
        assert_eq!((image.name.as_str(), image.kind), ("a_b.png", Kind::Image));
        let key = format!("ghp_{}", "a1".repeat(18));
        let text = add_at(&root, true, "n.txt", key.clone().into_bytes()).unwrap();
        assert_eq!(
            add_at(&root, false, "a.zip", b"PK\x03\x04\0".to_vec()).unwrap_err(),
            KIND
        );
        let own = [image.clone()];
        let all = load_at(&root, &own, [text.clone()].iter()).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].bytes, png);
        assert!(!String::from_utf8_lossy(&all[1].bytes).contains(&key));

        leave(&root, |id| id.starts_with('b'));
        assert_eq!(load_at(&root, &own, [].iter()).err().unwrap(), GONE);
        // An earlier one gone is only left out.
        assert_eq!(load_at(&root, &[], own.iter()).unwrap().len(), 0);
        assert!(path_at(&root, &text.id).is_ok());
        assert!(path_at(&root, "../x").is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_name_with_accents_comes_back_from_its_header() {
        assert_eq!(percent_decoded("Relat%C3%B3rio%201.pdf"), "Relatório 1.pdf");
        assert_eq!(percent_decoded("100%.txt"), "100%.txt");
        assert_eq!(percent_decoded("%é"), "%é");
    }

    #[test]
    fn a_pdf_too_big_is_still_known_as_one() {
        let dir = std::env::temp_dir().join(format!("ferlo-seen-{}", now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut big = b"%PDF-1.4\n".to_vec();
        big.resize(MAX_BYTES + 1, b' ');
        std::fs::write(dir.join("big.pdf"), big).unwrap();
        std::fs::write(dir.join("a.txt"), "words").unwrap();
        assert!(is_seen(&dir.join("big.pdf")) && read(&dir.join("big.pdf")).is_err());
        assert!(!is_seen(&dir.join("a.txt")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
