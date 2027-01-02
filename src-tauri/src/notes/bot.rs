//! The ObsidianBot (18/12, 20/12): one question at a time, about your
//! notes. Ferlo picks the notes worth reading (never a hidden one, never
//! one with a credential), says which it read, and hands their text to
//! Claude Code with no tools, no hooks and no MCP servers, in an empty
//! folder made for it: it can open nothing by itself. A change it proposes
//! to the note you opened is only shown; your Aceitar writes it. Its
//! conversations are kept in Ferlo's own file since 23/12 (`chats.rs`),
//! masked: what you asked and what it answered, never a note's text it read
//! nor a change it proposed; of what you allowed, what takes it back
//! (`ferlo_core::notes::undo`), for your Desfazer; another vault picked, or a
//! folder hidden, deletes them. Off in Settings, it reads nothing. Some questions Ferlo answers itself, with no AI
//! (21/12): the credentials and the empty notes; tags and moves it proposes
//! and does only on your Permitir (`organize.rs`). A question may come back
//! as one of those (22/12): Ferlo then does it as if you had asked it so.
//! Since 23/12 it is told the vault's notes, may ask to read more (given
//! masked, once per question) and proposes any change to the vault, which
//! Ferlo checks, shows and does only on your Permitir (`ops.rs`).

use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use ferlo_core::attach::Attached;
use ferlo_core::kept::{self, Kept};
use ferlo_core::notes::bot::{self as core, DiffLine, Route};
use ferlo_core::notes::markdown::Doc;
use ferlo_core::notes::ops::Op;
use ferlo_core::notes::secrets;
use ferlo_core::notes::tags::{self, Way};
use ferlo_core::notes::undo::{self, Undo};
use ferlo_core::requests::valid_model;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};

use super::{gather, hidden, ops, organize, render, Gathered, Ref, HIDDEN, SECRET};
use crate::requests;

mod allow;
mod ask;
mod sort;

use allow::*;
use ask::*;
use sort::*;

const EVENT: &str = "ferlo://obsbot";
/// One answer, at most: it is killed beyond.
const WAIT: Duration = Duration::from_secs(3 * 60);
/// Questions kept of one conversation: its last ones.
const MAX_TURNS: usize = 60;

const BUSY: &str = "busy";
const INVALID: &str = "invalid";
/// Turned off in Settings.
const OFF: &str = "off";
/// The vault, or its hidden folders, changed while it read: ask again.
const AGAIN: &str = "again";
/// Ferlo closed before it answered.
const CLOSED: &str = "closed";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Run {
    Reading,
    Done,
    Failed,
}

/// What was asked, as `ferlo_core::notes::bot::Route` read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Ask,
    Review,
    Secrets,
    Empty,
    Organize,
    Move,
}

/// The notes with a credential, critical and not: never what it is.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Counted {
    pub critical: usize,
    pub sensitive: usize,
}

/// Once you allowed: how many were written or moved, and the ones left as
/// they were (changed since, or a note of that name there).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Done {
    pub done: usize,
    pub left: Vec<Ref>,
    /// What takes it back.
    #[serde(skip)]
    pub(crate) back: Vec<Undo>,
}

/// What takes back what you allowed, and the vault it was done in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TakeBack {
    root: String,
    undos: Vec<Undo>,
}

impl TakeBack {
    fn new(root: &std::path::Path, undos: Vec<Undo>) -> Self {
        Self {
            root: root.to_string_lossy().into_owned(),
            undos,
        }
    }

    fn size(&self) -> usize {
        self.undos
            .iter()
            .fold(0, |all, undo| all.saturating_add(undo.size()))
    }

    /// The island is told how many, never the notes' texts.
    fn many<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_u64(self.undos.len() as u64)
    }
}

/// A note and the tags it proposes for it, while it is still `stamp`.
#[derive(Debug, Clone, Serialize)]
pub struct Tagged {
    #[serde(flatten)]
    pub at: Ref,
    pub tags: Vec<String>,
    #[serde(skip)]
    pub(crate) stamp: String,
}

