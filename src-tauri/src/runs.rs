//! GitHub's Actions on the island (#324): what runs on the pull request
//! open, a repository's runs, a job's steps and what it wrote; and its code. All of it is
//! only read, but "Run again": one failed job Ferlo showed, on the user's
//! confirmed click (ADR 0007).

use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use ferlo_core::atlantis::{read_sheets, Sheets, SHEETS_QUERY};
use ferlo_core::code::{self, Code, Last};
use ferlo_core::github::Checks;
use ferlo_core::runs::{self, Check, Job, Live, Run};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::github::{self, GhError, GithubState};
use crate::repos::listed;
use crate::review::{read_repo, readable, Writing, NOT_IN_SIGHT, ODD};

/// The most of a job's log, of a plan's comments or of a branch's files that
/// is read; one longer is seen on GitHub.
pub(crate) const MAX_LOG: u64 = 24 * 1024 * 1024;
pub(crate) const LOG_TIMEOUT: Duration = Duration::from_secs(60);
pub(crate) const NO_REPO: &str = "Ferlo does not read that repository.";
const NOT_SHOWN: &str = "That job is no longer the one shown.";
const NO_LOG: &str = "GitHub did not give this job's log.";

/// The failed jobs shown here, the latest last: the only ones run again.
static FAILED: Mutex<Vec<(String, String, u64)>> = Mutex::new(Vec::new());
const KEPT_FAILED: usize = 50;

pub(crate) async fn aside<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let done = tauri::async_runtime::spawn_blocking(work).await;
    done.map_err(|e| e.to_string())?
}

/// One read of GitHub's REST API as `login`.
pub(crate) fn get(
    gh: &Path,
    login: &str,
    path: Option<String>,
    jq: Option<&str>,
) -> Result<String, String> {
    let path = path.ok_or(NO_REPO)?;
    let token = github::check_token(gh, login).map_err(|GhError(e)| e)?;
    let mut args = vec!["api", "--hostname", "github.com", "--method", "GET", &path];
    args.extend(jq.into_iter().flat_map(|jq| ["--jq", jq]));
    github::run_gh(gh, &args, Some(&token)).map_err(|GhError(e)| e)
}

/// The page of a repository Ferlo reads, or of a folder, a file or a run in it.
pub(crate) fn repo_page(app: &AppHandle, url: &str) -> bool {
    let state = app.state::<GithubState>();
    let logins = state.logins();
    ferlo_core::repos::repo_of(url)
        .is_some_and(|repo| logins.iter().any(|login| shows(&state, login, repo)))
}

/// One its lists tell of, or among its repositories as last listed (#333).
pub(crate) fn shows(state: &GithubState, login: &str, repo: &str) -> bool {
    state.has_repo(login, repo) || (state.reads(login) && listed(login, repo))
}

/// One its lists tell of, or of a pull request open here that left them: the
/// only ones whose jobs are run again.
pub(crate) fn told(state: &GithubState, login: &str, repo: &str) -> bool {
    state.has_repo(login, repo) || (state.reads(login) && read_repo(login, repo))
}

fn sees(app: &AppHandle, login: &str, repo: &str) -> bool {
    let state = app.state::<GithubState>();
    told(&state, login, repo) || shows(&state, login, repo)
}

pub(crate) fn may_read(
    app: &AppHandle,
    login: &str,
    repo: &str,
) -> Result<std::path::PathBuf, String> {
    if !sees(app, login, repo) {
        return Err(NO_REPO.into());
    }
    github::find_gh().ok_or_else(|| "GitHub CLI not found".into())
}

/// Its code: only of one its lists tell of now, or that it listed.
pub(crate) fn may_read_code(
    app: &AppHandle,
    login: &str,
    repo: &str,
) -> Result<std::path::PathBuf, String> {
    if !shows(&app.state::<GithubState>(), login, repo) {
        return Err(NO_REPO.into());
    }
    may_read(app, login, repo)
}

