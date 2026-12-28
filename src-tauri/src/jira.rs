//! The Jira bot (#309): Ferlo starts Claude Code for one question, with the
//! Atlassian connector of your Claude account, follows what it reads and
//! answers it when it asks to change something: no, until you allow it on
//! its card. What it may do is ferlo-core's (`jira.rs`). The credentials
//! Ferlo saw in what it read live in memory only (21/12, the alerts: where
//! and what kind, never the value). Of your Jira two things are written to
//! disk: the cards and pages you starred, their address, key and title, in
//! the preferences; and, since 23/12, the conversations, in Ferlo's own file
//! (`chats.rs`), masked: what you asked, what it answered and which changes
//! were made, never the text of one. Only the island calls in here
//! (`capabilities/default.json`). Opening its page starts Claude Code ahead
//! for the next question (22/12): one at most, gone unused after
//! [`WARM_WAIT`], and with Ferlo.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use ferlo_core::attach::Attached;
use ferlo_core::diff::DiffLine;
use ferlo_core::jira::alerts::{self, Alert};
use ferlo_core::jira::doc::{self, Doc};
use ferlo_core::jira::favs::{self, Fav};
use ferlo_core::jira::past::{self, Past};
use ferlo_core::jira::{self as core, Change, Item, Run, State, MAX_ITEMS};
use ferlo_core::kept;
use ferlo_core::requests::{valid_model, CARD_WAIT_MS};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::requests::{self, join_within, skip_line, tail};

mod run;

use run::*;

const EVENT: &str = "ferlo://jira";
/// The cards and pages beside it (20/12).
const DOCS_EVENT: &str = "ferlo://jira-docs";
/// The credentials it saw (21/12): the whole list, each time it changes.
const ALERTS_EVENT: &str = "ferlo://jira-alerts";
/// Cards and pages kept for the panel, the oldest forgotten first.
const MAX_DOCS: usize = 8;
/// The model when none is picked: it reads and answers in a few seconds.
pub(crate) const MODEL: &str = "sonnet";
/// Reading for one question, and making what you allowed, at most.
const READ_WAIT: Duration = Duration::from_secs(5 * 60);
const CHANGE_WAIT: Duration = Duration::from_secs(2 * 60);
/// Done, it ends by itself within this; killed beyond.
const END_WAIT: Duration = Duration::from_secs(5);
/// A longer line is not one this reads (a page too long to be handed on).
const MAX_LINE: u64 = 8 << 20;
/// Started ahead, it waits this long for a question.
const WARM_WAIT: Duration = Duration::from_secs(10 * 60);

/// Why a question did not start, for the island to word: a code.
const BUSY: &str = "busy";
const INVALID: &str = "invalid";
/// Nobody answered its card in time.
const LATE: &str = "late";
/// A card or page with a credential you did not change yet: not edited here.
const SECRET: &str = "secret";
/// No room for one more favorite.
const FULL: &str = "full";

#[derive(Default)]
pub struct JiraState {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    items: Vec<Item>,
    /// The sites your account opened, for their links.
    sites: BTreeSet<String>,
    /// The same by their id, as an answer listed them (22/12): a new
    /// question reads on them without looking them up. In memory only.
    clouds: BTreeMap<String, String>,
    /// Claude Code started ahead for the next question (22/12).
    warm: Option<Warm>,
    last: u64,
    live: Option<Live>,
    /// The panel's run (20/12): reading one card or page, or sending what you allowed there.
    doc: Option<Live>,
    /// What the panel's last run did.
    work: Option<Work>,
    /// Cards and pages read whole for the panel: in memory only.
    docs: Vec<Doc>,
    /// The change the panel showed, waiting for your Permitir: its ticket, once.
    pending: Option<(String, Change)>,
    /// The conversations "+" put away (21/12), kept in the file (23/12).
    past: Vec<Past>,
    /// When the conversation's last question ended, and whether it is starred.
    ended_ms: u64,
    star: bool,
    /// The one just deleted, for its Desfazer.
    gone: Option<Past>,
    /// What the file was last written for: see [`Inner::due_save`].
    saved: Option<Mark>,
    /// The credentials seen in what was read (21/12): in memory only.
    alerts: Vec<Alert>,
}

