//! Atlantis on pull requests (#161): what the latest plan adds, changes,
//! replaces and destroys. The commit statuses tell where the run stands and
//! the counts, at every check; Atlantis's own plan comment tells the detail,
//! read once the pull request changes. Everything here only reads what came
//! back.

use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;

pub mod ask;

mod alone;
mod comments;
mod cover;
mod detail;
mod fields;
mod parts;
mod sheet;
#[cfg(test)]
mod sheet_tests;
mod statuses;
#[cfg(test)]
mod tests;

pub use alone::Alone;
pub use comments::*;
pub use detail::*;
pub use sheet::*;
pub use statuses::*;

/// Folders whose name makes an environment production, as the maintainer
/// set them (24/11/2026, "for now").
const PRODUCTION: [&str; 5] = ["production", "prod", "prd", "infraestructure", "network"];
/// Destroying or replacing one of these loses data or keys.
const DATA: [&str; 21] = [
    "aws_backup_vault",
    "aws_cognito_user_pool",
    "aws_db_instance",
    "aws_docdb_cluster",
    "aws_dynamodb_table",
    "aws_ebs_volume",
    "aws_ecr_repository",
    "aws_efs_file_system",
    "aws_elasticache_cluster",
    "aws_elasticache_replication_group",
    "aws_elasticsearch_domain",
    "aws_kinesis_stream",
    "aws_kms_key",
    "aws_msk_cluster",
    "aws_neptune_cluster",
    "aws_opensearch_domain",
    "aws_rds_cluster",
    "aws_redshift_cluster",
    "aws_route53_zone",
    "aws_s3_bucket",
    "aws_secretsmanager_secret",
];
const MAX_NAME_CHARS: usize = 300;
const MAX_ERROR_CHARS: usize = 200;
const MAX_PROJECTS: usize = 200;
/// Groups kept from one comment; what destroys or replaces gets room past
/// it, so the data at risk is never the part left out.
const MAX_GROUPS: usize = 300;
const MAX_DANGER_GROUPS: usize = 400;
/// Groups the island lists.
const SHOWN_GROUPS: usize = 60;
/// A comment belongs to a run when posted this long before its last status
/// at most (real plans: 0 to 3 s), or this long after: a plan run again
/// takes longer than that, so its predecessor's comment is never taken.
const BEFORE_RUN_SECS: i64 = 30;
const AFTER_RUN_SECS: i64 = 10;
/// Accounts named on a pull request's card (#173), production first.
const MAX_ENVS: usize = 6;
/// Projects listed in the Atlantis tab (#173); the counts stay complete.
const MAX_RUNS: usize = 40;
/// A live log's link, at most this long.
const MAX_URL_CHARS: usize = 512;

/// Where a pull request's latest Atlantis run stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Planning,
    Planned,
    PlanFailed,
    /// Every failed project waits for another pull request's lock.
    Locked,
    Applying,
    Applied,
    ApplyFailed,
}

/// What a plan does to one resource, the most dangerous first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    Destroy,
    Replace,
    Change,
    Add,
}

/// What deserves care in a plan, the most serious first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Alert {
    /// Data or keys destroyed or replaced: the types are in `data`.
    Data,
    /// Something destroyed or replaced in production.
    Production,
    /// Objects changed outside Terraform: the apply undoes it.
    Drift,
    /// The list shows part of the plan; the counts are complete.
    Partial,
    /// Only the statuses' counts so far.
    NoDetail,
}

/// Changes of one kind, in one project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Group {
    /// The project, when the plan has several with changes.
    pub project: Option<String>,
    pub op: Op,
    /// The resource type: "aws_instance".
    pub kind: String,
    pub count: u32,
    /// The first resource's address, shown when it is alone.
    pub address: String,
}

/// What a project of the run shown is doing (#173).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RunState {
    Running,
    Failed,
    /// Waiting for its turn in an apply.
    Queued,
    Done,
    /// Nothing to apply: its plan changes nothing.
    Skipped,
}

/// One project of the run shown (#173): the plan's while it plans and once
/// planned, the apply's once it applies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Run {
    pub name: String,
    /// The folders after the region: "data/rds", else the name.
    pub label: String,
    pub env: Option<String>,
    pub state: RunState,
    /// Its plan's counts, once planned.
    pub add: u32,
    pub change: u32,
    pub destroy: u32,
    /// Its log on the Atlantis server, live while it runs.
    pub url: Option<String>,
}