/// "organiza minhas notas com tags": the notes without a tag it may read,
/// those left out for a credential, the way you picked and what it proposes.
#[derive(Debug, Clone, Serialize)]
pub struct Tagging {
    pub untagged: usize,
    pub out: usize,
    pub way: Option<Way>,
    /// The way the AI took from what you asked, while reading your notes:
    /// offered for your click, never started by it (more notes would go).
    pub suggest: Option<Way>,
    /// Picked by the AI, not asked by you: what you write next is not taken as the way.
    pub picked: bool,
    pub proposed: Vec<Tagged>,
    pub done: Option<Done>,
    /// The vault they are in: written in no other.
    #[serde(skip)]
    pub(crate) root: std::path::PathBuf,
}

/// "move as notas de X para Y": which, from where, to which folder (`new`:
/// made when they move).
#[derive(Debug, Clone, Serialize)]
pub struct Moves {
    pub from: String,
    pub to: String,
    pub new: bool,
    pub notes: Vec<Ref>,
    pub done: Option<Done>,
    #[serde(skip)]
    pub(crate) root: std::path::PathBuf,
}

/// The changes it proposed to the vault (23/12), each shown with its steps
/// or why it cannot be done; done only on your Permitir.
#[derive(Debug, Clone, Serialize)]
pub struct Changes {
    pub ops: Vec<Op>,
    pub done: Option<Done>,
    #[serde(skip)]
    pub(crate) root: std::path::PathBuf,
}

/// A change to the open note, as it proposed it: Aceitar writes `text`
/// over the note if it is still `stamp`.
#[derive(Debug, Clone, Serialize)]
pub struct Proposal {
    #[serde(flatten)]
    pub at: Ref,
    pub stamp: String,
    pub text: String,
    pub diff: Vec<DiffLine>,
    /// The vault it is in: written in no other.
    #[serde(skip)]
    pub(crate) root: std::path::PathBuf,
}

/// What a question kept in the file had proposed: how many notes your
/// Permitir changed, or nothing was allowed and it is to be asked again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Before {
    Done(usize),
    Dropped,
}

/// A question as the file keeps it.
#[derive(Serialize, Deserialize)]
struct Turn {
    id: u64,
    at_ms: u64,
    ask: String,
    #[serde(default)]
    files: Vec<Attached>,
    state: Run,
    answer: String,
    said: Doc,
    read: Vec<Ref>,
    used: Vec<Ref>,
    from_notes: bool,
    error: Option<String>,
    kind: Kind,
    secrets: Option<Counted>,
    before: Option<Before>,
    #[serde(default)]
    back: TakeBack,
    #[serde(default)]
    undone: Option<Done>,
}

/// A conversation as the file keeps it.
#[derive(Serialize, Deserialize)]
struct Chat {
    id: u64,
    at_ms: u64,
    star: bool,
    turns: Vec<Turn>,
}

