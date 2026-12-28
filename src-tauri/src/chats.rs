//! The bots' conversations on disk (23/12): a file for each in Ferlo's own
//! folder, readable by you only, a masked copy of what is in memory
//! (`cortex_core::kept`). Read once when Ferlo opens, written whole when a
//! conversation changes. And Settings' part: how long the conversations
//! stay, Ferlo's own too (`talk.rs`), and deleting them all.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use cortex_core::kept::{self, DAYS, DEFAULT_DAYS, MAX_BYTES};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};

use crate::state::now_ms;

pub(crate) const JIRA: &str = "jira-chats.json";
pub(crate) const NOTES: &str = "notes-chats.json";
/// They were all deleted: the island forgets the ones it holds.
const CLEARED_EVENT: &str = "cortex://chats-cleared";

/// One write at a time, and the files that could not be read: never written
/// over, until they are all deleted.
static FILES: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

/// With the preferences unreadable, for ever: the choice is not known.
pub(crate) fn days() -> u16 {
    crate::prefs::load_valid().map_or(0, |p| p.chats_days.unwrap_or(DEFAULT_DAYS))
}

/// The conversations kept in `file`; none when there is none yet.
pub(crate) fn load(file: &str) -> Vec<Value> {
    crate::hooks::data_dir().map_or_else(|_| Vec::new(), |dir| load_at(&dir.join(file)))
}

fn load_at(path: &Path) -> Vec<Value> {
    let read = match crate::files::read_bounded(path, MAX_BYTES) {
        Ok(Some(text)) => kept::from_file(&text),
        Ok(None) if std::fs::symlink_metadata(path).is_err() => return Vec::new(),
        Ok(None) => Err("too big".into()),
        Err(e) => Err(e.to_string()),
    };
    read.unwrap_or_else(|error| {
        eprintln!("cortex: {}: {error}", path.display());
        FILES
            .lock()
            .expect("chats poisoned")
            .insert(path.to_owned());
        Vec::new()
    })
}

/// Some of what `file` has could not be read: not written over either.
pub(crate) fn leave(file: &str) {
    eprintln!("cortex: {file}: a conversation cannot be read");
    if let Ok(dir) = crate::hooks::data_dir() {
        FILES.lock().expect("chats poisoned").insert(dir.join(file));
    }
}

/// The files whose last write failed: what is in memory is not all in them.
static UNSAVED: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());

pub(crate) fn wrote(file: &'static str, ok: bool) {
    let mut unsaved = UNSAVED.lock().expect("chats poisoned");
    if ok {
        unsaved.remove(file);
    } else {
        unsaved.insert(file);
    }
}

/// Every file read whole and written: they say all the conversations have.
pub(crate) fn on_disk() -> bool {
    FILES.lock().expect("chats poisoned").is_empty()
        && UNSAVED.lock().expect("chats poisoned").is_empty()
}

/// `file` written with the conversations as `now` they are: asked once it is
/// its turn, so an older copy never lands on a newer one. On a thread of its own.
pub(crate) fn save(file: &'static str, now: impl FnOnce() -> Vec<Value> + Send + 'static) {
    std::thread::spawn(move || {
        let saved = crate::hooks::data_dir().and_then(|dir| save_at(&dir.join(file), now));
        wrote(file, saved.is_ok());
        if let Err(error) = saved {
            eprintln!("cortex: cannot keep {file}: {error}");
        }
    });
}

/// `file` gone before this returns: what it kept may not be read again.
pub(crate) fn drop_now(file: &str) {
    let mut unread = FILES.lock().expect("chats poisoned");
    let gone = crate::hooks::data_dir().and_then(|dir| {
        let path = dir.join(file);
        remove(&path)?;
        unread.remove(&path);
        Ok(())
    });
    if let Err(error) = gone {
        eprintln!("cortex: cannot delete {file}: {error}");
    }
}

fn save_at(path: &Path, now: impl FnOnce() -> Vec<Value>) -> Result<(), String> {
    let unread = FILES.lock().expect("chats poisoned");
    if unread.contains(path) {
        return Ok(());
    }
    let chats = now();
    if chats.is_empty() {
        return remove(path);
    }
    crate::files::write_private(path, kept::to_file(chats).as_bytes()).map_err(|e| e.to_string())
}

fn remove(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

/// Settings › Inteligência: how many days a conversation stays.
#[tauri::command]
pub async fn chats_set_days(app: AppHandle, days: u16) -> Result<(), String> {
    if !DAYS.contains(&days) {
        return Err("unknown number of days".into());
    }
    let prefs = crate::prefs::update(|p| p.chats_days = Some(days))?;
    crate::prefs::emit(&app, crate::prefs::IslandPrefs::from(&prefs));
    crate::jira::trim(&app, days, now_ms());
    crate::notes::bot::trim(&app, days, now_ms());
    crate::talk::trim(days).await
}

/// Settings › Inteligência: every conversation deleted, of Ferlo's and of
/// both bots; one still being answered ends in a new one.
#[tauri::command]
pub async fn chats_clear(app: AppHandle) -> Result<(), String> {
    app.state::<crate::jira::JiraState>().forget();
    app.state::<crate::notes::BotState>().forget();
    crate::jira::emit(&app);
    crate::notes::bot::emit(&app);
    let _ = app.emit(CLEARED_EVENT, ());
    tauri::async_runtime::spawn_blocking(|| {
        let dir = crate::hooks::data_dir()?;
        let mut unread = FILES.lock().expect("chats poisoned");
        for file in [JIRA, NOTES] {
            let path = dir.join(file);
            remove(&path)?;
            unread.remove(&path);
        }
        crate::attach::forget();
        crate::talk::forget()
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_conversations_come_back_and_one_unreadable_file_is_left_as_it_is() {
        let dir = std::env::temp_dir().join(format!("ferlo-chats-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(JIRA);
        assert!(load_at(&path).is_empty());
        let chat = json!({ "at_ms": 1, "star": false, "turns": [{ "ask": "senha: hunter22" }] });
        save_at(&path, || vec![chat]).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("hunter22"), "{text}");
        assert_eq!(load_at(&path).len(), 1);
        // The last one deleted: no file stays.
        save_at(&path, Vec::new).unwrap();
        assert!(!path.exists());

        std::fs::write(&path, "not json").unwrap();
        assert!(load_at(&path).is_empty());
        save_at(&path, || vec![json!({ "turns": [] })]).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "not json");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
