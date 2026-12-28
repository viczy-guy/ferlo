//! A pull request from a conversation's folder (25/12, ADR 0006, 16): on
//! your click, or because a message you wrote in it asked for one. Ferlo
//! does each step itself (`git add`, the commit, the push, the pull request,
//! who approves), so its locks hold whoever wrote the code: never to the
//! main branch, never forced, and nothing goes while a line looks like a
//! password. What an agent writes, or a file says, never starts it.

use crate::github::{self, GhError, GithubState};
use crate::project::{existing, look, Git, DIFF};
use crate::question::{self, Question};
use crate::requests;
use crate::state::now_ms;
use cortex_core::notes::secrets::mask;
use cortex_core::project::{Looked, Staged, State as Change};
use cortex_core::pull::{self as core, About, Leak, Made, Order, People, Words};
use cortex_core::requests::{Agent as Runs, Record, RunState};
use cortex_core::transcripts::history::{Did, Entry};
use cortex_core::transcripts::Agent;
use serde::Serialize;
use std::collections::{BTreeSet, HashMap};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

mod git;
mod hub;
mod message;

use git::*;
use hub::*;
use message::*;

/// One of them went on: its [`View`].
pub const EVENT: &str = "cortex://pull";
/// A commit's hooks may run the project's tests; a push, too.
const WORK: Duration = Duration::from_secs(15 * 60);
/// Writing the texts, at most.
const WRITING: Duration = Duration::from_secs(2 * 60);
/// A new file's text looked at, at most: past it, the commit is, before it goes.
const LOOKED_AT: u64 = 8 << 20;
/// Conversations whose last pull request is kept in memory.
const KEPT: usize = 30;

