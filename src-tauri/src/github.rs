//! Opt-in GitHub polling through the user's CLI credentials.
use crate::prefs::{self, Prefs};
use ferlo_core::{
    atlantis::{with_detail, Stage},
    github::{
        account_is_shown, active_account, device_code, has_account, is_valid_login, is_valid_token,
        overall_state, parse_accounts, parse_summary, poll_due, release_notes_url, GhAccount,
        CLI_URL, DEVICE_URL, MAX_ACCOUNTS, POLL_SECS, POLL_SLOW_SECS, QUERY,
    },
    notices::{
        is_notice_switch, keep_switched_on, known_from_json, known_to_json, notifications_path,
        parse_failed_runs, parse_marks, parse_plans, parse_quote, parse_runs_now, plan_query,
        read_answer, remember, review_path, runs_fields, runs_query, FailedRun, Known, LastRun,
        Mark, PlanCache, QuoteCache, RunNow, MAX_KNOWN_BYTES, MAX_MARKS, MAX_QUOTE_FETCH,
    },
    people::{self, People},
    photos::{faces, Face},
    robots::{belt, parse_said, said_query, SaidCache},
    GithubSummary,
};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc, Arc, Mutex, MutexGuard,
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::Notify;

mod gh;
mod poll;
mod tasks;

pub(crate) use gh::*;
pub use poll::*;
pub(crate) use tasks::*;

pub const GITHUB_EVENT: &str = "ferlo://github";
const GH_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_STDOUT: u64 = 2 * 1024 * 1024;
const MAX_DIAGNOSTICS: u64 = 64 * 1024;
// Only the host Ferlo reads: another host's slow answer never holds it up.
const AUTH_STATUS: &[&str] = &[
    "auth",
    "status",
    "--hostname",
    "github.com",
    "--json",
    "hosts",
];
/// How long `gh`'s accounts and each one's token stay in memory (#260): one
/// `gh` per check instead of three. Never written anywhere, never sent to a
/// window; a failed check, "Refresh now" and a sign-in forget them.
const KEEP_AUTH: Duration = Duration::from_secs(5 * 60);

#[derive(Clone, Serialize)]
pub struct AccountStatus {
    pub login: String,
    pub active: bool,
    pub shown: bool,
    pub state: &'static str,
    pub message: Option<String>,
    pub summary: Option<GithubSummary>,
    /// On the first answer after launch only: the keys of the notices that
    /// came while Ferlo was closed (#157).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub new_since_last_run: Vec<String>,
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Task {
    Idle,
    Installing,
    SigningIn { code: Option<String> },
    Failed { message: String },
}

#[derive(Clone, Serialize)]
pub struct GithubStatus {
    pub enabled: bool,
    pub state: &'static str,
    pub message: Option<String>,
    pub accounts: Vec<AccountStatus>,
    pub installer: Option<&'static str>,
    pub task: Task,
    /// The notices turned off in Settings (#260).
    pub notices_off: Vec<String>,
    /// Who may tell the user (#308).
    pub people: People,
}

/// The status as the windows hear it: without the time of the check.
fn heard(status: &GithubStatus) -> String {
    let mut status = status.clone();
    for summary in status
        .accounts
        .iter_mut()
        .filter_map(|a| a.summary.as_mut())
    {
        summary.fetched_at_ms = 0;
    }
    serde_json::to_string(&status).unwrap_or_default()
}

struct Inner {
    status: GithubStatus,
    /// The status as the windows last heard it.
    told: String,
    prefs: Prefs,
    revision: u64,
    /// A notice turned back on (#260): each account's next good answer waits
    /// for all the words, as its first does, so what came while it was off
    /// arrives known and never rings later.
    read_all_words: Vec<String>,
    // Kept until the worker reaps the child and restores the active account.
    running: Option<Arc<AtomicBool>>,
}

impl Inner {
    /// Tells the windows what changed: a check that found all as it was, every
    /// 5 s, is not news (its time is never shown).
    fn emit(&mut self, app: &AppHandle) {
        let now = heard(&self.status);
        if now != self.told {
            let _ = app.emit_str(GITHUB_EVENT, now.clone());
            self.told = now;
        }
    }

