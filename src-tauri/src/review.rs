//! Reviewing a pull request from its page in the island (#91), with what you
//! say on its lines (#324): a write to GitHub on a click, as the account asked for its
//! review, on a pull request Ferlo read (ADR 0007).

use crate::github::{self, GhError, GithubState};
use ferlo_core::{
    github::PullRequest,
    review::{
        self,
        notes::{self, Note, Shown},
        whole::{self, Whole},
        Verdict,
    },
    suggestion::{clean_text, TextError},
};
use std::{
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};

/// One write from the island at a time: a second click while one is on its
/// way never sends twice.
static WRITING: AtomicBool = AtomicBool::new(false);

pub(crate) struct Writing;

impl Writing {
    pub(crate) fn start() -> Result<Self, String> {
        if WRITING.swap(true, Ordering::AcqRel) {
            Err(BUSY.into())
        } else {
            Ok(Self)
        }
    }

    /// Its turn, once the write before it is done: for a reply already told
    /// "sent" (#261). At most `max`; each `gh` call has its own timeout.
    pub(crate) fn wait(max: Duration) -> Result<Self, String> {
        let start = Instant::now();
        loop {
            match Self::start() {
                Err(_) if start.elapsed() < max => std::thread::sleep(Duration::from_millis(100)),
                turn => return turn,
            }
        }
    }
}

impl Drop for Writing {
    fn drop(&mut self) {
        WRITING.store(false, Ordering::Release);
    }
}

const BUSY: &str = "Something else is being sent to GitHub.";
const NOT_ASKING: &str = "That pull request no longer asks for your review.";
pub(crate) const NOT_IN_SIGHT: &str = "That pull request is no longer in sight.";
const NOT_SEEN: &str = "See every file it changes before approving it.";
const NEW_COMMIT: &str = "It got a new commit: see what changed first.";
pub(crate) const ODD: &str = "unexpected response from gh";

/// The pull requests read whole to be shown, the last ones: what must be seen
/// of each, at which commit, before it is approved.
struct ReadHere {
    login: String,
    id: String,
    pull: PullRequest,
    head: String,
    marks: Vec<String>,
    lines: Vec<Shown>,
}
static READ: Mutex<Vec<ReadHere>> = Mutex::new(Vec::new());
const KEPT_READ: usize = 20;

/// The one `login` reads and comments on: in Ferlo's last answer, or read
/// whole here before it left it (approved, say), its page still open.
pub(crate) fn in_sight(
    state: &GithubState,
    login: &str,
    url: &str,
    id: &str,
) -> Option<PullRequest> {
    let read = || {
        let kept = READ.lock().unwrap_or_else(|e| e.into_inner());
        let read = |k: &&ReadHere| k.id == id && k.login == login && k.pull.url == url;
        kept.iter().find(read).map(|k| k.pull.clone())
    };
    // Its own lock let go first: `open_url` takes the two the other way round.
    let read = state.in_sight(login, url, id).or_else(read)?;
    state.reads(login).then_some(read)
}

/// The one `login` only reads: those, and the ones of a repository whose list
/// it opened (#333). What writes asks [`in_sight`].
pub(crate) fn readable(
    state: &GithubState,
    login: &str,
    url: &str,
    id: &str,
) -> Option<PullRequest> {
    in_sight(state, login, url, id).or_else(|| crate::repos::pull(state, login, url, id))
}

/// A page of one read whole here: it opens in the browser after it left the lists.
pub(crate) fn read_here(url: &str) -> bool {
    let kept = READ.lock().unwrap_or_else(|e| e.into_inner());
    kept.iter().any(|k| k.pull.has_page(url))
}

/// Whether `login` read one of that repository whole here: its Actions stay read too.
pub(crate) fn read_repo(login: &str, repo: &str) -> bool {
    let kept = READ.lock().unwrap_or_else(|e| e.into_inner());
    kept.iter()
        .any(|k| k.login == login && k.pull.repo.eq_ignore_ascii_case(repo))
}

