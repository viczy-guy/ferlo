//! What the island tells the user about GitHub (#131): a review requested, a
//! pull request approved or failing, an Atlantis plan or apply (#161), a
//! failed action. The shell fetches; everything here only reads what came back.

use crate::atlantis::{read_comments, Comment, Detail, Plan, Stage};
use crate::github::{Checks, GithubSummary, PullRequest, Review};
use crate::session::truncate;
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

mod marks;
pub use marks::{
    parse_marks, parse_quote, review_path, Mark, Quote, QuoteCache, MAX_MARKS, MAX_QUOTE_FETCH,
};

mod api;
mod known;
#[cfg(test)]
pub(crate) mod tests;

pub use api::*;
pub use known::*;

/// Pull requests whose comments are read per poll; the others wait for the
/// next. Two keeps the answer (8 comments of up to 64 KiB each, JSON-escaped)
/// under the 2 MiB the shell reads.
pub const MAX_PLAN_FETCH: usize = 2;
/// Plans remembered; the least recently read go first.
const MAX_PLANS: usize = 64;
/// Comments read per pull request: an Atlantis plan, its continuations and
/// the apply after it.
const PLAN_COMMENTS: usize = 8;
/// Failed reads in a row of one pull request before waiting for it to change.
const MAX_READ_FAILURES: u8 = 3;
/// An apply stays news for an hour: Atlantis merges its pull request at once,
/// which leaves the open lists (#161).
const APPLIED_WINDOW_MS: u64 = 60 * 60 * 1000;
/// A pull request you approved is news for an hour after its merge (#260):
/// no flood of old ones at the first check.
const MERGED_WINDOW_MS: u64 = 60 * 60 * 1000;
/// One of yours is news for an hour after it was opened (decision 64).
const OPENED_WINDOW_MS: u64 = 60 * 60 * 1000;
pub const MAX_RUNS: usize = 10;
/// Failed actions older than this are not news.
const RUNS_WINDOW_MS: u64 = 24 * 60 * 60 * 1000;
const MAX_DETAIL_CHARS: usize = 60;
/// A title inside a phrase, its "…" included: the island is at most 460
/// points wide, and the phrase must keep "was approved!" in sight.
const MAX_TITLE_CHARS: usize = 24;
/// Pull requests in the Atlantis tab (#173).
const MAX_WATCHED: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NoticeKind {
    /// Someone asked for your review.
    Review,
    /// Your pull request was approved (#135).
    Approved,
    /// Your pull request's checks fail.
    Failed,
    /// An Atlantis plan of yours is ready and only adds or changes (#161).
    PlanReady,
    /// An Atlantis plan destroys or replaces something.
    PlanDestroys,
    /// An Atlantis plan failed.
    PlanFailed,
    /// An Atlantis apply of yours went through.
    Applied,
    /// An Atlantis apply of yours failed.
    ApplyFailed,
    /// An action you started failed.
    Action,
    /// Somebody mentioned you, or your team (#260).
    Mention,
    /// Somebody commented on your pull request.
    Comment,
    /// You were assigned a pull request.
    Assigned,
    /// Somebody asks for changes on your pull request.
    ChangesRequested,
    /// A pull request you approved was merged…
    Merged,
    /// …though its Atlantis plan was never applied.
    MergedUnapplied,
    /// A pull request of yours was just opened: who reviews it? (decision 64)
    Opened,
}

impl NoticeKind {
    /// Its switch in Settings → GitHub, "Also notify" (#260); `None`: always on.
    pub fn switch(self) -> Option<&'static str> {
        match self {
            Self::Mention => Some("mention"),
            Self::Comment => Some("comment"),
            Self::ChangesRequested => Some("changes_requested"),
            Self::Assigned => Some("assigned"),
            Self::Merged | Self::MergedUnapplied => Some("merged"),
            _ => None,
        }
    }
}

/// The notices Settings → GitHub can turn off, by name, all on by default.
pub const NOTICE_SWITCHES: [&str; 5] = [
    "mention",
    "comment",
    "changes_requested",
    "assigned",
    "merged",
];