/// What the file depends on: the question at work and where it is, how many
/// ended on screen and when, and every conversation with its star.
type Mark = (Option<(u64, State)>, usize, u64, Vec<(u64, bool)>);

/// What the panel's run is doing, or did, for the island to word.
#[derive(Clone, Serialize)]
pub struct Work {
    /// The card or page.
    doc: String,
    /// It sends a change; else it reads.
    send: bool,
    state: State,
    made: Option<bool>,
    error: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct DocsView {
    docs: Vec<Doc>,
    work: Option<Work>,
}

/// A change ready to go, as the panel shows it before your Permitir.
#[derive(Serialize)]
pub struct Prepared {
    ticket: String,
    title: Option<String>,
    diff: Vec<DiffLine>,
    /// Its text as it would be, drawn as the panel draws one read.
    blocks: Vec<doc::Block>,
}

/// Claude Code waiting for a question, started with `jira_args(model, portuguese)`.
struct Warm {
    child: Child,
    folder: PathBuf,
    /// Its name among the processes Ferlo ends when it quits.
    key: String,
    model: String,
    portuguese: bool,
    at: Instant,
    /// Gone with it, used, replaced or ended: its timer stops then.
    _timer: Sender<()>,
}

impl Warm {
    fn fits(&mut self, model: &str, portuguese: bool) -> bool {
        self.model == model
            && self.portuguese == portuguese
            && self.at.elapsed() < WARM_WAIT
            && matches!(self.child.try_wait(), Ok(None))
    }
}

struct Live {
    run: Run,
    /// What goes to its standard input; gone, it ends.
    input: Sender<String>,
    /// Since when it is where it is.
    at: (State, Instant),
}

impl JiraState {
    /// The conversations kept, put away: none is on screen when Ferlo opens.
    pub fn load() -> Self {
        let (mut past, whole) = past::from_values(crate::chats::load(crate::chats::JIRA));
        if !whole {
            crate::chats::leave(crate::chats::JIRA);
        }
        kept::trim(&mut past, crate::chats::days(), crate::state::now_ms());
        let items = past.iter().flat_map(|one| &one.items);
        let inner = Inner {
            // Their ids stay theirs.
            last: items.map(|item| item.id).max().unwrap_or(0),
            sites: past::sites(&past),
            past,
            ..Inner::default()
        };
        Self {
            inner: Mutex::new(inner),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().expect("jira mutex poisoned")
    }

    /// Every conversation deleted; a question at work ends in a new one.
    pub(crate) fn forget(&self) {
        let mut inner = self.lock();
        inner.past.clear();
        inner.items.clear();
        inner.star = false;
        inner.gone = None;
    }
}

/// The ones past their days go.
pub(crate) fn trim(app: &AppHandle, days: u16, now_ms: u64) {
    kept::trim(&mut app.state::<JiraState>().lock().past, days, now_ms);
    emit(app);
}

/// A restart would cut a change, or drop the card that asks for it.
pub(crate) fn at_work(app: &AppHandle) -> bool {
    app.state::<JiraState>().lock().at_work()
}

impl Inner {
    /// The conversation on screen put away.
    fn put_away(&mut self) {
        let items = std::mem::take(&mut self.items);
        let star = std::mem::take(&mut self.star);
        past::put_away(&mut self.past, items, self.ended_ms, star);
    }

    /// The conversation on screen, by its first question: the one at work when it is the first.
    fn on_screen(&self) -> Option<u64> {
        let live = self.live.as_ref().map(|l| l.run.item.id);
        self.items.first().map(|item| item.id).or(live)
    }