/// An account a run's projects are in (#173): the folder before the region.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Env {
    pub name: String,
    pub production: bool,
}

/// What an apply did, as Terraform tells it at the end of each project
/// ("Apply complete! Resources: 2 added, 1 changed, 0 destroyed."): a
/// replacement counts once added and once destroyed (#248).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Applied {
    pub add: u32,
    pub change: u32,
    pub destroy: u32,
}

impl Applied {
    fn plus(self, other: Self) -> Self {
        Self {
            add: self.add.saturating_add(other.add),
            change: self.change.saturating_add(other.change),
            destroy: self.destroy.saturating_add(other.destroy),
        }
    }
}

/// One project of a plan that changes several, to apply alone (#163).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Target {
    /// As the Resumo heads its changes (`Group::project`).
    pub label: String,
    /// Atlantis's id for it, as its statuses name it: its name, else
    /// "dir/workspace".
    pub id: String,
    /// The comment that applies it alone: "atlantis apply -p name".
    pub command: String,
    /// Its own counts, as Terraform prints them, and where.
    pub add: u32,
    pub change: u32,
    pub destroy: u32,
    pub env: Option<String>,
    pub production: bool,
    /// Applied since the plan, alone.
    pub applied: bool,
}

/// One project as its statuses tell it: Atlantis plans and applies each by
/// itself too (`-p`), so each has its own times.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stand {
    /// Atlantis's id for it.
    pub id: String,
    pub planned_at: String,
    /// Its plan's counts, as Terraform prints them; none when it failed, runs,
    /// or changes nothing.
    pub counts: Option<Applied>,
    /// It has nothing to apply: its plan says so.
    pub nothing: bool,
    /// How its last apply after that plan ended.
    pub applied: Option<bool>,
}

impl Stand {
    /// Nothing of it is left to apply.
    pub fn settled(&self) -> bool {
        self.nothing || self.applied == Some(true)
    }
}

/// Why Atlantis refused to apply, by its own words ("**Apply Failed**: …").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    Approval,
    Mergeable,
    /// The base branch moved: it must be merged into the pull request.
    Diverged,
    Policies,
    Locked,
    /// Words of its own, in the plan's `error`.
    Other,
}

/// What runs now in a plan or an apply (#173).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Live {
    /// Atlantis prepares (its pre-workflow hooks), before the first project.
    pub preparing: bool,
    /// The project running, once one is.
    pub project: Option<String>,
    /// Since when, as GitHub writes it.
    pub since: String,
    /// The live log of what runs.
    pub url: Option<String>,
}

