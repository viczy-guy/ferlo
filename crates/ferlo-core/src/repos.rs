//! The repositories an account sees (#333): as GitHub lists them, the ones
//! pushed to last first; how a few of them stand; the open pull requests of
//! one; and the ones you pinned. Only read.

pub mod front;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::code::label;
use crate::github::{
    is_node_id, is_valid_login, pulls, run_state, urgency, Checks, PullRequest, MAX_REPO_PULLS,
};
use crate::notices::is_repo_name;
use crate::robots::when;

/// Pages of 100 read, at most: the rest is on GitHub.
pub const MAX_PAGES: usize = 5;
/// Repositories whose state is asked at once, and in one question: GitHub
/// takes a second or two for each ten.
pub const MAX_NOWS: usize = 30;
pub const NOWS_EACH: usize = 10;
/// The ones pinned, of every account.
pub const MAX_PINS: usize = 30;
const MAX_CURSOR: usize = 200;

/// A page of the account's repositories: its own, the ones it was asked into
/// and its organizations'.
pub const LIST: &str = "query($after: String) { viewer { repositories(first: 100, after: $after, affiliations: [OWNER, COLLABORATOR, ORGANIZATION_MEMBER], ownerAffiliations: [OWNER, COLLABORATOR, ORGANIZATION_MEMBER], orderBy: {field: PUSHED_AT, direction: DESC}) { totalCount pageInfo { hasNextPage endCursor } nodes { id nameWithOwner description isPrivate isArchived pushedAt primaryLanguage { name color } } } } }";

/// How each one stands: its open pull requests, and the last runs of GitHub's
/// Actions (the app 15368) on its own branch's last commit.
pub const NOWS: &str = "query($ids: [ID!]!) { nodes(ids: $ids) { ... on Repository { id pullRequests(states: OPEN) { totalCount } defaultBranchRef { target { ... on Commit { checkSuites(last: 20, filterBy: {appId: 15368}) { nodes { status conclusion workflowRun { workflow { databaseId } } } } } } } } } }";

/// Its open pull requests, the last opened first ([`MAX_REPO_PULLS`]).
pub const PULLS: &str = "query($o: String!, $n: String!) { viewer { login } repository(owner: $o, name: $n) { closed: pullRequests(states: [CLOSED, MERGED]) { totalCount } open: pullRequests(states: OPEN, first: 50, orderBy: {field: CREATED_AT, direction: DESC}) { totalCount nodes { id number title url isDraft reviewDecision createdAt updatedAt headRefOid repository { nameWithOwner } author { __typename login avatarUrl ... on User { name } } additions deletions changedFiles comments { totalCount } commits(last: 1) { nodes { commit { statusCheckRollup { state } status { contexts { context state description createdAt targetUrl creator { login } } } } } } } } } }";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Repo {
    /// "loja/site".
    pub name: String,
    /// GitHub's own id for it.
    #[serde(skip)]
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    pub private: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub archived: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<Language>,
    /// None in an empty one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pushed_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Language {
    pub name: String,
    /// "#3178c6", as GitHub paints it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub repos: Vec<Repo>,
    pub total: u64,
    /// Where the next one starts.
    pub next: Option<String>,
}

/// How a repository stands now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Now {
    pub name: String,
    pub pulls: u64,
    /// Its Actions' on its own branch's last commit; `None` when none ran.
    pub actions: Checks,
}

/// A repository's open pull requests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RepoPulls {
    pub pulls: Vec<RepoPull>,
    pub open: u64,
    pub closed: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RepoPull {
    pub pull: PullRequest,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opened_at: Option<String>,
    pub comments: u64,
}

/// One pinned, on the account it was pinned in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pin {
    pub login: String,
    pub repo: String,
}

