//! The protection's notes on disk (#14): `ferlo-protection.json` in Ferlo's
//! data folder, which the relay reads before every tool call, with Ferlo
//! open or not; what it blocked, as the relay logged it; and "allow once".
//! What leaves an agent less protected is asked by the system (`question.rs`),
//! never only by a page; what protects more is written at once.

use crate::question::{self, Question};
use cortex_core::protection::{self as core, Blocked, Once, Protection};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::AppHandle;

/// A block the relay marked came: the island reads the log again.
pub const EVENT: &str = "cortex://protection";
/// And the way out: nothing in Ferlo writes over it.
const NOT_OURS: &str = "The security notes were changed outside Ferlo, so nothing in them is enforced. Delete ferlo-protection.json from Ferlo's data folder and write them again.";
const CHANGED: &str = "The security notes changed meanwhile. Look again.";
const CANNOT_KEEP: &str = "These security notes cannot be kept.";
const TOO_LONG: &str = "These security notes are too long to keep. Make them shorter.";
const ONCE_LINK: &str =
    "The folder for allowing once is not a folder of Ferlo's, so nothing is allowed once.";

/// One change at a time.
static CHANGING: Mutex<()> = Mutex::new(());

/// A blocked call, and whether it may be allowed once.
#[derive(Serialize)]
pub struct Shown {
    #[serde(flatten)]
    blocked: Blocked,
    release: bool,
}

fn dir() -> Result<PathBuf, String> {
    crate::hooks::data_dir()
}

/// None yet is everything free; one not read now is an error, never "nothing held".
fn read_at(path: &Path) -> Result<Protection, String> {
    match crate::files::read_bounded(path, core::MAX_BYTES) {
        Ok(Some(text)) => Protection::from_json(&text).ok_or_else(|| NOT_OURS.to_owned()),
        Ok(None) if std::fs::symlink_metadata(path).is_err() => Ok(Protection::default()),
        Ok(None) => Err(NOT_OURS.to_owned()),
        Err(e) => Err(format!("cannot read the security notes: {e}")),
    }
}

/// `next` in place of `before`, unless the file changed since it was read.
fn write_at(path: &Path, before: &Protection, next: Protection) -> Result<Protection, String> {
    let _one = CHANGING.lock().expect("protection poisoned");
    if read_at(path)? != *before {
        return Err(CHANGED.to_owned());
    }
    // What the relay would refuse is never written: it would hold nothing.
    let text = next.to_json();
    if text.len() as u64 > core::MAX_BYTES {
        return Err(TOO_LONG.to_owned());
    }
    let kept = Protection::from_json(&text).ok_or(CANNOT_KEEP)?;
    crate::files::write_private(path, text.as_bytes())
        .map_err(|e| format!("cannot write the security notes: {e}"))?;
    Ok(kept)
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| e.to_string())?
}

/// What the agent is told comes in the language you see Ferlo in.
fn in_your_language(mut notes: Protection) -> Protection {
    notes.language = crate::language::current(&crate::prefs::load()).to_owned();
    notes
}

#[tauri::command]
pub async fn protection_notes() -> Result<Protection, String> {
    blocking(|| read_at(&dir()?.join(core::FILE))).await
}

/// The notes as written, and whether they hold an agent back less than before.
#[derive(Debug, Serialize)]
pub struct Saved {
    notes: Protection,
    loosened: bool,
}

/// The notes as the page changed them. Less protection is written on the
/// page's click, with no question of the system's: the user's decision of
/// 22/12 (the page offers Desfazer after it).
#[tauri::command]
pub async fn protection_save(notes: Protection) -> Result<Saved, String> {
    let path = dir()?.join(core::FILE);
    let before = {
        let path = path.clone();
        blocking(move || read_at(&path)).await?
    };
    let mut next = notes.checked().ok_or(CANNOT_KEEP)?;
    next.offered |= before.offered;
    let next = in_your_language(next);
    let loosened = before.loosens(&next);
    blocking(move || write_at(&path, &before, next))
        .await
        .map(|notes| Saved { notes, loosened })
}

