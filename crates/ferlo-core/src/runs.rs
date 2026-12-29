//! What runs on GitHub (#324): the checks of a commit, the runs of a
//! repository's Actions, a job's steps and what it wrote. GitHub gives a
//! job's words only once it ended.

use serde::Serialize;
use serde_json::Value;

use crate::github::{check_state, is_valid_login, run_state, urgency, Checks, GithubSummary};
use crate::notices::{is_repo_name, is_run_page};
use crate::robots::{one_line, when};

/// Checks read, by [`contexts`], and shown.
const MAX_CHECKS: usize = 60;
const MAX_NAME_CHARS: usize = 200;
/// The lines kept of a step: its last ones, where an error is.
pub const MAX_LINES: usize = 600;
const MAX_LINE_CHARS: usize = 500;
const MAX_STEPS: usize = 100;

/// The checks of a commit, in a query; what [`checks`] reads.
macro_rules! contexts {
    () => {
        "statusCheckRollup { contexts(first: 100) { totalCount nodes { __typename ... on CheckRun { databaseId name status conclusion startedAt completedAt detailsUrl title checkSuite { workflowRun { databaseId runNumber workflow { name } } } } ... on StatusContext { context state createdAt description } } } }"
    };
}
pub(crate) use contexts;

/// What runs on a pull request now, by GitHub's own id for it: on its last
/// commit, and on the one it became once merged.
pub const LIVE: &str = concat!(
    "query($id: ID!) { node(id: $id) { ... on PullRequest { headRefOid state last: commits(last: 1) { nodes { commit { ",
    contexts!(),
    " } } } mergeCommit { ",
    contexts!(),
    " } } } }"
);

/// How it ended, when it neither passed nor failed by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Odd {
    Skipped,
    Cancelled,
}

/// One check of a commit: a job of GitHub's Actions, or another app's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Check {
    pub name: String,
    pub state: Checks,
    /// It did not start yet.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub waiting: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub odd: Option<Odd>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended: Option<String>,
    /// Its run's page, in this repository's Actions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// What an app says of it, in a line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    /// A job's id in Actions, and the run it is of.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub job: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run: Option<InRun>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InRun {
    pub id: u64,
    pub number: u64,
    pub workflow: String,
}

/// What runs on a pull request, the failing first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Live {
    pub head: String,
    pub state: State,
    pub checks: Vec<Check>,
    pub checks_more: u64,
    /// Once merged: what its merge started where it went.
    pub after: Vec<Check>,
    pub after_more: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Open,
    Merged,
    Closed,
}

/// A run of a repository's Actions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Run {
    pub id: u64,
    pub number: u64,
    pub workflow: String,
    pub title: String,
    /// What started it, as GitHub writes it: "push", "pull_request", "schedule".
    pub event: String,
    pub branch: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// The pull request it is of.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pull: Option<u64>,
    pub state: Checks,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub waiting: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub odd: Option<Odd>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended: Option<String>,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Step {
    pub name: String,
    pub state: Checks,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub waiting: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub odd: Option<Odd>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended: Option<String>,
    /// What it wrote, once its job ended: its last lines.
    pub lines: Vec<Line>,
    /// Lines before those.
    pub more: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Line {
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<Mark>,
}

/// A line GitHub marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mark {
    Error,
    Warning,
    /// The title of a group of lines.
    Group,
}

/// A job whole.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Job {
    #[serde(flatten)]
    pub check: Check,
    pub steps: Vec<Step>,
    /// Its own page, where its words come while it runs.
    pub page: String,
}

fn odd(conclusion: Option<&str>) -> Option<Odd> {
    match conclusion {
        Some("SKIPPED") => Some(Odd::Skipped),
        Some("CANCELLED") => Some(Odd::Cancelled),
        _ => None,
    }
}

fn words(v: &Value) -> String {
    one_line(v.as_str().unwrap_or_default(), MAX_NAME_CHARS)
}

