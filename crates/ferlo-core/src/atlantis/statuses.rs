use super::*;

/// One commit status, as far as it is read.
#[derive(Clone, Copy)]
struct Entry<'a> {
    state: &'a str,
    at: &'a str,
    description: &'a str,
    url: &'a str,
    creator: &'a str,
}

impl Entry<'_> {
    fn pending(&self) -> bool {
        matches!(self.state, "PENDING" | "EXPECTED")
    }
}

/// The run as the statuses of the pull request's last commit tell it;
/// `None` without Atlantis.
pub fn from_statuses(contexts: &Value) -> Option<Plan> {
    let mut plan_run: Option<Entry> = None;
    let mut apply_run: Option<Entry> = None;
    // Atlantis runs its pre-workflow hooks before a plan's first project and
    // before an apply's (#173).
    let mut hooks: Vec<Entry> = Vec::new();
    let mut planned: Vec<(&str, Entry)> = Vec::new();
    let mut applies: Vec<(&str, Entry)> = Vec::new();
    let mut checks_failed = false;
    for c in contexts.as_array().into_iter().flatten() {
        let (Some(name), Some(state)) = (c["context"].as_str(), c["state"].as_str()) else {
            continue;
        };
        let entry = Entry {
            state,
            at: c["createdAt"]
                .as_str()
                .filter(|t| t.len() <= 25)
                .unwrap_or(""),
            description: c["description"].as_str().unwrap_or(""),
            url: c["targetUrl"].as_str().unwrap_or(""),
            creator: c["creator"]["login"]
                .as_str()
                .filter(|l| l.len() <= 64)
                .unwrap_or(""),
        };
        if name == "atlantis/plan" {
            plan_run = Some(entry);
        } else if name == "atlantis/apply" {
            apply_run = Some(entry);
        } else if name.starts_with("atlantis/pre_workflow_hook") {
            hooks.push(entry);
        } else if let Some(project) = name.strip_prefix("atlantis/plan: ") {
            if project.chars().count() <= MAX_NAME_CHARS {
                planned.push((project, entry));
            }
        } else if let Some(project) = name.strip_prefix("atlantis/apply: ") {
            if project.chars().count() <= MAX_NAME_CHARS {
                applies.push((project, entry));
            }
        } else if !name.starts_with("atlantis") && matches!(state, "FAILURE" | "ERROR") {
            checks_failed = true;
        }
    }
    let plan_run = plan_run?;
    let (plan_at, author) = (plan_run.at, plan_run.creator);
    // A project's status counts only from the account that wrote the plan's:
    // anyone who may push can post one named for a project, with any numbers.
    let foreign = planned
        .iter()
        .chain(&applies)
        .any(|(_, e)| e.creator != author);
    planned.retain(|(_, e)| e.creator == author);
    applies.retain(|(_, e)| e.creator == author);
    let (add, change, destroy, projects, unchanged, failed) = plan_totals(&planned);
    let envs = accounts(planned.iter().filter_map(|(name, _)| environment(name)));
    let planned_stage = match plan_run.state {
        "PENDING" | "EXPECTED" => Stage::Planning,
        "SUCCESS" if failed == 0 => Stage::Planned,
        _ => Stage::PlanFailed,
    };
    let stands: Vec<Stand> = planned
        .iter()
        .take(MAX_PROJECTS)
        .map(|(name, e)| stand(name, e, &applies))
        .collect();
    // An apply counts once it came after the latest plan. Atlantis also
    // marks it done when there was nothing to apply, with no project of its
    // own; and it stays pending, done, when only some projects were applied.
    let (stage, at) = match apply_run {
        // The two of a plan that leaves nothing to apply come together.
        Some(apply) if apply.at > plan_at || (apply.at == plan_at && apply.state == "SUCCESS") => {
            let ran = applies.iter().any(|(_, p)| p.at > plan_at)
                || stands.iter().any(|s| s.applied.is_some());
            match apply.state {
                "PENDING" | "EXPECTED"
                    if apply
                        .description
                        .to_ascii_lowercase()
                        .contains("in progress") =>
                {
                    (Stage::Applying, apply.at)
                }
                "SUCCESS" if ran => (Stage::Applied, apply.at),
                "FAILURE" | "ERROR" => (Stage::ApplyFailed, apply.at),
                _ => (planned_stage, plan_at),
            }
        }
        _ => (planned_stage, plan_at),
    };
    // A live log only from the account that writes Atlantis's own plan
    // status, and only one named for Atlantis: anyone who may push can post
    // a status with any link, even one named "atlantis/plan".
    let trusted = named_for_atlantis(author);
    let link =
        |e: &Entry| (trusted && e.creator == author && is_job_url(e.url)).then(|| e.url.to_owned());
    let (live, runs, [runs_hidden, runs_done, runs_total]) =
        runs(stage, at, plan_at, &hooks, &planned, &applies, &link);
    let production = envs.iter().any(|e| e.production);
    let every = !foreign && !stands.is_empty() && stands.len() == planned.len();
    // Its word on the whole says nothing of a project planned again since.
    let all_done = |a: Entry| {
        a.state == "SUCCESS"
            && a.at >= plan_at
            && !stands
                .iter()
                .any(|s| s.planned_at.as_str() > a.at && !s.settled())
    };
    let settled = plan_run.state == "SUCCESS"
        && matches!(stage, Stage::Planned | Stage::Applied)
        && (apply_run.is_some_and(all_done) || (every && stands.iter().all(Stand::settled)));
    // Applied alone since its plan (`-p`): not to apply again.
    let done = |s: &&Stand| s.applied == Some(true);
    let applied_ids = stands.iter().filter(done).map(|s| s.id.clone()).collect();
    let left = stands
        .iter()
        .filter(|s| !done(s))
        .filter_map(|s| s.counts)
        .fold(Applied::default(), Applied::plus);
    let mut plan = Plan {
        stage,
        add,
        change,
        replace: 0,
        destroy,
        projects,
        unchanged,
        env: envs.first().map(|e| e.name.clone()),
        production,
        data: Vec::new(),
        alerts: Vec::new(),
        groups: Vec::new(),
        partial: add > 0 || change > 0 || destroy > 0,
        error: None,
        locked_by: None,
        comment_url: None,
        envs,
        live,
        runs,
        runs_hidden,
        runs_done,
        runs_total,
        applied: None,
        targets: Vec::new(),
        refused: None,
        refused_ids: Vec::new(),
        can_plan: false,
        can_apply: false,
        applied_ids,
        left,
        stands,
        settled,
        apart: false,
        failed,
        checks_failed,
        drift: false,
        at: at.into(),
        planned_at: plan_at.into(),
        author: author.into(),
        foreign,
    };
    plan.alerts = alerts(&plan);
    Some(plan)
}