/// Why it stopped, for the island to word: a code.
/// No `gh`, or no account of it that may send to this repository.
const NO_GH: &str = "no-gh";
const NO_ACCESS: &str = "no-access";
/// Its remote is not on github.com, or it has none.
const NOT_GITHUB: &str = "not-github";
/// The folder is on no branch.
const NO_BRANCH: &str = "no-branch";
/// On the main branch, with no new one named.
const MAIN: &str = "main";
/// Another branch than the one you saw.
const MOVED: &str = "moved";
const NOTHING: &str = "nothing";
/// There are changes, none of this conversation's.
const NOT_OURS: &str = "not-ours";
const LEAK: &str = "leak";
/// A text that goes with it looks like it has one: a commit's message, the title, the description.
const LEAK_TEXT: &str = "leak-text";
/// Read again, your message does not ask for one now.
const NOT_NOW: &str = "not-now";
/// No Claude Code to write its texts and read your message again.
const NO_WRITER: &str = "no-writer";
/// The agent still answers there: what would go is half done.
const ANSWERING: &str = "answering";
/// More than can be looked at for a password.
const TOO_BIG: &str = "too-big";
/// Git, a hook or GitHub said no: in its own words.
const STEP: &str = "step";
const GITHUB: &str = "github";
const STOPPED: &str = "stopped";
const TOO_LONG: &str = "too-long";
const BUSY: &str = "busy";
const GONE: &str = "gone";
const INVALID: &str = "invalid";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum What {
    /// Asked in the conversation: what goes, and with which words.
    Words,
    Check,
    Branch,
    Add,
    Commit,
    Push,
    Pull,
    Ask,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Mark {
    Wait,
    Now,
    Done,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
struct Step {
    what: What,
    mark: Mark,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct Failed {
    code: &'static str,
    /// The program's own words, any credential in them covered.
    said: String,
}

impl Failed {
    fn code(code: &'static str) -> Self {
        Self {
            code,
            said: String::new(),
        }
    }
    fn said(code: &'static str, said: &str) -> Self {
        // On Windows Git also warns about line ends, once per file: not why it failed.
        let lines: Vec<&str> = said
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.ends_with("the next time Git touches it"))
            .collect();
        let last = lines[lines.len().saturating_sub(12)..].join("\n");
        let clean: String = mask(&last)
            .chars()
            .filter(|c| *c == '\n' || !c.is_control())
            .collect();
        let over = clean.chars().count().saturating_sub(900);
        Self {
            code,
            said: clean.chars().skip(over).collect(),
        }
    }
}

/// A code of the folder's own reading ("no-git", "not-repo"…), as it is.
fn code_of(code: String) -> Failed {
    let known = [
        "no-git",
        "not-repo",
        "own-programs",
        NO_GH,
        NO_ACCESS,
        NOT_GITHUB,
        NO_BRANCH,
        LEAK_TEXT,
        MAIN,
        GITHUB,
    ];
    known
        .into_iter()
        .find(|k| *k == code)
        .map_or_else(|| Failed::said(STEP, &code), Failed::code)
}

/// One, as the island shows it.
#[derive(Debug, Clone, Serialize)]
pub struct View {
    agent: Agent,
    id: String,
    /// Asked by a message in the conversation, not on the screen.
    chat: bool,
    at_ms: u64,
    repo: String,
    base: String,
    /// The branch it goes in.
    to: String,
    title: String,
    draft: bool,
    /// The one it goes to was there before.
    update: bool,
    files: Vec<String>,
    added: usize,
    removed: usize,
    /// Changed in the folder and not in it.
    left: Vec<String>,
    steps: Vec<Step>,
    failed: Option<Failed>,
    leak: Option<Leak>,
    pull: Option<Made>,
    login: String,
    reviewers: Vec<String>,
    /// Named in your message, and nobody there by that name.
    lost: Vec<String>,
    going: bool,
    done: bool,
}

/// Where it goes: whose account, which repository, its main branch and remote.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Hub {
    login: String,
    repo: String,
    base: String,
    remote: String,
    /// The last commits the folder shares with it, as GitHub itself said.
    known: Vec<String>,
}

/// What was read of the folder when the screen opened, or the message asked.
#[derive(Debug, Clone)]
struct Ready {
    hub: Hub,
    branch: String,
    open: Option<Made>,
    /// Commits of the branch that GitHub does not have.
    ahead: usize,
    /// The commit the folder was on.
    head: String,
}

#[derive(Debug, Clone)]
struct Job {
    folder: PathBuf,
    view: View,
    order: Order,
    /// The branch the folder was on.
    from: String,
    remote: String,
    known: Vec<String>,
    /// Where it is pushed: GitHub's own address, whatever the remote's is.
    url: String,
    /// The commit the folder was on; another one since is not this one's to send.
    at: String,
    /// The commit that goes, once made: tried again, it is this one that goes.
    head: Option<String>,
    /// Your message, until its texts are written.
    typed: Option<(String, Vec<String>, String)>,
    /// Lines you said are no password: the file, from the repository's top, and its text.
    fine: Vec<(String, String)>,
    stopped: bool,
}

#[derive(Default)]
pub struct PullState {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    jobs: HashMap<String, Job>,
    ready: HashMap<String, Ready>,
    /// What you changed with "Edit", by conversation: it goes with the conversation's.
    yours: HashMap<String, BTreeSet<String>>,
    /// Folders one is at work in, from their repository's top: two
    /// conversations of the same one take turns.
    taken: BTreeSet<PathBuf>,
}

impl PullState {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().expect("pull poisoned")
    }

    /// Your "Save" on a file beside the conversation.
    pub(crate) fn edited(&self, agent: Agent, id: &str, path: &str) {
        let mut inner = self.lock();
        inner
            .yours
            .entry(key_of(agent, id))
            .or_default()
            .insert(path.to_owned());
    }

    /// One goes in that conversation: its next message waits, or the agent
    /// would change the files that are going.
    pub(crate) fn going(&self, agent: Agent, id: &str) -> bool {
        let inner = self.lock();
        inner
            .jobs
            .get(&key_of(agent, id))
            .is_some_and(|j| j.view.going)
    }

    /// Any goes: a restart would cut it.
    pub(crate) fn busy(&self) -> bool {
        self.lock().jobs.values().any(|j| j.view.going)
    }

    fn stopped(&self, key: &str) -> bool {
        self.lock().jobs.get(key).is_some_and(|j| j.stopped)
    }
}

fn key_of(agent: Agent, id: &str) -> String {
    match agent {
        Agent::Claude => format!("claude {id}"),
        Agent::Codex => format!("codex {id}"),
    }
}