    /// Every conversation, the one on screen first, with its question at work.
    fn all(&self) -> Vec<Past> {
        let mut all = self.past.clone();
        let mut items = self.items.clone();
        items.extend(self.live.iter().map(|l| l.run.item.clone()));
        let at_ms = match self.live {
            Some(_) => crate::state::now_ms(),
            None => self.ended_ms,
        };
        past::put_away(&mut all, items, at_ms, self.star);
        all
    }

    /// Whether what the file keeps changed since this last said so: a
    /// question began, waits for you, is being made or ended, or a
    /// conversation came, went or got its star. Not at each step it reads.
    fn due_save(&mut self) -> bool {
        let live = self
            .live
            .as_ref()
            .map(|l| (l.run.item.id, l.run.item.state));
        let mut chats: Vec<(u64, bool)> = self.past.iter().map(|p| (p.id, p.star)).collect();
        chats.extend(self.on_screen().map(|id| (id, self.star)));
        let mark = (live, self.items.len(), self.ended_ms, chats);
        let changed = self.saved.as_ref() != Some(&mark);
        self.saved = Some(mark);
        changed
    }

    /// Its card waits for you, or what you allowed is being made.
    fn at_work(&self) -> bool {
        self.live
            .as_ref()
            .is_some_and(|l| matches!(l.run.item.state, State::Asking | State::Changing))
            || self
                .doc
                .as_ref()
                .is_some_and(|l| l.run.item.state == State::Changing)
    }

    /// The cards and pages, each credential masked, changed or not: its
    /// value never leaves here.
    fn docs_view(&self) -> DocsView {
        DocsView {
            docs: self.docs.iter().map(alerts::masked).collect(),
            work: self.work.clone(),
        }
    }

    /// Your sites, for their links: the ones the conversation opened, and
    /// those of your favorites, so one still opens after a restart.
    fn sites_with(&self, favs: &[Fav]) -> BTreeSet<String> {
        let mut sites = self.sites();
        sites.extend(favs::sites_of(favs));
        sites
    }

    /// Whether the card or page `id` has a credential you did not change yet.
    fn secret(&self, id: &str) -> bool {
        self.docs
            .iter()
            .any(|d| d.id == id && alerts::is_open(&self.alerts, &d.url))
    }

    /// Your sites, for their links: the ones the conversation opened.
    fn sites(&self) -> BTreeSet<String> {
        let live = self.live.iter().flat_map(|l| l.run.sites().iter());
        self.sites.iter().chain(live).cloned().collect()
    }

    fn view(&self) -> Vec<Item> {
        let live = self.live.iter().map(|l| &l.run.item);
        self.items
            .iter()
            .chain(live)
            .cloned()
            .map(|mut item| {
                item.changes = item
                    .changes
                    .into_iter()
                    .map(alerts::masked_change)
                    .collect();
                item
            })
            .collect()
    }

    /// The one asked about, while it runs: the conversation's or the panel's.
    fn live(&mut self, id: u64) -> Option<&mut Live> {
        if self.live.as_ref().is_some_and(|l| l.run.item.id == id) {
            return self.live.as_mut();
        }
        self.doc.as_mut().filter(|l| l.run.item.id == id)
    }