    fn cancel(&mut self) {
        if let Some(cancel) = &self.running {
            cancel.store(true, Ordering::Relaxed);
        }
        self.status.task = Task::Idle;
    }
}

pub struct GithubState {
    inner: Mutex<Inner>,
    wake: Notify,
    /// When the last good answer was asked for (wall clock, ms; 0 for none),
    /// so coming back from a sleep can wait for one asked after it (#157).
    answered_ms: AtomicU64,
}

/// What asks for your review ([`GithubState::asked`]).
#[derive(Default)]
pub struct Asked {
    pub pulls: Vec<(String, ferlo_core::github::PullRequest)>,
    /// The accounts shown that did not answer.
    pub silent: Vec<String>,
}

impl GithubState {
    pub fn new(prefs: Prefs, people: People) -> Self {
        Self {
            inner: Mutex::new(Inner {
                told: String::new(),
                status: GithubStatus {
                    enabled: prefs.github,
                    state: if prefs.github { "checking" } else { "off" },
                    message: None,
                    accounts: Vec::new(),
                    installer: None,
                    task: Task::Idle,
                    notices_off: prefs.github_notices_off.clone(),
                    people,
                },
                prefs,
                revision: 0,
                read_all_words: Vec::new(),
                running: None,
            }),
            wake: Notify::new(),
            answered_ms: AtomicU64::new(0),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().expect("github mutex poisoned")
    }

    pub fn enabled(&self) -> bool {
        self.lock().status.enabled
    }

    /// When the last good answer was asked for; `None` while GitHub is off.
    pub fn answered_ms(&self) -> Option<u64> {
        self.enabled()
            .then(|| self.answered_ms.load(Ordering::Relaxed))
    }

    /// Whether Ferlo reads `login` now: the only account a suggestion may go
    /// as (#250).
    pub fn connected(&self, login: &str) -> bool {
        let inner = self.lock();
        inner.status.enabled
            && inner
                .status
                .accounts
                .iter()
                .any(|a| a.state == "ok" && a.login.eq_ignore_ascii_case(login))
    }

    /// The accounts Ferlo reads and that answer, the active one first.
    pub fn logins(&self) -> Vec<String> {
        let inner = self.lock();
        if !inner.status.enabled {
            return Vec::new();
        }
        let mut all: Vec<_> = inner
            .status
            .accounts
            .iter()
            .filter(|a| a.state == "ok" && a.shown)
            .collect();
        all.sort_by_key(|a| !a.active);
        all.iter().map(|a| a.login.clone()).collect()
    }

    /// Poll now rather than at the next turn, asking `gh` its accounts again.
    pub fn refresh(&self) {
        if self.enabled() {
            forget_auth();
            self.wake.notify_one();
        }
    }

    /// The pull request at `url` asking `login` for its review, as last
    /// read, while Ferlo reads that account, and still the one the box
    /// showed (`id`): the only one it reviews (#91).
    pub fn asking(
        &self,
        login: &str,
        url: &str,
        id: &str,
    ) -> Option<ferlo_core::github::PullRequest> {
        self.read_now(login, |summary| {
            ferlo_core::review::asking(summary, url, id).cloned()
        })
    }

    /// The pull request at `url` that `login` sees, as last read, while Ferlo
    /// reads that account, still the one shown (`id`): the only one it reads
    /// whole, and comments on.
    pub fn in_sight(
        &self,
        login: &str,
        url: &str,
        id: &str,
    ) -> Option<ferlo_core::github::PullRequest> {
        self.read_now(login, |summary| {
            ferlo_core::review::in_sight(summary, url, id).cloned()
        })
    }

    /// Whether Ferlo reads `login` now: turned on, shown, and it answers.
    pub fn reads(&self, login: &str) -> bool {
        self.read_now(login, |_| Some(())).is_some()
    }

    /// Whether `login`'s lists tell of `repo`: the only ones whose jobs it runs again (`crate::runs`).
    pub fn has_repo(&self, login: &str, repo: &str) -> bool {
        self.read_now(login, |summary| {
            ferlo_core::runs::has_repo(summary, repo).then_some(())
        })
        .is_some()
    }

    /// The pull request at `url` of `login`'s own, open, as last read, still
    /// the one the box showed (`id`): the only one it asks reviews on.
    pub fn yours(
        &self,
        login: &str,
        url: &str,
        id: &str,
    ) -> Option<ferlo_core::github::PullRequest> {
        self.read_now(login, |summary| {
            ferlo_core::review::yours(summary, url, id).cloned()
        })
    }

    /// Every pull request asking for a review of the accounts Ferlo reads,
    /// each once, with the account it asks first; and the ones that did not
    /// answer the last time: what is missing of theirs may still be there
    /// (#305). `None` while no account is known.
    pub fn asked(&self) -> Option<Asked> {
        let inner = self.lock();
        if !inner.status.enabled || inner.status.accounts.is_empty() {
            return None;
        }
        let mut asked = Asked::default();
        for account in inner.status.accounts.iter().filter(|a| a.shown) {
            if account.state != "ok" {
                asked.silent.push(account.login.clone());
                continue;
            }
            // A hidden one too: it keeps the analysis it has, in case it comes back.
            let asking = |s: &'_ GithubSummary| -> Vec<_> {
                s.review_requests.iter().chain(&s.hidden).cloned().collect()
            };
            for pull in account.summary.iter().flat_map(asking) {
                if !asked.pulls.iter().any(|(_, p)| p.url == pull.url) {
                    asked.pulls.push((account.login.clone(), pull));
                }
            }
        }
        Some(asked)
    }