pub fn is_notice_switch(name: &str) -> bool {
    NOTICE_SWITCHES.contains(&name)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Notice {
    /// The same while the notice stands; a new failure or plan gets a new one.
    pub key: String,
    pub kind: NoticeKind,
    /// Where it happened: "ferlo #128 · checks".
    pub detail: String,
    pub url: String,
    /// The pull request's number and short title, for the phrases that name
    /// it ("Your PR #128 (Short title) was approved!"); 0 and empty otherwise.
    pub number: u64,
    pub title: String,
    /// The Atlantis run it tells about; on a review request, its plan when
    /// that destroys nothing (#161).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<Plan>,
    /// Who did it, as GitHub names them: who mentioned or commented, asks
    /// for changes, merged (#260); who asks for a review (or opened the pull
    /// request), the newest approver (#90).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// Their words, on one line, cut.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quote: Option<String>,
    /// When it happened, as GitHub writes it (ISO 8601).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    /// A comment on a line of code: the file, and the line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u64>,
    /// A comment's or a mention's words: where a reply from its box goes (#261).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply: Option<crate::reply::Place>,
}

/// A failed workflow run the user started, from GitHub's own notice of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailedRun {
    pub id: String,
    pub repo: String,
    pub workflow: String,
    pub reference: String,
    pub updated_at: String,
    /// The run itself, once GitHub said which one stands failed there now.
    pub page: Option<String>,
}

impl FailedRun {
    /// GitHub's notice names no run: its repository's Actions page until asked.
    pub fn url(&self) -> String {
        self.page
            .clone()
            .unwrap_or_else(|| format!("https://github.com/{}/actions", self.repo))
    }

    /// This failure and no other: the same workflow failing again is another.
    pub fn key(&self) -> String {
        format!("action:{}:{}", self.id, self.updated_at)
    }
}

/// Where a failed run's branch or tag stands now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunNow {
    /// Nothing left to do: it passed since, or its branch is gone.
    Over,
    /// Still failed, on this page.
    Failed(String),
    /// Running again, not read, or nothing said of it: its notice stands.
    Unknown,
}

