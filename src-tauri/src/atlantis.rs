//! Asking Atlantis from the island (#163): `atlantis plan`, or `atlantis
//! apply` once confirmed, as a comment on the pull request, on a click, as
//! the account the island named, for the plan it showed (ADR 0007).
//! Atlantis decides the rest: its rules still stand.

use crate::{
    github::{self, GhError, GithubState},
    review::Writing,
};
use ferlo_core::{
    atlantis::{
        ask::{self, Ask},
        Alone,
    },
    reply,
};
use std::{path::Path, sync::Mutex};
use tauri::{AppHandle, Manager};

const MOVED: &str = "That plan moved on GitHub since.";

/// The projects of the last plans read whole for their tab: what one alone is
/// asked by.
struct Read {
    login: String,
    url: String,
    planned_at: String,
    alone: Vec<Alone>,
}
static READ: Mutex<Vec<Read>> = Mutex::new(Vec::new());
const KEPT: usize = 20;

/// Keeps them, for the plan of `planned_at`.
pub(crate) fn keep(login: &str, url: &str, planned_at: &str, alone: Vec<Alone>) {
    let mut kept = READ.lock().unwrap_or_else(|e| e.into_inner());
    kept.retain(|k| !(k.url == url && k.login == login));
    if kept.len() >= KEPT {
        kept.remove(0);
    }
    kept.push(Read {
        login: login.into(),
        url: url.into(),
        planned_at: planned_at.into(),
        alone,
    });
}

fn kept(login: &str, url: &str, planned_at: &str) -> Vec<Alone> {
    let kept = READ.lock().unwrap_or_else(|e| e.into_inner());
    let one = kept
        .iter()
        .find(|k| k.url == url && k.login == login && k.planned_at == planned_at);
    one.map(|k| k.alone.clone()).unwrap_or_default()
}