/// What runs now on the pull request at `url`, as `login` sees it.
#[tauri::command]
pub async fn github_live(
    app: AppHandle,
    login: String,
    url: String,
    id: String,
) -> Result<Live, String> {
    let pull = readable(&app.state::<GithubState>(), &login, &url, &id).ok_or(NOT_IN_SIGHT)?;
    aside(move || {
        let gh = github::find_gh().ok_or("GitHub CLI not found")?;
        let id = [format!(
            "id={}",
            ferlo_core::review::target(&pull).ok_or(NOT_IN_SIGHT)?
        )];
        let answer = github::graphql(&gh, &login, runs::LIVE, &id).map_err(|GhError(e)| e)?;
        runs::live(&answer, &pull.repo).ok_or_else(|| ODD.into())
    })
    .await
}

/// The Atlantis plan of the pull request at `url`, whole, out of the
/// comments of the account that runs it: never kept nor logged here.
#[tauri::command]
pub async fn github_plan(
    app: AppHandle,
    login: String,
    url: String,
    id: String,
) -> Result<Option<Sheets>, String> {
    let pull = readable(&app.state::<GithubState>(), &login, &url, &id).ok_or(NOT_IN_SIGHT)?;
    aside(move || {
        let plan = pull.plan.as_ref().ok_or(NOT_IN_SIGHT)?;
        let gh = github::find_gh().ok_or("GitHub CLI not found")?;
        let id = ferlo_core::review::target(&pull).ok_or(NOT_IN_SIGHT)?;
        let answer =
            github::graphql_most(&gh, &login, SHEETS_QUERY, &[format!("id={id}")], MAX_LOG)
                .map_err(|GhError(e)| e)?;
        let sheets = read_sheets(&answer, plan).ok_or(ODD)?;
        if let Some(sheets) = &sheets {
            crate::atlantis::keep(&login, &url, &plan.planned_at, sheets.alone.clone());
        }
        Ok(sheets)
    })
    .await
}

/// What a branch of a repository has at `path`; without one, its own branch.
#[tauri::command]
pub async fn github_code(
    app: AppHandle,
    login: String,
    repo: String,
    branch: Option<String>,
    path: String,
) -> Result<Code, String> {
    aside(move || {
        let gh = may_read_code(&app, &login, &repo)?;
        let branch = branch.as_deref();
        let fields = code::fields(&repo, branch, &path).ok_or(NO_REPO)?;
        let answer = github::graphql_most(&gh, &login, code::QUERY, &fields, MAX_LOG)
            .map_err(|GhError(e)| e)?;
        code::read(&answer, &repo, branch, &path).ok_or_else(|| ODD.into())
    })
    .await
}

/// The last commit of each of `names`, in that folder.
#[tauri::command]
pub async fn github_code_lasts(
    app: AppHandle,
    login: String,
    repo: String,
    commit: String,
    path: String,
    names: Vec<String>,
) -> Result<Vec<Last>, String> {
    aside(move || {
        let gh = may_read_code(&app, &login, &repo)?;
        let (query, fields) = code::lasts(&repo, &commit, &path, &names).ok_or(NO_REPO)?;
        let answer =
            github::graphql_most(&gh, &login, &query, &fields, MAX_LOG).map_err(|GhError(e)| e)?;
        code::read_lasts(&answer, &names).ok_or_else(|| ODD.into())
    })
    .await
}

/// A repository's latest runs.
#[tauri::command]
pub async fn github_runs(app: AppHandle, login: String, repo: String) -> Result<Vec<Run>, String> {
    aside(move || {
        let gh = may_read(&app, &login, &repo)?;
        let answer = get(&gh, &login, runs::runs_path(&repo), Some(&runs::runs_jq()))?;
        runs::read_runs(&answer, &repo).ok_or_else(|| ODD.into())
    })
    .await
}

#[derive(Serialize)]
pub struct WholeRun {
    run: Run,
    jobs: Vec<Check>,
}