/// The pull request at `url` (`id`, GitHub's own) whole, as `login` sees it.
#[tauri::command]
pub async fn github_pull(
    app: AppHandle,
    login: String,
    url: String,
    id: String,
) -> Result<Whole, String> {
    let state = app.state::<GithubState>();
    let pull = readable(&state, &login, &url, &id).ok_or(NOT_IN_SIGHT)?;
    let only_read = in_sight(&state, &login, &url, &id).is_none();
    tauri::async_runtime::spawn_blocking(move || {
        let gh = github::find_gh().ok_or("GitHub CLI not found")?;
        let read = read(&gh, &login, &pull)?;
        // Kept, it would be one to comment on and to merge.
        if only_read {
            return Ok(read);
        }
        let mut kept = READ.lock().unwrap_or_else(|e| e.into_inner());
        kept.retain(|k| !(k.id == id && k.login == login));
        if kept.len() >= KEPT_READ {
            kept.remove(0);
        }
        kept.push(ReadHere {
            login,
            id,
            pull,
            head: read.live.head.clone(),
            marks: read.marks(),
            lines: read.shown(),
        });
        Ok(read)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Only reads. Its files are the latest commit's, whichever it is: read
/// again when another came while they were.
fn read(gh: &Path, login: &str, pull: &PullRequest) -> Result<Whole, String> {
    let id = [format!("id={}", review::target(pull).ok_or(NOT_IN_SIGHT)?)];
    let token = github::account_token(gh, login).map_err(|GhError(e)| e)?;
    let ask = |query| github::graphql_with(gh, &token, query, &id).map_err(|GhError(e)| e);
    for _ in 0..2 {
        let answer = ask(whole::QUERY)?;
        let mut files = Vec::new();
        for page in 1..=whole::MAX_FILE_PAGES {
            let path = whole::files_path(pull, page).ok_or(NOT_IN_SIGHT)?;
            let args = [
                "api",
                "--hostname",
                "github.com",
                "--method",
                "GET",
                &path,
                "--jq",
                whole::FILES_JQ,
            ];
            let some = github::run_gh(gh, &args, Some(&token)).map_err(|GhError(e)| e)?;
            let some = whole::read_files(&some).ok_or(ODD)?;
            let last = (some.len() as u64) < whole::FILES_PER_PAGE;
            files.extend(some);
            if last {
                break;
            }
        }
        let head = whole::head(&answer).ok_or(ODD)?;
        if whole::head(&ask(whole::HEAD)?).as_ref() == Some(&head) {
            return whole::read(&answer, files, pull).ok_or_else(|| ODD.into());
        }
    }
    Err("It is getting new commits now: try again in a moment.".into())
}

/// `text` on the conversation of the pull request at `url`, as `login`.
#[tauri::command]
pub async fn github_comment(
    app: AppHandle,
    login: String,
    url: String,
    id: String,
    text: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let text = clean_text(&text).map_err(|e| e.to_string())?;
        let state = app.state::<GithubState>();
        let pull = in_sight(&state, &login, &url, &id).ok_or(NOT_IN_SIGHT)?;
        let _writing = Writing::start()?;
        let gh = github::find_gh().ok_or("GitHub CLI not found")?;
        say(&gh, &login, &pull, &text, || {
            in_sight(&state, &login, &url, &id)
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The comment, made as `login`, on GitHub's own id for `pull`.
fn say(
    gh: &Path,
    login: &str,
    pull: &PullRequest,
    text: &str,
    now: impl Fn() -> Option<PullRequest>,
) -> Result<(), String> {
    let id = review::target(pull).ok_or(NOT_IN_SIGHT)?;
    let token = github::account_token(gh, login).map_err(|GhError(e)| e)?;
    if now().is_none() {
        return Err(NOT_IN_SIGHT.into());
    }
    let fields = [format!("id={id}"), format!("body={text}")];
    let made = github::graphql_with(gh, &token, ferlo_core::reply::COMMENT, &fields)
        .map_err(|GhError(e)| e)?;
    if ferlo_core::reply::commented(&made, id) {
        Ok(())
    } else {
        Err(ODD.into())
    }
}

/// Reviews the pull request at `url` the page showed (`id`, GitHub's own) with
/// `text` and the `notes` on its lines, as `login`. An approval is of the commit
/// `head`, once every file Ferlo read of it was `seen`; notes are on its lines.
#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn github_review(
    app: AppHandle,
    login: String,
    url: String,
    id: String,
    verdict: Verdict,
    text: String,
    head: String,
    seen: Vec<String>,
    notes: Vec<Note>,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let approves = verdict == Verdict::Approve;
        let commit = if approves {
            Some(may_approve(&login, &id, &head, &seen)?)
        } else {
            None
        };
        let notes = on_lines(&login, &id, &head, notes)?;
        let commit = commit.or((!notes.is_empty()).then_some(head.as_str()));
        send(&app, &login, &url, &id, verdict, &text, commit, &notes)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The commit an approval is of: the one read whole here, every file seen.
fn may_approve<'a>(
    login: &str,
    id: &str,
    head: &'a str,
    seen: &[String],
) -> Result<&'a str, String> {
    let kept = READ.lock().unwrap_or_else(|e| e.into_inner());
    let read = kept.iter().find(|k| k.id == id && k.login == login);
    match read {
        Some(read) if read.head != head => Err(NEW_COMMIT.into()),
        Some(read) if whole::all_seen(&read.marks, seen) => Ok(head),
        _ => Err(NOT_SEEN.into()),
    }
}

/// `notes`, each on a line of what was read whole here, still at `head`.
fn on_lines(login: &str, id: &str, head: &str, notes: Vec<Note>) -> Result<Vec<Note>, String> {
    if notes.is_empty() {
        return Ok(notes);
    }
    let kept = READ.lock().unwrap_or_else(|e| e.into_inner());
    let read = kept.iter().find(|k| k.id == id && k.login == login);
    let read = read.ok_or(NOT_IN_SIGHT)?;
    if read.head != head {
        return Err(NEW_COMMIT.into());
    }
    notes::checked(notes, &read.lines).map_err(|e| e.to_string())
}

#[allow(clippy::too_many_arguments)]
fn send(
    app: &AppHandle,
    login: &str,
    url: &str,
    id: &str,
    verdict: Verdict,
    text: &str,
    commit: Option<&str>,
    notes: &[Note],
) -> Result<(), String> {
    let body = review::body(verdict, text, !notes.is_empty()).map_err(|e| e.to_string())?;
    // Only one Ferlo read as asking this account for its review, the one
    // the box showed: never an address the page made up, nor another pull
    // request at it since.
    let state = app.state::<GithubState>();
    let pull = state.asking(login, url, id).ok_or(NOT_ASKING)?;
    let _writing = Writing::start()?;
    let gh = github::find_gh().ok_or("GitHub CLI not found")?;
    let words = Words {
        body: body.as_deref(),
        notes,
    };
    post(&gh, login, verdict, words, commit, &pull, || {
        state.asking(login, url, id)
    })
}

/// What a review says: on the pull request, and on its lines.
#[derive(Clone, Copy, Default)]
struct Words<'a> {
    body: Option<&'a str>,
    notes: &'a [Note],
}

/// The review, made as `login`, on GitHub's own id for `pull`; `now` is
/// what Ferlo reads at that address by then. With a `commit`, it goes only
/// while that is still the latest, and names it: one pushed in the second
/// between is not what was approved, nor has it the lines commented on.
fn post(
    gh: &Path,
    login: &str,
    verdict: Verdict,
    words: Words,
    commit: Option<&str>,
    pull: &PullRequest,
    now: impl Fn() -> Option<PullRequest>,
) -> Result<(), String> {
    let id = review::target(pull).ok_or(NOT_ASKING)?;
    let token = github::account_token(gh, login).map_err(|GhError(e)| e)?;
    // Turned off, hidden, answered elsewhere, or another pull request at
    // that address while the token was read: nothing goes.
    if now().is_none_or(|again| again.node_id != id) {
        return Err(NOT_ASKING.into());
    }
    let mut fields = vec![format!("id={id}")];
    if let Some(commit) = commit {
        let head =
            github::graphql_with(gh, &token, whole::HEAD, &fields).map_err(|GhError(e)| e)?;
        if whole::head(&head).as_deref() != Some(commit) {
            return Err(NEW_COMMIT.into());
        }
        fields.push(format!("commit={commit}"));
    }
    fields.push(format!("event={}", verdict.event()));
    fields.extend(words.body.map(|body| format!("body={body}")));
    fields.extend(notes::fields(words.notes));
    let response = github::graphql_with(gh, &token, &notes::mutation(words.notes), &fields)
        .map_err(|GhError(e)| e)?;
    if review::reviewed(&response, verdict, pull) {
        Ok(())
    } else {
        Err("unexpected response from gh".into())
    }
}

const NOT_YOURS: &str = "That pull request is no longer one of your open ones.";
/// The request was taken back, but its comment could not be.
const NOTE_STAYED: &str = "note stayed";

/// Who can review `login`'s own pull request at `url` (`id`, GitHub's own),
/// GitHub's suggestions first, and who of its repository matches `query`:
/// only what was typed goes to GitHub (decision 64).
#[tauri::command]
pub async fn github_reviewers(
    app: AppHandle,
    login: String,
    url: String,
    id: String,
    query: String,
) -> Result<review::Reviewers, String> {
    let pull = app
        .state::<GithubState>()
        .yours(&login, &url, &id)
        .ok_or(NOT_YOURS)?;
    let words = ferlo_core::people::find_words(&query).unwrap_or_default();
    tauri::async_runtime::spawn_blocking(move || {
        let gh = github::find_gh().ok_or("GitHub CLI not found")?;
        let (owner, name) = pull.repo.split_once('/').ok_or(NOT_YOURS)?;
        let fields = [
            format!("id={id}"),
            format!("o={owner}"),
            format!("n={name}"),
            format!("q={words}"),
        ];
        let answer = github::graphql(&gh, &login, review::REVIEWERS_QUERY, &fields)
            .map_err(|GhError(e)| e)?;
        review::parse_reviewers(&answer, &login).ok_or_else(|| "unexpected response from gh".into())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// What asking a review did: whether its note, when there was one, went
/// too, as a comment on the pull request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Asked {
    pub note: bool,
}

/// A review the island asked (21/12): Undo takes back only this request,
/// to these people, and only the note Ferlo itself left with it.
struct AskedHere {
    login: String,
    url: String,
    reviewers: Vec<String>,
    note: Option<u64>,
}
static ASKED: Mutex<Vec<AskedHere>> = Mutex::new(Vec::new());
/// Requests kept for Undo: its toast lasts seconds.
const KEPT_ASKED: usize = 20;

/// Asks `reviewers` to review `login`'s own pull request at `url`, as
/// `login`, once the island's question named them and that pull request;
/// `note`, when not empty, goes after it as a comment of `login`'s.
#[tauri::command]
pub async fn github_ask_review(
    app: AppHandle,
    login: String,
    url: String,
    id: String,
    reviewers: Vec<String>,
    note: Option<String>,
) -> Result<Asked, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<GithubState>();
        let pull = state.yours(&login, &url, &id).ok_or(NOT_YOURS)?;
        let who = review::reviewers_to_ask(&reviewers, &login).ok_or("invalid reviewers")?;
        // Checked before anything goes: a note too long sends nothing.
        let note = match note.as_deref().map(clean_text) {
            None | Some(Err(TextError::Empty)) => None,
            Some(Ok(text)) => Some(text),
            Some(Err(TextError::TooLong)) => return Err("note too long".into()),
        };
        let _writing = Writing::start()?;
        let gh = github::find_gh().ok_or("GitHub CLI not found")?;
        ask(&gh, &login, &pull, &who, || state.yours(&login, &url, &id))?;
        let made = note
            .as_deref()
            .and_then(|note| comment(&gh, &login, &pull, note));
        let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
        asked.retain(|a| {
            !(a.login == login && a.url == pull.url && review::same_reviewers(&a.reviewers, &who))
        });
        if asked.len() >= KEPT_ASKED {
            asked.remove(0);
        }
        asked.push(AskedHere {
            login: login.clone(),
            url: pull.url.clone(),
            reviewers: who.clone(),
            note: made,
        });
        Ok(Asked {
            note: note.is_none() || made.is_some(),
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Undo, a moment after a review was asked from the island: takes back
/// the request to `reviewers` on `login`'s own pull request, and the note
/// Ferlo left with it, if any.
#[tauri::command]
pub async fn github_unask_review(
    app: AppHandle,
    login: String,
    url: String,
    id: String,
    reviewers: Vec<String>,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<GithubState>();
        let pull = state.yours(&login, &url, &id).ok_or(NOT_YOURS)?;
        let who = review::reviewers_to_ask(&reviewers, &login).ok_or("invalid reviewers")?;
        let _writing = Writing::start()?;
        let gh = github::find_gh().ok_or("GitHub CLI not found")?;
        // Only a request the island made, to exactly these people.
        let note = {
            let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
            let at = asked
                .iter()
                .position(|a| {
                    a.login == login
                        && a.url == pull.url
                        && review::same_reviewers(&a.reviewers, &who)
                })
                .ok_or("not asked here")?;
            asked.remove(at).note
        };
        unask(&gh, &login, &pull, &who, note, || {
            state.yours(&login, &url, &id)
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The approval of `who` asked on pull request `number` of `repo`, which
/// Ferlo itself just made (`pull.rs`): it is not among the ones read yet.
pub(crate) fn ask_on(
    gh: &Path,
    login: &str,
    repo: &str,
    number: u64,
    who: &[String],
    stopped: &dyn Fn() -> bool,
) -> Result<(), String> {
    let who = review::reviewers_to_ask(who, login).ok_or("invalid reviewers")?;
    let pull = PullRequest {
        repo: repo.to_owned(),
        number,
        ..PullRequest::default()
    };
    ask(gh, login, &pull, &who, || {
        (!stopped()).then(|| pull.clone())
    })
}

/// `text` as a comment on `pull`'s conversation, as `login`: GitHub's id
/// for it, or none when it did not go.
fn comment(gh: &Path, login: &str, pull: &PullRequest, text: &str) -> Option<u64> {
    let path = review::comment_path(pull)?;
    let token = github::account_token(gh, login).ok()?;
    let body = format!("body={text}");
    let args = [
        "api",
        "--hostname",
        "github.com",
        "--method",
        "POST",
        &path,
        "-f",
        &body,
    ];
    let response = github::run_gh(gh, &args, Some(&token)).ok()?;
    review::commented(&response, pull)
}

/// Takes the request to `who` back, then `note`, Ferlo's comment, if any.
fn unask(
    gh: &Path,
    login: &str,
    pull: &PullRequest,
    who: &[String],
    note: Option<u64>,
    now: impl Fn() -> Option<PullRequest>,
) -> Result<(), String> {
    let path = review::request_path(pull).ok_or(NOT_YOURS)?;
    let token = github::account_token(gh, login).map_err(|GhError(e)| e)?;
    if now().is_none_or(|again| again.node_id != pull.node_id) {
        return Err(NOT_YOURS.into());
    }
    let fields: Vec<String> = who.iter().map(|l| format!("reviewers[]={l}")).collect();
    let mut args = vec![
        "api",
        "--hostname",
        "github.com",
        "--method",
        "DELETE",
        &path,
    ];
    for field in &fields {
        args.extend(["-f", field]);
    }
    let response = github::run_gh(gh, &args, Some(&token)).map_err(|GhError(e)| e)?;
    if !review::unrequested(&response, pull, who) {
        return Err("unexpected response from gh".into());
    }
    let Some(path) = note.and_then(|id| review::comment_delete_path(pull, id)) else {
        return Ok(());
    };
    github::run_gh(
        gh,
        &[
            "api",
            "--hostname",
            "github.com",
            "--method",
            "DELETE",
            &path,
        ],
        Some(&token),
    )
    .map(|_| ())
    .map_err(|_| NOTE_STAYED.into())
}

/// The request, made as `login` on `pull`; `now` is what Ferlo reads at its
/// address by then.
fn ask(
    gh: &Path,
    login: &str,
    pull: &PullRequest,
    who: &[String],
    now: impl Fn() -> Option<PullRequest>,
) -> Result<(), String> {
    let path = review::request_path(pull).ok_or(NOT_YOURS)?;
    let token = github::account_token(gh, login).map_err(|GhError(e)| e)?;
    if now().is_none_or(|again| again.node_id != pull.node_id) {
        return Err(NOT_YOURS.into());
    }
    // `-f` sends each as a string, as it is; `reviewers[]` makes the list.
    let fields: Vec<String> = who.iter().map(|l| format!("reviewers[]={l}")).collect();
    let mut args = vec!["api", "--hostname", "github.com", "--method", "POST", &path];
    for field in &fields {
        args.extend(["-f", field]);
    }
    let response = github::run_gh(gh, &args, Some(&token)).map_err(|GhError(e)| e)?;
    if review::requested(&response, pull, who) {
        Ok(())
    } else {
        Err("unexpected response from gh".into())
    }
}

/// A review request, for the tests here and in `github.rs`.
#[cfg(test)]
pub(crate) fn asked() -> PullRequest {
    PullRequest {
        repo: "acme/infra-live".into(),
        number: 412,
        title: "Fila de jobs".into(),
        url: "https://github.com/acme/infra-live/pull/412".into(),
        draft: false,
        author: Some("ana".into()),
        checks: ferlo_core::github::Checks::Pending,
        review: ferlo_core::github::Review::Required,
        updated_at: String::new(),
        plan: None,
        head: String::new(),
        head_oid: String::new(),
        requested_at: None,
        requested_by: Some("ana".into()),
        node_id: "PR_kwDOA1b2c35Rja3q".into(),
        additions: 120,
        deletions: 30,
        files: 4,
        check_runs: Vec::new(),
        approved_by: Vec::new(),
        approved_at: None,
        changes: Vec::new(),
        merged_at: None,
        merged_by: None,
        base: None,
        ..PullRequest::default()
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::suggestion::tests::{calls, fake_gh};

    const MADE: &str = r#"{"data":{"addPullRequestReview":{"pullRequestReview":{"state":"APPROVED","pullRequest":{"id":"PR_kwDOA1b2c35Rja3q"}}}}}"#;

    fn said(body: &str) -> Words<'_> {
        Words {
            body: Some(body),
            notes: &[],
        }
    }

    #[test]
    fn a_review_is_one_write_to_the_pull_requests_own_id_as_the_named_account() {
        let gh = fake_gh(MADE);
        let body = "@file {owner} $id\n\nBoa!";
        assert_eq!(
            post(
                &gh,
                "voce",
                Verdict::Approve,
                said(body),
                None,
                &asked(),
                || Some(asked())
            ),
            Ok(())
        );
        let calls = calls(&gh);
        assert_eq!(calls.matches("call\n").count(), 2, "{calls}");
        // The token is read with none in hand, and only the write carries it.
        assert!(calls.contains(
            "[auth]\n[token]\n[--hostname]\n[github.com]\n[--user]\n[voce]\ntoken=none\n"
        ));
        assert!(calls.contains(&format!(
            "[api]\n[graphql]\n[--hostname]\n[github.com]\n[-f]\n[query={}]\n\
             [-f]\n[id=PR_kwDOA1b2c35Rja3q]\n[-f]\n[event=APPROVE]\n[-f]\n[body={body}]\n\
             token=gho_fake123\n",
            review::MUTATION
        )));
        let _ = std::fs::remove_dir_all(gh.parent().unwrap());
    }

    #[test]
    fn an_approval_without_words_goes_with_none() {
        let gh = fake_gh(MADE);
        assert_eq!(
            post(
                &gh,
                "voce",
                Verdict::Approve,
                Words::default(),
                None,
                &asked(),
                || { Some(asked()) }
            ),
            Ok(())
        );
        let calls = calls(&gh);
        assert!(
            calls.contains("[event=APPROVE]\ntoken=gho_fake123\n"),
            "{calls}"
        );
        let _ = std::fs::remove_dir_all(gh.parent().unwrap());
    }

    #[test]
    fn an_approval_names_the_commit_that_was_seen_and_none_goes_once_another_came() {
        let head = "c".repeat(40);
        let gh = fake_gh(&MADE.replace(
            r#"{"data":{"#,
            &format!(r#"{{"data":{{"node":{{"headRefOid":"{head}"}},"#),
        ));
        let approve = |commit: &str| {
            post(
                &gh,
                "voce",
                Verdict::Approve,
                said("b"),
                Some(commit),
                &asked(),
                || Some(asked()),
            )
        };
        assert_eq!(approve(&"d".repeat(40)), Err(NEW_COMMIT.into()));
        assert!(!calls(&gh).contains("mutation"));
        assert_eq!(approve(&head), Ok(()));
        assert!(calls(&gh).contains(&format!(
            "[-f]\n[id=PR_kwDOA1b2c35Rja3q]\n[-f]\n[commit={head}]\n[-f]\n[event=APPROVE]\n[-f]\n[body=b]\n"
        )));
        let _ = std::fs::remove_dir_all(gh.parent().unwrap());
    }

    #[test]
    fn a_pull_request_is_approved_only_once_all_ferlo_read_of_it_was_seen() {
        let head = "e".repeat(40);
        let gh = fake_gh(&format!(
            r#"{{"data":{{"node":{{"headRefOid":"{head}","changedFiles":1}}}}}}"#
        ));
        let file = format!(
            r#"[{{"filename":"a.ts","status":"added","sha":"{head}","additions":1,"deletions":0,"patch":"@@ -0,0 +1 @@\n+a"}}]"#
        );
        std::fs::write(gh.with_file_name("files.json"), file).unwrap();
        let whole = read(&gh, "voce", &asked()).unwrap();
        // Its commit is read before its files, and again after them.
        let calls = calls(&gh);
        assert_eq!(calls.matches("[graphql]").count(), 2, "{calls}");
        assert!(calls.contains("[repos/acme/infra-live/pulls/412/files?per_page=100&page=1]"));
        assert!(!calls.contains("mutation") && !calls.contains("POST"));
        let seen = whole.marks();
        let may = |head: &str, seen: &[String]| {
            may_approve("voce", "PR_seen", head, seen).map(str::to_owned)
        };
        // Never read here: nothing the page says makes it seen.
        assert_eq!(may(&head, &seen), Err(NOT_SEEN.into()));
        READ.lock().unwrap().push(ReadHere {
            login: "voce".into(),
            id: "PR_seen".into(),
            pull: asked(),
            head: whole.live.head.clone(),
            marks: whole.marks(),
            lines: whole.shown(),
        });
        assert_eq!(may(&head, &[]), Err(NOT_SEEN.into()));
        assert_eq!(may(&"f".repeat(40), &seen), Err(NEW_COMMIT.into()));
        assert_eq!(may(&head, &seen), Ok(head.clone()));
        // A comment on a line, only one of that commit that was read.
        let on = |id: &str, head: &str, line| {
            let note = Note {
                path: "a.ts".into(),
                side: notes::Side::Is,
                line,
                text: "Oi".into(),
            };
            on_lines("voce", id, head, vec![note]).map(|notes| notes.len())
        };
        assert_eq!(on("PR_seen", &head, 1), Ok(1));
        assert!(on("PR_seen", &head, 2).is_err());
        assert_eq!(on("PR_seen", &"f".repeat(40), 1), Err(NEW_COMMIT.into()));
        assert_eq!(on("PR_other", &head, 1), Err(NOT_IN_SIGHT.into()));
        let _ = std::fs::remove_dir_all(gh.parent().unwrap());
    }

    #[test]
    fn a_comment_goes_to_the_pull_requests_own_id_and_nowhere_once_it_left() {
        let gh = fake_gh(
            r#"{"data":{"addComment":{"subject":{"id":"PR_kwDOA1b2c35Rja3q"},"commentEdge":{"node":{"id":"IC_1"}}}}}"#,
        );
        assert_eq!(
            say(&gh, "voce", &asked(), "Oi", || None),
            Err(NOT_IN_SIGHT.into())
        );
        assert!(!calls(&gh).contains("[api]"));
        assert_eq!(say(&gh, "voce", &asked(), "Oi", || Some(asked())), Ok(()));
        assert!(calls(&gh).contains("[-f]\n[id=PR_kwDOA1b2c35Rja3q]\n[-f]\n[body=Oi]\n"));
        let _ = std::fs::remove_dir_all(gh.parent().unwrap());
    }

    #[test]
    fn what_is_said_on_lines_goes_in_the_reviews_one_write_at_the_commit_read() {
        let head = "c".repeat(40);
        let gh = fake_gh(
            &MADE
                .replace(
                    r#"{"data":{"#,
                    &format!(r#"{{"data":{{"node":{{"headRefOid":"{head}"}},"#),
                )
                .replace("APPROVED", "COMMENTED"),
        );
        let notes = [Note {
            path: "src/a.ts".into(),
            side: notes::Side::Is,
            line: 8,
            text: "@file {owner}".into(),
        }];
        let words = Words {
            body: None,
            notes: &notes,
        };
        let sent = |commit: &str| {
            post(
                &gh,
                "voce",
                Verdict::Comment,
                words,
                Some(commit),
                &asked(),
                || Some(asked()),
            )
        };
        assert_eq!(sent(&"d".repeat(40)), Err(NEW_COMMIT.into()));
        assert!(!calls(&gh).contains("mutation"));
        assert_eq!(sent(&head), Ok(()));
        let calls = calls(&gh);
        assert_eq!(calls.matches("mutation").count(), 1, "{calls}");
        assert!(calls.contains(&format!(
            "[commit={head}]\n[-f]\n[event=COMMENT]\n[-f]\n[p0=src/a.ts]\n[-f]\n[t0=@file {{owner}}]\n"
        )));
        let _ = std::fs::remove_dir_all(gh.parent().unwrap());
    }

    #[test]
    fn an_answer_that_is_not_that_review_fails() {
        let gh = fake_gh(MADE);
        // Asked for changes, GitHub says approved: not what was sent.
        assert_eq!(
            post(
                &gh,
                "voce",
                Verdict::RequestChanges,
                said("b"),
                None,
                &asked(),
                || { Some(asked()) }
            ),
            Err("unexpected response from gh".into())
        );
        assert_eq!(
            post(
                &gh,
                "-x",
                Verdict::Approve,
                said("b"),
                None,
                &asked(),
                || Some(asked())
            ),
            Err("invalid GitHub login".into())
        );
        let _ = std::fs::remove_dir_all(gh.parent().unwrap());
    }

    #[test]
    fn a_request_gone_or_moved_while_the_token_was_read_sends_nothing() {
        let gh = fake_gh(MADE);
        let mut other = asked();
        other.node_id = "PR_kwDOOther".into();
        for now in [None, Some(other)] {
            assert_eq!(
                post(
                    &gh,
                    "voce",
                    Verdict::Approve,
                    said("b"),
                    None,
                    &asked(),
                    || now.clone()
                ),
                Err(NOT_ASKING.into())
            );
        }
        // Nor without GitHub's id for it: no token read either.
        let mut unknown = asked();
        unknown.node_id = String::new();
        assert_eq!(
            post(
                &gh,
                "voce",
                Verdict::Approve,
                said("b"),
                None,
                &unknown,
                || Some(unknown.clone())
            ),
            Err(NOT_ASKING.into())
        );
        let calls = calls(&gh);
        assert!(!calls.contains("[api]"), "{calls}");
        assert_eq!(calls.matches("[auth]").count(), 2, "{calls}");
        let _ = std::fs::remove_dir_all(gh.parent().unwrap());
    }

    #[test]
    fn a_review_is_asked_in_one_post_to_your_pull_request_as_its_account() {
        let gh =
            fake_gh(r#"{"number":412,"requested_reviewers":[{"login":"ana"},{"login":"bruno"}]}"#);
        let who = ["ana".to_owned(), "bruno".to_owned()];
        assert_eq!(ask(&gh, "voce", &asked(), &who, || Some(asked())), Ok(()));
        let calls = calls(&gh);
        assert_eq!(calls.matches("call\n").count(), 2, "{calls}");
        assert!(calls.contains(
            "[api]\n[--hostname]\n[github.com]\n[--method]\n[POST]\n\
             [repos/acme/infra-live/pulls/412/requested_reviewers]\n\
             [-f]\n[reviewers[]=ana]\n[-f]\n[reviewers[]=bruno]\ntoken=gho_fake123\n"
        ));
        let _ = std::fs::remove_dir_all(gh.parent().unwrap());
    }

    #[test]
    fn a_note_goes_as_a_comment_of_the_same_account() {
        let gh = fake_gh(
            r#"{"id":77,"issue_url":"https://api.github.com/repos/acme/infra-live/issues/412"}"#,
        );
        assert_eq!(comment(&gh, "voce", &asked(), "Olha o job novo"), Some(77));
        assert!(calls(&gh).contains(
            "[api]\n[--hostname]\n[github.com]\n[--method]\n[POST]\n\
             [repos/acme/infra-live/issues/412/comments]\n[-f]\n[body=Olha o job novo]\ntoken=gho_fake123\n"
        ));
        let _ = std::fs::remove_dir_all(gh.parent().unwrap());
    }

    #[test]
    fn undo_takes_the_request_back_and_then_only_ferlos_note() {
        let gh = fake_gh(r#"{"number":412,"requested_reviewers":[]}"#);
        let who = ["ana".to_owned()];
        assert_eq!(
            unask(&gh, "voce", &asked(), &who, Some(77), || Some(asked())),
            Ok(())
        );
        let calls = calls(&gh);
        assert!(calls.contains(
            "[api]\n[--hostname]\n[github.com]\n[--method]\n[DELETE]\n\
             [repos/acme/infra-live/pulls/412/requested_reviewers]\n[-f]\n[reviewers[]=ana]\ntoken=gho_fake123\n"
        ));
        assert!(calls.contains(
            "[api]\n[--hostname]\n[github.com]\n[--method]\n[DELETE]\n\
             [repos/acme/infra-live/issues/comments/77]\ntoken=gho_fake123\n"
        ));
        let _ = std::fs::remove_dir_all(gh.parent().unwrap());
    }

    #[test]
    fn undo_on_a_pull_request_gone_or_still_asking_them_takes_nothing_else() {
        let gh = fake_gh(r#"{"number":412,"requested_reviewers":[{"login":"ana"}]}"#);
        let who = ["ana".to_owned()];
        assert_eq!(
            unask(&gh, "voce", &asked(), &who, Some(77), || Some(asked())),
            Err("unexpected response from gh".into())
        );
        assert_eq!(
            unask(&gh, "voce", &asked(), &who, Some(77), || None),
            Err(NOT_YOURS.into())
        );
        let calls = calls(&gh);
        assert!(!calls.contains("comments/77"), "{calls}");
        assert_eq!(calls.matches("[DELETE]").count(), 1, "{calls}");
        let _ = std::fs::remove_dir_all(gh.parent().unwrap());
    }

    #[test]
    fn a_pull_request_gone_while_the_token_was_read_asks_nobody() {
        let gh = fake_gh(r#"{"number":412,"requested_reviewers":[{"login":"ana"}]}"#);
        let who = ["ana".to_owned()];
        assert_eq!(
            ask(&gh, "voce", &asked(), &who, || None),
            Err(NOT_YOURS.into())
        );
        assert!(!calls(&gh).contains("[api]"));
        // GitHub's answer without one of them: not what was asked.
        let both = ["ana".to_owned(), "bruno".to_owned()];
        assert_eq!(
            ask(&gh, "voce", &asked(), &both, || Some(asked())),
            Err("unexpected response from gh".into())
        );
        let _ = std::fs::remove_dir_all(gh.parent().unwrap());
    }

    #[test]
    fn a_second_write_waits_for_the_first() {
        let first = Writing::start().unwrap();
        assert_eq!(Writing::start().err().as_deref(), Some(BUSY));
        // A reply waits its turn, for a while.
        assert_eq!(
            Writing::wait(Duration::from_millis(150)).err().as_deref(),
            Some(BUSY)
        );
        let done = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            drop(first);
        });
        assert!(Writing::wait(Duration::from_secs(5)).is_ok());
        done.join().unwrap();
        assert!(Writing::start().is_ok());
    }
}