/// Asks Atlantis for `ask` on the pull request at `url`, as `login`: the
/// plan it showed (`planned_at`), all of it or one project (`project`,
/// Atlantis's id for it).
#[tauri::command]
pub async fn github_atlantis(
    app: AppHandle,
    login: String,
    url: String,
    planned_at: String,
    ask: Ask,
    project: Option<String>,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<GithubState>();
        // Only a pull request Ferlo reads for that account, with that plan
        // still on it: never an address the page made up, nor words it wrote.
        let place = || {
            // Its own lock let go first.
            let alone = kept(&login, &url, &planned_at);
            state.atlantis_place(&login, &url, &planned_at, ask, project.as_deref(), &alone)
        };
        let (id, body) = place().ok_or(MOVED)?;
        let _writing = Writing::start()?;
        let gh = github::find_gh().ok_or("GitHub CLI not found")?;
        post(&gh, &login, &id, &body, &planned_at, place)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The comment, made as `login` on GitHub's own id for the pull request,
/// for the plan of `planned_at`; `now` is where and what Ferlo reads for it
/// by then.
fn post(
    gh: &Path,
    login: &str,
    id: &str,
    body: &str,
    planned_at: &str,
    now: impl Fn() -> Option<(String, String)>,
) -> Result<(), String> {
    let token = github::account_token(gh, login).map_err(|GhError(e)| e)?;
    // Turned off, hidden, another plan, or another pull request at that
    // address while the token or the plan was read: nothing goes.
    let moved = || now().is_none_or(|again| again.0 != id || again.1 != body);
    if moved() {
        return Err(MOVED.into());
    }
    // `-f` sends each value as a string, as it is: no `@file`, no placeholders.
    let id_field = format!("id={id}");
    // Ferlo's read may be seconds old, and Atlantis acts on its latest plan:
    // GitHub's own word, just now, that it is still the one shown.
    let latest = format!("query={}", ask::LATEST);
    let read = [
        "api",
        "--hostname",
        "github.com",
        "graphql",
        "-f",
        &latest,
        "-f",
        &id_field,
    ];
    let response = github::run_gh(gh, &read, Some(&token)).map_err(|GhError(e)| e)?;
    if !ask::still_latest(&response, planned_at) || moved() {
        return Err(MOVED.into());
    }
    let query = format!("query={}", reply::COMMENT);
    let body_field = format!("body={body}");
    let args = [
        "api",
        "--hostname",
        "github.com",
        "graphql",
        "-f",
        &query,
        "-f",
        &id_field,
        "-f",
        &body_field,
    ];
    let response = github::run_gh(gh, &args, Some(&token)).map_err(|GhError(e)| e)?;
    if reply::commented(&response, id) {
        Ok(())
    } else {
        Err("unexpected response from gh".into())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::suggestion::tests::{calls, fake_gh};

    const ID: &str = "PR_kwDOA1b2c35Rja3q";
    const AT: &str = "2026-11-25T10:00:00Z";

    /// GitHub's answer to the read and to the comment at once: the fake
    /// `gh` gives every call the same, each reads its own part.
    fn made(latest: &str, on: &str) -> String {
        serde_json::json!({"data": {
            "node": {"commits": {"nodes": [{"commit": {"status": {"context": {"createdAt": latest}}}}]}},
            "addComment": {"subject": {"id": on}, "commentEdge": {"node": {"id": "IC_kwDOA1b2c36Xa"}}},
        }})
        .to_string()
    }

    fn here(body: &str) -> Option<(String, String)> {
        Some((ID.into(), body.into()))
    }

    #[test]
    fn an_apply_is_one_comment_on_the_pull_requests_own_id_as_the_named_account() {
        let gh = fake_gh(&made(AT, ID));
        let body = "atlantis apply -p prod_iam";
        assert_eq!(post(&gh, "voce", ID, body, AT, || here(body)), Ok(()));
        let calls = calls(&gh);
        assert_eq!(calls.matches("call\n").count(), 3, "{calls}");
        // The token is read with none in hand; the plan read again and the
        // comment carry it.
        assert!(calls.contains(
            "[auth]\n[token]\n[--hostname]\n[github.com]\n[--user]\n[voce]\ntoken=none\n"
        ));
        assert!(calls.contains(&format!(
            "[api]\n[--hostname]\n[github.com]\n[graphql]\n[-f]\n[query={}]\n\
             [-f]\n[id={ID}]\ntoken=gho_fake123\n",
            ask::LATEST
        )));
        assert!(calls.contains(&format!(
            "[api]\n[--hostname]\n[github.com]\n[graphql]\n[-f]\n[query={}]\n\
             [-f]\n[id={ID}]\n[-f]\n[body={body}]\ntoken=gho_fake123\n",
            reply::COMMENT
        )));
        let _ = std::fs::remove_dir_all(gh.parent().unwrap());
    }

    #[test]
    fn a_plan_moved_or_a_pull_request_gone_while_the_token_was_read_sends_nothing() {
        let gh = fake_gh(&made(AT, ID));
        let body = "atlantis apply";
        for now in [
            None,
            Some(("PR_kwDOOther".into(), body.into())),
            here("atlantis plan"),
        ] {
            assert_eq!(
                post(&gh, "voce", ID, body, AT, || now.clone()),
                Err(MOVED.into())
            );
        }
        let calls = calls(&gh);
        assert!(!calls.contains("[api]"), "{calls}");
        let _ = std::fs::remove_dir_all(gh.parent().unwrap());
    }

    #[test]
    fn the_projects_read_are_of_that_plan_and_account_only() {
        let (url, other) = ("https://github.com/a/b/pull/1", "2026-11-25T10:03:00Z");
        let plan = ferlo_core::atlantis::from_statuses(&serde_json::json!([
            {"context": "atlantis/plan", "state": "FAILURE", "description": "", "createdAt": AT, "creator": {"login": "atlantis"}},
            {"context": "atlantis/plan: a", "state": "SUCCESS", "description": "Plan: 1 to add, 0 to change, 0 to destroy.", "createdAt": AT, "creator": {"login": "atlantis"}},
            {"context": "atlantis/plan: b", "state": "FAILURE", "description": "", "createdAt": AT, "creator": {"login": "atlantis"}},
        ]))
        .unwrap();
        let body = "Ran Plan for 2 projects:\n### 1. project: `a` dir: `a` workspace: `default`\n```diff\n  # x.a will be created\n```\n### 2. project: `b` dir: `b` workspace: `default`\n**Plan Error**\n```\nError: no\n```\n";
        let answer = serde_json::json!({"data": {"node": {"comments": {"nodes": [{"body": body, "url": "https://github.com/a/b/pull/1#c", "createdAt": AT, "author": {"login": "atlantis"}}]}}}});
        let sheets = ferlo_core::atlantis::read_sheets(&answer.to_string(), &plan)
            .unwrap()
            .unwrap();
        keep("voce", url, AT, sheets.alone);
        let of = |login, url, at| kept(login, url, at).len();
        assert_eq!(of("voce", url, AT), 2);
        assert_eq!((of("ana", url, AT), of("voce", url, other)), (0, 0));
        assert_eq!(of("voce", "https://github.com/a/b/pull/2", AT), 0);
        assert_eq!(
            ask::comment(&plan, Ask::Plan, Some("b"), &kept("voce", url, AT)).as_deref(),
            Some("atlantis plan -p b")
        );
    }

    #[test]
    fn an_account_turned_off_while_the_plan_was_read_again_sends_nothing() {
        let gh = fake_gh(&made(AT, ID));
        let body = "atlantis apply";
        let asked = std::cell::Cell::new(0);
        let now = || {
            asked.set(asked.get() + 1);
            (asked.get() == 1).then(|| (ID.to_owned(), body.to_owned()))
        };
        assert_eq!(post(&gh, "voce", ID, body, AT, now), Err(MOVED.into()));
        let calls = calls(&gh);
        assert!(calls.contains(ask::LATEST), "{calls}");
        assert!(!calls.contains(reply::COMMENT), "{calls}");
        let _ = std::fs::remove_dir_all(gh.parent().unwrap());
    }

    #[test]
    fn another_plan_on_github_since_ferlos_last_read_sends_nothing() {
        let gh = fake_gh(&made("2026-11-25T10:03:00Z", ID));
        let body = "atlantis apply";
        assert_eq!(
            post(&gh, "voce", ID, body, AT, || here(body)),
            Err(MOVED.into())
        );
        let calls = calls(&gh);
        assert!(calls.contains(ask::LATEST), "{calls}");
        assert!(!calls.contains(reply::COMMENT), "{calls}");
        let _ = std::fs::remove_dir_all(gh.parent().unwrap());
    }

    #[test]
    fn an_answer_for_another_pull_request_or_a_bad_login_fails() {
        let gh = fake_gh(&made(AT, "PR_kwDOOther"));
        assert_eq!(
            post(&gh, "voce", ID, "atlantis plan", AT, || here(
                "atlantis plan"
            )),
            Err("unexpected response from gh".into())
        );
        assert_eq!(
            post(&gh, "-x", ID, "atlantis plan", AT, || here("atlantis plan")),
            Err("invalid GitHub login".into())
        );
        let _ = std::fs::remove_dir_all(gh.parent().unwrap());
    }
}