    /// Where a reply from the box with this notice (`key`) goes, as `login`,
    /// while Ferlo reads that account: only beside the comment the box
    /// showed (`url`) (#261).
    pub fn reply_place(
        &self,
        login: &str,
        key: &str,
        url: &str,
    ) -> Option<ferlo_core::reply::Place> {
        self.read_now(login, |summary| {
            ferlo_core::reply::place_of(summary, key, url)
        })
    }

    /// Where `atlantis plan` or `atlantis apply` goes as `login`, GitHub's
    /// id for the pull request at `url`, and its words, while Ferlo reads
    /// that account: only with the plan the island showed (#163).
    pub fn atlantis_place(
        &self,
        login: &str,
        url: &str,
        planned_at: &str,
        ask: ferlo_core::atlantis::ask::Ask,
        project: Option<&str>,
        alone: &[ferlo_core::atlantis::Alone],
    ) -> Option<(String, String)> {
        self.read_now(login, |summary| {
            ferlo_core::atlantis::ask::place(summary, url, planned_at, ask, project, alone)
        })
    }

    /// A choice of who may tell (#308): kept first, then applied at once to
    /// what GitHub last said.
    pub fn choose_people(
        &self,
        app: &AppHandle,
        change: impl FnOnce(&mut People) -> bool,
        save: impl FnOnce(&People) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut inner = self.lock();
        let mut people = inner.status.people.clone();
        if !change(&mut people) {
            return Err("Ferlo could not keep that choice.".into());
        }
        save(&people)?;
        let status = &mut inner.status;
        for summary in status
            .accounts
            .iter_mut()
            .filter_map(|a| a.summary.as_mut())
        {
            people::apply(summary, &people);
        }
        status.people = people;
        inner.emit(app);
        Ok(())
    }

