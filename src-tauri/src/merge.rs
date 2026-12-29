//! Merging a pull request from its page in the island (#330): on a click,
//! after the page asked, as an account that sees it. GitHub's rules are read
//! again just before and never passed over: its API lets an admin through,
//! so Ferlo holds it here (ADR 0007).

use crate::github::{self, GhError, GithubState};
use crate::review::{in_sight, Writing, NOT_IN_SIGHT, ODD};
use ferlo_core::{
    github::PullRequest,
    review::{
        self,
        merge::{self, Method, Rules, Standing},
    },
};
use std::{path::Path, thread, time::Duration};
use tauri::{AppHandle, Manager};

const NOT_OPEN: &str = "That pull request is not open any more.";
/// GitHub works out whether it can be merged once asked: again, this often.
const TRIES: usize = 4;
const BETWEEN: Duration = Duration::from_millis(1500);

/// What the pull request at `url` (`id`, GitHub's own) still waits for, as
/// `login` sees it. Only reads.
#[tauri::command]
pub async fn github_standing(
    app: AppHandle,
    login: String,
    url: String,
    id: String,
) -> Result<Standing, String> {
    let pull = in_sight(&app.state::<GithubState>(), &login, &url, &id).ok_or(NOT_IN_SIGHT)?;
    tauri::async_runtime::spawn_blocking(move || {
        let gh = github::find_gh().ok_or("GitHub CLI not found")?;
        let token = github::account_token(&gh, &login).map_err(|GhError(e)| e)?;
        standing(&gh, &token, &pull, BETWEEN)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Merges it the way asked, as `login`, at the commit `head` and into the
/// branch `into` the page showed.
#[tauri::command]
pub async fn github_merge(
    app: AppHandle,
    login: String,
    url: String,
    id: String,
    head: String,
    into: String,
    method: Method,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<GithubState>();
        let now = || in_sight(&state, &login, &url, &id);
        let pull = now().ok_or(NOT_IN_SIGHT)?;
        let _writing = Writing::start()?;
        let gh = github::find_gh().ok_or("GitHub CLI not found")?;
        merge(&gh, &login, &pull, (&head, &into), method, BETWEEN, now)?;
        // Its row says so soon, not at the next turn.
        state.refresh();
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

fn standing(
    gh: &Path,
    token: &str,
    pull: &PullRequest,
    between: Duration,
) -> Result<Standing, String> {
    let id = [format!("id={}", review::target(pull).ok_or(NOT_IN_SIGHT)?)];
    let mut rules: Option<(String, Rules)> = None;
    let mut tries = 0;
    loop {
        tries += 1;
        let answer = github::graphql_with(gh, token, merge::QUERY, &id).map_err(|GhError(e)| e)?;
        let path = merge::rules_path(&answer, pull).ok_or(ODD)?;
        // Not every account may read them: GitHub's own word on it stands all the same.
        if rules.as_ref().is_none_or(|(of, _)| *of != path) {
            let args = ["api", "--hostname", "github.com", "--method", "GET", &path];
            let read = Rules::read(&github::run_gh(gh, &args, Some(token)).unwrap_or_default());
            rules = Some((path, read));
        }
        let of = rules.as_ref().map(|(_, r)| r.clone()).unwrap_or_default();
        let read = merge::read(&answer, of).ok_or(NOT_OPEN)?;
        if !read.unsure() || tries == TRIES {
            return Ok(read);
        }
        thread::sleep(between);
    }
}

fn merge(
    gh: &Path,
    login: &str,
    pull: &PullRequest,
    (head, into): (&str, &str),
    method: Method,
    between: Duration,
    now: impl Fn() -> Option<PullRequest>,
) -> Result<(), String> {
    let id = review::target(pull).ok_or(NOT_IN_SIGHT)?;
    let token = github::account_token(gh, login).map_err(|GhError(e)| e)?;
    let standing = standing(gh, &token, pull, between)?;
    standing
        .may(head, into, method)
        .map_err(|e| e.to_string())?;
    // Turned off, hidden, or another pull request at that address meanwhile.
    if now().is_none() {
        return Err(NOT_IN_SIGHT.into());
    }
    // `head` is GitHub's own word by now: `may` compared them.
    let fields = [
        format!("id={id}"),
        format!("head={}", standing.head),
        format!("method={}", method.name()),
    ];
    let made =
        github::graphql_with(gh, &token, merge::MUTATION, &fields).map_err(|GhError(e)| e)?;
    if merge::merged(&made, id) {
        Ok(())
    } else {
        Err(ODD.into())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::review::asked;
    use crate::suggestion::tests::{calls, fake_gh};
    use serde_json::{json, Value};

    const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";
    const ID: &str = "PR_kwDOA1b2c35Rja3q";

    /// GitHub's answer to every call at once: each reads its own part.
    fn answer(state: &str, merged: Value) -> String {
        json!({"data": {
            "node": {"state": "OPEN", "isDraft": false, "headRefOid": HEAD, "baseRefName": "main", "mergeable": if state == "UNKNOWN" { "UNKNOWN" } else { "MERGEABLE" }, "mergeStateStatus": state,
                "baseRepository": {"viewerPermission": "ADMIN", "viewerDefaultMergeMethod": "SQUASH", "squashMergeAllowed": true},
                "commits": {"nodes": [{"commit": {"statusCheckRollup": null}}]}},
            "mergePullRequest": {"pullRequest": merged},
        }})
        .to_string()
    }

    fn go(gh: &Path, head: &str, now: impl Fn() -> Option<PullRequest>) -> Result<(), String> {
        merge(
            gh,
            "voce",
            &asked(),
            (head, "main"),
            Method::Squash,
            Duration::ZERO,
            now,
        )
    }

    #[test]
    fn a_merge_is_one_write_of_the_commit_shown_after_its_rules_are_read_again() {
        let gh = fake_gh(&answer("CLEAN", json!({"id": ID, "state": "MERGED"})));
        assert_eq!(go(&gh, HEAD, || Some(asked())), Ok(()));
        let calls = calls(&gh);
        // The token, how it stands, the branch's rules, the merge.
        assert_eq!(calls.matches("call\n").count(), 4, "{calls}");
        assert!(calls.contains("[repos/acme/infra-live/rules/branches/main?per_page=100]\n"));
        assert!(calls.ends_with(&format!(
            "[query={}]\n[-f]\n[id={ID}]\n[-f]\n[head={HEAD}]\n[-f]\n[method=SQUASH]\ntoken=gho_fake123\n",
            merge::MUTATION
        )), "{calls}");
        let _ = std::fs::remove_dir_all(gh.parent().unwrap());
    }

    #[test]
    fn what_a_rule_holds_is_never_sent_not_even_by_an_admin() {
        for (state, reads) in [("BLOCKED", 1), ("DIRTY", 1), ("UNKNOWN", TRIES)] {
            let gh = fake_gh(&answer(state, json!({"id": ID, "state": "MERGED"})));
            let held = merge::Refused::Held.to_string();
            assert_eq!(go(&gh, HEAD, || Some(asked())), Err(held), "{state}");
            let calls = calls(&gh);
            assert!(!calls.contains("mutation"), "{calls}");
            assert_eq!(calls.matches("mergeStateStatus").count(), reads);
            let _ = std::fs::remove_dir_all(gh.parent().unwrap());
        }
    }

    #[test]
    fn a_new_commit_or_one_gone_from_sight_merges_nothing_and_an_odd_answer_fails() {
        let gh = fake_gh(&answer("CLEAN", json!({"id": ID, "state": "OPEN"})));
        let moved = merge::Refused::Moved.to_string();
        assert_eq!(go(&gh, &"f".repeat(40), || Some(asked())), Err(moved));
        assert_eq!(go(&gh, HEAD, || None), Err(NOT_IN_SIGHT.into()));
        assert!(!calls(&gh).contains("mutation"));
        assert_eq!(go(&gh, HEAD, || Some(asked())), Err(ODD.into()));
        let _ = std::fs::remove_dir_all(gh.parent().unwrap());
    }
}