/// One run of a repository, with its jobs.
#[tauri::command]
pub async fn github_run(
    app: AppHandle,
    login: String,
    repo: String,
    run: u64,
) -> Result<WholeRun, String> {
    aside(move || {
        let gh = may_read(&app, &login, &repo)?;
        let one = get(&gh, &login, runs::run_path(&repo, run), Some(runs::RUN_JQ))?;
        let jobs = get(
            &gh,
            &login,
            runs::jobs_path(&repo, run),
            Some(runs::JOBS_JQ),
        )?;
        let run = runs::read_run(&one, &repo).ok_or(ODD)?;
        let jobs = runs::read_jobs(&jobs, &repo).ok_or(ODD)?;
        Ok(WholeRun { run, jobs })
    })
    .await
}

#[derive(Serialize)]
pub struct JobShown {
    #[serde(flatten)]
    job: Job,
    /// Why what it wrote is not there, once it ended.
    #[serde(skip_serializing_if = "Option::is_none")]
    no_log: Option<String>,
}

/// One job, its steps, and what each wrote once it ended.
#[tauri::command]
pub async fn github_job(
    app: AppHandle,
    login: String,
    repo: String,
    job: u64,
) -> Result<JobShown, String> {
    aside(move || {
        let gh = may_read(&app, &login, &repo)?;
        let answer = get(&gh, &login, runs::job_path(&repo, job), None)?;
        let mut read = runs::read_job(&answer, &repo).ok_or(ODD)?;
        let mut no_log = None;
        if read.check.state != Checks::Pending && !read.steps.is_empty() {
            match log(&gh, &login, &repo, job) {
                Ok(text) => runs::give_log(&mut read.steps, &text),
                Err(why) => no_log = Some(why),
            }
        }
        if read.check.state == Checks::Failing {
            let mut failed = FAILED.lock().unwrap_or_else(|e| e.into_inner());
            let one = (login, repo, job);
            failed.retain(|other| *other != one);
            if failed.len() >= KEPT_FAILED {
                failed.remove(0);
            }
            failed.push(one);
        }
        Ok(JobShown { job: read, no_log })
    })
    .await
}

/// What a job wrote. `gh` keeps back a text with a terminal's colors unless
/// told otherwise, and an older one does not know how to be told.
fn log(gh: &Path, login: &str, repo: &str, job: u64) -> Result<String, String> {
    let path = format!("{}/logs", runs::job_path(repo, job).ok_or(NO_REPO)?);
    let token = github::check_token(gh, login).map_err(|GhError(e)| e)?;
    let args = ["api", "--hostname", "github.com", "--method", "GET", &path];
    for extra in [Some("--allow-escape-sequences"), None] {
        let args: Vec<&str> = args.into_iter().chain(extra).collect();
        let read = github::gh_output_most(gh, &args, &token, LOG_TIMEOUT, MAX_LOG);
        if let Ok((true, text, _)) = read {
            return Ok(String::from_utf8_lossy(&text).into_owned());
        }
    }
    Err(NO_LOG.into())
}

/// Runs one failed job again, and what waits for it: one Ferlo showed, as
/// the account it was shown to.
#[tauri::command]
pub async fn github_rerun(
    app: AppHandle,
    login: String,
    repo: String,
    job: u64,
) -> Result<(), String> {
    aside(move || {
        if !told(&app.state::<GithubState>(), &login, &repo) {
            return Err(NO_REPO.into());
        }
        let gh = may_read(&app, &login, &repo)?;
        let one = (login, repo, job);
        let shown = || {
            FAILED
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .contains(&one)
        };
        if !shown() {
            return Err(NOT_SHOWN.into());
        }
        let _writing = Writing::start()?;
        let (login, repo, job) = &one;
        let path = format!("{}/rerun", runs::job_path(repo, *job).ok_or(NO_REPO)?);
        let token = github::account_token(&gh, login).map_err(|GhError(e)| e)?;
        // Turned off or hidden while its token was read: nothing goes.
        if !told(&app.state::<GithubState>(), login, repo) {
            return Err(NO_REPO.into());
        }
        let args = ["api", "--hostname", "github.com", "--method", "POST", &path];
        github::run_gh(&gh, &args, Some(&token)).map_err(|GhError(e)| e)?;
        // Asked once: its next try is another job.
        FAILED
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|other| *other != one);
        Ok(())
    })
    .await
}
