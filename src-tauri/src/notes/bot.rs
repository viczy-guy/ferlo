//! The ObsidianBot (18/12, 20/12): one question at a time, about your
//! notes. Ferlo picks the notes worth reading (never a hidden one, never
//! one with a credential), says which it read, and hands their text to
//! Claude Code with no tools, no hooks and no MCP servers, in an empty
//! folder made for it: it can open nothing by itself. A change it proposes
//! to the note you opened is only shown; your Aceitar writes it through
//! `notes_save`. Its conversations are kept in Ferlo's own file since 23/12
//! (`chats.rs`), masked: what you asked and what it answered, never a note's
//! text it read nor a change it proposed; another vault picked, or a folder
//! hidden, deletes them. Off in Settings, it reads nothing. Some questions Ferlo answers itself, with no AI
//! (21/12): the credentials and the empty notes; tags and moves it proposes
//! and does only on your Permitir (`organize.rs`). A question may come back
//! as one of those (22/12): Ferlo then does it as if you had asked it so.
//! Since 23/12 it is told the vault's notes, may ask to read more (given
//! masked, once per question) and proposes any change to the vault, which
//! Ferlo checks, shows and does only on your Permitir (`ops.rs`).

use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use cortex_core::attach::Attached;
use cortex_core::kept::{self, Kept};
use cortex_core::notes::bot::{self as core, DiffLine, Route};
use cortex_core::notes::markdown::Doc;
use cortex_core::notes::ops::Op;
use cortex_core::notes::secrets;
use cortex_core::notes::tags::{self, Way};
use cortex_core::requests::valid_model;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};

use super::{gather, Ref};
use crate::requests;

const EVENT: &str = "cortex://obsbot";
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