/// How its programs are known while they run (`requests::spawn_once`).
pub(crate) const RUN_KEY: &str = "pull:";
fn run_key(key: &str) -> String {
    format!("{RUN_KEY}{key}")
}

/// A file the screen offers.
#[derive(Debug, Serialize)]
pub struct Offered {
    path: String,
    state: Change,
    added: Option<usize>,
    removed: Option<usize>,
    /// Changed in this conversation.
    own: bool,
    /// Changed by you, beside it.
    yours: bool,
}

/// What the screen opens with.
#[derive(Debug, Serialize)]
pub struct Draft {
    repo: String,
    login: String,
    base: String,
    branch: String,
    /// It is the main one: a new one is needed.
    main: bool,
    open: Option<Made>,
    ahead: usize,
    files: Vec<Offered>,
    more: usize,
}

async fn off<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn pull_draft(app: AppHandle, agent: Agent, id: String) -> Result<Draft, String> {
    off(move || {
        let folder = crate::transcripts::resume(&app, agent, &id)?.folder;
        let looked = look(&folder)?;
        let ready = ready(&app, &folder, &looked)?;
        let key = key_of(agent, &id);
        let own = touched(&app, agent, &id);
        let state = app.state::<PullState>();
        let mut inner = state.lock();
        let yours = inner.yours.get(&key).cloned().unwrap_or_default();
        inner.ready.insert(key, ready.clone());
        Ok(Draft {
            main: core::is_main(&ready.branch, &ready.hub.base),
            repo: ready.hub.repo,
            login: ready.hub.login,
            base: core::base_of(&ready.branch, &ready.hub.base),
            branch: ready.branch,
            open: ready.open,
            ahead: ready.ahead,
            files: looked
                .files
                .into_iter()
                .map(|f| Offered {
                    own: own.contains(&f.path),
                    yours: yours.contains(&f.path),
                    path: f.path,
                    state: f.state,
                    added: f.added,
                    removed: f.removed,
                })
                .collect(),
            more: looked.more,
        })
    })
    .await
}

/// The texts, written by Claude Code from the change of `files` and what the
/// conversation says; refused when it is not there, and you write them.
#[tauri::command]
pub async fn pull_words(
    app: AppHandle,
    agent: Agent,
    id: String,
    files: Vec<String>,
) -> Result<Words, String> {
    off(move || {
        let folder = crate::transcripts::resume(&app, agent, &id)?.folder;
        let key = key_of(agent, &id);
        let hub = app
            .state::<PullState>()
            .lock()
            .ready
            .get(&key)
            .map(|r| r.hub.clone())
            .ok_or(GONE)?;
        let talk = talk_of(&app, agent, &id);
        // Not the steps' own key: "Stop" there is theirs.
        words(
            &app,
            &format!("words {key}"),
            &folder,
            &files,
            &hub,
            &talk,
            None,
        )
    })
    .await
}

/// Who may approve: who did before, and who matches `query`.
#[tauri::command]
pub async fn pull_people(
    app: AppHandle,
    agent: Agent,
    id: String,
    query: String,
) -> Result<People, String> {
    let hub = app
        .state::<PullState>()
        .lock()
        .ready
        .get(&key_of(agent, &id))
        .map(|r| r.hub.clone())
        .ok_or(GONE)?;
    off(move || people(&hub, &query)).await
}

/// Your click on "Create PR", with what the screen shows.
#[tauri::command]
pub async fn pull_start(
    app: AppHandle,
    agent: Agent,
    id: String,
    order: Order,
) -> Result<(), String> {
    off(move || {
        let folder = crate::transcripts::resume(&app, agent, &id)?.folder;
        let key = key_of(agent, &id);
        let order = order.checked().ok_or(INVALID)?;
        let ready = app
            .state::<PullState>()
            .lock()
            .ready
            .get(&key)
            .cloned()
            .ok_or(GONE)?;
        let mut job = Job::new(agent, &id, &folder, false);
        job.set(order, &ready)?;
        begin(&app, key, job)
    })
    .await
}

