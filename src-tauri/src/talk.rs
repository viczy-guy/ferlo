//! "Fale com o Ferlo" (20/12): what the line under the pointer is, and a
//! question answered by the fast model, with no tools, in a folder of its
//! own, empty and removed after (as "Explain"). Since 22/12 the same call
//! also chooses steps from Ferlo's closed list; the island runs them. Since
//! 23/12 it is a conversation: the last turns go with the line, and the
//! conversations are kept in Ferlo's own file, on this computer only. Since
//! 23/12 the model may be Opus or one of Codex's, read only, with no tools,
//! in the same kind of folder. Only the island calls in here.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use cortex_core::attach::{self, Attached, Kind, Loaded};
use cortex_core::talk::chats::{Chat, Chats, Listed, Turn, MAX_BYTES};
use cortex_core::talk::{self as core, Intent, Said, TalkBy, Told};
use cortex_core::tasks::clock::At;
use tauri::AppHandle;

use crate::{explain, requests};

/// Its run, at most: it is killed beyond. Opus and Codex take longer than Haiku.
const WAIT: Duration = Duration::from_secs(120);
/// Codex's last message, at most: the answer is capped well under it.
const MAX_MESSAGE: u64 = 256 * 1024;
pub(crate) const FILE: &str = "talk-chats.json";

/// Codex answers, and a PDF was attached.
const CODEX_PDF: &str = "codex-pdf";

/// One change of the file at a time.
static CHANGING: Mutex<()> = Mutex::new(());

/// `now`, the island's: a task's "hoje" is its day. With Ferlo's AI off, a
/// line of several things is read by the rules alone, as before. `follows`,
/// the conversation has earlier turns.
#[tauri::command]
pub fn talk_read(text: String, now: At, follows: bool) -> Intent {
    let ai = core::talk_args(crate::prefs::load().talk_model.as_deref()).is_some();
    core::intent(&text, now, ai, follows)
}

