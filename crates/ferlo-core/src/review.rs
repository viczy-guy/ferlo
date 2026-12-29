//! Reviewing a pull request from its page in the island (#91): a comment, an
//! approval, or asking for changes: only one that asks the account for its review, as Ferlo
//! last read it, sent to GitHub's own id for it, with words checked here
//! (ADR 0007).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::github::{is_node_id, is_valid_login, GithubSummary, PullRequest};
use crate::notices::is_repo_name;
use crate::people::{person_name, Found};
use crate::suggestion::{clean_text, TextError};

pub mod merge;
pub mod notes;
pub mod whole;

/// The one write a review is, sent through `gh api graphql` with `id`,
/// `event` and `body` as its variables: to the pull request's own id, which
/// a renamed repository, its name taken by another, never moves. An
/// approval names the commit that was seen too (`commit`).
pub const MUTATION: &str = "mutation($id: ID!, $event: PullRequestReviewEvent!, $body: String, $commit: GitObjectID) { addPullRequestReview(input: {pullRequestId: $id, event: $event, body: $body, commitOID: $commit}) { pullRequestReview { state pullRequest { id } } } }";

/// What the box sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// Neither: only words, on it or on its lines.
    Comment,
    Approve,
    RequestChanges,
}

impl Verdict {
    /// GitHub's `event` for it.
    pub fn event(self) -> &'static str {
        match self {
            Self::Comment => "COMMENT",
            Self::Approve => "APPROVE",
            Self::RequestChanges => "REQUEST_CHANGES",
        }
    }

    /// The `state` of the review GitHub makes of it.
    fn state(self) -> &'static str {
        match self {
            Self::Comment => "COMMENTED",
            Self::Approve => "APPROVED",
            Self::RequestChanges => "CHANGES_REQUESTED",
        }
    }
}

/// The pull request at `url` asking this account for its review, as Ferlo
/// read it, and still the one the box showed (GitHub's `id` for it): the only
/// kind it reviews.
pub fn asking<'a>(summary: &'a GithubSummary, url: &str, id: &str) -> Option<&'a PullRequest> {
    summary
        .review_requests
        .iter()
        .find(|pull| pull.url == url && pull.node_id == id)
}

/// The pull request at `url` this account reads, open or lately merged, still
/// the one shown (`id`): the only kind it reads whole, and comments on.
pub fn in_sight<'a>(summary: &'a GithubSummary, url: &str, id: &str) -> Option<&'a PullRequest> {
    let pulls = summary.mine.iter().chain(&summary.review_requests);
    pulls
        .chain(&summary.hidden)
        .chain(&summary.merged)
        .chain(&summary.approved_merged)
        .find(|pull| pull.url == url && pull.node_id == id)
}

/// Where a review of `pull` goes: GitHub's own id for it, from Ferlo's read,
/// when it has GitHub's shape.
pub fn target(pull: &PullRequest) -> Option<&str> {
    is_node_id(&pull.node_id).then_some(pull.node_id.as_str())
}

/// The review's words, yours and nothing else, checked as a suggestion's
/// are: for changes GitHub asks for some; an approval may have none, nor
/// does a comment that has `notes` on its lines.
pub fn body(verdict: Verdict, text: &str, notes: bool) -> Result<Option<String>, TextError> {
    match verdict {
        Verdict::Approve if text.trim().is_empty() => Ok(None),
        Verdict::Comment if notes && text.trim().is_empty() => Ok(None),
        _ => clean_text(text).map(Some),
    }
}

/// Whether GitHub's answer is that review, made on that pull request. An
/// error beside it does not undo it: saying it failed would invite another.
pub fn reviewed(response: &str, verdict: Verdict, pull: &PullRequest) -> bool {
    let Ok(answer) = serde_json::from_str::<Value>(response) else {
        return false;
    };
    let made = &answer["data"]["addPullRequestReview"]["pullRequestReview"];
    made["state"] == verdict.state()
        && target(pull).is_some_and(|id| made["pullRequest"]["id"] == id)
}