/// "Use the recommended", or "not now": asked once. Neither leaves anyone less protected.
#[tauri::command]
pub async fn protection_recommend(accept: bool) -> Result<Protection, String> {
    blocking(move || {
        let path = dir()?.join(core::FILE);
        let before = read_at(&path)?;
        let next = if accept {
            before.recommended()
        } else {
            Protection {
                offered: true,
                ..before.clone()
            }
        };
        write_at(&path, &before, in_your_language(next))
    })
    .await
}

/// A folder (`folder`) or a file picked in the system's window, for a
/// note's lists: its path only, said from the home (`~/.kube/`); `None` when
/// the window was closed. Nothing is read or written here.
#[tauri::command]
pub async fn protection_pick(app: AppHandle, folder: bool) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri_plugin_dialog::DialogExt;
        let dialog = app.dialog().file();
        let picked = if folder {
            dialog.blocking_pick_folder()
        } else {
            dialog.blocking_pick_file()
        }?;
        let path = picked.into_path().ok()?;
        let home = crate::hooks::home().ok();
        Some(core::picked(&path, home.as_deref(), folder))
    })
    .await
    .ok()
    .flatten()
}

/// What the relay blocked, the newest first.
#[tauri::command]
pub async fn protection_blocked() -> Result<Vec<Shown>, String> {
    blocking(|| {
        Ok(read_log(&dir()?)
            .into_iter()
            .map(|blocked| Shown {
                release: blocked.releasable(),
                blocked,
            })
            .collect())
    })
    .await
}

fn read_log(dir: &Path) -> Vec<Blocked> {
    // A few appends can land past the size the relay puts it aside at.
    let read = |name: &str| {
        crate::files::read_bounded(&dir.join(name), core::MAX_LOG_BYTES * 2)
            .ok()
            .flatten()
            .unwrap_or_default()
    };
    core::blocked_from_log(&format!("{}\n{}", read(core::LOG_OLD), read(core::LOG)))
}

/// "Allow once" a call the relay blocked, found in its log by when and in
/// which conversation: asked by the system first. `false` when you said no.
#[tauri::command]
pub async fn protection_release(
    app: AppHandle,
    at_ms: u64,
    session: String,
) -> Result<bool, String> {
    let dir = dir()?;
    let blocked = {
        let dir = dir.clone();
        blocking(move || Ok(read_log(&dir))).await?
    }
    .into_iter()
    .find(|b| b.at_ms == at_ms && b.session == session)
    .ok_or("That block is not in the log any more.")?;
    let once =
        Once::of(&blocked, crate::state::now_ms()).ok_or("This one cannot be allowed once.")?;
    let question = Question::Release {
        tool: &blocked.tool,
        folder: &blocked.cwd,
        what: &blocked.detail,
    };
    if !question::ask(&app, question).await {
        return Ok(false);
    }
    blocking(move || write_once(&dir.join(core::ONCE_DIR), &once, crate::state::now_ms())).await?;
    Ok(true)
}