/// Everything worth a notice in one account's summary, most urgent first.
pub fn notices(summary: &GithubSummary) -> Vec<Notice> {
    let pr = |kind, key: &str, pull: &PullRequest, what: String| Notice {
        key: format!("{key}:{}", pull.url),
        kind,
        detail: bounded(&format!("{} #{} · {what}", short(&pull.repo), pull.number)),
        url: pull.url.clone(),
        number: pull.number,
        title: short_title(&pull.title),
        plan: None,
        by: None,
        quote: None,
        at: None,
        file: None,
        line: None,
        reply: None,
    };
    let mut out = Vec::new();
    let recent = iso_utc(summary.fetched_at_ms.saturating_sub(APPLIED_WINDOW_MS));
    let open = summary
        .mine
        .iter()
        .map(|p| (p, true, false))
        .chain(summary.review_requests.iter().map(|p| (p, false, false)));
    for (pull, own, merged) in open.chain(summary.merged.iter().map(|p| (p, true, true))) {
        let Some(plan) = &pull.plan else {
            continue;
        };
        let (kind, tag) = match plan.stage {
            // Once merged, only an apply is news, and for an hour.
            Stage::Applied if own && plan.at >= recent => (NoticeKind::Applied, "applied"),
            _ if merged => continue,
            Stage::PlanFailed => (NoticeKind::PlanFailed, "plan-failed"),
            Stage::Planned if plan.destroy > 0 || plan.replace > 0 => {
                (NoticeKind::PlanDestroys, "plan")
            }
            Stage::Planned if own && (plan.add > 0 || plan.change > 0) => {
                (NoticeKind::PlanReady, "plan")
            }
            Stage::ApplyFailed if own => (NoticeKind::ApplyFailed, "apply-failed"),
            _ => continue,
        };
        let where_ = plan.env.clone().unwrap_or_else(|| match plan.projects {
            0 | 1 => "Atlantis".into(),
            n => format!("{n} projects"),
        });
        let mut notice = pr(kind, tag, pull, where_);
        // Another run, another notice.
        notice.key.push_str(&format!(":{}", plan.at));
        notice.plan = Some(plan.clone());
        out.push(notice);
    }
    for pull in summary.mine.iter().filter(|pull| failure_told(pull)) {
        out.push(pr(NoticeKind::Failed, "failed", pull, "checks".into()));
    }
    for run in &summary.failed_runs {
        // On one of the user's own pull requests: "A PR failed!" says it,
        // unless Atlantis's notice speaks for that one: a workflow that never
        // started has no check run to fail its checks with (#260).
        if summary
            .mine
            .iter()
            .any(|p| p.repo == run.repo && p.head == run.reference && failure_told(p))
        {
            continue;
        }
        out.push(Notice {
            key: run.key(),
            kind: NoticeKind::Action,
            detail: bounded(&format!(
                "{} · {} ({})",
                short(&run.repo),
                run.workflow,
                run.reference
            )),
            url: run.url(),
            number: 0,
            title: String::new(),
            plan: None,
            by: None,
            quote: None,
            at: None,
            file: None,
            line: None,
            reply: None,
        });
    }
    // Changes asked on your own pull requests (#260): amber, they wait for
    // you. One per review: another withdrawn never brings one back.
    for pull in &summary.mine {
        for change in &pull.changes {
            let words = review_path(pull, change)
                .and_then(|path| summary.quotes.get(&path).cloned().flatten());
            let mut notice = pr(NoticeKind::ChangesRequested, "changes", pull, String::new());
            notice.key.push_str(&format!(
                ":{}:{}",
                change.by,
                change.at.as_deref().unwrap_or_default()
            ));
            notice.detail = where_(pull);
            notice.by = Some(change.by.clone());
            notice.at = change.at.clone();
            if let Some(words) = words {
                notice.url = words.url;
                notice.quote = Some(words.text).filter(|text| !text.is_empty());
            }
            out.push(notice);
        }
    }
    // A pull request you approved merged in the last hour (#260); amber when
    // its Atlantis plan was never applied: the cloud is not what the code says.
    let recent_merge = iso_utc(summary.fetched_at_ms.saturating_sub(MERGED_WINDOW_MS));
    for pull in &summary.approved_merged {
        let Some(at) = pull.merged_at.as_ref().filter(|at| **at >= recent_merge) else {
            continue;
        };
        let unapplied = pull.plan.as_ref().is_some_and(|plan| match plan.stage {
            Stage::Applied | Stage::Applying => false,
            // "No changes": nothing to apply.
            Stage::Planned => [plan.add, plan.change, plan.replace, plan.destroy]
                .iter()
                .any(|n| *n > 0),
            // Planning, failed or locked: nothing was applied.
            _ => true,
        });
        // Merged by you: no news, unless its plan was never applied.
        let yours = pull
            .merged_by
            .as_deref()
            .is_some_and(|by| by.eq_ignore_ascii_case(&summary.login));
        if yours && !unapplied {
            continue;
        }
        let kind = if unapplied {
            NoticeKind::MergedUnapplied
        } else {
            NoticeKind::Merged
        };
        let mut notice = pr(kind, "merged", pull, String::new());
        // The phrase names the number already.
        notice.detail = bounded(short(&pull.repo));
        notice.plan = pull.plan.clone();
        notice.by = pull.merged_by.clone();
        notice.at = Some(at.clone());
        out.push(notice);
    }
    // Just opened, by a conversation of Ferlo's or not: who reviews it?
    let recent_open = iso_utc(summary.fetched_at_ms.saturating_sub(OPENED_WINDOW_MS));
    for pull in &summary.mine {
        if pull
            .created_at
            .as_ref()
            .is_some_and(|at| *at >= recent_open)
        {
            let mut notice = pr(NoticeKind::Opened, "opened", pull, pull.title.clone());
            notice.at = pull.created_at.clone();
            out.push(notice);
        }
    }
    for pull in &summary.review_requests {
        let who = pull.author.as_deref().unwrap_or("review");
        let mut notice = pr(NoticeKind::Review, "review", pull, who.into());
        // Whose photo leads it (#90): who asks, or who opened it.
        notice.by = pull.requested_by.clone().or_else(|| pull.author.clone());
        // A plan that destroys has its own notice; any other rides along.
        notice.plan = pull
            .plan
            .clone()
            .filter(|p| p.stage == Stage::Planned && p.destroy == 0 && p.replace == 0);
        out.push(notice);
    }
    for pull in &summary.mine {
        // Whatever its checks do, or a red-then-green CI would announce the
        // same approval twice; while they fail, "A PR failed!" stands beside it.
        if !pull.draft && pull.review == Review::Approved {
            out.push(Notice {
                key: format!("approved:{}", pull.url),
                kind: NoticeKind::Approved,
                // The phrase names the number already.
                detail: bounded(short(&pull.repo)),
                url: pull.url.clone(),
                number: pull.number,
                title: short_title(&pull.title),
                plan: None,
                // The newest approver, named and in the photo (#90).
                by: pull.approved_by.first().cloned(),
                quote: None,
                at: None,
                file: None,
                line: None,
                reply: None,
            });
        }
    }
    // What GitHub's notifications mark (#260). A comment shows once its
    // words are read, each comment once: never the user's own, a bot's or
    // Atlantis's, nor one a change request told already. A mention, once per
    // thread, with its words while they name the user (or the team that
    // brought it); an assignment, without words.
    for mark in &summary.marks {
        let read = mark.comment.as_deref().map(|path| summary.quotes.get(path));
        let words = read.flatten().and_then(Option::as_ref);
        let person = |words: &&Quote| !words.by.eq_ignore_ascii_case(&summary.login) && !words.bot;
        let (key, words) = match mark.kind {
            NoticeKind::Comment => {
                let Some(words) = words.filter(person).filter(|w| {
                    !atlantis_account(summary, &w.by) && !told_by_change(summary, &mark.url, w)
                }) else {
                    continue;
                };
                let id = mark
                    .comment
                    .as_deref()
                    .and_then(|path| path.rsplit('/').next())
                    .unwrap_or_default();
                (format!("comment:{}:{id}", mark.thread), Some(words))
            }
            NoticeKind::Mention => (
                format!("mention:{}", mark.thread),
                words
                    .filter(person)
                    .filter(|w| w.mentions || (mark.team && w.teams)),
            ),
            _ => (format!("assigned:{}", mark.thread), None),
        };
        out.push(Notice {
            key,
            kind: mark.kind,
            // "You were assigned #93" names the number already.
            detail: if mark.kind == NoticeKind::Assigned {
                bounded(short(&mark.repo))
            } else {
                bounded(&format!("{} #{}", short(&mark.repo), mark.number))
            },
            url: words.map_or_else(|| mark.url.clone(), |w| w.url.clone()),
            number: mark.number,
            title: short_title(&mark.title),
            plan: None,
            by: words.map(|w| w.by.clone()),
            quote: words
                .map(|w| w.text.clone())
                .filter(|text| !text.is_empty()),
            at: Some(
                words
                    .and_then(|w| w.at.clone())
                    .unwrap_or_else(|| mark.updated_at.clone()),
            ),
            file: words.and_then(|w| w.file.clone()),
            line: words.and_then(|w| w.line),
            reply: words.and_then(|w| crate::reply::place(mark, w)),
        });
    }
    // Turned off in Settings (#260): the island never hears of them.
    keep_switched_on(&mut out, &summary.off);
    out
}