/// The checks of a commit's `rollup`, the failing first, and how many more
/// there are.
pub(crate) fn checks(rollup: &Value, repo: &str) -> (Vec<Check>, u64) {
    let nodes = rollup["contexts"]["nodes"].as_array();
    let nodes = nodes.map_or(&[][..], Vec::as_slice);
    let mut checks: Vec<Check> = nodes.iter().filter_map(|n| check(n, repo)).collect();
    checks.sort_by_key(|c| urgency(&c.state));
    let left = checks.len().saturating_sub(MAX_CHECKS) as u64;
    checks.truncate(MAX_CHECKS);
    let total = rollup["contexts"]["totalCount"].as_u64().unwrap_or(0);
    (checks, total.saturating_sub(nodes.len() as u64) + left)
}

fn check(node: &Value, repo: &str) -> Option<Check> {
    let (name, state) = check_state(node)?;
    // "…/actions/runs/1/job/2": the run's own page.
    let url = node["detailsUrl"].as_str().map(|url| {
        let end = url.find("/job/").unwrap_or(url.len());
        &url[..end]
    });
    let run = &node["checkSuite"]["workflowRun"];
    let run = run["databaseId"].as_u64().map(|id| InRun {
        id,
        number: run["runNumber"].as_u64().unwrap_or(0),
        workflow: words(&run["workflow"]["name"]),
    });
    let at = |key: &str| when(&node[key]).map(str::to_owned);
    let status = node["__typename"] == "StatusContext";
    let said = words(&node[if status { "description" } else { "title" }]);
    Some(Check {
        name: one_line(&name, MAX_NAME_CHARS),
        waiting: state == Checks::Pending && !status && node["status"] != "IN_PROGRESS",
        odd: odd(node["conclusion"].as_str()),
        // A status only says when it was last written.
        started: at(if status { "createdAt" } else { "startedAt" }),
        ended: at("completedAt"),
        url: url.filter(|url| is_run_page(url, repo)).map(str::to_owned),
        said: (!said.is_empty()).then_some(said),
        job: run.as_ref().and(node["databaseId"].as_u64()),
        run,
        state,
    })
}

/// What runs, from `node`, the pull request in the answer to [`LIVE`].
pub(crate) fn live_of(node: &Value, repo: &str) -> Option<Live> {
    let head = crate::review::whole::oid(&node["headRefOid"])?.to_owned();
    let last = node.pointer("/last/nodes/0/commit/statusCheckRollup");
    let (checks, checks_more) = self::checks(last.unwrap_or(&Value::Null), repo);
    let (after, after_more) = self::checks(&node["mergeCommit"]["statusCheckRollup"], repo);
    Some(Live {
        head,
        state: match node["state"].as_str() {
            Some("MERGED") => State::Merged,
            Some("CLOSED") => State::Closed,
            _ => State::Open,
        },
        checks,
        checks_more,
        after,
        after_more,
    })
}

/// The answer to [`LIVE`].
pub fn live(json: &str, repo: &str) -> Option<Live> {
    let v: Value = serde_json::from_str(json).ok()?;
    live_of(v.pointer("/data/node")?, repo)
}

/// Whether `repo` is one this account's lists tell of: the only ones whose
/// Actions it reads.
pub fn has_repo(summary: &GithubSummary, repo: &str) -> bool {
    let pulls = summary.mine.iter().chain(&summary.review_requests);
    pulls
        .chain(&summary.hidden)
        .chain(&summary.merged)
        .chain(&summary.approved_merged)
        .map(|pull| &pull.repo)
        .chain(summary.failed_runs.iter().map(|run| &run.repo))
        .any(|of| of.eq_ignore_ascii_case(repo))
}

/// The repository whose run, or one of its jobs, `url` is the page of.
pub fn repo_of(url: &str) -> Option<&str> {
    let (repo, _) = url
        .strip_prefix("https://github.com/")?
        .split_once("/actions/runs/")?;
    (is_repo_name(repo) && is_run_page(url, repo)).then_some(repo)
}

/// Where a repository's latest runs are; `None` for what is no repository.
pub fn runs_path(repo: &str) -> Option<String> {
    is_repo_name(repo).then(|| format!("repos/{repo}/actions/runs?per_page=40"))
}
pub fn run_path(repo: &str, run: u64) -> Option<String> {
    is_repo_name(repo).then(|| format!("repos/{repo}/actions/runs/{run}"))
}
pub fn jobs_path(repo: &str, run: u64) -> Option<String> {
    is_repo_name(repo).then(|| format!("repos/{repo}/actions/runs/{run}/jobs?per_page=100"))
}
pub fn job_path(repo: &str, job: u64) -> Option<String> {
    is_repo_name(repo).then(|| format!("repos/{repo}/actions/jobs/{job}"))
}