    /// What `read` makes of each account Ferlo reads now.
    pub fn read_each<T>(&self, read: impl Fn(&GithubSummary) -> T) -> Vec<(String, T)> {
        let inner = self.lock();
        let accounts = inner.status.accounts.iter();
        accounts
            .filter(|a| inner.status.enabled && a.state == "ok")
            .filter_map(|a| Some((a.login.clone(), read(a.summary.as_ref()?))))
            .collect()
    }

    /// Whether the pull request at `url` shows `robot` to `login` (#308).
    pub fn has_robot(&self, login: &str, url: &str, robot: &str) -> bool {
        self.read_now(login, |summary| {
            let pulls = summary.mine.iter().chain(&summary.review_requests);
            let pull = pulls.chain(&summary.hidden).find(|pull| pull.url == url)?;
            pull.robots.iter().any(|r| r.id == robot).then_some(())
        })
        .is_some()
    }

    /// What `read` finds in the last answer for `login`, while Ferlo reads
    /// that account (GitHub on, the account shown and answering).
    fn read_now<T>(&self, login: &str, read: impl Fn(&GithubSummary) -> Option<T>) -> Option<T> {
        let inner = self.lock();
        if !inner.status.enabled {
            return None;
        }
        inner
            .status
            .accounts
            .iter()
            .filter(|a| a.state == "ok" && a.login.eq_ignore_ascii_case(login))
            .filter_map(|a| a.summary.as_ref())
            .find_map(read)
    }