/// One project, by its plan's status and the applies' after it.
fn stand(name: &str, plan: &Entry, applies: &[(&str, Entry)]) -> Stand {
    let planned = plan.state == "SUCCESS";
    let counts = plan_counts(plan.description).filter(|_| planned);
    let apply = applies
        .iter()
        .find(|(n, a)| *n == name && a.at > plan.at && !a.pending());
    Stand {
        id: name.into(),
        planned_at: plan.at.into(),
        counts: counts.map(|(add, change, destroy)| Applied {
            add,
            change,
            destroy,
        }),
        nothing: planned && counts.is_none() && plan.description.contains("No changes"),
        applied: apply.map(|(_, a)| a.state == "SUCCESS"),
    }
}

/// An account named for Atlantis: anyone who may push can post a status
/// named "atlantis/plan", only Atlantis's own account is named so.
pub(crate) fn named_for_atlantis(login: &str) -> bool {
    login.to_ascii_lowercase().contains("atlantis")
}

/// The plan's counts by its projects' statuses: (add, change, destroy,
/// projects planned, of them without changes, failed).
fn plan_totals(planned: &[(&str, Entry)]) -> (u32, u32, u32, u32, u32, u32) {
    let (mut add, mut change, mut destroy) = (0u32, 0u32, 0u32);
    let (mut projects, mut unchanged, mut failed) = (0u32, 0u32, 0u32);
    for (_, e) in planned {
        match e.state {
            "SUCCESS" => {
                projects = projects.saturating_add(1);
                match plan_counts(e.description) {
                    Some((a, ch, d)) if a > 0 || ch > 0 || d > 0 => {
                        add = add.saturating_add(a);
                        change = change.saturating_add(ch);
                        destroy = destroy.saturating_add(d);
                    }
                    _ => unchanged = unchanged.saturating_add(1),
                }
            }
            "FAILURE" | "ERROR" => {
                projects = projects.saturating_add(1);
                failed = failed.saturating_add(1);
            }
            _ => {}
        }
    }
    (add, change, destroy, projects, unchanged, failed)
}