/// What is read of a run: the rest of it is its whole repository, twice.
pub const RUN_JQ: &str = "{id, run_number, name, display_title, event, status, conclusion, head_branch, run_started_at, updated_at, actor: .actor.login, pull: .pull_requests[0].number}";
pub fn runs_jq() -> String {
    format!("[.workflow_runs[] | {RUN_JQ}]")
}
pub const JOBS_JQ: &str =
    "[.jobs[] | {id, run_id, name, status, conclusion, started_at, completed_at}]";

/// The REST API writes in small letters what GraphQL writes in capitals.
fn rest_state(v: &Value) -> Option<(Checks, bool, Option<Odd>)> {
    let upper = |key: &str| v[key].as_str().map(str::to_ascii_uppercase);
    let (status, conclusion) = (upper("status"), upper("conclusion"));
    let state = run_state(status.as_deref(), conclusion.as_deref())?;
    let waiting = state == Checks::Pending && status.as_deref() != Some("IN_PROGRESS");
    Some((state, waiting, odd(conclusion.as_deref())))
}

fn run(v: &Value, repo: &str) -> Option<Run> {
    let id = v["id"].as_u64()?;
    let (state, waiting, odd) = rest_state(v)?;
    let at = |key: &str| when(&v[key]).map(str::to_owned);
    Some(Run {
        id,
        number: v["run_number"].as_u64()?,
        workflow: words(&v["name"]),
        title: words(&v["display_title"]),
        event: words(&v["event"]),
        branch: words(&v["head_branch"]),
        by: v["actor"]
            .as_str()
            .filter(|l| is_valid_login(l.trim_end_matches("[bot]")))
            .map(str::to_owned),
        pull: v["pull"].as_u64(),
        started: at("run_started_at"),
        ended: at("updated_at").filter(|_| state != Checks::Pending),
        url: format!("https://github.com/{repo}/actions/runs/{id}"),
        state,
        waiting,
        odd,
    })
}

/// A repository's latest runs ([`runs_path`], [`runs_jq`]), the newest first.
pub fn read_runs(json: &str, repo: &str) -> Option<Vec<Run>> {
    let all: Vec<Value> = serde_json::from_str(json).ok()?;
    Some(all.iter().filter_map(|v| run(v, repo)).collect())
}

/// One run ([`run_path`], [`RUN_JQ`]).
pub fn read_run(json: &str, repo: &str) -> Option<Run> {
    run(&serde_json::from_str(json).ok()?, repo)
}

fn rest_job(v: &Value, repo: &str) -> Option<Check> {
    let (state, waiting, odd) = rest_state(v)?;
    let at = |key: &str| when(&v[key]).map(str::to_owned);
    Some(Check {
        name: words(&v["name"]),
        state,
        waiting,
        odd,
        // GitHub gives one that waits a start too: when it was made.
        started: at("started_at").filter(|_| !waiting),
        ended: at("completed_at"),
        url: v["run_id"]
            .as_u64()
            .map(|run| format!("https://github.com/{repo}/actions/runs/{run}")),
        said: None,
        job: Some(v["id"].as_u64()?),
        run: None,
    })
}

/// A run's jobs ([`jobs_path`], [`JOBS_JQ`]), as it runs them.
pub fn read_jobs(json: &str, repo: &str) -> Option<Vec<Check>> {
    let all: Vec<Value> = serde_json::from_str(json).ok()?;
    Some(all.iter().filter_map(|v| rest_job(v, repo)).collect())
}