/// Asking for a review (decision 64): GitHub's suggestions for the pull
/// request, who is asked already, and who of its repository can review,
/// matching `q` (all of them, empty), in one read. Everything goes as
/// variables.
pub const REVIEWERS_QUERY: &str = "query($id: ID!, $o: String!, $n: String!, $q: String!) { node(id: $id) { ... on PullRequest { suggestedReviewers { reviewer { login name } } reviewRequests(first: 20) { nodes { requestedReviewer { ... on User { login } } } } } } repository(owner: $o, name: $n) { assignableUsers(query: $q, first: 10) { nodes { login name } } } }";
/// People asked at once.
pub const MAX_REVIEWERS: usize = 10;
const MAX_SHOWN: usize = 10;

/// Who the picker shows.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Reviewers {
    /// GitHub's suggestions: who owns or last touched its files.
    pub suggested: Vec<Found>,
    /// Who of its repository can review, matching what was typed.
    pub people: Vec<Found>,
    /// Who is asked already.
    pub asked: Vec<String>,
}

/// The user's own open pull request at `url`, as Ferlo read it, still the
/// one the box showed (GitHub's `id` for it): the only kind it asks reviews on.
pub fn yours<'a>(summary: &'a GithubSummary, url: &str, id: &str) -> Option<&'a PullRequest> {
    summary
        .mine
        .iter()
        .find(|pull| pull.url == url && pull.node_id == id)
}

/// GitHub's answer to [`REVIEWERS_QUERY`]: each person once, never its author.
pub fn parse_reviewers(json: &str, author: &str) -> Option<Reviewers> {
    let answer: Value = serde_json::from_str(json).ok()?;
    let data = answer.get("data")?;
    let people = |list: Option<&Value>, at: &str| -> Vec<Found> {
        let mut out: Vec<Found> = Vec::new();
        for one in list.and_then(Value::as_array).into_iter().flatten() {
            let who = if at.is_empty() { one } else { &one[at] };
            let Some(login) = who["login"].as_str().filter(|l| is_valid_login(l)) else {
                continue;
            };
            if login.eq_ignore_ascii_case(author)
                || out.iter().any(|f| f.login.eq_ignore_ascii_case(login))
                || out.len() == MAX_SHOWN
            {
                continue;
            }
            out.push(Found {
                login: login.to_owned(),
                name: who["name"].as_str().and_then(person_name),
            });
        }
        out
    };
    let pull = &data["node"];
    Some(Reviewers {
        suggested: people(pull.get("suggestedReviewers"), "reviewer"),
        people: people(data.pointer("/repository/assignableUsers/nodes"), ""),
        asked: people(pull.pointer("/reviewRequests/nodes"), "requestedReviewer")
            .into_iter()
            .map(|f| f.login)
            .collect(),
    })
}

/// Who to ask, as GitHub takes them: each a login, once, never the author,
/// one at least and [`MAX_REVIEWERS`] at most; `None` otherwise.
pub fn reviewers_to_ask(logins: &[String], author: &str) -> Option<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for login in logins {
        if !is_valid_login(login) || login.eq_ignore_ascii_case(author) {
            return None;
        }
        if !out.iter().any(|l| l.eq_ignore_ascii_case(login)) {
            out.push(login.clone());
        }
    }
    (1..=MAX_REVIEWERS).contains(&out.len()).then_some(out)
}

/// Where the request goes: `repos/{owner}/{name}/pulls/{number}/requested_reviewers`.
pub fn request_path(pull: &PullRequest) -> Option<String> {
    (is_repo_name(&pull.repo) && pull.number > 0).then(|| {
        format!(
            "repos/{}/pulls/{}/requested_reviewers",
            pull.repo, pull.number
        )
    })
}