/// What was asked, as `cortex_core::notes::bot::Route` read it.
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
#[derive(Debug, Clone, Default, Serialize)]
pub struct Done {
    pub done: usize,
    pub left: Vec<Ref>,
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
    /// From the file: what came of what it had proposed.
    pub before: Option<Before>,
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
        inner.items.retain(|i| i.state == Run::Reading);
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

/// "Apagar esta conversa", from the file too; not while it answers in it.
#[tauri::command]
pub fn obsbot_clear(app: AppHandle, conv: u64) {
    {
        let state = app.state::<BotState>();
        let mut inner = state.lock();
        let answering = |i: &BotItem| i.conv == conv && i.state == Run::Reading;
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

/// The model sent, valid; none sent: the one picked in Settings →
/// Intelligence, Sonnet unless chosen (decision 37). Refused when the bot is
/// off.
fn model_of(model: &str) -> Result<String, String> {
    if !valid_model(model) {
        return Err(INVALID.into());
    }
    let prefs = crate::prefs::load();
    if prefs.notes_bot == Some(false) {
        return Err(OFF.into());
    }
    Ok(match model {
        "" => prefs
            .bot_model
            .unwrap_or_else(|| core::DEFAULT_BOT_MODEL.to_owned()),
        model => model.to_owned(),
    })
}

fn ask(
    app: &AppHandle,
    text: &str,
    note: Option<&str>,
    model: &str,
    conv: Option<u64>,
    files: Vec<Attached>,
) -> Result<u64, String> {
    let text = core::clean_ask(text).ok_or(INVALID)?;
    let model = model_of(model)?;
    // While it waits to know how to organize, what you write is the way (22/12).
    if let Some((id, conv)) = waiting(app, conv).filter(|_| files.is_empty()) {
        if let Some(way) = core::way_answer(&text) {
            organize_with(app, id, way, &model, false)?;
            return Ok(conv);
        }
    }
    let kind = match core::route(&text) {
        // Its answer is in what was attached: Claude Code's to read.
        _ if !files.is_empty() => Kind::Ask,
        Route::Ask => Kind::Ask,
        Route::Review => Kind::Review,
        here => return answer_here(app, &text, here, conv, &model),
    };
    let claude = requests::claude_path(app).ok_or(requests::MISSING_AGENT)?;
    let state = app.state::<BotState>();
    let vault = {
        let inner = state.lock();
        if inner.busy {
            return Err(BUSY.into());
        }
        inner.vault
    };
    let gathered = gather(app, &text, note, kind == Kind::Review)?;
    // Read before the lock is held: 20 MB take a while.
    let earlier: Vec<Attached> = {
        let inner = state.lock();
        let same = inner.items.iter().filter(|i| Some(i.conv) == conv);
        same.flat_map(|i| i.files.clone()).collect()
    };
    let loaded = crate::attach::load(&files, earlier.iter())?;
    let (id, conv, turns) = {
        let mut inner = state.lock();
        if inner.busy {
            return Err(BUSY.into());
        }
        // What it read may be of a folder hidden since: nothing of it is kept.
        if inner.vault != vault {
            return Err(AGAIN.into());
        }
        inner.busy = true;
        let (id, conv) = inner.next(conv);
        let turns: Vec<(String, String)> = inner
            .items
            .iter()
            .filter(|i| i.conv == conv && i.state == Run::Done)
            .filter(|i| matches!(i.kind, Kind::Ask | Kind::Review))
            .map(|i| (i.ask.clone(), i.answer.clone()))
            .collect();
        inner.keep(BotItem {
            note: gathered.focus.as_ref().map(|(at, _, _)| at.clone()),
            state: Run::Reading,
            read: gathered.notes.iter().map(|(at, _)| at.clone()).collect(),
            skipped: gathered.skipped.clone(),
            files,
            ..BotItem::new(id, conv, &text, kind)
        });
        (id, conv, turns)
    };
    emit(app);
    let app = app.clone();
    let review = kind == Kind::Review;
    std::thread::spawn(move || {
        let answered = answer(
            &app, &claude, &text, &gathered, &turns, &model, review, vault, &loaded,
        );
        // The operation it picked (22/12), found as if asked in those words.
        let mut found = BotItem::new(id, conv, &text, kind);
        let picked = match &answered {
            Ok(Answered { act: Some(act), .. }) if kind == Kind::Ask => {
                Some(here(&app, act.clone(), &mut found))
            }
            _ => None,
        };
        {
            let state = app.state::<BotState>();
            let mut inner = state.lock();
            inner.busy = false;
            let same_vault = inner.vault == vault;
            if let Some(item) = inner.items.iter_mut().find(|i| i.id == id) {
                match answered {
                    Ok(answered) => {
                        item.state = Run::Done;
                        item.answer = answered.answer;
                        item.said = answered.said;
                        item.used = answered.used;
                        item.change = answered.change.filter(|_| same_vault);
                        item.open = answered.open.filter(|_| same_vault);
                        item.from_notes = answered.from_notes;
                        item.read.extend(answered.more);
                        item.changes = answered.changes.filter(|_| same_vault);
                        match picked {
                            Some(Ok(way)) if same_vault => {
                                item.kind = found.kind;
                                item.secrets = found.secrets;
                                item.organize = found.organize;
                                item.moves = found.moves;
                                (item.change, item.open) = (None, None);
                                item.changes = None;
                                if let Some(tagging) = item.organize.as_mut() {
                                    tagging.suggest = way;
                                    tagging.picked = true;
                                }
                            }
                            Some(Err(error)) => {
                                item.state = Run::Failed;
                                item.error = Some(error);
                            }
                            _ => {}
                        }
                    }
                    Err(error) => {
                        item.state = Run::Failed;
                        item.error = Some(error);
                    }
                }
            }
        }
        emit(&app);
    });
    Ok(conv)
}

/// The organize that ends conversation `conv`, while it waits to know how:
/// nothing proposed yet (or after "Outro jeito", or a failure), nothing written.
fn waiting(app: &AppHandle, conv: Option<u64>) -> Option<(u64, u64)> {
    let conv = conv?;
    let state = app.state::<BotState>();
    let inner = state.lock();
    let last = inner.items.iter().rev().find(|i| i.conv == conv)?;
    let tagging = last.organize.as_ref()?;
    let waits = last.state != Run::Reading
        && !tagging.picked
        && tagging.done.is_none()
        && tagging.untagged > 0
        && tagging.proposed.is_empty();
    waits.then_some((last.id, conv))
}

/// What Ferlo answers with no AI (21/12): the credentials counted, the
/// empty notes (in Saúde), the notes without a tag found, a move found; the
/// tags proposed at once when you said how (22/12). Which conversation it
/// went in.
fn answer_here(
    app: &AppHandle,
    text: &str,
    route: Route,
    conv: Option<u64>,
    model: &str,
) -> Result<u64, String> {
    let state = app.state::<BotState>();
    let vault = state.lock().vault;
    let mut item = BotItem::new(0, 0, text, Kind::Empty);
    let way = here(app, route, &mut item)?;
    let (id, conv) = {
        let mut inner = state.lock();
        // Found in a vault, or with hidden folders, that are no more.
        if inner.vault != vault {
            return Err(AGAIN.into());
        }
        // Proposing at once: reading from here, never shown done before it starts.
        if way.is_some() {
            if inner.busy {
                return Err(BUSY.into());
            }
            item.state = Run::Reading;
            inner.busy = true;
        }
        let (id, conv) = inner.next(conv);
        (item.id, item.conv) = (id, conv);
        inner.keep(item);
        (id, conv)
    };
    emit(app);
    if let Some(way) = way {
        propose_now(app, id, way, model);
    }
    Ok(conv)
}

/// What Ferlo finds for `route`, with no AI, set on `item`; the way to
/// propose tags in at once, when you said how.
fn here(app: &AppHandle, route: Route, item: &mut BotItem) -> Result<Option<Way>, String> {
    match route {
        Route::Secrets => {
            let (critical, sensitive) = super::organize::credentials(app)?;
            item.kind = Kind::Secrets;
            item.secrets = Some(Counted {
                critical,
                sensitive,
            });
        }
        Route::Organize(way) => {
            let found = super::organize::untagged(app)?;
            item.kind = Kind::Organize;
            item.organize = Some(Tagging {
                untagged: found.total,
                out: found.out,
                way: None,
                suggest: None,
                picked: false,
                proposed: Vec::new(),
                done: None,
                root: found.root,
            });
            return Ok(way.filter(|_| found.total > 0));
        }
        Route::Move(asked) => {
            item.kind = Kind::Move;
            if let Some(asked) = asked {
                item.moves = super::organize::find_move(app, &asked)?;
            }
        }
        Route::Empty => item.kind = Kind::Empty,
        Route::Review => item.kind = Kind::Review,
        Route::Ask => {}
    }
    Ok(None)
}

/// The tags proposed in your way, now, for an item kept reading with the bot
/// taken; what keeps them from it shows on the item.
fn propose_now(app: &AppHandle, id: u64, way: Way, model: &str) {
    let Err(error) = organize_with(app, id, way, model, true) else {
        return;
    };
    {
        let state = app.state::<BotState>();
        let mut inner = state.lock();
        inner.busy = false;
        if let Some(item) = inner.items.iter_mut().find(|i| i.id == id) {
            item.state = Run::Failed;
            item.error = Some(error);
        }
    }
    emit(app);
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

fn organize(app: &AppHandle, id: u64, way: &str, model: &str) -> Result<(), String> {
    if way.is_empty() {
        return ask_how(app, id);
    }
    // The way the AI read in what you asked, on your click.
    let way = if way == "suggest" {
        let state = app.state::<BotState>();
        let inner = state.lock();
        inner
            .items
            .iter()
            .find(|i| i.id == id)
            .and_then(|i| i.organize.as_ref()?.suggest.clone())
            .ok_or(INVALID)?
    } else {
        Way::parse(way).ok_or(INVALID)?
    };
    let model = model_of(model)?;
    organize_with(app, id, way, &model, false)
}

/// "Outro jeito": what it proposed goes, and what you write next is the way.
fn ask_how(app: &AppHandle, id: u64) -> Result<(), String> {
    {
        let state = app.state::<BotState>();
        let mut inner = state.lock();
        let item = inner
            .items
            .iter_mut()
            .find(|i| i.id == id && i.state != Run::Reading)
            .ok_or(INVALID)?;
        let tagging = item
            .organize
            .as_mut()
            .filter(|t| t.done.is_none())
            .ok_or(INVALID)?;
        tagging.way = None;
        tagging.picked = false;
        tagging.proposed.clear();
        item.state = Run::Done;
        item.error = None;
    }
    emit(app);
    Ok(())
}

/// The tags proposed for item `id` in `way`, by `model` (already checked).
/// `claimed`: the item was kept reading with the bot taken for it.
fn organize_with(
    app: &AppHandle,
    id: u64,
    way: Way,
    model: &str,
    claimed: bool,
) -> Result<(), String> {
    let model = model.to_owned();
    let claude = requests::claude_path(app).ok_or(requests::MISSING_AGENT)?;
    let state = app.state::<BotState>();
    let vault = state.lock().vault;
    let found = super::organize::untagged(app)?;
    {
        let mut inner = state.lock();
        if inner.busy && !claimed {
            return Err(BUSY.into());
        }
        if inner.vault != vault {
            return Err(AGAIN.into());
        }
        let item = inner
            .items
            .iter_mut()
            .find(|i| i.id == id && (claimed || i.state != Run::Reading))
            .ok_or(INVALID)?;
        let tagging = item
            .organize
            .as_mut()
            .filter(|t| t.done.is_none())
            .ok_or(INVALID)?;
        tagging.suggest = None;
        tagging.untagged = found.total;
        tagging.out = found.out;
        tagging.way = Some(way.clone());
        tagging.proposed.clear();
        tagging.root = found.root.clone();
        item.state = Run::Reading;
        item.error = None;
        inner.busy = true;
    }
    emit(app);
    let app = app.clone();
    std::thread::spawn(move || {
        let proposed = propose(&app, &claude, &way, &found.notes, &model, vault);
        {
            let state = app.state::<BotState>();
            let mut inner = state.lock();
            inner.busy = false;
            let same_vault = inner.vault == vault;
            if let Some(item) = inner.items.iter_mut().find(|i| i.id == id) {
                match proposed {
                    Ok(proposed) => {
                        item.state = Run::Done;
                        if let Some(tagging) = item.organize.as_mut().filter(|_| same_vault) {
                            tagging.proposed = proposed;
                        }
                    }
                    Err(error) => {
                        item.state = Run::Failed;
                        item.error = Some(error);
                    }
                }
            }
        }
        emit(&app);
    });
    Ok(())
}

/// The tags Claude Code proposes for `notes` (with what each was when read).
fn propose(
    app: &AppHandle,
    claude: &std::path::Path,
    way: &Way,
    notes: &[(Ref, String, String)],
    model: &str,
    vault: u64,
) -> Result<Vec<Tagged>, String> {
    if notes.is_empty() {
        return Ok(Vec::new());
    }
    // Once more where it leaves, as for a question.
    if notes
        .iter()
        .any(|(at, text, _)| secrets::in_note(&at.path, text).is_some())
    {
        return Err(super::SECRET.into());
    }
    let hidden = super::hidden()?;
    if notes
        .iter()
        .any(|(at, _, _)| cortex_core::notes::in_hidden(&at.path, &hidden))
    {
        return Err(super::HIDDEN.into());
    }
    if app.state::<BotState>().lock().vault != vault {
        return Err(AGAIN.into());
    }
    let portuguese = crate::language::current(&crate::prefs::load()) == "pt";
    let nonce = format!("{:032x}", requests::random_u128());
    let given: Vec<core::Given> = notes
        .iter()
        .map(|(at, text, _)| core::Given {
            title: &at.title,
            folder: &at.folder,
            text,
        })
        .collect();
    let prompt = tags::tags_prompt(way, &given, portuguese, &nonce);
    let (output, said) = crate::explain::run_in_empty_folder(
        app,
        &format!("obsbot:{nonce}"),
        claude,
        &tags::tags_args(model),
        &prompt,
        WAIT,
    )?;
    let read =
        tags::read_tags(&output, notes.len()).map_err(|error| requests::or_said(error, &said))?;
    Ok(read
        .into_iter()
        .map(|(at, tags)| Tagged {
            at: notes[at].0.clone(),
            tags,
            stamp: notes[at].2.clone(),
        })
        .collect())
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

enum Work {
    Tags(std::path::PathBuf, Vec<Tagged>),
    Move(std::path::PathBuf, Vec<Ref>, String),
    Ops(std::path::PathBuf, Vec<Op>),
}

fn allow(app: &AppHandle, id: u64, paths: &[String]) -> Result<(), String> {
    let state = app.state::<BotState>();
    let picked = |path: &str| paths.iter().any(|p| p == path);
    // Taken here, so a second click writes nothing.
    let work = {
        let mut inner = state.lock();
        let item = inner
            .items
            .iter_mut()
            .find(|i| i.id == id && i.state == Run::Done)
            .ok_or(INVALID)?;
        let work = match (&item.organize, &item.moves, &item.changes) {
            (Some(tagging), _, _) if !tagging.proposed.is_empty() => Work::Tags(
                tagging.root.clone(),
                tagging
                    .proposed
                    .iter()
                    .filter(|one| picked(&one.at.path))
                    .cloned()
                    .collect(),
            ),
            (_, Some(moves), _) => Work::Move(
                moves.root.clone(),
                moves
                    .notes
                    .iter()
                    .filter(|one| picked(&one.path))
                    .cloned()
                    .collect(),
                moves.to.clone(),
            ),
            (_, _, Some(changes)) => Work::Ops(
                changes.root.clone(),
                changes
                    .ops
                    .iter()
                    .enumerate()
                    .filter(|(at, op)| op.refused.is_none() && picked(&at.to_string()))
                    .map(|(_, op)| op.clone())
                    .collect(),
            ),
            _ => return Err(INVALID.into()),
        };
        match item.done() {
            Some(slot) if slot.is_none() => *slot = Some(Done::default()),
            _ => return Err(INVALID.into()),
        }
        work
    };
    let done = match &work {
        Work::Tags(root, tagged) => super::organize::write_tags(app, root, tagged),
        Work::Move(root, notes, to) => super::organize::move_notes(app, root, notes, to),
        Work::Ops(root, ops) => super::ops::apply(app, root, ops),
    };
    {
        let mut inner = state.lock();
        if let Some(slot) = inner
            .items
            .iter_mut()
            .find(|i| i.id == id)
            .and_then(BotItem::done)
        {
            // Not done at all: Permitir can be clicked again.
            *slot = done.as_ref().ok().cloned();
        }
    }
    emit(app);
    done.map(|_| ())
}

/// What it answered, drawn, with its links to the vault's notes.
struct Answered {
    answer: String,
    said: Doc,
    /// The notes it answered from, of those it read.
    used: Vec<Ref>,
    change: Option<Proposal>,
    open: Option<Ref>,
    from_notes: bool,
    /// The operation it picked.
    act: Option<Route>,
    /// The notes it asked to read and was given, masked (23/12).
    more: Vec<Ref>,
    changes: Option<Changes>,
}

#[allow(clippy::too_many_arguments)]
fn answer(
    app: &AppHandle,
    claude: &std::path::Path,
    ask: &str,
    gathered: &super::Gathered,
    turns: &[(String, String)],
    model: &str,
    review: bool,
    vault: u64,
    files: &[cortex_core::attach::Loaded],
) -> Result<Answered, String> {
    // Once more where it leaves: a credential in a note's text or name never
    // goes, nor a note of a folder hidden meanwhile.
    if gathered
        .notes
        .iter()
        .any(|(at, text)| secrets::in_note(&at.path, text).is_some())
    {
        return Err(super::SECRET.into());
    }
    let portuguese = crate::language::current(&crate::prefs::load()) == "pt";
    // What it is given: where, what it is, and what goes (masked, for a
    // note it asked to read); the ones it asked for first.
    let mut notes: Vec<(Ref, String, String)> = gathered
        .notes
        .iter()
        .map(|(at, text)| (at.clone(), text.clone(), text.clone()))
        .collect();
    let mut more: Vec<Ref> = Vec::new();
    let mut asking = true;
    let focus = gathered.focus.as_ref();
    let read = loop {
        let hidden = super::hidden()?;
        if notes
            .iter()
            .any(|(at, _, _)| cortex_core::notes::in_hidden(&at.path, &hidden))
        {
            return Err(super::HIDDEN.into());
        }
        // A folder hidden since it began (the conversations go first, then
        // the list): neither what it read nor the turns before go.
        if app.state::<BotState>().lock().vault != vault {
            return Err(AGAIN.into());
        }
        let nonce = format!("{:032x}", requests::random_u128());
        let given: Vec<core::Given> = notes
            .iter()
            .map(|(at, _, sent)| core::Given {
                title: &at.title,
                folder: &at.folder,
                text: sent,
            })
            .collect();
        let prompt = core::bot_prompt(
            ask,
            &given,
            focus.is_some(),
            review,
            turns,
            portuguese,
            &gathered.index,
            asking,
            &nonce,
        );
        let (output, said) = crate::explain::run_with_files(
            app,
            &format!("obsbot:{nonce}"),
            claude,
            &core::bot_args(model),
            &prompt,
            files,
            WAIT,
        )?;
        // The open note is the first: its whole new text only when all of it went.
        let whole = core::whole(&given).first() == Some(&true);
        let open_text = focus.filter(|_| whole).map(|(_, text, _)| text.as_str());
        let read = core::read_answer(&output, open_text)
            .map_err(|error| requests::or_said(error, &said))?;
        if !asking || read.read.is_empty() {
            break read;
        }
        // Once: what it asks to read (none it may: it is told so), then it answers.
        asking = false;
        let have: Vec<&str> = notes.iter().map(|(at, _, _)| at.path.as_str()).collect();
        let found = super::ops::more(app, &read.read, &have)?;
        more = found.iter().map(|m| m.at.clone()).collect();
        let found = found
            .into_iter()
            .map(|m| (m.at, m.text, m.masked))
            .collect();
        notes = core::with_more(std::mem::take(&mut notes), found, focus.is_some());
    };
    // Only notes it read: never another by a name it made up.
    let given = |title: &str| {
        // Two notes of that name: neither, rather than the wrong one.
        let mut found = notes
            .iter()
            .filter(|(at, _, _)| at.title.eq_ignore_ascii_case(title));
        let (at, _, _) = found.next()?;
        found.next().is_none().then(|| at.clone())
    };
    // With no note given, nothing came from them, whatever it says; nor
    // without one note it names that it was given.
    let used: Vec<_> = read
        .used
        .iter()
        .filter(|_| read.from_notes && !notes.is_empty())
        .filter_map(|title| given(title))
        .collect();
    let from_notes = !used.is_empty();
    let open = read.open.as_deref().and_then(given);
    let change = read.change.and_then(|text| {
        let (at, was, stamp) = focus?;
        Some(Proposal {
            at: at.clone(),
            stamp: stamp.clone(),
            diff: core::diff(was, &text),
            text,
        })
    });
    // Its changes, when it picked no operation of Ferlo's and it is no review.
    let changes = if read.ops.is_empty() || read.act.is_some() || review {
        None
    } else {
        let sent: Vec<core::Given> = notes
            .iter()
            .map(|(at, _, sent)| core::Given {
                title: &at.title,
                folder: &at.folder,
                text: sent,
            })
            .collect();
        let seen: Vec<super::ops::Seen> = notes
            .iter()
            .zip(core::whole(&sent))
            .map(|((at, text, _), whole)| (at.path.clone(), text.clone(), whole))
            .collect();
        let (root, ops) = super::ops::plan(app, &read.ops, &seen)?;
        Some(Changes {
            ops,
            done: None,
            root,
        })
    };
    // Masked whole: drawn, a credential's name and its value are apart, and
    // the file could not tell the value (`kept`).
    let answer = secrets::mask(&read.answer);
    Ok(Answered {
        said: super::render(app, &answer),
        answer,
        used,
        change,
        open,
        from_notes,
        act: read.act,
        more,
        changes,
    })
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
        let mut inner = Inner::default();
        inner.keep(BotItem {
            change: Some(Proposal {
                at: note.clone(),
                stamp: String::new(),
                text: "o texto inteiro da nota".into(),
                diff: Vec::new(),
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
                    left: Vec::new(),
                }),
                root: std::path::PathBuf::new(),
            }),
            ..asked(2, 2, Run::Done)
        });
        inner.keep(asked(3, 1, Run::Reading));
        inner.items.iter_mut().for_each(|i| i.star = i.conv == 1);
        let chats = inner.chats();
        assert_eq!((chats[0].id, chats[0].turns.len()), (1, 2));
        let values = chats.iter().map(|c| serde_json::to_value(c).unwrap());
        let text = kept::to_file(values.collect());
        assert!(!text.contains("texto inteiro"), "{text}");

        let mut back = Inner::default();
        let read = kept::from_file(&text).unwrap();
        back.set(
            read.into_iter()
                .map(|c| serde_json::from_value(c).unwrap())
                .collect(),
        );
        let items = &back.items;
        assert_eq!(items.iter().map(|i| i.id).collect::<Vec<_>>(), [1, 2, 3]);
        assert_eq!(items[0].before, Some(Before::Dropped));
        assert_eq!(items[1].before, Some(Before::Done(3)));
        assert!(items[0].star && !items[1].star && items[2].star);
        // Cut by Ferlo closing.
        assert_eq!(items[2].state, Run::Failed);
        assert_eq!(items[2].error.as_deref(), Some(CLOSED));
        // Kept once more, what came of it is still told.
        assert_eq!(back.chats()[1].turns[0].before, Some(Before::Done(3)));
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