impl Kept for Chat {
    fn at_ms(&self) -> u64 {
        self.at_ms
    }
    fn star(&self) -> bool {
        self.star
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct BotItem {
    pub id: u64,
    /// The conversation it is in, and when it was asked.
    pub conv: u64,
    pub at_ms: u64,
    pub ask: String,
    /// What was attached to it (23/12).
    pub files: Vec<Attached>,
    /// "Falar desta nota": the note it was asked about.
    pub note: Option<Ref>,
    pub state: Run,
    /// What it read, and what it left out for a credential.
    pub read: Vec<Ref>,
    pub skipped: Vec<Ref>,
    pub answer: String,
    /// The answer drawn, its [[links]] to the vault's notes.
    pub said: Doc,
    /// The notes its answer comes from, of the ones it read.
    pub used: Vec<Ref>,
    pub change: Option<Proposal>,
    /// The note you asked it to open, one of those it read (21/12).
    pub open: Option<Ref>,
    /// False when the answer came from what it knows, not your notes (22/12).
    pub from_notes: bool,
    pub error: Option<String>,
    pub kind: Kind,
    pub secrets: Option<Counted>,
    pub organize: Option<Tagging>,
    /// None for a move it could not find: it asks which.
    pub moves: Option<Moves>,
    /// What it proposes to change in the vault (23/12).
    pub changes: Option<Changes>,
    /// Its conversation is starred: it does not go by itself.
    pub star: bool,
    /// From the file, or your Aceitar: what came of what it had proposed.
    pub before: Option<Before>,
    /// What your Desfazer takes back, and what it did.
    #[serde(serialize_with = "TakeBack::many")]
    pub back: TakeBack,
    pub undone: Option<Done>,
    /// Notes being written for it: what takes them back comes with the end.
    #[serde(skip)]
    writing: bool,
}

impl BotItem {
    fn new(id: u64, conv: u64, ask: &str, kind: Kind) -> Self {
        Self {
            id,
            conv,
            at_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64),
            ask: ask.to_owned(),
            files: Vec::new(),
            note: None,
            state: Run::Done,
            read: Vec::new(),
            skipped: Vec::new(),
            answer: String::new(),
            said: Doc::default(),
            used: Vec::new(),
            change: None,
            open: None,
            from_notes: true,
            error: None,
            kind,
            secrets: None,
            organize: None,
            moves: None,
            changes: None,
            star: false,
            before: None,
            back: TakeBack::default(),
            undone: None,
            writing: false,
        }
    }

    /// As the file keeps it.
    fn turn(mut self) -> Turn {
        let proposed = self.change.is_some();
        let before = match self.done() {
            Some(Some(done)) => Some(Before::Done(done.done)),
            Some(None) => Some(Before::Dropped),
            None if proposed => Some(Before::Dropped),
            None => self.before,
        };
        let cut = self.state == Run::Reading;
        Turn {
            id: self.id,
            at_ms: self.at_ms,
            ask: self.ask,
            files: self.files,
            state: if cut { Run::Failed } else { self.state },
            answer: self.answer,
            said: self.said,
            read: self.read,
            used: self.used,
            from_notes: self.from_notes,
            error: if cut { Some(CLOSED.into()) } else { self.error },
            // What it proposed is not there to be drawn again.
            kind: if before.is_some() {
                Kind::Ask
            } else {
                self.kind
            },
            secrets: self.secrets,
            before,
            back: self.back,
            undone: self.undone,
        }
    }

    fn of(turn: Turn, conv: u64, star: bool) -> Self {
        Self {
            at_ms: turn.at_ms,
            files: turn.files,
            state: turn.state,
            answer: turn.answer,
            said: turn.said,
            read: turn.read,
            used: turn.used,
            from_notes: turn.from_notes,
            error: turn.error,
            secrets: turn.secrets,
            before: turn.before,
            back: turn.back,
            undone: turn.undone,
            star,
            ..Self::new(turn.id, conv, &turn.ask, turn.kind)
        }
    }

    /// Where what your Permitir did goes.
    fn done(&mut self) -> Option<&mut Option<Done>> {
        match (&mut self.organize, &mut self.moves, &mut self.changes) {
            (Some(tagging), _, _) => Some(&mut tagging.done),
            (_, Some(moves), _) => Some(&mut moves.done),
            (_, _, Some(changes)) => Some(&mut changes.done),
            _ => None,
        }
    }
}

#[derive(Default)]
pub struct BotState {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    items: Vec<BotItem>,
    last: u64,
    last_conv: u64,
    busy: bool,
    /// One more each time the vault changes: a change proposed for the
    /// vault before is never kept.
    vault: u64,
    /// The conversation just deleted, for its Desfazer.
    gone: Vec<BotItem>,
}

impl BotState {
    /// The conversations kept.
    pub fn load() -> Self {
        let mut inner = Inner::default();
        let kept = crate::chats::load(crate::chats::NOTES);
        let all = kept.len();
        let chats: Vec<Chat> = kept
            .into_iter()
            .filter_map(|chat| serde_json::from_value(chat).ok())
            .collect();
        if chats.len() < all {
            crate::chats::leave(crate::chats::NOTES);
        }
        inner.set(chats);
        inner.trim(crate::chats::days(), crate::state::now_ms());
        inner.last = inner.items.iter().map(|i| i.id).max().unwrap_or(0);
        inner.last_conv = inner.items.iter().map(|i| i.conv).max().unwrap_or(0);
        Self {
            inner: Mutex::new(inner),
        }
    }