    /// The pull request at this address, as last read, with its plan:
    /// "Explain" (#162) reads the plan Ferlo holds, never one it is handed.
    pub fn pull(&self, url: &str) -> Option<ferlo_core::github::PullRequest> {
        let inner = self.lock();
        inner
            .status
            .accounts
            .iter()
            .filter_map(|account| account.summary.as_ref())
            .flat_map(|s| s.mine.iter().chain(&s.review_requests).chain(&s.merged))
            .find(|pull| pull.url == url && pull.plan.is_some())
            .cloned()
    }
}

#[tauri::command]
pub fn github_status(state: State<'_, GithubState>) -> GithubStatus {
    state.lock().status.clone()
}

#[tauri::command]
pub fn github_set_enabled(
    app: AppHandle,
    enabled: bool,
    state: State<'_, GithubState>,
) -> Result<(), String> {
    let mut inner = state.lock();
    inner.prefs = prefs::update(|p| p.github = enabled)?;
    inner.revision += 1;
    forget_auth();
    inner.status.enabled = enabled;
    inner.status.state = if enabled { "checking" } else { "off" };
    inner.status.message = None;
    if !enabled {
        inner.cancel();
        inner.status.accounts.clear();
        inner.status.installer = None;
    }
    inner.emit(&app);
    state.wake.notify_one();
    Ok(())
}

#[tauri::command]
pub fn github_set_account_shown(
    app: AppHandle,
    login: String,
    shown: bool,
    state: State<'_, GithubState>,
) -> Result<(), String> {
    if !is_valid_login(&login) {
        return Err("invalid GitHub login".into());
    }
    let mut inner = state.lock();
    let mut prefs = inner.prefs.clone();
    if shown {
        prefs
            .github_hidden
            .retain(|name| !name.eq_ignore_ascii_case(&login));
    } else if account_is_shown(&prefs.github_hidden, &login) {
        if prefs.github_hidden.len() >= MAX_ACCOUNTS {
            return Err("too many hidden GitHub accounts".into());
        }
        prefs.github_hidden.push(login.clone());
    }
    inner.prefs = prefs::update(|p| p.github_hidden = prefs.github_hidden)?;
    inner.revision += 1;
    if let Some(account) = inner
        .status
        .accounts
        .iter_mut()
        .find(|a| a.login.eq_ignore_ascii_case(&login))
    {
        account.shown = shown;
        if !shown {
            account.state = "hidden";
            account.message = None;
            account.summary = None;
        } else if account.state == "hidden" {
            // The next poll supplies the current authentication and fetch state.
            account.state = "error";
        }
    }
    inner.emit(&app);
    state.wake.notify_one();
    Ok(())
}

/// Settings → GitHub, "Also notify" (#260): one of the notices on or off.
#[tauri::command]
pub fn github_set_notice(
    app: AppHandle,
    kind: String,
    enabled: bool,
    state: State<'_, GithubState>,
) -> Result<(), String> {
    if !is_notice_switch(&kind) {
        return Err("Unknown notice.".into());
    }
    let mut inner = state.lock();
    inner.prefs = prefs::update(|p| {
        p.github_notices_off.retain(|name| *name != kind);
        if !enabled {
            p.github_notices_off.push(kind.clone());
        }
    })?;
    // A check under way read with the old switches: its answer is not taken.
    inner.revision += 1;
    let off = inner.prefs.github_notices_off.clone();
    inner.status.notices_off = off.clone();
    // Off: gone from the island at once, even while checks fail. On: from
    // the next check, what stood meanwhile known already (#260).
    if !enabled {
        for summary in inner
            .status
            .accounts
            .iter_mut()
            .filter_map(|a| a.summary.as_mut())
        {
            keep_switched_on(&mut summary.notices, &off);
            summary.off = off.clone();
        }
    } else {
        let logins = inner
            .status
            .accounts
            .iter()
            .map(|a| a.login.clone())
            .collect();
        inner.read_all_words = logins;
    }
    inner.emit(&app);
    // The next check tells the island; no need to ask `gh` its accounts again.
    state.wake.notify_one();
    Ok(())
}

#[tauri::command]
pub fn github_refresh(state: State<'_, GithubState>) {
    state.refresh();
}

#[tauri::command]
pub fn open_url(url: String, app: AppHandle, state: State<'_, GithubState>) -> Result<(), String> {
    if url != DEVICE_URL
        && url != CLI_URL
        && url != release_notes_url(&app.package_info().version.to_string())
        && !state
            .lock()
            .status
            .accounts
            .iter()
            .any(|a| a.summary.as_ref().is_some_and(|s| s.has_url(&url)))
        // A reply's box, kept once GitHub's answer moved its notice on (#261).
        && !crate::reply::replied_to(&url)
        && !crate::review::read_here(&url)
        && !crate::runs::repo_page(&app, &url)
        && !crate::repos::has_page(&state, &url)
    {
        return Err("URL is not in the current GitHub summary".into());
    }
    open_in_browser(&url)
}

#[tauri::command]
pub fn github_sign_in(app: AppHandle, state: State<'_, GithubState>) -> Result<(), String> {
    let gh = find_gh().ok_or("GitHub CLI not found")?;
    start_task(
        &app,
        &state,
        Operation::SignIn,
        move |app, previous, cancel| sign_in(app, &gh, previous, cancel),
    )
}

#[tauri::command]
pub fn github_install(app: AppHandle, state: State<'_, GithubState>) -> Result<(), String> {
    if find_gh().is_some() {
        return Err("GitHub CLI is already installed".into());
    }
    let (name, path) = installer().ok_or("GitHub CLI installer is unavailable")?;
    start_task(&app, &state, Operation::Install, move |app, _, cancel| {
        let mut command = child_command(&path);
        if name == "brew" {
            command
                .args(["install", "gh"])
                .env("HOMEBREW_NO_ENV_HINTS", "1");
        } else {
            command.args([
                "install",
                "--id",
                "GitHub.cli",
                "--exact",
                "--source",
                "winget",
                "--silent",
                "--accept-package-agreements",
                "--accept-source-agreements",
                "--disable-interactivity",
            ]);
        }
        run_task(app, command, Operation::Install, cancel)?;
        Ok(())
    })
}

#[tauri::command]
pub fn github_cancel_task(app: AppHandle, state: State<'_, GithubState>) -> Result<(), String> {
    let mut inner = state.lock();
    inner.cancel();
    inner.emit(&app);
    Ok(())
}

#[cfg(test)]
mod tests;