/// "Try again", from the step it stopped at; `skip`, without the file that
/// looks like it has a password.
#[tauri::command]
pub async fn pull_again(
    app: AppHandle,
    agent: Agent,
    id: String,
    skip: bool,
) -> Result<(), String> {
    let key = key_of(agent, &id);
    let mut job = stopped_at(&app, &key)?;
    if skip {
        let leak = job.view.leak.clone().ok_or(GONE)?;
        if leak.outside {
            return Err(GONE.into());
        }
        job.order.files.retain(|f| *f != leak.file);
        job.view.files.clone_from(&job.order.files);
        job.view.left.push(leak.file);
    }
    begin(&app, key, job)
}

/// "It is not a password": the system asks, and only that line of that file passes.
#[tauri::command]
pub async fn pull_fine(app: AppHandle, agent: Agent, id: String) -> Result<bool, String> {
    let key = key_of(agent, &id);
    let leak = stopped_at(&app, &key)?.view.leak.ok_or(GONE)?;
    let line = leak.line.to_string();
    let question = Question::NoPassword {
        file: &leak.file,
        line: &line,
    };
    if !question::ask(&app, question).await {
        return Ok(false);
    }
    // As it is now: something else may have happened while the question was open.
    let mut job = stopped_at(&app, &key)?;
    if job.view.leak.as_ref() != Some(&leak) {
        return Ok(false);
    }
    job.fine.push((leak.top, leak.text));
    begin(&app, key, job)?;
    Ok(true)
}

/// ■: the program running now ends, and nothing after it starts.
#[tauri::command]
pub fn pull_stop(app: AppHandle, agent: Agent, id: String) {
    let key = key_of(agent, &id);
    if let Some(job) = app.state::<PullState>().lock().jobs.get_mut(&key) {
        job.stopped = true;
    }
    requests::stop_once(&app, &run_key(&key));
}

/// It, on GitHub: its address is Ferlo's own (`core::Made`).
#[tauri::command]
pub fn pull_open(
    state: tauri::State<'_, PullState>,
    agent: Agent,
    id: String,
) -> Result<(), String> {
    let url = state
        .lock()
        .jobs
        .get(&key_of(agent, &id))
        .and_then(|job| job.view.pull.as_ref().map(|made| made.url.clone()))
        .ok_or(GONE)?;
    github::open_in_browser(&url)
}

/// The ones of this run of Ferlo, for an island that just came up.
#[tauri::command]
pub fn pull_jobs(state: tauri::State<'_, PullState>) -> Vec<View> {
    state.lock().jobs.values().map(|j| j.view.clone()).collect()
}

/// A message of yours in the conversation asked for it, and the agent is
/// done with the rest: what goes is what the conversation changed (`said`,
/// its files and words in Ferlo's own log).
pub(crate) fn asked(app: &AppHandle, record: &Record, typed: &str, said: (Vec<String>, String)) {
    let Some(session) = record.session.clone() else {
        return;
    };
    let agent = match record.agent {
        Runs::ClaudeCode => Agent::Claude,
        Runs::Codex => Agent::Codex,
    };
    if record.state != RunState::Done || core::asks(typed).is_none() {
        return;
    }
    let key = key_of(agent, &session);
    let mut job = Job::new(agent, &session, Path::new(&record.folder), true);
    job.typed = Some((typed.to_owned(), said.0, said.1));
    job.view.steps = vec![Step {
        what: What::Words,
        mark: Mark::Wait,
    }];
    // One still going is the same request, already on its way.
    if begin(app, key.clone(), job.clone()) == Err(ANSWERING.to_owned()) {
        // A message got in first: said on its card, with "Try again".
        job.view.steps[0].mark = Mark::Failed;
        job.view.failed = Some(Failed::code(ANSWERING));
        tell(app, &key, &job);
    }
}