/// Each account once, production first, as many as a card names.
pub(super) fn accounts<'a>(found: impl Iterator<Item = &'a str>) -> Vec<Env> {
    let mut envs: Vec<&str> = Vec::new();
    for env in found {
        if !envs.contains(&env) {
            envs.push(env);
        }
    }
    envs.sort_by_key(|e| !is_production(e));
    envs.into_iter()
        .take(MAX_ENVS)
        .map(|name| Env {
            name: name.into(),
            production: is_production(name),
        })
        .collect()
}

/// What runs now and the projects of the run shown (#173): the plan's while
/// planning and once planned, each plan project in the apply once it
/// applies. A running plan lists only its own projects so far.
fn runs(
    stage: Stage,
    at: &str,
    plan_at: &str,
    hooks: &[Entry],
    planned: &[(&str, Entry)],
    applies: &[(&str, Entry)],
    link: &dyn Fn(&Entry) -> Option<String>,
) -> (Option<Live>, Vec<Run>, [u32; 3]) {
    let applying = matches!(stage, Stage::Applying | Stage::Applied | Stage::ApplyFailed);
    // Every apply after the plan of its project: one at a time (`-p`) applies
    // it in parts, and a try again supersedes a failure project by project.
    let this_apply = |e: &Entry| e.at > plan_at;
    let make = |name: &str, state: RunState, plan: Option<&Entry>, log: Option<&Entry>| {
        let (add, change, destroy) = plan
            .and_then(|e| plan_counts(e.description))
            .unwrap_or_default();
        Run {
            name: name.into(),
            label: run_label(name),
            env: environment(name).map(str::to_owned),
            state,
            add,
            change,
            destroy,
            url: log.and_then(link),
        }
    };
    let state_of = |e: &Entry| match e.state {
        "PENDING" | "EXPECTED" => RunState::Running,
        "SUCCESS" => RunState::Done,
        _ => RunState::Failed,
    };
    // (state, when it ran, the run), sorted below.
    let mut all: Vec<(RunState, &str, Run)> = Vec::new();
    if applying {
        for (name, e) in planned.iter().filter(|(_, e)| e.state == "SUCCESS") {
            let apply = applies
                .iter()
                .find(|(n, a)| n == name && a.at > e.at)
                .map(|(_, a)| a);
            let counts = plan_counts(e.description);
            let no_changes = e.description.contains("No changes") || counts == Some((0, 0, 0));
            let (state, when) = match apply {
                // Left pending by an apply that stopped: it did not finish.
                Some(a) if a.pending() && !(stage == Stage::Applying && a.at >= at) => {
                    (RunState::Queued, a.at)
                }
                Some(a) => (state_of(a), a.at),
                None if no_changes => (RunState::Skipped, e.at),
                // Changes not applied: waiting, or left out of a partial apply.
                None if counts.is_some() => (RunState::Queued, e.at),
                // An empty description may hide changes: queued until the apply ends.
                None if stage == Stage::Applying => (RunState::Queued, e.at),
                None => (RunState::Skipped, e.at),
            };
            all.push((state, when, make(name, state, Some(e), apply.or(Some(e)))));
        }
        for (name, a) in applies.iter().filter(|(_, a)| this_apply(a)) {
            if !planned
                .iter()
                .any(|(n, e)| n == name && e.state == "SUCCESS")
            {
                all.push((state_of(a), a.at, make(name, state_of(a), None, Some(a))));
            }
        }
    } else {
        for (name, e) in planned {
            if stage == Stage::Planning && e.at < plan_at {
                continue;
            }
            all.push((state_of(e), e.at, make(name, state_of(e), Some(e), Some(e))));
        }
    }
    let live = matches!(stage, Stage::Planning | Stage::Applying).then(|| {
        // A hook left pending by an interrupted run is not this run's.
        let fresh = |h: &Entry| match (epoch_secs(at), epoch_secs(h.at)) {
            (Some(run), Some(hook)) => hook >= run.saturating_sub(30),
            _ => true,
        };
        let hook = hooks
            .iter()
            .filter(|h| h.pending() && fresh(h))
            .max_by_key(|h| h.at);
        let list = if stage == Stage::Applying {
            applies
        } else {
            planned
        };
        let project = list
            .iter()
            .filter(|(_, e)| e.pending() && e.at >= at)
            .max_by_key(|(_, e)| e.at);
        // A project that began after the hook: the preparation is over.
        let hook = hook.filter(|h| project.is_none_or(|(_, e)| e.at < h.at));
        match (hook, project) {
            (Some(hook), _) => Live {
                preparing: true,
                project: None,
                since: hook.at.into(),
                url: link(hook),
            },
            (None, Some((name, e))) => Live {
                preparing: false,
                project: Some((*name).into()),
                since: e.at.into(),
                url: link(e),
            },
            (None, None) => Live {
                preparing: false,
                project: None,
                since: at.into(),
                url: None,
            },
        }
    });
    all.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
    let count = |keep: &dyn Fn(RunState) -> bool| {
        let n = all.iter().filter(|(state, _, _)| keep(*state)).count();
        u32::try_from(n).unwrap_or(u32::MAX)
    };
    let done = count(&|s| s == RunState::Done);
    let total = count(&|s| s != RunState::Skipped);
    let hidden = u32::try_from(all.len().saturating_sub(MAX_RUNS)).unwrap_or(u32::MAX);
    let runs = all
        .into_iter()
        .take(MAX_RUNS)
        .map(|(_, _, run)| run)
        .collect();
    (live, runs, [hidden, done, total])
}