/// Its minutes go on a thread of their own, never on the socket's runtime.
/// `now`, the island's, as for `talk_read`; `before`, the conversation so
/// far; `told`, how Ferlo's settings, your agents and what runs are now.
#[tauri::command]
pub async fn talk_answer(
    app: AppHandle,
    question: String,
    now: At,
    before: Vec<Turn>,
    files: Option<Vec<Attached>>,
    told: Told,
) -> Result<Said, String> {
    let files = crate::attach::clean(files.unwrap_or_default());
    tauri::async_runtime::spawn_blocking(move || {
        answer(&app, &question, now, &before, &files, told)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn answer(
    app: &AppHandle,
    question: &str,
    now: At,
    before: &[Turn],
    files: &[Attached],
    told: Told,
) -> Result<Said, String> {
    let question = question.trim();
    if question.is_empty() {
        return Err("no question".into());
    }
    let prefs = crate::prefs::load();
    // With the AI off, nothing leaves the Mac, whatever the island sent.
    let by = core::talk_args(prefs.talk_model.as_deref()).ok_or("Ferlo's AI is off")?;
    let nonce = format!("{:032x}", requests::random_u128());
    let key = format!("talk:{nonce}");
    let portuguese = crate::language::current(&prefs) == "pt";
    let told = Told {
        // Unreadable now, it still answers: without them.
        tasks: crate::tasks::view_at(now).unwrap_or_default(),
        name: prefs.you_name,
        about: prefs.you_about,
        ..told
    };
    let prompt = core::talk_prompt(question, before, &told, now, portuguese, &nonce);
    let own = files.len();
    let mut files = crate::attach::load(files, before.iter().flat_map(|turn| &turn.files))?;
    match by {
        TalkBy::Claude(args) => {
            let claude = requests::claude_path(app).ok_or(requests::MISSING_AGENT)?;
            let (output, said) =
                explain::run_with_files(app, &key, &claude, &args, &prompt, &files, WAIT)?;
            core::read_said(&output, now, question).map_err(|error| requests::or_said(error, &said))
        }
        TalkBy::Codex(model) => {
            // It has no way in for a PDF: one sent now is said, an earlier one left out.
            if files.iter().take(own).any(|f| f.kind == Kind::Pdf) {
                return Err(CODEX_PDF.into());
            }
            files.retain(|f| f.kind != Kind::Pdf);
            let codex = requests::codex_path(app).ok_or(requests::MISSING_AGENT)?;
            let prompt = prompt + &attach::told(&files, &nonce);
            let folder = explain::empty_folder()?;
            let asked = by_codex(app, &key, &codex, &folder, &model, &prompt, &files);
            let _ = std::fs::remove_dir_all(&folder);
            let (message, said) = asked?;
            core::read_codex_said(&message, now, question)
                .map_err(|error| requests::or_said(error, &said))
        }
    }
}

#[allow(clippy::too_many_arguments)]
/// Codex in `folder`, empty and yours only: the answer's shape written there
/// for it, and its last message read back from there.
fn by_codex(
    app: &AppHandle,
    key: &str,
    codex: &Path,
    folder: &Path,
    model: &str,
    prompt: &str,
    files: &[Loaded],
) -> Result<(String, String), String> {
    let schema = folder.join("schema.json");
    let out = folder.join("answer.json");
    std::fs::write(&schema, core::SCHEMA).map_err(|e| e.to_string())?;
    let text = |path: &Path| path.to_string_lossy().into_owned();
    let mut pictures = Vec::new();
    for (nth, file) in files.iter().enumerate() {
        if file.kind == Kind::Image {
            let path = folder.join(format!("{nth}-{}", attach::safe_name(&file.name)));
            std::fs::write(&path, &file.bytes).map_err(|e| e.to_string())?;
            pictures.push(text(&path));
        }
    }
    let mut args = core::codex_talk_args(model, &text(folder), &text(&schema), &text(&out));
    attach::codex_pictures(&mut args, &pictures);
    let (_, said) = requests::run_once(app, key, codex, folder, &args, prompt, WAIT)?;
    let message = crate::files::read_bounded(&out, MAX_MESSAGE)
        .ok()
        .flatten()
        .unwrap_or_default();
    Ok((message, said))
}

/// The conversations kept, the newest first.
#[tauri::command]
pub async fn talk_chats() -> Result<Vec<Listed>, String> {
    trim(crate::chats::days()).await?;
    in_file(|chats| Ok(chats.list())).await
}

/// Starred, it does not go by itself.
#[tauri::command]
pub async fn talk_chat_star(id: u64, on: bool) -> Result<Vec<Listed>, String> {
    in_file(move |chats| {
        chats.star(id, on);
        Ok(chats.list())
    })
    .await
}

/// The ones past their days go.
pub(crate) async fn trim(days: u16) -> Result<(), String> {
    in_file(move |chats| {
        chats.trim(days, crate::state::now_ms());
        Ok(())
    })
    .await
}

/// All of them deleted, whatever the file has.
pub(crate) fn forget() -> Result<(), String> {
    let _one = CHANGING.lock().expect("talk chats poisoned");
    match std::fs::remove_file(path()?) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

/// One, to open it again.
#[tauri::command]
pub async fn talk_chat(id: u64) -> Result<Option<Chat>, String> {
    in_file(move |chats| Ok(chats.get(id).cloned())).await
}

/// Kept, masked and capped by `cortex_core`, in place of the one with its id.
#[tauri::command]
pub async fn talk_chat_save(chat: Chat) -> Result<Vec<Listed>, String> {
    in_file(move |chats| {
        chats.put(&chat);
        Ok(chats.list())
    })
    .await
}

/// Taken out of the file: it comes back for its Undo through `talk_chat_save`.
#[tauri::command]
pub async fn talk_chat_delete(id: u64) -> Result<Option<Chat>, String> {
    in_file(move |chats| Ok(chats.delete(id))).await
}

async fn in_file<T: Send + 'static>(
    change: impl FnOnce(&mut Chats) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || apply(&path()?, change))
        .await
        .map_err(|e| e.to_string())?
}

fn path() -> Result<PathBuf, String> {
    Ok(crate::hooks::data_dir()?.join(FILE))
}

/// Read, changed and written back when it changed; none yet is an empty list,
/// one too big or not readable is an error, so it is not written over.
fn apply<T>(
    path: &Path,
    change: impl FnOnce(&mut Chats) -> Result<T, String>,
) -> Result<T, String> {
    let _one = CHANGING.lock().expect("talk chats poisoned");
    let mut chats = match crate::files::read_bounded(path, MAX_BYTES) {
        Ok(Some(text)) => Chats::from_json(&text)?,
        Ok(None) if std::fs::symlink_metadata(path).is_err() => Chats::default(),
        Ok(None) => return Err(format!("{FILE} is too big")),
        Err(e) => return Err(format!("cannot read {FILE}: {e}")),
    };
    let before = chats.clone();
    let out = change(&mut chats)?;
    if chats != before {
        let wrote = crate::files::write_private(path, chats.to_json().as_bytes());
        crate::chats::wrote(FILE, wrote.is_ok());
        wrote.map_err(|e| format!("cannot write {FILE}: {e}"))?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_conversation_is_kept_in_the_file_and_one_unreadable_is_left_as_it_is() {
        let dir = std::env::temp_dir().join(format!("ferlo-talk-{}", std::process::id()));
        let file = dir.join(FILE);
        let chat = Chat {
            id: 7,
            at_ms: 9,
            turns: vec![Turn {
                me: "abre o PROJ-12".into(),
                said: "Pedi ao JiraBot.".into(),
                did: vec![],
                files: vec![],
            }],
            star: false,
        };
        assert!(apply(&file, |chats| Ok(chats.list())).unwrap().is_empty());
        // Nothing changed: no file is made.
        assert!(!file.exists());
        let saved = chat.clone();
        let list = apply(&file, move |chats| {
            chats.put(&saved);
            Ok(chats.list())
        })
        .unwrap();
        assert_eq!(list[0].title, "abre o PROJ-12");
        assert_eq!(
            apply(&file, |chats| Ok(chats.get(7).cloned())).unwrap(),
            Some(chat)
        );
        assert!(apply(&file, |chats| Ok(chats.delete(7))).unwrap().is_some());
        assert!(apply(&file, |chats| Ok(chats.list())).unwrap().is_empty());

        std::fs::write(&file, "not json").unwrap();
        assert!(apply(&file, |chats| Ok(chats.list())).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "not json");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