    /// Every conversation deleted but the one it is answering in.
    pub(crate) fn forget(&self) {
        let mut inner = self.lock();
        inner.items.retain(|i| i.state == Run::Reading || i.writing);
        inner.gone.clear();
        for item in &mut inner.items {
            item.star = false;
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().expect("obsbot mutex poisoned")
    }
}

impl Inner {
    /// A new question's id, in `conv` when it is one of them, else in a new one.
    fn next(&mut self, conv: Option<u64>) -> (u64, u64) {
        self.last += 1;
        let conv = match conv {
            Some(conv) if self.items.iter().any(|i| i.conv == conv) => conv,
            _ => {
                self.last_conv += 1;
                self.last_conv
            }
        };
        (self.last, conv)
    }

    fn keep(&mut self, mut item: BotItem) {
        let conv = item.conv;
        item.star = self.items.iter().any(|i| i.conv == conv && i.star);
        self.items.push(item);
        if self.items.iter().filter(|i| i.conv == conv).count() > MAX_TURNS {
            if let Some(at) = self.items.iter().position(|i| i.conv == conv) {
                self.items.remove(at);
            }
        }
        self.trim(0, 0);
    }

    /// Without what takes back the changes that do not fit in
    /// [`undo::MAX_KEPT`], the newest counted first.
    fn fit(&mut self) {
        let mut left = undo::MAX_KEPT;
        for item in self.items.iter_mut().rev() {
            match left.checked_sub(item.back.size()) {
                Some(now) => left = now,
                None => item.back = TakeBack::default(),
            }
        }
    }

    /// Its conversations as the file keeps them, the last asked first.
    fn chats(&self) -> Vec<Chat> {
        let mut all: Vec<Chat> = Vec::new();
        for item in self.items.iter().rev() {
            let turn = item.clone().turn();
            match all.iter_mut().find(|chat| chat.id == item.conv) {
                Some(chat) => chat.turns.insert(0, turn),
                None => all.push(Chat {
                    id: item.conv,
                    at_ms: item.at_ms,
                    star: item.star,
                    turns: vec![turn],
                }),
            }
        }
        all
    }

    fn set(&mut self, chats: Vec<Chat>) {
        self.items = chats
            .into_iter()
            .flat_map(|chat| {
                let (id, star) = (chat.id, chat.star);
                chat.turns
                    .into_iter()
                    .map(move |turn| BotItem::of(turn, id, star))
            })
            .collect();
        self.items.sort_by_key(|item| item.id);
    }