/// One job ([`job_path`]), its steps without a word yet.
pub fn read_job(json: &str, repo: &str) -> Option<Job> {
    let v: Value = serde_json::from_str(json).ok()?;
    let check = rest_job(&v, repo)?;
    let steps = v["steps"].as_array().map_or(&[][..], Vec::as_slice);
    let steps = steps.iter().take(MAX_STEPS).filter_map(|s| {
        let (state, waiting, odd) = rest_state(s)?;
        let at = |key: &str| when(&s[key]).map(str::to_owned);
        Some(Step {
            name: words(&s["name"]),
            state,
            waiting,
            odd,
            started: at("started_at"),
            ended: at("completed_at"),
            lines: Vec::new(),
            more: 0,
        })
    });
    let steps = steps.collect();
    let page = format!("{}/job/{}", check.url.as_ref()?, check.job?);
    Some(Job { check, steps, page })
}

/// Without the colors and the moves a terminal obeys, nor any other
/// character nobody sees.
fn bare(line: &str) -> String {
    let mut out = String::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            if c == '\t' {
                out.push_str("  ");
            } else if !c.is_control() && !crate::analysis::is_unseen(c) {
                out.push(c);
            }
            continue;
        }
        match chars.next() {
            // "ESC [ 31 m": to its letter.
            Some('[') => while chars.next().is_some_and(|c| !('@'..='~').contains(&c)) {},
            // "ESC ] 8 ; … BEL": a link, a title.
            Some(']') => while chars.next().is_some_and(|c| c != '\u{7}' && c != '\u{1b}') {},
            _ => {}
        }
    }
    out
}