/// "data/rds" for "infraestructure/aws/production/sa-east-1/data/rds" (or
/// joined with `_`, as Atlantis names a project by its folders).
pub(super) fn run_label(name: &str) -> String {
    let sep = if name.contains('/') { '/' } else { '_' };
    let parts: Vec<&str> = name.split(sep).collect();
    match parts.iter().position(|p| is_region(p)) {
        Some(i) if i + 1 < parts.len() => parts[i + 1..].join(&sep.to_string()),
        _ => name.into(),
    }
}

/// A log on the Atlantis server: https, bounded, in one piece.
pub(super) fn is_job_url(url: &str) -> bool {
    // A host alone: no `user@` before it, which would send the browser elsewhere.
    let host = |h: &str| {
        !h.is_empty()
            && h.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'))
    };
    url.len() <= MAX_URL_CHARS
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
        && url
            .strip_prefix("https://")
            .and_then(|rest| rest.split_once('/'))
            .is_some_and(|(h, rest)| {
                let path = rest.split(['?', '#']).next().unwrap_or("");
                host(h) && format!("/{path}").contains("/jobs/")
            })
}

/// "Plan: 1 to import, 2 to add, 0 to change, 1 to destroy." (also behind a
/// log prefix) → (add, change, destroy); imports change nothing.
pub(super) fn plan_counts(text: &str) -> Option<(u32, u32, u32)> {
    let at = text.find("Plan: ")?;
    let (mut add, mut change, mut destroy) = (0, 0, 0);
    for part in text[at + "Plan: ".len()..].split(',') {
        let part = part.trim().trim_end_matches('.');
        let (n, what) = part.split_once(' ')?;
        let n: u32 = n.parse().ok()?;
        match what {
            "to add" => add = n,
            "to change" => change = n,
            "to destroy" => destroy = n,
            "to import" | "to forget" => {}
            _ => return None,
        }
    }
    Some((add, change, destroy))
}