/// Whether an own pull request's failing checks get "A PR failed!": not
/// when Atlantis failed and nothing else did, which its notice tells.
fn failure_told(pull: &PullRequest) -> bool {
    let atlantis_failed = pull.plan.as_ref().is_some_and(|p| {
        !p.checks_failed
            && matches!(
                p.stage,
                Stage::PlanFailed | Stage::Locked | Stage::ApplyFailed
            )
    });
    pull.checks == Checks::Failing && !atlantis_failed
}

/// Whether `by` runs Atlantis: the account that writes its statuses on any
/// pull request in sight, merged ones too. Its comments are told as plans.
fn atlantis_account(summary: &GithubSummary, by: &str) -> bool {
    summary
        .mine
        .iter()
        .chain(&summary.review_requests)
        .chain(&summary.merged)
        .chain(&summary.approved_merged)
        .filter_map(|pull| pull.plan.as_ref())
        .any(|plan| plan.author.eq_ignore_ascii_case(by))
}

/// Whether these words came in a review that asks for changes on that pull
/// request of the user's: its notice tells them already, unless turned off.
fn told_by_change(summary: &GithubSummary, url: &str, words: &Quote) -> bool {
    switched_on(NoticeKind::ChangesRequested, &summary.off)
        && words.review.is_some()
        && summary
            .mine
            .iter()
            .filter(|pull| pull.url.eq_ignore_ascii_case(url))
            .flat_map(|pull| &pull.changes)
            .any(|change| change.review == words.review)
}