/// A pull request's latest Atlantis run, as the island shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Plan {
    pub stage: Stage,
    pub add: u32,
    pub change: u32,
    pub replace: u32,
    pub destroy: u32,
    /// Projects planned so far (every one, once planned), and those of them
    /// without changes.
    pub projects: u32,
    pub unchanged: u32,
    /// The environment shown: production first, else the first one found.
    pub env: Option<String>,
    pub production: bool,
    /// Resource types whose data a destroy or a replace loses.
    pub data: Vec<String>,
    pub alerts: Vec<Alert>,
    pub groups: Vec<Group>,
    /// The list shows part of the plan, or none of it.
    pub partial: bool,
    pub error: Option<String>,
    pub locked_by: Option<u64>,
    /// The plan's comment on GitHub.
    pub comment_url: Option<String>,
    /// Every account its projects are in, production first (#173).
    pub envs: Vec<Env>,
    /// While a plan or an apply runs: what runs now.
    pub live: Option<Live>,
    /// The projects of the run shown: running, failed, queued, done, skipped.
    pub runs: Vec<Run>,
    /// Projects left out of `runs` for size.
    pub runs_hidden: u32,
    /// Of the run shown, the projects done and those it runs (an apply
    /// skips the ones without changes), counted before `runs` is cut.
    pub runs_done: u32,
    pub runs_total: u32,
    /// Once applied: what the applies of this plan did, by their comments;
    /// `None` until every project's end was read (#248).
    pub applied: Option<Applied>,
    /// With several projects changing, each one, to apply alone (#163).
    pub targets: Vec<Target>,
    /// An apply Atlantis refused to run (its approval, its mergeability…):
    /// the plan stands, to apply once that is met (#163).
    pub refused: Option<Refusal>,
    /// What the island may ask Atlantis now, as `ask::comment` allows it (#163).
    pub can_plan: bool,
    pub can_apply: bool,
    /// The projects that refusal is about: their plan stands, another's failed apply does not.
    #[serde(skip)]
    pub refused_ids: Vec<String>,
    /// Projects applied since their plan, by Atlantis's id for them.
    pub applied_ids: Vec<String>,
    /// What an apply of all of it has left to do, by the statuses.
    pub left: Applied,
    /// Every project of it.
    #[serde(skip)]
    pub stands: Vec<Stand>,
    /// Atlantis says all of it is applied, or that nothing was to: by its
    /// word on the whole, or on every project.
    #[serde(skip)]
    pub settled: bool,
    /// An apply of all of it would not do what its statuses tell: Atlantis
    /// threw some of its plans away, or they are out of sight.
    #[serde(skip)]
    pub apart: bool,
    /// Projects whose plan failed, by their statuses.
    #[serde(skip)]
    pub failed: u32,
    /// A status that is not Atlantis's fails too (another CI).
    #[serde(skip)]
    pub checks_failed: bool,
    #[serde(skip)]
    pub drift: bool,
    /// When this run's stage began, as GitHub writes it: a new run, a new
    /// notice; and the island's comment to Atlantis was taken (#163).
    pub at: String,
    /// When its plan ran: a comment is only ever read as this plan's when
    /// posted then. The island keeps an explanation (#162) by it.
    pub planned_at: String,
    /// The account that wrote the plan's status: only its comments are read.
    #[serde(skip)]
    pub author: String,
    /// A project's status came from another account: left out, so what an
    /// apply would do is not known (#163).
    #[serde(skip)]
    pub foreign: bool,
}

impl Plan {
    /// Whether that project's plan is still the one of the comment posted at
    /// `posted`: Atlantis posts it once the statuses of its projects are in.
    fn still_planned(&self, id: &str, posted: &str) -> bool {
        self.stands.iter().any(|s| {
            s.id == id
                && matches!(
                    (epoch_secs(&s.planned_at), epoch_secs(posted)),
                    (Some(at), Some(posted)) if at <= posted + AFTER_RUN_SECS
                )
        })
    }

    /// Whether the URL is one of this run's links: its plan comment, or the
    /// live log of its preparation or of a project (#173).
    pub fn has_link(&self, url: &str) -> bool {
        self.comment_url.as_deref() == Some(url)
            || self.live.as_ref().and_then(|l| l.url.as_deref()) == Some(url)
            || self.runs.iter().any(|r| r.url.as_deref() == Some(url))
    }
}

/// The environment of a project, by its folder or its name (Atlantis joins
/// the folders of a generated name with `_`): the folder right before the
/// region (`…/production/sa-east-1/…`). Without a region, a production
/// folder anywhere. A root folder or a sub-folder that happens to share a
/// production name (`infraestructure/…`, `…/networking/…`) is no environment.
pub fn environment(path: &str) -> Option<&str> {
    let parts: Vec<&str> = if path.contains('/') {
        path.split('/').collect()
    } else {
        path.split('_').collect()
    };
    if let Some(i) = parts.iter().position(|p| is_region(p)) {
        return parts[..i].last().copied().filter(|p| !p.is_empty());
    }
    parts.into_iter().find(|p| is_production(p))
}

pub fn is_production(env: &str) -> bool {
    PRODUCTION.iter().any(|p| p.eq_ignore_ascii_case(env))
}

/// "sa-east-1", "us-gov-west-1": letters, then words, then a number.
fn is_region(part: &str) -> bool {
    let words: Vec<&str> = part.split('-').collect();
    let Some((number, letters)) = words.split_last() else {
        return false;
    };
    words.len() >= 3
        && words[0].len() == 2
        && letters
            .iter()
            .all(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_lowercase()))
        && !number.is_empty()
        && number.bytes().all(|b| b.is_ascii_digit())
}