impl Job {
    fn new(agent: Agent, id: &str, folder: &Path, chat: bool) -> Self {
        Self {
            folder: folder.to_owned(),
            view: View {
                agent,
                id: id.to_owned(),
                chat,
                at_ms: now_ms(),
                repo: String::new(),
                base: String::new(),
                to: String::new(),
                title: String::new(),
                draft: false,
                update: false,
                files: Vec::new(),
                added: 0,
                removed: 0,
                left: Vec::new(),
                steps: Vec::new(),
                failed: None,
                leak: None,
                pull: None,
                login: String::new(),
                reviewers: Vec::new(),
                lost: Vec::new(),
                going: false,
                done: false,
            },
            order: Order::default(),
            from: String::new(),
            remote: String::new(),
            known: Vec::new(),
            url: String::new(),
            at: String::new(),
            head: None,
            typed: None,
            fine: Vec::new(),
            stopped: false,
        }
    }

    /// What it does, once what goes is known.
    fn set(&mut self, order: Order, ready: &Ready) -> Result<(), String> {
        if order.branch.is_none() && core::is_main(&ready.branch, &ready.hub.base) {
            return Err(MAIN.into());
        }
        let to = order.branch.clone().unwrap_or(ready.branch.clone());
        if core::is_main(&to, &ready.hub.base) {
            return Err(MAIN.into());
        }
        if order.tells() {
            return Err(LEAK_TEXT.into());
        }
        let open = ready.open.clone().filter(|_| order.branch.is_none());
        let view = &mut self.view;
        view.repo.clone_from(&ready.hub.repo);
        view.base = core::base_of(&ready.branch, &ready.hub.base);
        view.login.clone_from(&ready.hub.login);
        view.to = to;
        view.title.clone_from(&order.title);
        view.draft = order.draft;
        view.update = open.is_some();
        view.files.clone_from(&order.files);
        view.reviewers.clone_from(&order.reviewers);
        let goes = !order.files.is_empty() || ready.ahead > 0 || order.branch.is_some();
        for (what, needed) in [
            (What::Check, !order.files.is_empty()),
            (What::Branch, order.branch.is_some()),
            (What::Add, !order.files.is_empty()),
            (What::Commit, !order.files.is_empty()),
            (What::Push, goes),
            (What::Pull, open.is_none()),
            (What::Ask, !order.reviewers.is_empty()),
        ] {
            if needed {
                view.steps.push(Step {
                    what,
                    mark: Mark::Wait,
                });
            }
        }
        view.pull = open;
        self.from.clone_from(&ready.branch);
        self.remote.clone_from(&ready.hub.remote);
        self.known.clone_from(&ready.hub.known);
        self.url = format!("https://github.com/{}.git", ready.hub.repo);
        self.at.clone_from(&ready.head);
        self.order = order;
        Ok(())
    }
}

/// A job that is not going, as it stopped.
fn stopped_at(app: &AppHandle, key: &str) -> Result<Job, String> {
    let state = app.state::<PullState>();
    let inner = state.lock();
    let job = inner.jobs.get(key).ok_or(GONE)?;
    if job.view.going || job.view.done {
        return Err(BUSY.into());
    }
    Ok(job.clone())
}

/// It goes, on a thread of its own; one at a time in a conversation.
fn begin(app: &AppHandle, key: String, mut job: Job) -> Result<(), String> {
    let (agent, id) = (job.view.agent, job.view.id.clone());
    // In one go with the look: a message sent meanwhile sees it going, or this sees the message.
    app.state::<requests::RequestsState>()
        .unless_answering(agent, &id, || {
            let state = app.state::<PullState>();
            let mut inner = state.lock();
            if inner.jobs.get(&key).is_some_and(|j| j.view.going) {
                return Err(BUSY);
            }
            if inner.jobs.len() >= KEPT && !inner.jobs.contains_key(&key) {
                let oldest = inner
                    .jobs
                    .iter()
                    .filter(|(_, j)| !j.view.going)
                    .min_by_key(|(_, j)| j.view.at_ms)
                    .map(|(key, _)| key.clone());
                if let Some(oldest) = oldest {
                    inner.jobs.remove(&oldest);
                }
            }
            job.stopped = false;
            job.view.going = true;
            job.view.failed = None;
            job.view.leak = None;
            for step in &mut job.view.steps {
                if step.mark == Mark::Failed {
                    step.mark = Mark::Wait;
                }
            }
            inner.jobs.insert(key.clone(), job.clone());
            Ok(())
        })
        .unwrap_or(Err(ANSWERING))?;
    let _ = app.emit(EVENT, job.view.clone());
    let app = app.clone();
    std::thread::spawn(move || go(&app, &key, job));
    Ok(())
}