    /// One that ended leaves its place to the next question; what the runs
    /// saw is checked into the alerts. True when they changed.
    fn settle(&mut self) -> bool {
        let found = [self.doc.as_mut(), self.live.as_mut()]
            .into_iter()
            .flatten()
            .flat_map(|l| l.run.new_alerts())
            .collect();
        let alerted = alerts::merge(&mut self.alerts, found);
        if let Some(live) = self.doc.as_mut() {
            for doc in live.run.new_docs() {
                self.docs.retain(|d| d.id != doc.id);
                self.docs.push(doc);
            }
            let over = self.docs.len().saturating_sub(MAX_DOCS);
            self.docs.drain(..over);
            let item = &live.run.item;
            if let Some(work) = self.work.as_mut() {
                work.state = item.state;
                work.made = item.changes.first().and_then(|c| c.made);
                work.error.clone_from(&item.error);
            }
            if !item.is_open() {
                self.doc = None;
            }
        }
        if self.live.as_ref().is_none_or(|l| l.run.item.is_open()) {
            return alerted;
        }
        if let Some(live) = self.live.take() {
            self.ended_ms = crate::state::now_ms();
            self.sites.extend(live.run.sites().iter().cloned());
            let found = live
                .run
                .clouds()
                .map(|(id, host)| (id.clone(), host.clone()));
            self.clouds.extend(found);
            self.items.push(live.run.item);
            let over = self.items.len().saturating_sub(MAX_ITEMS);
            self.items.drain(..over);
        }
        alerted
    }
}

pub(crate) fn emit(app: &AppHandle) {
    let (view, changed) = {
        let state = app.state::<JiraState>();
        let mut inner = state.lock();
        (inner.view(), inner.due_save())
    };
    let _ = app.emit(EVENT, view);
    if changed {
        let app = app.clone();
        crate::chats::save(crate::chats::JIRA, move || {
            let mut all = app.state::<JiraState>().lock().all();
            kept::trim(&mut all, crate::chats::days(), crate::state::now_ms());
            past::to_values(all)
        });
    }
}

fn emit_docs(app: &AppHandle) {
    let view = app.state::<JiraState>().lock().docs_view();
    let _ = app.emit(DOCS_EVENT, view);
}

/// The alerts changed: the list, and the cards and pages masked or not by them.
fn emit_alerts(app: &AppHandle) {
    let all = app.state::<JiraState>().lock().alerts.clone();
    let _ = app.emit(ALERTS_EVENT, all);
    emit_docs(app);
}

#[tauri::command]
pub fn jira_view(app: AppHandle) -> Vec<Item> {
    app.state::<JiraState>().lock().view()
}

/// The question asked, and its conversation: the id of its first question.
#[derive(Serialize)]
pub struct Asked {
    id: u64,
    conv: u64,
}

/// Ask it: one question at a time. `today`, where you are, as YYYY-MM-DD;
/// `instead_of`, the question you rewrote; `on`, the talk line's (23/12):
/// see [`only_on`].
#[tauri::command]
pub async fn jira_ask(
    app: AppHandle,
    text: String,
    model: String,
    today: String,
    instead_of: Option<u64>,
    on: Option<u64>,
    files: Option<Vec<Attached>>,
) -> Result<Asked, String> {
    let files = crate::attach::clean(files.unwrap_or_default());
    // Finding Claude Code may wait for the login shell: never on the
    // runtime that serves the agents' socket.
    tauri::async_runtime::spawn_blocking(move || {
        ask(&app, &text, &model, &today, instead_of, on, files)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Its page opened (22/12): Claude Code started ahead with `model`, so the
/// next question does not wait for it to start and reach the connector.
/// One at most; another model or language takes its place.
#[tauri::command]
pub async fn jira_warm(app: AppHandle, model: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || warm(&app, &model))
        .await
        .map_err(|e| e.to_string())?
}

/// Its card answered: `texts`, the comments you edited, one per change.
#[tauri::command]
pub fn jira_answer(
    app: AppHandle,
    id: u64,
    allow: bool,
    texts: Vec<Option<String>>,
) -> Result<(), String> {
    // Never made under a restart that would cut it.
    if allow && app.state::<crate::updates::UpdateState>().installing() {
        return Err(INVALID.into());
    }
    let mut went = false;
    change(&app, id, |live| {
        if !allow {
            live.run.refuse();
            went = true;
        } else if let Some(line) = live.run.allow(&texts) {
            went = live.input.send(line).is_ok();
        }
    });
    went.then_some(()).ok_or_else(|| INVALID.into())
}

/// Stops it while it reads; what you allowed is made whole.
#[tauri::command]
pub fn jira_stop(app: AppHandle, id: u64) {
    change(&app, id, |live| live.run.stop());
}

/// A new conversation, the one on screen put away; not under one at work.
#[tauri::command]
pub fn jira_clear(app: AppHandle) {
    {
        let state = app.state::<JiraState>();
        let mut inner = state.lock();
        if inner.live.is_some() {
            return;
        }
        inner.put_away();
    }
    emit(&app);
}

/// The conversations put away, the newest first, and whether the one on
/// screen is starred.
#[derive(Serialize)]
pub struct PastView {
    star: bool,
    past: Vec<Past>,
}

#[tauri::command]
pub fn jira_past(app: AppHandle) -> PastView {
    let days = crate::chats::days();
    let state = app.state::<JiraState>();
    let mut inner = state.lock();
    kept::trim(&mut inner.past, days, crate::state::now_ms());
    PastView {
        star: inner.star,
        past: inner.past.clone(),
    }
}

/// Conversation `id` starred or not: starred, it does not go by itself.
#[tauri::command]
pub fn jira_star(app: AppHandle, id: u64, on: bool) {
    {
        let state = app.state::<JiraState>();
        let mut inner = state.lock();
        if inner.on_screen() == Some(id) {
            inner.star = on;
        } else if let Some(one) = inner.past.iter_mut().find(|p| p.id == id) {
            one.star = on;
        }
    }
    emit(&app);
}

/// Conversation `id` deleted, from the file too; back with
/// [`jira_undelete`]. Not the one on screen while it is at work.
#[tauri::command]
pub fn jira_delete(app: AppHandle, id: u64) -> Result<(), String> {
    {
        let state = app.state::<JiraState>();
        let mut inner = state.lock();
        if inner.on_screen() == Some(id) {
            if inner.live.is_some() {
                return Err(BUSY.into());
            }
            inner.put_away();
        }
        let at = inner.past.iter().position(|p| p.id == id).ok_or(INVALID)?;
        inner.gone = Some(inner.past.remove(at));
    }
    emit(&app);
    Ok(())
}

/// The last one deleted, back.
#[tauri::command]
pub fn jira_undelete(app: AppHandle) {
    {
        let state = app.state::<JiraState>();
        let mut inner = state.lock();
        if let Some(one) = inner.gone.take() {
            inner.past.push(one);
            kept::trim(&mut inner.past, 0, 0);
        }
    }
    emit(&app);
}

/// Conversation `id` back on screen, the one there put away; not under one at work.
#[tauri::command]
pub fn jira_reopen(app: AppHandle, id: u64) -> Result<(), String> {
    {
        let state = app.state::<JiraState>();
        let mut inner = state.lock();
        if inner.live.is_some() {
            return Err(BUSY.into());
        }
        let Inner {
            past,
            items,
            ended_ms,
            star,
            ..
        } = &mut *inner;
        (*ended_ms, *star) = past::reopen(past, items, id, *ended_ms, *star).ok_or(INVALID)?;
    }
    emit(&app);
    Ok(())
}

/// A page of a site of yours, in the browser.
#[tauri::command]
pub fn jira_open(app: AppHandle, url: String) -> Result<(), String> {
    let favs = crate::prefs::load().jira_favs;
    let yours = {
        let state = app.state::<JiraState>();
        let sites = state.lock().sites_with(&favs);
        core::is_page(&url, &sites)
    };
    if !yours {
        return Err(INVALID.into());
    }
    crate::github::open_in_browser(&url)
}

/// A card or page of yours, read whole beside the JiraBot (20/12): its id
/// for the panel; an error when the link is not one, for the browser.
#[tauri::command]
pub async fn jira_doc_open(app: AppHandle, url: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let favs = crate::prefs::load().jira_favs;
        let (kind, site, key) = {
            let state = app.state::<JiraState>();
            let sites = state.lock().sites_with(&favs);
            doc::doc_link(&url, &sites).ok_or(INVALID)?
        };
        let line = doc::read_message(kind, &site, &key);
        let id = doc::doc_id(kind, &site, &key);
        start_panel(&app, &id, line, None)?;
        Ok(id)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// What your edit of card or page `id` would change, to show before your
/// Permitir: its ticket goes with it, once. `preview`: only shown (the
/// JiraBot's proposal), no ticket. `bot`: the texts are its rewrite.
#[tauri::command]
pub fn jira_doc_change(
    app: AppHandle,
    id: String,
    title: String,
    mut texts: Vec<String>,
    preview: bool,
    bot: bool,
) -> Result<Prepared, String> {
    let state = app.state::<JiraState>();
    let mut inner = state.lock();
    // What it would show is what was read: the value too.
    if inner.secret(&id) {
        return Err(SECRET.into());
    }
    let doc = inner.docs.iter().find(|d| d.id == id).ok_or(INVALID)?;
    // Shown masked: never changed from here (r9 review).
    if !alerts::editable(doc, &title, &texts) {
        return Err(SECRET.into());
    }
    if bot {
        texts = doc::fitted(doc, &texts);
    }
    let edit = doc::edit(doc, &title, &texts).map_err(|e| e.to_string())?;
    let mut ticket = String::new();
    if !preview {
        ticket = ferlo_core::requests::new_id(requests::random_u128());
        inner.pending = Some((ticket.clone(), doc::doc_change(doc, &edit)));
    }
    let shown = alerts::masked_edit(edit);
    Ok(Prepared {
        ticket,
        title: shown.title,
        diff: shown.diff,
        blocks: shown.blocks,
    })
}

/// You allowed the change the panel showed with `ticket`: it goes, as it was
/// shown, while the card or page is still as you saw it.
#[tauri::command]
pub async fn jira_doc_send(app: AppHandle, ticket: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        // Never made under a restart that would cut it.
        if app.state::<crate::updates::UpdateState>().installing() {
            return Err(INVALID.into());
        }
        let change = {
            let state = app.state::<JiraState>();
            let mut inner = state.lock();
            let change = match inner.pending.take() {
                Some((sent, change)) if sent == ticket => change,
                _ => return Err(INVALID.into()),
            };
            if inner.secret(change.doc().unwrap_or_default()) {
                return Err(SECRET.into());
            }
            change
        };
        let line = doc::send_message(&change);
        let id = change.doc().unwrap_or_default().to_owned();
        start_panel(&app, &id, line, Some(change))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// What Ferlo saw so far, the newest last.
#[tauri::command]
pub fn jira_alerts(app: AppHandle) -> Vec<Alert> {
    app.state::<JiraState>().lock().alerts.clone()
}

/// You changed the credential of alert `id` where it came from (`done`), or
/// it goes back on the list: its card or page masked again.
#[tauri::command]
pub fn jira_alert_done(app: AppHandle, id: String, done: bool) {
    let changed = {
        let state = app.state::<JiraState>();
        let mut inner = state.lock();
        alerts::set_done(&mut inner.alerts, &id, done)
    };
    if changed {
        emit_alerts(&app);
    }
}

/// A card or page starred, or not (21/12): kept in the preferences, its
/// address, key and title only. One starred is a page of a site of yours.
#[tauri::command]
pub fn jira_fav(app: AppHandle, fav: Fav, on: bool) -> Result<(), String> {
    let fav = fav.clean().ok_or(INVALID)?;
    let kept = crate::prefs::load().jira_favs;
    if on {
        let sites = app.state::<JiraState>().lock().sites_with(&kept);
        if !core::is_page(&fav.url, &sites) {
            return Err(INVALID.into());
        }
    }
    let mut room = true;
    let prefs = crate::prefs::update(|p| match favs::star(&p.jira_favs, fav, on) {
        Some(all) => p.jira_favs = all,
        None => room = false,
    })?;
    if !room {
        return Err(FULL.into());
    }
    crate::prefs::emit(&app, crate::prefs::IslandPrefs::from(&prefs));
    Ok(())
}

/// The panel's run for card or page `doc`: one at a time.
fn start_panel(
    app: &AppHandle,
    doc: &str,
    line: String,
    change: Option<Change>,
) -> Result<(), String> {
    let claude = requests::claude_path(app).ok_or(requests::MISSING_AGENT)?;
    let prefs = crate::prefs::load();
    let portuguese = crate::language::current(&prefs) == "pt";
    let state = app.state::<JiraState>();
    let (input, lines) = channel::<String>();
    let id = {
        let mut inner = state.lock();
        if inner.doc.is_some() {
            return Err(BUSY.into());
        }
        inner.last += 1;
        let _ = input.send(line);
        let send = change.is_some();
        let run = Run::panel(
            Item::new(inner.last, String::new()),
            &inner.sites_with(&prefs.jira_favs),
            change,
        );
        inner.work = Some(Work {
            doc: doc.to_owned(),
            send,
            state: run.item.state,
            made: None,
            error: None,
        });
        inner.doc = Some(Live {
            at: (run.item.state, Instant::now()),
            run,
            input,
        });
        inner.last
    };
    let started = spawn(app, id, &claude, MODEL, portuguese, lines, None, || {
        emit_docs(app)
    });
    if let Err(error) = &started {
        let mut inner = state.lock();
        inner.doc = None;
        if let Some(work) = inner.work.as_mut() {
            work.state = State::Failed;
            work.error = Some(error.clone());
        }
        drop(inner);
        emit_docs(app);
    }
    started
}

#[cfg(test)]
mod tests {
    use super::*;

    fn live(id: u64, state: State) -> Live {
        let mut item = Item::new(id, "a".into());
        item.state = state;
        Live {
            run: Run::new(item),
            input: channel().0,
            at: (state, Instant::now()),
        }
    }

    #[test]
    fn the_talk_lines_question_goes_on_its_conversation_only_while_it_is_on_screen() {
        let mut inner = Inner {
            items: vec![Item::new(4, "a".into()), Item::new(5, "b".into())],
            ..Inner::default()
        };
        only_on(&mut inner, 4);
        assert_eq!(inner.items.len(), 2);
        assert!(inner.past.is_empty());
        // The user opened another one in the JiraBot meanwhile: this one is put away, a new one starts.
        only_on(&mut inner, 9);
        assert!(inner.items.is_empty());
        assert_eq!(inner.past[0].id, 4);
        // None on screen: nothing to put away.
        only_on(&mut inner, 0);
        assert_eq!(inner.past.len(), 1);
    }

    #[test]
    fn the_file_is_written_when_a_question_begins_or_ends_and_not_at_each_step() {
        let mut inner = Inner {
            live: Some(live(1, State::Reading)),
            ..Inner::default()
        };
        assert!(inner.due_save() && !inner.due_save());
        // Its first question still at work: it is the one on screen, and its star is kept.
        assert_eq!(inner.on_screen(), Some(1));
        inner.star = true;
        assert!(inner.due_save() && inner.all()[0].star);
        inner.star = false;
        // Allowed: kept as being made, so it is not done twice after a crash.
        inner.live = Some(live(1, State::Changing));
        assert!(inner.due_save());
        assert_eq!(inner.all()[0].items[0].state, State::Changing);
        inner.live = Some(live(1, State::Done));
        inner.settle();
        assert!(inner.due_save() && !inner.due_save());
        inner.star = true;
        assert!(inner.due_save());
        inner.put_away();
        assert!(inner.past[0].star && !inner.star);
    }

    #[test]
    fn one_that_ended_leaves_its_place_and_the_oldest_is_forgotten() {
        let mut inner = Inner::default();
        for id in 1..=MAX_ITEMS as u64 + 2 {
            inner.live = Some(live(id, State::Asking));
            inner.settle();
            assert!(inner.live(id).is_some() && inner.live(id + 1).is_none());
            inner.live = Some(live(id, State::Done));
            inner.settle();
            assert!(inner.live.is_none());
        }
        let ids: Vec<u64> = inner.view().iter().map(|i| i.id).collect();
        assert_eq!((ids.len(), ids[0]), (MAX_ITEMS, 3));
    }

    #[test]
    fn the_panels_run_hands_over_what_it_read_and_leaves_its_place() {
        use serde_json::json;
        let sites = BTreeSet::from(["acme.atlassian.net".to_owned()]);
        let mut run = Run::panel(Item::new(7, String::new()), &sites, None);
        let input = json!({ "cloudId": "acme.atlassian.net", "issueIdOrKey": "PROJ-1" });
        let card = json!({ "key": "PROJ-1", "fields": { "summary": "A" } }).to_string();
        for line in [
            json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": "a", "name": "mcp__claude_ai_Atlassian__getJiraIssue", "input": input }] } }),
            json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "tool_use_id": "a", "content": [{ "type": "text", "text": card }] }] } }),
        ] {
            run.read(&line.to_string());
        }
        let mut inner = Inner {
            live: Some(live(6, State::Reading)),
            doc: Some(Live {
                run,
                input: channel().0,
                at: (State::Reading, Instant::now()),
            }),
            work: Some(Work {
                doc: "card:acme.atlassian.net:PROJ-1".into(),
                send: false,
                state: State::Reading,
                made: None,
                error: None,
            }),
            ..Inner::default()
        };
        // Both run at once, each found by its id.
        assert!(inner.live(6).is_some() && inner.live(7).is_some());
        inner.settle();
        assert_eq!(
            inner.docs_view().docs[0].id,
            "card:acme.atlassian.net:PROJ-1"
        );
        let line =
            json!({ "type": "result", "subtype": "success", "is_error": false, "result": "OK" });
        inner.live(7).unwrap().run.read(&line.to_string());
        inner.settle();
        assert!(inner.doc.is_none() && inner.live(6).is_some());
        assert_eq!(inner.docs.len(), 1);
        assert_eq!(inner.work.as_ref().map(|w| w.state), Some(State::Done));
    }

