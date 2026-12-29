use super::*;

/// "owner/name", as GitHub allows them: owners are letters, digits and
/// hyphens; names may add "_" and "." but are never "." or "..".
pub fn is_repo_name(name: &str) -> bool {
    let Some((owner, repo)) = name.split_once('/') else {
        return false;
    };
    let owner_ok = (1..=39).contains(&owner.len())
        && owner.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    let repo_ok = (1..=100).contains(&repo.len())
        && !matches!(repo, "." | "..")
        && repo
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    owner_ok && repo_ok
}

/// Bounds of GitHub's `X-Poll-Interval`: its usual 60 s, and an hour so a
/// strange value never stops the reads for longer.
const POLL_FLOOR_SECS: u64 = 60;
const POLL_CEILING_SECS: u64 = 60 * 60;

/// A `gh api --include` answer: its status, the seconds GitHub asks to wait
/// before the next read (`X-Poll-Interval`), its `ETag`, and the body.
#[derive(Debug, PartialEq, Eq)]
pub struct Answer<'a> {
    pub status: u16,
    pub poll_secs: Option<u64>,
    pub etag: Option<String>,
    pub body: &'a str,
}

impl Answer<'_> {
    /// How long to wait before the next read: what GitHub asks, else 60 s;
    /// a "not modified" that does not say keeps what was asked `last`.
    pub fn wait_secs(&self, last: Option<u64>) -> u64 {
        self.poll_secs
            .or(last.filter(|_| self.status == 304))
            .unwrap_or(POLL_FLOOR_SECS)
    }
}

/// `None` without a status line, or without the blank line that ends the headers.
pub fn read_answer(text: &str) -> Option<Answer<'_>> {
    let (first, mut rest) = text.split_once('\n')?;
    // "HTTP/2.0 304 Not Modified"
    let mut status_line = first.trim_end_matches('\r').split(' ');
    if !status_line.next()?.starts_with("HTTP/") {
        return None;
    }
    let status = status_line.next()?.parse::<u16>().ok()?;
    let (mut poll_secs, mut etag) = (None, None);
    loop {
        let (line, next) = rest.split_once('\n')?;
        rest = next;
        let line = line.trim_end_matches('\r');
        if line.is_empty() {
            return Some(Answer {
                status,
                poll_secs,
                etag,
                body: rest,
            });
        }
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let (name, value) = (name.trim(), value.trim());
        if name.eq_ignore_ascii_case("x-poll-interval") {
            if let Ok(asked) = value.parse::<u64>() {
                poll_secs = Some(asked.clamp(POLL_FLOOR_SECS, POLL_CEILING_SECS));
            }
        } else if name.eq_ignore_ascii_case("etag") && is_etag(value) {
            etag = Some(value.to_owned());
        }
    }
}

/// An `ETag` sent back as is in a header: `"…"` or `W/"…"`, visible ASCII.
fn is_etag(value: &str) -> bool {
    let quoted = value.strip_prefix("W/").unwrap_or(value);
    value.len() <= 200
        && quoted.len() >= 2
        && quoted.starts_with('"')
        && quoted.ends_with('"')
        && quoted[1..quoted.len() - 1]
            .bytes()
            .all(|b| (0x21..=0x7e).contains(&b) && b != b'"')
}

/// The REST path for the unread notices of the last day; `participating`,
/// only those the user takes part in (#260): mentions, comments,
/// assignments, without the failed actions.
pub fn notifications_path(now_ms: u64, participating: bool) -> String {
    format!(
        "notifications?{}since={}&per_page=50",
        if participating {
            "participating=true&"
        } else {
            ""
        },
        iso_utc(now_ms.saturating_sub(RUNS_WINDOW_MS))
    )
}