    /// Without the conversations past their days or beyond the most kept;
    /// never the one it is answering in.
    fn trim(&mut self, days: u16, now_ms: u64) {
        struct One(u64, u64, bool);
        impl Kept for One {
            fn at_ms(&self) -> u64 {
                self.1
            }
            fn star(&self) -> bool {
                self.2
            }
        }
        let mut all: Vec<One> = Vec::new();
        for item in self.items.iter().rev() {
            if !all.iter().any(|one| one.0 == item.conv) {
                all.push(One(item.conv, item.at_ms, item.star));
            }
        }
        kept::trim(&mut all, days, now_ms);
        self.items
            .retain(|i| i.state == Run::Reading || all.iter().any(|one| one.0 == i.conv));
    }
}

/// The conversations changed: the island sees them, and the file keeps them.
pub(crate) fn emit(app: &AppHandle) {
    let items = app.state::<BotState>().lock().items.clone();
    let _ = app.emit(EVENT, items);
    let app = app.clone();
    crate::chats::save(crate::chats::NOTES, move || {
        let mut chats = app.state::<BotState>().lock().chats();
        kept::trim(&mut chats, crate::chats::days(), crate::state::now_ms());
        let values = chats.iter().filter_map(|c| serde_json::to_value(c).ok());
        values.collect::<Vec<Value>>()
    });
}

/// The ones past their days go.
pub(crate) fn trim(app: &AppHandle, days: u16, now_ms: u64) {
    app.state::<BotState>().lock().trim(days, now_ms);
    emit(app);
}

/// Another vault, or none: the conversation goes with it, so nothing read
/// in one vault reaches a question about another; an answer still being made
/// finds no place when it comes. The file is emptied too, before this returns.
pub(crate) fn vault_changed(app: &AppHandle) {
    {
        let state = app.state::<BotState>();
        let mut inner = state.lock();
        inner.vault += 1;
        inner.items.clear();
        inner.gone.clear();
    }
    crate::chats::drop_now(crate::chats::NOTES);
    emit(app);
}

#[tauri::command]
pub fn obsbot_view(app: AppHandle) -> Vec<BotItem> {
    app.state::<BotState>().lock().items.clone()
}

/// Conversation `conv` starred or not: starred, it does not go by itself.
#[tauri::command]
pub fn obsbot_star(app: AppHandle, conv: u64, on: bool) {
    for item in &mut app.state::<BotState>().lock().items {
        if item.conv == conv {
            item.star = on;
        }
    }
    emit(&app);
}

/// The last conversation deleted, back.
#[tauri::command]
pub fn obsbot_undelete(app: AppHandle) {
    {
        let state = app.state::<BotState>();
        let mut inner = state.lock();
        let gone = std::mem::take(&mut inner.gone);
        inner.items.extend(gone);
        inner.items.sort_by_key(|item| item.id);
        inner.trim(0, 0);
    }
    emit(&app);
}

/// "Apagar esta conversa", from the file too; not while it answers in it or
/// writes for it.
#[tauri::command]
pub fn obsbot_clear(app: AppHandle, conv: u64) {
    {
        let state = app.state::<BotState>();
        let mut inner = state.lock();
        let answering = |i: &BotItem| i.conv == conv && (i.state == Run::Reading || i.writing);
        if inner.items.iter().any(answering) {
            return;
        }
        let all = std::mem::take(&mut inner.items);
        let (gone, items) = all.into_iter().partition(|i| i.conv == conv);
        (inner.gone, inner.items) = (gone, items);
    }
    emit(&app);
}

/// Ask it; `note`, the note it is about ("Falar desta nota"); `conv`, the
/// conversation it goes on, none for a new one. Which one it went in.
#[tauri::command]
pub async fn obsbot_ask(
    app: AppHandle,
    text: String,
    note: Option<String>,
    model: String,
    conv: Option<u64>,
    files: Option<Vec<Attached>>,
) -> Result<u64, String> {
    let files = crate::attach::clean(files.unwrap_or_default());
    // Finding Claude Code may wait for the login shell, and the vault is read.
    tauri::async_runtime::spawn_blocking(move || {
        ask(&app, &text, note.as_deref(), &model, conv, files)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// "Por assunto", "Por tipo de nota", "Por projeto": it reads the notes
/// without a tag (never a hidden one, never one with a credential) and
/// proposes tags for them; nothing is written until your Permitir. `way`
/// empty: "Outro jeito", it asks how again.
#[tauri::command]
pub async fn obsbot_organize(
    app: AppHandle,
    id: u64,
    way: String,
    model: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || organize(&app, id, &way, &model))
        .await
        .map_err(|e| e.to_string())?
}

/// Permitir: the tags it proposed written, or the notes moved, for the ones
/// of `paths` you left marked; for its changes (23/12), `paths` are their
/// places in the list. Once.
#[tauri::command]
pub async fn obsbot_allow(app: AppHandle, id: u64, paths: Vec<String>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || allow(&app, id, &paths))
        .await
        .map_err(|e| e.to_string())?
}

/// Aceitar: the change it proposed to the open note, written over it if it
/// still is what it read. The note as it is now.
#[tauri::command]
pub async fn obsbot_accept(app: AppHandle, id: u64) -> Result<super::NoteView, String> {
    tauri::async_runtime::spawn_blocking(move || accept(&app, id))
        .await
        .map_err(|e| e.to_string())?
}

/// Desfazer: what your Permitir or Aceitar did, taken back; a note changed
/// since stays as it is.
#[tauri::command]
pub async fn obsbot_undo(app: AppHandle, id: u64) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || take_back(&app, id))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(id: u64, conv: u64, state: Run) -> BotItem {
        BotItem {
            at_ms: id,
            state,
            answer: format!("resposta {id}"),
            ..BotItem::new(id, conv, &format!("pergunta {id}"), Kind::Ask)
        }
    }