/// The exception, in a file of its own; the ones past their time go first,
/// and nothing else: never through a link, never a file not named as one.
fn write_once(folder: &Path, once: &Once, now_ms: u64) -> Result<(), String> {
    if std::fs::symlink_metadata(folder).is_ok_and(|m| !m.is_dir()) {
        return Err(ONCE_LINK.to_owned());
    }
    if let Ok(files) = std::fs::read_dir(folder) {
        for file in files.flatten() {
            if !file.file_name().to_str().is_some_and(core::is_once_name) {
                continue;
            }
            let file = file.path();
            let spent = crate::files::read_bounded(&file, core::MAX_ONCE_BYTES)
                .ok()
                .flatten()
                .and_then(|t| Once::from_json(&t))
                .is_none_or(|o| o.until_ms <= now_ms);
            if spent {
                let _ = std::fs::remove_file(file);
            }
        }
    }
    crate::files::write_private(&folder.join(once.file_name()), once.to_json().as_bytes())
        .map_err(|e| format!("cannot allow it once: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cortex_core::protection::Kind;

    fn temp(label: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("ferlo-protection-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn notes_are_kept_and_a_file_that_is_not_theirs_is_not_written_over() {
        let dir = temp("notes");
        let path = dir.join(core::FILE);
        let fresh = read_at(&path).unwrap();
        assert_eq!(fresh, Protection::default());
        let on = write_at(&path, &fresh, fresh.recommended()).unwrap();
        assert_eq!(read_at(&path), Ok(on.clone()));
        // Read before a change that came meanwhile: refused.
        assert_eq!(
            write_at(&path, &fresh, fresh.clone()),
            Err(CHANGED.to_owned())
        );
        std::fs::write(&path, "[1]").unwrap();
        assert!(read_at(&path).is_err() && write_at(&path, &on, on.clone()).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "[1]");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn notes_too_long_to_read_back_are_never_written() {
        let dir = temp("long");
        let path = dir.join(core::FILE);
        let fresh = read_at(&path).unwrap();
        let on = write_at(&path, &fresh, fresh.recommended()).unwrap();
        // Each entry within its bounds; all of them together past what the relay reads.
        let entries = || {
            (0..32)
                .map(|i| format!("{i}{}", "é".repeat(190)))
                .collect::<Vec<_>>()
        };
        let mut long = on.clone();
        long.notes.extend((0..19).map(|i| core::Note {
            id: format!("n{i}"),
            name: format!("N{i}"),
            why: String::new(),
            rules: Default::default(),
            files: entries(),
            commands: entries(),
            write: Vec::new(),
            instructions: String::new(),
            applies: vec![core::Target::All],
        }));
        let long = long.checked().unwrap();
        assert_eq!(write_at(&path, &on, long), Err(TOO_LONG.to_owned()));
        assert_eq!(read_at(&path), Ok(on));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_exception_is_written_whole_and_spent_ones_are_cleared() {
        let dir = temp("once");
        let folder = dir.join(core::ONCE_DIR);
        let blocked = Blocked {
            at_ms: 1,
            agent: "claude-code".into(),
            session: "s1".into(),
            cwd: String::new(),
            tool: "Bash".into(),
            detail: "cat .env".into(),
            cut: false,
            why: cortex_core::protection::Why::Kind(Kind::Secrets),
            note: None,
            digest: "0123456789abcdef".into(),
        };
        let old = Once::of(&blocked, 0).unwrap();
        write_once(&folder, &old, 0).unwrap();
        // Only what is named as an exception is cleared.
        std::fs::write(folder.join("notes.md"), "mine").unwrap();
        let other = Once::of(
            &Blocked {
                detail: "cat .env.local".into(),
                ..blocked
            },
            core::ONCE_MS,
        )
        .unwrap();
        write_once(&folder, &other, core::ONCE_MS).unwrap();
        let mut left: Vec<_> = std::fs::read_dir(&folder)
            .unwrap()
            .flatten()
            .map(|f| f.file_name())
            .collect();
        left.sort();
        assert_eq!(
            left,
            [
                std::ffi::OsString::from(other.file_name()),
                std::ffi::OsString::from("notes.md")
            ]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn an_exception_is_never_written_through_a_link() {
        let dir = temp("once-link");
        let elsewhere = dir.join("elsewhere");
        std::fs::create_dir_all(&elsewhere).unwrap();
        let stray = elsewhere.join("0123456789abcdef.json");
        std::fs::write(&stray, "mine").unwrap();
        let folder = dir.join(core::ONCE_DIR);
        std::os::unix::fs::symlink(&elsewhere, &folder).unwrap();
        let once = Once {
            session: "s1".into(),
            tool: "Bash".into(),
            detail: "cat .env".into(),
            digest: "0123456789abcdef".into(),
            until_ms: core::ONCE_MS,
        };
        assert_eq!(write_once(&folder, &once, 0), Err(ONCE_LINK.to_owned()));
        assert_eq!(std::fs::read_to_string(&stray).unwrap(), "mine");
        assert_eq!(std::fs::read_dir(&elsewhere).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_log_and_the_one_put_aside_are_read_together() {
        let dir = temp("log");
        std::fs::create_dir_all(&dir).unwrap();
        let line = |at: u64| {
            format!("{{\"at_ms\":{at},\"agent\":\"claude-code\",\"session\":\"s\",\"tool\":\"Bash\",\"detail\":\"x\",\"why\":\"ferlo\"}}\n")
        };
        std::fs::write(dir.join(core::LOG_OLD), line(1)).unwrap();
        std::fs::write(dir.join(core::LOG), line(2)).unwrap();
        let read: Vec<u64> = read_log(&dir).iter().map(|b| b.at_ms).collect();
        assert_eq!(read, [2, 1]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