/// UTC "YYYY-MM-DDTHH:MM:SSZ" (days to civil date: H. Hinnant's algorithm).
pub(super) fn iso_utc(ms: u64) -> String {
    let secs = ms / 1000;
    let (days, rem) = ((secs / 86_400) as i64, secs % 86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// The failed runs among GitHub's notices: "CI workflow run failed for main
/// branch", which GitHub sends to whoever started the run. One per workflow
/// and branch, the latest (GitHub lists the newest first).
pub fn parse_failed_runs(json: &str) -> Vec<FailedRun> {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    items
        .iter()
        .filter(|n| n["reason"] == "ci_activity" && n["unread"] == true)
        .filter(|n| n["subject"]["type"] == "CheckSuite")
        .filter_map(|n| {
            let id = n["id"].as_str().filter(|id| {
                !id.is_empty() && id.len() <= 24 && id.bytes().all(|b| b.is_ascii_digit())
            })?;
            let repo = n["repository"]["full_name"]
                .as_str()
                .filter(|r| is_repo_name(r))?;
            let updated_at = n["updated_at"].as_str().filter(|t| {
                t.len() <= 25
                    && t.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-:.".contains(&b))
            })?;
            let title = n["subject"]["title"].as_str()?;
            let (workflow, rest) = title.split_once(" workflow run failed for ")?;
            let reference = rest
                .strip_suffix(" branch")
                .or_else(|| rest.strip_suffix(" tag"))
                .unwrap_or(rest);
            Some(FailedRun {
                id: id.into(),
                repo: repo.into(),
                workflow: run_words(workflow),
                reference: reference
                    .trim()
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(255)
                    .collect(),
                updated_at: updated_at.into(),
                page: None,
            })
        })
        .fold(Vec::<FailedRun>::new(), |mut runs, run| {
            if !runs.iter().any(|r| {
                r.repo == run.repo && r.workflow == run.workflow && r.reference == run.reference
            }) {
                runs.push(run);
            }
            runs
        })
        .into_iter()
        .take(MAX_RUNS)
        .collect()
}

/// One GraphQL request for where the branch or tag of `count` failed runs
/// stands now, passed as [`runs_fields`] (never pasted into the query).
pub fn runs_query(count: usize) -> String {
    let vars: Vec<String> = (0..count)
        .map(|i| {
            format!(
                "$o{i}: String!, $n{i}: String!, $h{i}: String!, $b{i}: String!, $t{i}: String!"
            )
        })
        .collect();
    let fields: String = (0..count)
        .map(|i| {
            format!(
                " r{i}: repository(owner: $o{i}, name: $n{i}) {{ branch: ref(qualifiedName: $b{i}) {{ target {{ ...suites }} }} tag: ref(qualifiedName: $t{i}) {{ target {{ ...suites ... on Tag {{ target {{ ...suites }} }} }} }} pulls: pullRequests(headRefName: $h{i}, states: OPEN, first: 20) {{ nodes {{ isCrossRepository }} }} }}"
            )
        })
        .collect();
    format!("query({}) {{{fields} }} fragment suites on Commit {{ checkSuites(last: 30) {{ nodes {{ status conclusion updatedAt workflowRun {{ url workflow {{ name }} }} }} }} }}", vars.join(", "))
}

/// The variables of [`runs_query`], as "name=value".
pub fn runs_fields(runs: &[FailedRun]) -> Vec<String> {
    runs.iter()
        .enumerate()
        .flat_map(|(i, run)| {
            let (owner, name) = run.repo.split_once('/').unwrap_or_default();
            [
                format!("o{i}={owner}"),
                format!("n{i}={name}"),
                format!("h{i}={}", run.reference),
                format!("b{i}=refs/heads/{}", run.reference),
                format!("t{i}=refs/tags/{}", run.reference),
            ]
        })
        .collect()
}

/// Where each of `runs` stands, in their order; `None` when it is not a
/// GraphQL response. GitHub answers the others when one repository cannot be
/// read: that one is not known.
pub fn parse_runs_now(json: &str, runs: &[FailedRun]) -> Option<Vec<RunNow>> {
    let v: Value = serde_json::from_str(json).ok()?;
    let data = v.get("data")?.as_object()?;
    let errors = v["errors"].as_array().map_or(&[][..], Vec::as_slice);
    let now = |i: usize, run: &FailedRun| {
        // Part of it refused: what is missing there may only be unread.
        if errors.iter().any(|e| e["path"][0] == format!("r{i}")) {
            return None;
        }
        let repo = &data.get(&format!("r{i}"))?.as_object()?;
        let (branch, tag) = (repo.get("branch")?, repo.get("tag")?);
        // A fork's branch, whose runs are told as this repository's: it is not
        // there, or another of its name is.
        let mut pulls = repo.get("pulls")?["nodes"].as_array()?.iter();
        if pulls.any(|pull| pull["isCrossRepository"] != false) {
            return None;
        }
        if branch.is_null() && tag.is_null() {
            return Some(RunNow::Over);
        }
        // A branch and a tag of one name: which one failed is not known.
        if !branch.is_null() && !tag.is_null() {
            return None;
        }
        let target = &(if branch.is_null() { tag } else { branch })["target"];
        // An annotated tag stands before its commit.
        let commit = if target["target"].is_object() {
            &target["target"]
        } else {
            target
        };
        // The newest of its workflow on the latest commit: run again there, only
        // that one counts. One skipped or cancelled says nothing of the failure.
        let last = commit["checkSuites"]["nodes"]
            .as_array()?
            .iter()
            .filter(|suite| !matches!(suite["conclusion"].as_str(), Some("SKIPPED" | "CANCELLED")))
            .filter(|suite| {
                suite["workflowRun"]["workflow"]["name"]
                    .as_str()
                    .is_some_and(|name| run_words(name) == run.workflow)
            })
            .max_by_key(|suite| suite["updatedAt"].as_str())?;
        match last["conclusion"].as_str()? {
            // Passed before it failed says nothing: what failed is not listed.
            "SUCCESS" | "NEUTRAL" => {
                (last["updatedAt"].as_str()? > run.updated_at.as_str()).then_some(RunNow::Over)
            }
            _ => last["workflowRun"]["url"]
                .as_str()
                .filter(|url| is_run_page(url, &run.repo))
                .map(|url| RunNow::Failed(url.to_owned())),
        }
    };
    Some(
        runs.iter()
            .enumerate()
            .map(|(i, run)| now(i, run).unwrap_or(RunNow::Unknown))
            .collect(),
    )
}

/// The page of one run of `repo`, or of one of its jobs, and of no other.
pub(crate) fn is_run_page(url: &str, repo: &str) -> bool {
    url.strip_prefix("https://github.com/")
        .and_then(|rest| rest.split_once("/actions/runs/"))
        .is_some_and(|(of, ids)| {
            let number =
                |id: &str| (1..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit());
            let (run, job) = ids.split_once("/job/").unwrap_or((ids, "0"));
            of.eq_ignore_ascii_case(repo) && number(run) && number(job)
        })
}

/// A workflow's name, whole enough to tell it from another.
fn run_words(text: &str) -> String {
    text.trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(255)
        .collect()
}

/// One GraphQL request for the latest comments of `count` pull requests,
/// passed as the variables `u0`, `u1`… (never pasted into the query).
pub fn plan_query(count: usize) -> String {
    let vars: Vec<String> = (0..count).map(|i| format!("$u{i}: URI!")).collect();
    let fields: String = (0..count)
        .map(|i| {
            format!(
                " p{i}: resource(url: $u{i}) {{ ... on PullRequest {{ comments(last: {PLAN_COMMENTS}) {{ nodes {{ body url createdAt author {{ login __typename }} }} }} }} }}"
            )
        })
        .collect();
    format!("query({}) {{{fields} }}", vars.join(", "))
}

/// Each pull request's latest plan and apply comments, in the order asked;
/// `None` for the whole answer when it is not a GraphQL response, and for a
/// pull request the account cannot read or with no plan in sight. Only the
/// comments of the account that wrote its plan's status count (`authors`,
/// one per pull request): anyone else's that looks like Atlantis's would
/// mislead.
pub fn parse_plans(json: &str, authors: &[&str]) -> Option<Vec<Option<Detail>>> {
    let v: Value = serde_json::from_str(json).ok()?;
    let data = v.get("data")?;
    Some(
        authors
            .iter()
            .enumerate()
            .map(|(i, author)| {
                let by_atlantis = |c: &&Value| {
                    !author.is_empty()
                        && c["author"]["login"]
                            .as_str()
                            .is_some_and(|login| login.eq_ignore_ascii_case(author))
                };
                let comments: Vec<Comment> = data[format!("p{i}")]["comments"]["nodes"]
                    .as_array()?
                    .iter()
                    .filter(by_atlantis)
                    .filter_map(|c| {
                        Some(Comment {
                            body: c["body"].as_str()?,
                            url: c["url"].as_str().unwrap_or(""),
                            created_at: c["createdAt"].as_str().unwrap_or(""),
                        })
                    })
                    .collect();
                let detail = read_comments(&comments);
                (detail.plan.is_some() || detail.apply.is_some()).then_some(detail)
            })
            .collect(),
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PlanRead {
    /// The pull request's `updatedAt` when its comments were last read.
    updated_at: String,
    /// The plan run they were read for: a detail is only ever shown with it.
    planned_at: String,
    detail: Option<Detail>,
    tried_ms: u64,
    /// Reads failed in a row: tried again alone, and given up after a few
    /// until the pull request changes (one too long for any answer).
    failures: u8,
}

/// A pull request whose comments are due: where, and what for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Due {
    pub url: String,
    pub updated_at: String,
    pub planned_at: String,
    /// The account that wrote the plan's status.
    pub author: String,
}

/// The detail of each pull request's latest plan, per account, read again
/// only once the pull request changed.
#[derive(Debug, Default)]
pub struct PlanCache {
    pub(super) reads: BTreeMap<String, PlanRead>,
}

impl PlanCache {
    pub const fn new() -> Self {
        Self {
            reads: BTreeMap::new(),
        }
    }

    fn key(login: &str, url: &str) -> String {
        format!("{}\n{url}", login.to_ascii_lowercase())
    }

    /// Up to [`MAX_PLAN_FETCH`] pull requests with an Atlantis run that is
    /// not planning, changed since their comments were read, the least
    /// recently tried first, so a few busy ones never keep the others
    /// waiting.
    pub fn due<'a>(
        &self,
        login: &str,
        pulls: impl IntoIterator<Item = &'a PullRequest>,
    ) -> Vec<Due> {
        let mut due: Vec<(u64, bool, &PullRequest, &Plan)> = pulls
            .into_iter()
            .filter_map(|p| {
                let plan = p
                    .plan
                    .as_ref()
                    .filter(|plan| plan.stage != Stage::Planning)?;
                match self.reads.get(&Self::key(login, &p.url)) {
                    Some(read) if read.updated_at == p.updated_at => None,
                    read => Some((
                        read.map_or(0, |r| r.tried_ms),
                        read.is_some_and(|r| r.failures > 0),
                        p,
                        plan,
                    )),
                }
            })
            .collect();
        due.sort_by_key(|(tried, _, _, _)| *tried);
        // After a failed read it goes alone: with a long plan, two could
        // overflow the answer every time.
        let take = if due.first().is_some_and(|(_, failed, _, _)| *failed) {
            1
        } else {
            MAX_PLAN_FETCH
        };
        due.into_iter()
            .take(take)
            .map(|(_, _, p, plan)| Due {
                url: p.url.clone(),
                updated_at: p.updated_at.clone(),
                planned_at: plan.planned_at.clone(),
                author: plan.author.clone(),
            })
            .collect()
    }

    /// The outcome of reading one pull request at `updated_at`, for the plan
    /// run `planned_at`: `None` when the request failed (read again later,
    /// after the others), `Some(None)` when no plan was in sight (later
    /// comments pushed it out: what was known for the same run stands).
    pub fn record(
        &mut self,
        login: &str,
        url: &str,
        updated_at: &str,
        planned_at: &str,
        read: Option<Option<Detail>>,
        now_ms: u64,
    ) {
        let entry = self
            .reads
            .entry(Self::key(login, url))
            .or_insert_with(|| PlanRead {
                updated_at: String::new(),
                planned_at: String::new(),
                detail: None,
                tried_ms: 0,
                failures: 0,
            });
        entry.tried_ms = now_ms;
        let read = match read {
            Some(read) => {
                entry.failures = 0;
                Some(read)
            }
            None => {
                entry.failures = entry.failures.saturating_add(1);
                // Given up until the pull request changes: what was known stands.
                (entry.failures >= MAX_READ_FAILURES).then_some(None)
            }
        };
        if let Some(detail) = read {
            entry.updated_at = updated_at.into();
            if detail.is_some() || entry.planned_at != planned_at {
                entry.detail = detail;
            }
            entry.planned_at = planned_at.into();
        }
        while self.reads.len() > MAX_PLANS {
            let oldest = self
                .reads
                .iter()
                .min_by_key(|(_, read)| read.tried_ms)
                .map(|(key, _)| key.clone());
            if let Some(oldest) = oldest {
                self.reads.remove(&oldest);
            }
        }
    }

    /// The detail read for this plan run, if any.
    pub fn detail(&self, login: &str, url: &str, planned_at: &str) -> Option<&Detail> {
        self.reads
            .get(&Self::key(login, url))
            .filter(|read| read.planned_at == planned_at)
            .and_then(|read| read.detail.as_ref())
    }
}