    #[test]
    fn the_conversations_come_back_from_the_file_without_a_notes_text() {
        let note = Ref::of("Infra/Runbook.md");
        let back = undo_of("o texto de antes\n");
        let mut inner = Inner::default();
        inner.keep(BotItem {
            change: Some(Proposal {
                at: note.clone(),
                stamp: String::new(),
                text: "o texto inteiro da nota".into(),
                diff: Vec::new(),
                root: std::path::PathBuf::new(),
            }),
            ..asked(1, 1, Run::Done)
        });
        inner.keep(BotItem {
            kind: Kind::Move,
            moves: Some(Moves {
                from: "a".into(),
                to: "b".into(),
                new: false,
                notes: vec![note],
                done: Some(Done {
                    done: 3,
                    ..Done::default()
                }),
                root: std::path::PathBuf::new(),
            }),
            back: back.clone(),
            ..asked(2, 2, Run::Done)
        });
        inner.keep(asked(3, 1, Run::Reading));
        inner.items.iter_mut().for_each(|i| i.star = i.conv == 1);
        let chats = inner.chats();
        assert_eq!((chats[0].id, chats[0].turns.len()), (1, 2));
        let values = chats.iter().map(|c| serde_json::to_value(c).unwrap());
        let text = kept::to_file(values.collect());
        assert!(!text.contains("texto inteiro"), "{text}");

        let mut again = Inner::default();
        let read = kept::from_file(&text).unwrap();
        again.set(
            read.into_iter()
                .map(|c| serde_json::from_value(c).unwrap())
                .collect(),
        );
        let items = &again.items;
        assert_eq!(items.iter().map(|i| i.id).collect::<Vec<_>>(), [1, 2, 3]);
        assert_eq!(items[0].before, Some(Before::Dropped));
        assert_eq!(items[1].before, Some(Before::Done(3)));
        // What takes it back is whole in the file, and the island told only how many.
        assert_eq!(items[1].back, back);
        assert_eq!(serde_json::to_value(&items[1]).unwrap()["back"], 1);
        assert!(items[0].star && !items[1].star && items[2].star);
        // Cut by Ferlo closing.
        assert_eq!(items[2].state, Run::Failed);
        assert_eq!(items[2].error.as_deref(), Some(CLOSED));
        // Kept once more, what came of it is still told.
        assert_eq!(again.chats()[1].turns[0].before, Some(Before::Done(3)));
    }

    fn undo_of(was: &str) -> TakeBack {
        let step = ferlo_core::notes::ops::Step::Trash {
            path: "Nota.md".into(),
            stamp: String::new(),
        };
        let undo = Undo::of("Nota.md", &[(&step, was.to_owned())]).unwrap();
        TakeBack::new(std::path::Path::new("/cofre"), vec![undo])
    }

    #[test]
    fn past_what_may_be_kept_the_oldest_changes_lose_their_undo_first() {
        let mut inner = Inner::default();
        let half = undo::MAX_KEPT / 2 - 1_000;
        for (id, size) in [(1, half), (2, half), (3, half), (4, 3 * half)] {
            inner.keep(BotItem {
                back: undo_of(&"x".repeat(size)),
                ..asked(id, id, Run::Done)
            });
        }
        inner.fit();
        let kept: Vec<usize> = inner.items.iter().map(|i| i.back.undos.len()).collect();
        assert_eq!(kept, [0, 1, 1, 0], "one too big takes no other's");
    }

    #[test]
    fn a_conversation_goes_whole_after_its_days_and_never_while_it_answers() {
        let mut inner = Inner::default();
        for item in [
            asked(1, 1, Run::Done),
            asked(2, 2, Run::Done),
            asked(3, 3, Run::Reading),
        ] {
            inner.keep(item);
        }
        let day = 24 * 60 * 60 * 1000;
        inner.keep(asked(9 * day, 1, Run::Done));
        inner.trim(7, 9 * day);
        let left: Vec<u64> = inner.items.iter().map(|i| i.conv).collect();
        assert_eq!(left, [1, 3, 1]);
        for id in 0..MAX_TURNS as u64 + 3 {
            inner.keep(asked(10 * day + id, 4, Run::Done));
        }
        assert_eq!(
            inner.items.iter().filter(|i| i.conv == 4).count(),
            MAX_TURNS
        );
    }
}