/// What a job wrote (`log`, GitHub's own text of it), given to its `steps`.
/// GitHub does not say which line is whose: a step's first one opens its
/// group ("##[group]Run …") at the second it started, and what is written
/// after the next one's second is no longer its.
pub fn give_log(steps: &mut [Step], log: &str) {
    // The ones that wrote: a skipped one has nothing.
    let ran: Vec<usize> = (0..steps.len())
        .filter(|&i| steps[i].odd != Some(Odd::Skipped) && steps[i].started.is_some())
        .collect();
    if ran.is_empty() {
        return;
    }
    let mut all: Vec<std::collections::VecDeque<Line>> = vec![Default::default(); steps.len()];
    let mut at = 0;
    for line in log.trim_start_matches('\u{feff}').lines() {
        // "2026-12-28T20:49:09.2613854Z words".
        let (second, text) = match line.split_once(' ') {
            Some((time, text)) if time.len() > 20 && time.ends_with('Z') && time.is_ascii() => {
                (Some(&time[..19]), text)
            }
            // A line broken by what was written in it.
            _ => (None, line),
        };
        let opens = [
            "##[group]Run ",
            "Post job cleanup.",
            "Cleaning up orphan processes",
        ]
        .iter()
        .any(|first| text.starts_with(first));
        while let (Some(second), Some(&next)) = (second, ran.get(at + 1)) {
            let from = steps[next].started.as_deref().unwrap_or_default();
            let from = from.get(..19).unwrap_or(from);
            if second > from || (second == from && opens) {
                at += 1;
                // It opens one step only, of those that start in the same second.
                if second == from {
                    break;
                }
            } else {
                break;
            }
        }
        if text.starts_with("##[endgroup]") {
            continue;
        }
        let (kind, text) = [
            ("##[error]", Some(Mark::Error)),
            ("##[warning]", Some(Mark::Warning)),
            ("##[group]", Some(Mark::Group)),
            ("##[command]", None),
            ("##[debug]", None),
        ]
        .into_iter()
        .find_map(|(mark, kind)| Some((kind, text.strip_prefix(mark)?)))
        .unwrap_or((None, text));
        let step = &mut steps[ran[at]];
        let lines = &mut all[ran[at]];
        if lines.len() == MAX_LINES {
            lines.pop_front();
            step.more += 1;
        }
        lines.push_back(Line {
            text: crate::session::truncate(&bare(text), MAX_LINE_CHARS),
            kind,
        });
    }
    for (step, lines) in steps.iter_mut().zip(all) {
        step.lines = lines.into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn step(name: &str, started: &str) -> Step {
        Step {
            name: name.into(),
            state: Checks::Passing,
            waiting: false,
            odd: None,
            started: Some(format!("2026-12-28T20:{started}Z")),
            ended: None,
            lines: vec![],
            more: 0,
        }
    }

    #[test]
    fn a_job_and_an_apps_check_are_told_apart_and_the_failing_come_first() {
        let page = "https://github.com/loja/site/actions/runs/7";
        let rollup = json!({"contexts": {"totalCount": 5, "nodes": [
            {"__typename": "CheckRun", "databaseId": 9, "name": "Lint", "status": "QUEUED", "conclusion": null, "detailsUrl": format!("{page}/job/9"),
             "checkSuite": {"workflowRun": {"databaseId": 7, "runNumber": 413, "event": "push", "workflow": {"name": "Testes"}}}},
            {"__typename": "CheckRun", "databaseId": 8, "name": "Sonar", "status": "COMPLETED", "conclusion": "FAILURE", "title": "2 problemas", "detailsUrl": "https://sonar.example/1", "checkSuite": {"workflowRun": null}},
            {"__typename": "CheckRun", "databaseId": 6, "name": "Site", "status": "COMPLETED", "conclusion": "SKIPPED", "checkSuite": {"workflowRun": {"databaseId": 7, "runNumber": 413, "workflow": {"name": "Testes"}}}},
            {"__typename": "StatusContext", "context": "atlantis/plan", "state": "PENDING", "createdAt": "2026-12-28T20:00:00Z", "description": "0/3 projects planned"},
        ]}});
        let (checks, more) = checks(&rollup, "loja/site");
        let shown: Vec<_> = checks
            .iter()
            .map(|c| {
                (
                    c.name.as_str(),
                    &c.state,
                    c.waiting,
                    c.job,
                    c.url.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("Sonar", &Checks::Failing, false, None, None),
                ("Lint", &Checks::Pending, true, Some(9), Some(page)),
                ("atlantis/plan", &Checks::Pending, false, None, None),
                ("Site", &Checks::Passing, false, Some(6), None),
            ]
        );
        assert_eq!(more, 1);
        assert_eq!(checks[0].said.as_deref(), Some("2 problemas"));
        assert_eq!(checks[1].run.as_ref().unwrap().number, 413);
        assert_eq!(checks[3].odd, Some(Odd::Skipped));
    }

    #[test]
    fn what_a_merge_started_is_told_apart_from_the_pull_requests_own() {
        let one = |name: &str| json!({"contexts": {"totalCount": 1, "nodes": [{"__typename": "CheckRun", "name": name, "status": "IN_PROGRESS"}]}});
        let answer = json!({"data": {"node": {"headRefOid": "a".repeat(40), "state": "MERGED",
            "last": {"nodes": [{"commit": {"statusCheckRollup": one("Testes")}}]},
            "mergeCommit": {"statusCheckRollup": one("Publicar")}}}});
        let live = live(&answer.to_string(), "loja/site").unwrap();
        assert_eq!(live.state, State::Merged);
        assert_eq!(live.checks[0].name, "Testes");
        assert_eq!(
            (live.after[0].name.as_str(), live.after[0].waiting),
            ("Publicar", false)
        );
        // Not merged yet, nothing ran: neither is an error.
        let bare = json!({"data": {"node": {"headRefOid": "a".repeat(40), "state": "OPEN", "mergeCommit": null}}});
        let none = self::live(&bare.to_string(), "loja/site").unwrap();
        assert!(none.checks.is_empty() && none.after.is_empty());
        assert_eq!(self::live("{}", "loja/site"), None);
    }

    #[test]
    fn a_repositorys_runs_are_read_and_an_odd_one_is_dropped() {
        let runs = json!([
            {"id": 7, "run_number": 413, "name": "Testes", "display_title": "Cupom", "event": "pull_request", "status": "in_progress", "conclusion": null, "head_branch": "cupom", "run_started_at": "2026-12-28T20:00:00Z", "updated_at": "2026-12-28T20:01:00Z", "actor": "ana", "pull": 128},
            {"id": 6, "run_number": 88, "name": "Publicar", "display_title": "Banner", "event": "push", "status": "completed", "conclusion": "timed_out", "head_branch": "main", "run_started_at": "2026-12-28T19:00:00Z", "updated_at": "2026-12-28T19:05:00Z", "actor": "robo[bot]", "pull": null},
            {"id": "x"},
        ]);
        let runs = read_runs(&runs.to_string(), "loja/site").unwrap();
        assert_eq!(runs.len(), 2);
        assert_eq!(
            (&runs[0].state, runs[0].pull, &runs[0].ended),
            (&Checks::Pending, Some(128), &None)
        );
        assert_eq!(
            (&runs[1].state, runs[1].by.as_deref()),
            (&Checks::Failing, Some("robo[bot]"))
        );
        assert_eq!(runs[1].url, "https://github.com/loja/site/actions/runs/6");
        assert_eq!(runs_path("loja/site/../outro"), None);
        let page = "https://github.com/loja/site/actions/runs/6/job/9";
        assert_eq!(repo_of(page), Some("loja/site"));
        assert_eq!(repo_of(&format!("{page}/../../x")), None);
        assert_eq!(
            repo_of("https://github.com.x/loja/site/actions/runs/6"),
            None
        );
    }

    #[test]
    fn a_jobs_words_go_to_the_step_that_wrote_them() {
        let mut steps = [
            step("Set up job", "49:09"),
            step("Run checkout", "49:09"),
            step("Skipped", "49:11"),
            step("Tests", "49:11"),
            step("Post Run checkout", "50:00"),
        ];
        steps[2].odd = Some(Odd::Skipped);
        let log = "\u{feff}2026-12-28T20:49:09.1000000Z Runner 2\n\
            2026-12-28T20:49:09.2000000Z ##[group]Operating System\n\
            2026-12-28T20:49:09.3000000Z ##[endgroup]\n\
            2026-12-28T20:49:09.9000000Z ##[group]Run actions/checkout\n\
            2026-12-28T20:49:10.0000000Z HEAD is now at 1\n\
            2026-12-28T20:49:11.0000000Z still the checkout\n\
            2026-12-28T20:49:11.5000000Z ##[group]Run npm test\n\
            2026-12-28T20:49:30.0000000Z \u{1b}[31m✖ vale\u{1b}[0m até\u{202E}\n\
            broken in two\n\
            2026-12-28T20:49:31.0000000Z ##[error]Process completed with exit code 1.\n\
            2026-12-28T20:50:00.0000000Z Post job cleanup.\n";
        give_log(&mut steps, log);
        let words =
            |i: usize| -> Vec<&str> { steps[i].lines.iter().map(|l| l.text.as_str()).collect() };
        assert_eq!(words(0), ["Runner 2", "Operating System"]);
        assert_eq!(
            words(1),
            [
                "Run actions/checkout",
                "HEAD is now at 1",
                "still the checkout"
            ]
        );
        assert!(words(2).is_empty());
        assert_eq!(
            words(3),
            [
                "Run npm test",
                "✖ vale até",
                "broken in two",
                "Process completed with exit code 1."
            ]
        );
        assert_eq!(steps[3].lines[3].kind, Some(Mark::Error));
        assert_eq!(words(4), ["Post job cleanup."]);
    }

    #[test]
    fn of_a_long_step_the_last_lines_stay() {
        let mut steps = [step("Tests", "49:09")];
        let log: String = (0..MAX_LINES + 5)
            .map(|i| format!("2026-12-28T20:49:10.0000000Z line {i}\n"))
            .collect();
        give_log(&mut steps, &log);
        assert_eq!((steps[0].lines.len(), steps[0].more), (MAX_LINES, 5));
        assert_eq!(steps[0].lines[0].text, "line 5");
        give_log(&mut [], &log);
    }

    #[test]
    fn a_job_is_read_with_its_steps_and_its_own_page() {
        let job = json!({"id": 9, "run_id": 7, "name": "Testes", "status": "in_progress", "conclusion": null, "started_at": "2026-12-28T20:49:09Z", "completed_at": null, "steps": [
            {"name": "Set up job", "status": "completed", "conclusion": "success", "started_at": "2026-12-28T20:49:09Z", "completed_at": "2026-12-28T20:49:10Z"},
            {"name": "Tests", "status": "pending", "conclusion": null, "started_at": null, "completed_at": null},
        ]});
        let job = read_job(&job.to_string(), "loja/site").unwrap();
        assert_eq!(
            job.page,
            "https://github.com/loja/site/actions/runs/7/job/9"
        );
        assert_eq!(
            (&job.steps[0].state, job.steps[1].waiting),
            (&Checks::Passing, true)
        );
        assert_eq!(read_job("{}", "loja/site"), None);
    }
}