    #[test]
    fn a_card_with_a_credential_is_always_shown_masked_and_not_edited_until_you_changed_it() {
        use serde_json::json;
        let sites = BTreeSet::from(["acme.atlassian.net".to_owned()]);
        let mut run = Run::panel(Item::new(7, String::new()), &sites, None);
        let input = json!({ "cloudId": "acme.atlassian.net", "issueIdOrKey": "PROJ-1" });
        let card = json!({ "key": "PROJ-1", "fields": { "summary": "A", "description": "senha: hunter22", "updated": "x" } }).to_string();
        for line in [
            json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": "a", "name": "mcp__claude_ai_Atlassian__getJiraIssue", "input": input }] } }),
            json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "tool_use_id": "a", "content": [{ "type": "text", "text": card }] }] } }),
        ] {
            run.read(&line.to_string());
        }
        let mut inner = Inner {
            doc: Some(Live {
                run,
                input: channel().0,
                at: (State::Reading, Instant::now()),
            }),
            ..Inner::default()
        };
        assert!(inner.settle(), "its alert came with it");
        let id = "card:acme.atlassian.net:PROJ-1";
        let shown = |inner: &Inner| serde_json::to_string(&inner.docs_view().docs).unwrap();
        assert!(!shown(&inner).contains("hunter22") && inner.secret(id));
        let alert = inner.alerts[0].id.clone();
        assert!(alerts::set_done(&mut inner.alerts, &alert, true));
        // Changed where it came from: no alert, its Edição open, the value still masked.
        assert!(!shown(&inner).contains("hunter22") && !inner.secret(id));
        assert!(!inner.settle(), "nothing new");
    }
}