/// Each step after the other, told as it goes, until one fails.
fn go(app: &AppHandle, key: &str, mut job: Job) {
    let turn = Turn::wait(app, key, &job.folder);
    while let Some(at) = job.view.steps.iter().position(|s| s.mark == Mark::Wait) {
        job.view.steps[at].mark = Mark::Now;
        if tell(app, key, &job) || turn.is_none() {
            job.view.steps[at].mark = Mark::Failed;
            job.view.failed = Some(Failed::code(STOPPED));
            break;
        }
        let what = job.view.steps[at].what;
        let did = step(app, key, &mut job, what);
        let stopped = tell(app, key, &job);
        if let Err(why) = did {
            job.view.steps[at].mark = Mark::Failed;
            // Killed by your ■: that, not what it managed to say.
            job.view.failed = Some(if stopped { Failed::code(STOPPED) } else { why });
            break;
        }
        job.view.steps[at].mark = Mark::Done;
    }
    job.view.going = false;
    job.view.done = job.view.failed.is_none();
    tell(app, key, &job);
    if job.view.done {
        app.state::<PullState>().lock().ready.remove(key);
        // The island reads its pull requests again: this one is there.
        app.state::<GithubState>().refresh();
    }
}

/// A folder is one's while this is held.
struct Turn {
    app: AppHandle,
    top: PathBuf,
}

impl Turn {
    /// Its turn there, once whatever goes before is done; `None`, stopped meanwhile.
    fn wait(app: &AppHandle, key: &str, folder: &Path) -> Option<Self> {
        let within = Git::of(folder).map_or(0, |git| {
            git.prefix
                .split('/')
                .filter(|part| !part.is_empty())
                .count()
        });
        let folder = folder.canonicalize().unwrap_or(folder.to_owned());
        let top = folder.ancestors().nth(within).unwrap_or(&folder).to_owned();
        let state = app.state::<PullState>();
        while !state.lock().taken.insert(top.clone()) {
            if state.stopped(key) {
                return None;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        Some(Self {
            app: app.clone(),
            top,
        })
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        self.app.state::<PullState>().lock().taken.remove(&self.top);
    }
}

/// Kept, and told to the island; whether you stopped it.
fn tell(app: &AppHandle, key: &str, job: &Job) -> bool {
    let stopped = {
        let state = app.state::<PullState>();
        let mut inner = state.lock();
        let stopped = inner.jobs.get(key).is_some_and(|j| j.stopped);
        let mut kept = job.clone();
        kept.stopped = stopped;
        inner.jobs.insert(key.to_owned(), kept);
        stopped
    };
    let _ = app.emit(EVENT, job.view.clone());
    stopped
}

fn step(app: &AppHandle, key: &str, job: &mut Job, what: What) -> Result<(), Failed> {
    match what {
        What::Words => from_message(app, key, job),
        What::Ask => {
            let made = job.view.pull.as_ref().ok_or(Failed::code(GONE))?;
            let gh = github::find_gh().ok_or(Failed::code(NO_GH))?;
            let _turn = crate::review::Writing::wait(Duration::from_secs(60))
                .map_err(|e| Failed::said(GITHUB, &e))?;
            let stopped = || app.state::<PullState>().stopped(key);
            crate::review::ask_on(
                &gh,
                &job.view.login,
                &job.view.repo,
                made.number,
                &job.view.reviewers,
                &stopped,
            )
            .map_err(|e| {
                if stopped() {
                    Failed::code(STOPPED)
                } else {
                    Failed::said(GITHUB, &e)
                }
            })
        }
        What::Pull => {
            let stopped = || app.state::<PullState>().stopped(key);
            job.view.pull = Some(create(job, &stopped)?);
            Ok(())
        }
        What::Check | What::Branch | What::Add | What::Commit | What::Push => {
            let git = Git::of(&job.folder).map_err(code_of)?;
            let run = |args: &[&str], stdin: &[u8]| work(app, key, &git, args, stdin);
            in_git(job, &git, what, &run)
        }
    }
}

#[cfg(test)]
mod tests;