/// Whether GitHub's answer is that pull request with every one asked.
pub fn requested(response: &str, pull: &PullRequest, logins: &[String]) -> bool {
    let Ok(answer) = serde_json::from_str::<Value>(response) else {
        return false;
    };
    let asked: Vec<&str> = answer["requested_reviewers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| r["login"].as_str())
        .collect();
    answer["number"].as_u64() == Some(pull.number)
        && logins
            .iter()
            .all(|l| asked.iter().any(|a| a.eq_ignore_ascii_case(l)))
}

/// The same people, in any order or case: Undo takes back only a request
/// the island made, to exactly whom it made it.
pub fn same_reviewers(a: &[String], b: &[String]) -> bool {
    let has = |list: &[String], login: &String| list.iter().any(|l| l.eq_ignore_ascii_case(login));
    a.len() == b.len() && a.iter().all(|l| has(b, l)) && b.iter().all(|l| has(a, l))
}

/// Whether GitHub's answer to taking a request back is that pull request
/// with none of `logins` asked any more.
pub fn unrequested(response: &str, pull: &PullRequest, logins: &[String]) -> bool {
    let Ok(answer) = serde_json::from_str::<Value>(response) else {
        return false;
    };
    let Some(asked) = answer["requested_reviewers"].as_array() else {
        return false;
    };
    answer["number"].as_u64() == Some(pull.number)
        && !asked
            .iter()
            .filter_map(|r| r["login"].as_str())
            .any(|a| logins.iter().any(|l| l.eq_ignore_ascii_case(a)))
}

/// Where a note to a pull request goes, as a comment on its conversation:
/// `repos/{owner}/{name}/issues/{number}/comments`.
pub fn comment_path(pull: &PullRequest) -> Option<String> {
    (is_repo_name(&pull.repo) && pull.number > 0)
        .then(|| format!("repos/{}/issues/{}/comments", pull.repo, pull.number))
}

/// GitHub's id for the comment it made, when its answer is a comment on
/// that pull request's conversation.
pub fn commented(response: &str, pull: &PullRequest) -> Option<u64> {
    let answer: Value = serde_json::from_str(response).ok()?;
    let on = format!("/repos/{}/issues/{}", pull.repo, pull.number).to_lowercase();
    let here = answer["issue_url"]
        .as_str()
        .is_some_and(|url| url.to_lowercase().ends_with(&on));
    answer["id"].as_u64().filter(|id| here && *id > 0)
}

/// Where the comment `id` of `pull`'s repository is taken back.
pub fn comment_delete_path(pull: &PullRequest, id: u64) -> Option<String> {
    (is_repo_name(&pull.repo) && id > 0)
        .then(|| format!("repos/{}/issues/comments/{id}", pull.repo))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::github::{Checks, Review};

    fn pull(repo: &str, number: u64, url: &str) -> PullRequest {
        PullRequest {
            repo: repo.into(),
            number,
            title: "Fila de jobs".into(),
            url: url.into(),
            draft: false,
            author: Some("ana".into()),
            checks: Checks::Passing,
            review: Review::Required,
            updated_at: String::new(),
            plan: None,
            head: String::new(),
            head_oid: String::new(),
            requested_at: None,
            requested_by: Some("ana".into()),
            node_id: "PR_kwDOA1b2c35Rja3q".into(),
            additions: 1,
            deletions: 0,
            files: 1,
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

    #[test]
    fn a_review_goes_to_githubs_own_id_for_the_pull_request_only() {
        let mut asked = pull("acme/x", 412, "https://github.com/acme/x/pull/412");
        assert_eq!(target(&asked), Some("PR_kwDOA1b2c35Rja3q"));
        for bad in ["", "PR_x y", "PR_x\n", "PR_\"x\""] {
            asked.node_id = bad.into();
            assert_eq!(target(&asked), None, "{bad:?}");
        }
        asked.node_id = "a".repeat(101);
        assert_eq!(target(&asked), None);
        // Its words go as variables, never into the mutation itself.
        assert!(MUTATION
            .starts_with("mutation($id: ID!, $event: PullRequestReviewEvent!, $body: String, $commit: GitObjectID)"));
    }

    #[test]
    fn only_a_pull_request_asking_for_the_review_is_reviewed() {
        let asked = pull("acme/x", 1, "https://github.com/acme/x/pull/1");
        let mine = pull("acme/x", 2, "https://github.com/acme/x/pull/2");
        let merged = pull("acme/x", 3, "https://github.com/acme/x/pull/3");
        let summary = GithubSummary {
            login: "voce".into(),
            mine: vec![mine.clone()],
            mine_total: 1,
            review_requests: vec![asked.clone()],
            review_requests_total: 1,
            fetched_at_ms: 0,
            merged: vec![],
            approved_merged: vec![merged.clone()],
            marks: vec![],
            quotes: std::collections::BTreeMap::new(),
            failed_runs: vec![],
            notices: vec![],
            atlantis: vec![],
            ..GithubSummary::default()
        };
        let id = asked.node_id.as_str();
        assert_eq!(asking(&summary, &asked.url, id), Some(&asked));
        assert_eq!(asking(&summary, &mine.url, id), None);
        assert_eq!(
            asking(&summary, "https://github.com/acme/x/pull/9", id),
            None
        );
        // Another pull request at that address than the one the box showed.
        assert_eq!(asking(&summary, &asked.url, "PR_kwDOOther"), None);
        assert_eq!(asking(&summary, &asked.url, ""), None);
        // Yours is read whole too, by the same two names.
        assert_eq!(in_sight(&summary, &mine.url, id), Some(&mine));
        assert_eq!(in_sight(&summary, &mine.url, "PR_kwDOOther"), None);
        // One merged is still read, never reviewed (#324).
        assert_eq!(in_sight(&summary, &merged.url, id), Some(&merged));
        assert_eq!(asking(&summary, &merged.url, id), None);
    }

    #[test]
    fn a_review_carries_your_words_and_nothing_else() {
        assert_eq!(body(Verdict::Approve, " \n ", false), Ok(None));
        assert_eq!(
            body(Verdict::Approve, "Boa!", false),
            Ok(Some("Boa!".into()))
        );
        assert_eq!(
            body(
                Verdict::RequestChanges,
                "  Troque por Path::join.\r\n",
                false
            ),
            Ok(Some("Troque por Path::join.".into()))
        );
        // GitHub asks for words with changes: none, nothing goes.
        assert_eq!(
            body(Verdict::RequestChanges, " \n ", true),
            Err(TextError::Empty)
        );
        // A comment says something, on it or on a line.
        assert_eq!(body(Verdict::Comment, " ", false), Err(TextError::Empty));
        assert_eq!(body(Verdict::Comment, " ", true), Ok(None));
        assert_eq!(
            body(Verdict::RequestChanges, &"a".repeat(2001), false),
            Err(TextError::TooLong)
        );
    }

    #[test]
    fn only_githubs_answer_for_that_review_counts() {
        let asked = pull("acme/x", 412, "https://github.com/acme/x/pull/412");
        let made = |state: &str, id: &str| {
            format!(
                r#"{{"data":{{"addPullRequestReview":{{"pullRequestReview":{{"state":"{state}","pullRequest":{{"id":"{id}"}}}}}}}}}}"#
            )
        };
        let here = "PR_kwDOA1b2c35Rja3q";
        assert!(reviewed(&made("APPROVED", here), Verdict::Approve, &asked));
        assert!(reviewed(
            &made("CHANGES_REQUESTED", here),
            Verdict::RequestChanges,
            &asked
        ));
        // Another state, another pull request, or no review at all.
        assert!(!reviewed(
            &made("COMMENTED", here),
            Verdict::Approve,
            &asked
        ));
        assert!(!reviewed(
            &made("APPROVED", here),
            Verdict::RequestChanges,
            &asked
        ));
        assert!(!reviewed(
            &made("APPROVED", "PR_kwDOOther"),
            Verdict::Approve,
            &asked
        ));
        assert!(!reviewed(
            r#"{"data":{"addPullRequestReview":null},"errors":[{"message":"no"}]}"#,
            Verdict::Approve,
            &asked
        ));
        assert!(!reviewed("not json", Verdict::Approve, &asked));
        // Made, with an error beside it: it was made.
        let partly = format!(
            r#"{{"data":{{"addPullRequestReview":{{"pullRequestReview":{{"state":"APPROVED","pullRequest":{{"id":"{here}"}}}}}}}},"errors":[{{"message":"x"}}]}}"#
        );
        assert!(reviewed(&partly, Verdict::Approve, &asked));
        // A pull request without GitHub's id for it is never taken as reviewed.
        let mut unknown = asked.clone();
        unknown.node_id = String::new();
        assert!(!reviewed(&made("APPROVED", ""), Verdict::Approve, &unknown));
    }

    #[test]
    fn the_verdicts_come_from_the_page_by_name() {
        assert_eq!(
            serde_json::from_str::<Verdict>(r#""request_changes""#).ok(),
            Some(Verdict::RequestChanges)
        );
        assert_eq!(Verdict::Approve.event(), "APPROVE");
        assert_eq!(
            serde_json::from_str::<Verdict>(r#""comment""#).ok(),
            Some(Verdict::Comment)
        );
        assert!(serde_json::from_str::<Verdict>(r#""dismiss""#).is_err());
    }

    #[test]
    fn a_review_is_asked_only_on_your_own_pull_request_still_the_one_shown() {
        let mine = pull("acme/x", 2, "https://github.com/acme/x/pull/2");
        let summary = GithubSummary {
            mine: vec![mine.clone()],
            review_requests: vec![pull("acme/x", 1, "https://github.com/acme/x/pull/1")],
            ..GithubSummary::default()
        };
        assert_eq!(yours(&summary, &mine.url, &mine.node_id), Some(&mine));
        assert_eq!(
            yours(&summary, "https://github.com/acme/x/pull/1", &mine.node_id),
            None
        );
        assert_eq!(yours(&summary, &mine.url, "PR_kwDOOther"), None);
    }

    #[test]
    fn the_picker_shows_githubs_suggestions_and_the_repository_without_the_author() {
        let answer = r#"{"data":{"node":{"suggestedReviewers":[{"reviewer":{"login":"ana","name":"Ana Souza"}},{"reviewer":{"login":"voce","name":"Eu"}},{"reviewer":{"login":"bad login"}}],"reviewRequests":{"nodes":[{"requestedReviewer":{"login":"bruno"}},{"requestedReviewer":{}}]}},"repository":{"assignableUsers":{"nodes":[{"login":"carla","name":null},{"login":"ANA","name":"Ana"}]}}}}"#;
        let found = parse_reviewers(answer, "voce").unwrap();
        let logins = |list: &[Found]| list.iter().map(|f| f.login.clone()).collect::<Vec<_>>();
        assert_eq!(logins(&found.suggested), ["ana"]);
        assert_eq!(found.suggested[0].name.as_deref(), Some("Ana Souza"));
        assert_eq!(logins(&found.people), ["carla", "ANA"]);
        assert_eq!(found.asked, ["bruno"]);
        assert_eq!(parse_reviewers("not json", "voce"), None);
        assert_eq!(parse_reviewers(r#"{"errors":[]}"#, "voce"), None);
    }

    #[test]
    fn only_valid_logins_go_each_once_never_the_author() {
        let list = |l: &[&str]| l.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            reviewers_to_ask(&list(&["ana", "bruno", "Ana"]), "voce"),
            Some(list(&["ana", "bruno"]))
        );
        assert_eq!(reviewers_to_ask(&list(&[]), "voce"), None);
        assert_eq!(reviewers_to_ask(&list(&["ana", "Voce"]), "voce"), None);
        assert_eq!(reviewers_to_ask(&list(&["ana", "-x"]), "voce"), None);
        let many: Vec<String> = (0..=MAX_REVIEWERS).map(|i| format!("p{i}")).collect();
        assert_eq!(reviewers_to_ask(&many, "voce"), None);
    }

    #[test]
    fn the_request_goes_to_its_repository_and_counts_once_github_lists_them_all() {
        let mine = pull("acme/x", 2, "https://github.com/acme/x/pull/2");
        assert_eq!(
            request_path(&mine).as_deref(),
            Some("repos/acme/x/pulls/2/requested_reviewers")
        );
        assert_eq!(request_path(&pull("acme/../x", 2, "u")), None);
        let asked = ["ana".to_owned(), "bruno".to_owned()];
        let answer = r#"{"number":2,"requested_reviewers":[{"login":"Ana"},{"login":"bruno"}]}"#;
        assert!(requested(answer, &mine, &asked));
        assert!(!requested(answer, &pull("acme/x", 3, "u"), &asked));
        assert!(!requested(
            r#"{"number":2,"requested_reviewers":[{"login":"ana"}]}"#,
            &mine,
            &asked
        ));
        assert!(!requested("{", &mine, &asked));
    }

    #[test]
    fn undo_matches_only_the_same_people_in_any_order_or_case() {
        let v = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(same_reviewers(&v(&["ana", "Bruno"]), &v(&["bruno", "Ana"])));
        assert!(!same_reviewers(&v(&["ana"]), &v(&["ana", "bruno"])));
        assert!(!same_reviewers(&v(&["ana", "ana"]), &v(&["ana", "bruno"])));
        assert!(!same_reviewers(&v(&["ana"]), &v(&["bruno"])));
    }

    #[test]
    fn a_request_taken_back_counts_once_none_of_them_is_asked() {
        let mine = pull("acme/x", 2, "https://github.com/acme/x/pull/2");
        let asked = ["ana".to_owned()];
        assert!(unrequested(
            r#"{"number":2,"requested_reviewers":[{"login":"bruno"}]}"#,
            &mine,
            &asked
        ));
        assert!(!unrequested(
            r#"{"number":2,"requested_reviewers":[{"login":"Ana"}]}"#,
            &mine,
            &asked
        ));
        assert!(!unrequested(
            r#"{"number":3,"requested_reviewers":[]}"#,
            &mine,
            &asked
        ));
        assert!(!unrequested(r#"{"number":2}"#, &mine, &asked));
        assert!(!unrequested("{", &mine, &asked));
    }

    #[test]
    fn a_note_goes_to_the_pull_requests_conversation_and_only_its_comment_is_taken_back() {
        let mine = pull("acme/x", 2, "https://github.com/acme/x/pull/2");
        assert_eq!(
            comment_path(&mine).as_deref(),
            Some("repos/acme/x/issues/2/comments")
        );
        assert_eq!(comment_path(&pull("acme/../x", 2, "u")), None);
        let made = r#"{"id":77,"issue_url":"https://api.github.com/repos/ACME/x/issues/2"}"#;
        assert_eq!(commented(made, &mine), Some(77));
        assert_eq!(commented(made, &pull("acme/x", 3, "u")), None);
        assert_eq!(
            commented(
                r#"{"id":77,"issue_url":"https://api.github.com/repos/acme/x/issues/20"}"#,
                &mine
            ),
            None
        );
        assert_eq!(
            commented(
                r#"{"issue_url":"https://api.github.com/repos/acme/x/issues/2"}"#,
                &mine
            ),
            None
        );
        assert_eq!(
            comment_delete_path(&mine, 77).as_deref(),
            Some("repos/acme/x/issues/comments/77")
        );
        assert_eq!(comment_delete_path(&mine, 0), None);
        assert_eq!(comment_delete_path(&pull("acme/../x", 2, "u"), 77), None);
    }
}