/// Leaves out the notices turned off in Settings → GitHub → "Also notify"
/// (#260); the others always show.
pub fn keep_switched_on(notices: &mut Vec<Notice>, off: &[String]) {
    notices.retain(|n| switched_on(n.kind, off));
}

fn switched_on(kind: NoticeKind, off: &[String]) -> bool {
    kind.switch()
        .is_none_or(|name| !off.iter().any(|o| o == name))
}

/// "ferlo #128": where a pull request is.
fn where_(pull: &PullRequest) -> String {
    bounded(&format!("{} #{}", short(&pull.repo), pull.number))
}

/// A pull request in the island's Atlantis tab (#173).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Watched {
    pub pull: PullRequest,
    /// The user's own; else it asks for their review.
    pub own: bool,
    pub merged: bool,
    /// 0 while its run goes, 1 locked, 2 moved in the last hour; with
    /// `at`, when it moved, the island orders the accounts' tabs as one.
    pub order: u8,
    pub at: String,
}

/// The Atlantis tab (#173): runs going first, then locked plans (they still
/// wait, however long), then the rest that moved in the last hour, the
/// latest first. What has not moved for an hour stays only on the GitHub
/// card; a merged pull request shows only for its apply.
pub fn watched(summary: &GithubSummary) -> Vec<Watched> {
    let recent = iso_utc(summary.fetched_at_ms.saturating_sub(APPLIED_WINDOW_MS));
    let all = summary
        .mine
        .iter()
        .map(|p| (p, true, false))
        .chain(summary.review_requests.iter().map(|p| (p, false, false)))
        .chain(summary.merged.iter().map(|p| (p, true, true)));
    let mut out: Vec<Watched> = Vec::new();
    for (pull, own, merged) in all {
        let Some(plan) = &pull.plan else {
            continue;
        };
        let order = match plan.stage {
            _ if merged && plan.stage != Stage::Applied => continue,
            Stage::Planning | Stage::Applying => 0,
            Stage::Locked => 1,
            _ if plan.at < recent => continue,
            _ => 2,
        };
        if out.iter().any(|w| w.pull.url == pull.url) {
            continue;
        }
        out.push(Watched {
            pull: pull.clone(),
            own,
            merged,
            order,
            at: plan.at.clone(),
        });
    }
    out.sort_by(|a, b| a.order.cmp(&b.order).then(b.at.cmp(&a.at)));
    out.truncate(MAX_WATCHED);
    out
}

fn short(repo: &str) -> &str {
    repo.rsplit('/').next().unwrap_or(repo)
}

fn bounded(text: &str) -> String {
    truncate(text, MAX_DETAIL_CHARS)
}

/// "Notices on the island…": at most [`MAX_TITLE_CHARS`] with the "…",
/// never a space before it.
// shortcut: cuts on characters, so a long title can split a joined emoji
// (👩‍💻); cut on graphemes if titles like that turn up.
fn short_title(title: &str) -> String {
    if title.chars().count() <= MAX_TITLE_CHARS {
        return title.into();
    }
    let cut: String = title.chars().take(MAX_TITLE_CHARS - 1).collect();
    format!("{}…", cut.trim_end())
}

/// Notice keys kept between launches, per account, so what came while Ferlo
/// was closed is news (#157): at most this many keys in all, each at most this
/// long (a longer one is never news, since it could not be kept).
pub const MAX_KNOWN: usize = 1000;
pub const MAX_KNOWN_KEY: usize = 300;
const MAX_KNOWN_LOGIN: usize = 64;
/// The most the kept keys take as JSON, every character escaped at worst.
pub const MAX_KNOWN_BYTES: u64 = (MAX_KNOWN * (2 * MAX_KNOWN_KEY + 3)
    + crate::github::MAX_ACCOUNTS * (2 * MAX_KNOWN_LOGIN + 6)
    + 2) as u64;

/// Each account's notice keys at its last answer, by lowercase login.
pub type Known = BTreeMap<String, BTreeSet<String>>;

/// Kinds a file saved before #260 could not hold: against one, never news.
const SINCE_260: [&str; 5] = ["changes:", "merged:", "mention:", "comment:", "assigned:"];
/// The entry that marks a file saved with them.
const SAVED_WITH_260: &str = "#260";