fn is_color(text: &str) -> bool {
    text.strip_prefix('#')
        .is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn repo(node: &Value) -> Option<Repo> {
    let said = |text: &Value| text.as_str().map(label).filter(|text| !text.is_empty());
    Some(Repo {
        name: node["nameWithOwner"]
            .as_str()
            .filter(|name| is_repo_name(name))?
            .into(),
        id: node["id"].as_str().filter(|id| is_node_id(id))?.into(),
        about: said(&node["description"]),
        // Unknown is said as private: never the other way round.
        private: node["isPrivate"].as_bool().unwrap_or(true),
        archived: node["isArchived"].as_bool().unwrap_or(false),
        language: said(&node["primaryLanguage"]["name"]).map(|name| Language {
            name,
            color: node["primaryLanguage"]["color"]
                .as_str()
                .filter(|color| is_color(color))
                .map(str::to_owned),
        }),
        pushed_at: when(&node["pushedAt"]).map(str::to_owned),
    })
}

/// A page of [`LIST`]; one GitHub does not show this account (an organization
/// that asks for its own sign-in) is left out.
pub fn read_list(json: &str) -> Option<Page> {
    let v: Value = serde_json::from_str(json).ok()?;
    let list = &v["data"]["viewer"]["repositories"];
    let next = list["pageInfo"]["endCursor"].as_str().filter(|cursor| {
        list["pageInfo"]["hasNextPage"] == true
            && (1..=MAX_CURSOR).contains(&cursor.len())
            && cursor.bytes().all(|b| b.is_ascii_graphic())
    });
    Some(Page {
        repos: list["nodes"].as_array()?.iter().filter_map(repo).collect(),
        total: list["totalCount"].as_u64()?,
        next: next.map(str::to_owned),
    })
}

/// [`NOWS`]'s answer, of the repositories asked: each one's name and id.
pub fn read_nows(json: &str, asked: &[(String, String)]) -> Option<Vec<Now>> {
    let v: Value = serde_json::from_str(json).ok()?;
    let nodes = v["data"]["nodes"].as_array()?;
    let now = |node: &Value| {
        let (name, _) = asked.iter().find(|(_, id)| node["id"] == **id)?;
        Some(Now {
            name: name.clone(),
            pulls: node["pullRequests"]["totalCount"].as_u64()?,
            actions: actions(&node["defaultBranchRef"]["target"]["checkSuites"]["nodes"]),
        })
    };
    Some(nodes.iter().filter_map(now).collect())
}

/// Every workflow's last run together, the most urgent; one cancelled says nothing.
fn actions(suites: &Value) -> Checks {
    let mut last: BTreeMap<u64, &Value> = BTreeMap::new();
    for suite in suites.as_array().into_iter().flatten() {
        let workflow = suite["workflowRun"]["workflow"]["databaseId"].as_u64();
        if let Some(id) = workflow.filter(|_| suite["conclusion"] != "CANCELLED") {
            last.insert(id, suite);
        }
    }
    last.values()
        .filter_map(|s| run_state(s["status"].as_str(), s["conclusion"].as_str()))
        .min_by_key(urgency)
        .unwrap_or_default()
}

/// [`PULLS`]'s variables.
pub fn pulls_fields(repo: &str) -> Option<[String; 2]> {
    let (owner, name) = repo.split_once('/').filter(|_| is_repo_name(repo))?;
    Some([format!("o={owner}"), format!("n={name}")])
}

/// [`PULLS`]'s answer.
pub fn read_pulls(json: &str) -> Option<RepoPulls> {
    let v: Value = serde_json::from_str(json).ok()?;
    let viewer = v["data"]["viewer"]["login"].as_str()?;
    let repo = &v["data"]["repository"];
    let nodes = repo["open"]["nodes"].as_array()?;
    let comments = |pull: &PullRequest| {
        let node = nodes.iter().find(|n| n["id"] == *pull.node_id)?;
        node["comments"]["totalCount"].as_u64()
    };
    Some(RepoPulls {
        pulls: pulls(&repo["open"], viewer, MAX_REPO_PULLS)
            .into_iter()
            .map(|pull| RepoPull {
                opened_at: pull.created_at.clone(),
                comments: comments(&pull).unwrap_or(0),
                pull,
            })
            .collect(),
        open: repo["open"]["totalCount"].as_u64()?,
        closed: repo["closed"]["totalCount"].as_u64().unwrap_or(0),
    })
}

/// The repository `url` is the page of, or of a folder, a file or a run in
/// it, or one of the pages its first page leads to.
pub fn repo_of(url: &str) -> Option<&str> {
    let own = url
        .strip_prefix("https://github.com/")
        .filter(|name| is_repo_name(name));
    own.or_else(|| crate::code::repo_of(url))
        .or_else(|| crate::runs::repo_of(url))
        .or_else(|| front::repo_of(url))
}

fn is_pin(pin: &Pin) -> bool {
    is_valid_login(&pin.login) && is_repo_name(&pin.repo)
}

fn same(a: &Pin, b: &Pin) -> bool {
    a.login.eq_ignore_ascii_case(&b.login) && a.repo.eq_ignore_ascii_case(&b.repo)
}

/// The pins as the preferences keep them, what is broken left out.
pub fn pins_from(value: &Value) -> Vec<Pin> {
    let mut out: Vec<Pin> = Vec::new();
    for one in value.as_array().into_iter().flatten() {
        let Ok(pin) = serde_json::from_value::<Pin>(one.clone()) else {
            continue;
        };
        if out.len() < MAX_PINS && is_pin(&pin) && !out.iter().any(|p| same(p, &pin)) {
            out.push(pin);
        }
    }
    out
}

/// `pin` put (at the end) or taken; `None` when it is none, or there is no room.
pub fn pinned(pins: &[Pin], pin: Pin, on: bool) -> Option<Vec<Pin>> {
    let mut out: Vec<Pin> = pins.iter().filter(|p| !same(p, &pin)).cloned().collect();
    if on {
        if !is_pin(&pin) || out.len() >= MAX_PINS {
            return None;
        }
        out.push(pin);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn node(name: &str) -> Value {
        json!({
            "id": format!("R_{}", name.replace('/', "")), "nameWithOwner": name,
            "description": "O site\nda loja", "isPrivate": true, "isArchived": false,
            "pushedAt": "2026-12-29T10:00:00Z",
            "primaryLanguage": { "name": "TypeScript", "color": "#3178c6" }
        })
    }
    fn list(nodes: Value, more: bool) -> String {
        json!({ "data": { "viewer": { "repositories": {
            "totalCount": 201, "nodes": nodes,
            "pageInfo": { "hasNextPage": more, "endCursor": "Y3Vyc29yOnYyOpK5" }
        } } } })
        .to_string()
    }

    #[test]
    fn a_page_of_repositories_is_read_and_says_where_the_next_starts() {
        let page = read_list(&list(json!([node("loja/site")]), true)).unwrap();
        assert_eq!(page.total, 201);
        assert_eq!(page.next.as_deref(), Some("Y3Vyc29yOnYyOpK5"));
        let [site] = page.repos.try_into().unwrap();
        assert_eq!(site.name, "loja/site");
        assert_eq!(site.about.as_deref(), Some("O site da loja"));
        assert!(site.private && !site.archived);
        assert_eq!(site.language.unwrap().color.as_deref(), Some("#3178c6"));
        assert_eq!(
            read_list(&list(json!([node("loja/site")]), false))
                .unwrap()
                .next,
            None
        );
    }

    #[test]
    fn what_github_does_not_show_is_left_out_and_odd_values_never_pass() {
        let mut odd = node("loja/app");
        odd["primaryLanguage"]["color"] = json!("url(https://x.y)");
        odd["pushedAt"] = json!("ontem");
        odd["isPrivate"] = Value::Null;
        let nodes = json!([null, node("sem-dono"), node("loja/.."), odd]);
        let page = read_list(&list(nodes, false)).unwrap();
        let [app] = page.repos.try_into().unwrap();
        assert_eq!(app.name, "loja/app");
        assert!(app.private && app.pushed_at.is_none());
        assert_eq!(app.language.unwrap().color, None);
        assert_eq!(read_list("{}"), None);
        assert_eq!(read_list(r#"{"data":null,"errors":[]}"#), None);
    }

    #[test]
    fn a_description_never_shows_a_credential() {
        let mut one = node("loja/site");
        let key = format!("ghp_{}", "a1B2".repeat(9));
        one["description"] = json!(format!("token {key}"));
        let page = read_list(&list(json!([one]), false)).unwrap();
        assert!(!page.repos[0].about.as_deref().unwrap().contains(&key));
    }

    fn suite(workflow: u64, status: &str, conclusion: Value) -> Value {
        json!({ "status": status, "conclusion": conclusion,
            "workflowRun": { "workflow": { "databaseId": workflow } } })
    }

    #[test]
    fn how_a_repository_stands_is_its_workflows_last_runs_the_most_urgent() {
        let ok = |w| suite(w, "COMPLETED", json!("SUCCESS"));
        let bad = |w| suite(w, "COMPLETED", json!("FAILURE"));
        let off = |w| suite(w, "COMPLETED", json!("CANCELLED"));
        let on = |w| suite(w, "IN_PROGRESS", Value::Null);
        for (suites, state) in [
            (json!([ok(1), bad(2)]), Checks::Failing),
            (json!([bad(1), ok(1)]), Checks::Passing),
            (json!([ok(1), on(2)]), Checks::Pending),
            (json!([ok(1), off(1)]), Checks::Passing),
            (json!([off(1)]), Checks::None),
            (
                json!([{ "status": "QUEUED", "workflowRun": null }]),
                Checks::None,
            ),
            (Value::Null, Checks::None),
        ] {
            assert_eq!(actions(&suites), state, "{suites}");
        }
        let asked = [("loja/site".to_owned(), "R_1".to_owned())];
        let answer = json!({ "data": { "nodes": [
            null,
            { "id": "R_1", "pullRequests": { "totalCount": 3 }, "defaultBranchRef": null },
            { "id": "R_other", "pullRequests": { "totalCount": 9 } }
        ] } });
        assert_eq!(
            read_nows(&answer.to_string(), &asked).unwrap(),
            [Now {
                name: "loja/site".into(),
                pulls: 3,
                actions: Checks::None
            }]
        );
        assert_eq!(read_nows("{}", &asked), None);
    }

    #[test]
    fn the_open_pull_requests_of_a_repository_come_with_when_and_how_many_said_something() {
        let pull = json!({
            "id": "PR_1", "number": 131, "title": "Fila", "url": "https://github.com/loja/site/pull/131",
            "isDraft": false, "reviewDecision": "APPROVED", "createdAt": "2026-12-29T10:00:00Z",
            "updatedAt": "2026-12-29T11:00:00Z", "repository": { "nameWithOwner": "loja/site" },
            "author": { "__typename": "User", "login": "bruno", "name": "Bruno" },
            "comments": { "totalCount": 4 },
            "commits": { "nodes": [{ "commit": { "statusCheckRollup": { "state": "FAILURE" }, "status": null } }] }
        });
        let answer = json!({ "data": { "viewer": { "login": "voce" }, "repository": {
            "closed": { "totalCount": 119 }, "open": { "totalCount": 62, "nodes": [pull] }
        } } });
        let read = read_pulls(&answer.to_string()).unwrap();
        assert_eq!((read.open, read.closed), (62, 119));
        let [one] = read.pulls.try_into().unwrap();
        assert_eq!(one.comments, 4);
        assert_eq!(one.opened_at.as_deref(), Some("2026-12-29T10:00:00Z"));
        assert_eq!(one.pull.checks, Checks::Failing);
        assert_eq!(
            read_pulls(r#"{"data":{"viewer":{"login":"voce"},"repository":null}}"#),
            None
        );
        assert_eq!(pulls_fields("loja/site").unwrap(), ["o=loja", "n=site"]);
        assert_eq!(pulls_fields("loja/site/x"), None);
    }

    #[test]
    fn only_a_repositorys_own_pages_are_its_pages() {
        for url in [
            "https://github.com/loja/site",
            "https://github.com/loja/site/tree/main/src",
            "https://github.com/loja/site/actions/runs/7",
        ] {
            assert_eq!(repo_of(url), Some("loja/site"), "{url}");
        }
        for url in [
            "https://github.com/loja",
            "https://github.com/loja/site?tab=x",
            "https://github.com/loja/site/settings",
            "https://github.com.evil.com/loja/site",
            "http://github.com/loja/site",
        ] {
            assert_eq!(repo_of(url), None, "{url}");
        }
    }

    #[test]
    fn a_pin_is_of_an_account_goes_at_the_end_and_never_past_the_most() {
        let pin = |login: &str, repo: &str| Pin {
            login: login.into(),
            repo: repo.into(),
        };
        let pins = pinned(&[], pin("voce", "loja/site"), true).unwrap();
        let pins = pinned(&pins, pin("voce-loja", "loja/site"), true).unwrap();
        assert_eq!(pins.len(), 2);
        assert_eq!(pinned(&pins, pin("voce", "../x"), true), None);
        let left = pinned(&pins, pin("VOCE", "Loja/Site"), false).unwrap();
        assert_eq!(left, [pin("voce-loja", "loja/site")]);
        let full: Vec<Pin> = (0..MAX_PINS)
            .map(|n| pin("voce", &format!("loja/s{n}")))
            .collect();
        assert_eq!(pinned(&full, pin("voce", "loja/x"), true), None);
        let kept = json!([pins[0], { "login": "voce" }, pins[0], pins[1], "x"]);
        assert_eq!(pins_from(&kept), pins);
        assert_eq!(pins_from(&Value::Null), []);
    }
}
