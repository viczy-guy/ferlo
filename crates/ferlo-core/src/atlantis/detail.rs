use super::*;

/// The statuses' run with the comments' detail: the changes grouped, the
/// data at risk, the environment by folder, the error or the lock. The
/// counts are the comments' when they add up to the statuses' (replacements
/// told apart) or show more going; otherwise the statuses', and the list is
/// partial. Only comments posted for this very run count.
pub fn with_detail(mut plan: Plan, detail: Option<&Detail>) -> Plan {
    let detail = detail.filter(|_| plan.stage != Stage::Planning);
    if plan.stage == Stage::ApplyFailed {
        let apply = detail
            .and_then(|d| d.apply.as_ref())
            .filter(|s| same_run(&s.created_at, &plan.at));
        plan.error = apply.and_then(|s| s.projects.iter().find_map(|p| p.error.clone()));
        // Atlantis ran none of it: every failure is its refusal, the plan
        // stands. Only a comment read whole says so of every project.
        let failed: Vec<&Project> = apply
            .filter(|s| !s.cut && !s.capped)
            .map(|s| s.projects.iter().filter(|p| p.error.is_some()).collect())
            .unwrap_or_default();
        if !failed.is_empty() && failed.iter().all(|p| p.refused) {
            plan.refused = Some(refusal(plan.error.as_deref().unwrap_or_default()));
            plan.refused_ids = failed.iter().map(|p| p.id()).collect();
        }
    }
    if plan.stage == Stage::Applied {
        plan.applied = detail.and_then(|d| applied(&d.completed, &plan.planned_at, plan.runs_done));
    }
    let section = detail
        .and_then(|d| d.plan.as_ref())
        .filter(|s| same_run(&s.created_at, &plan.planned_at));
    if let Some(section) = section {
        let earlier = detail.map_or(&[][..], |d| &d.earlier);
        let whole = alone::whole(section, earlier, &plan);
        merge(&mut plan, &whole);
    }
    plan.alerts = alerts(&plan);
    plan.can_plan = ask::can_plan(&plan);
    plan.can_apply = ask::can_apply(&plan);
    plan
}

fn merge(plan: &mut Plan, section: &Section) {
    plan.comment_url = Some(section.url.clone());
    plan.apart = alone::apart(section, plan);
    let mut ops = [0u64; 4];
    for project in &section.projects {
        for (sum, n) in ops.iter_mut().zip(project.ops) {
            *sum += u64::from(n);
        }
    }
    let [destroy, replace, change, add] = ops;
    let adds_up = !section.cut
        && add + replace == u64::from(plan.add)
        && destroy + replace == u64::from(plan.destroy)
        && change == u64::from(plan.change);
    // The statuses read one "Plan:" line per project: a project that prints
    // several (a run-all) may hide what goes; the comment never does. Part of
    // one only ever raises what goes.
    let more_going = destroy + replace > u64::from(plan.destroy);
    let clamp = |n: u64| u32::try_from(n).unwrap_or(u32::MAX);
    if adds_up || (more_going && !section.cut) {
        (plan.add, plan.change, plan.replace, plan.destroy) =
            (clamp(add), clamp(change), clamp(replace), clamp(destroy));
        plan.partial = section.capped;
    } else if more_going {
        // The statuses' adds count a replacement's creation, as many as their
        // destroys at most: told apart now.
        plan.add = plan.add.saturating_sub(clamp(replace).min(plan.destroy));
        (plan.replace, plan.destroy) = (clamp(replace), clamp(destroy));
    }
    let changed: Vec<&Project> = section
        .projects
        .iter()
        .filter(|p| !p.changes.is_empty())
        .collect();
    let mut groups: Vec<Group> = changed
        .iter()
        .flat_map(|project| {
            let label = (changed.len() > 1).then(|| project_label(project));
            project
                .changes
                .iter()
                .map(move |((op, kind), (count, address))| Group {
                    project: label.clone(),
                    op: *op,
                    kind: kind.clone(),
                    count: *count,
                    address: address.clone(),
                })
        })
        .collect();
    // The project with the most dangerous change first; in each, the most
    // dangerous, then the most numerous.
    let mut worst: BTreeMap<Option<String>, Op> = BTreeMap::new();
    for g in &groups {
        let op = worst.entry(g.project.clone()).or_insert(g.op);
        *op = (*op).min(g.op);
    }
    groups.sort_by(|a, b| {
        let key = |g: &Group| {
            (
                worst[&g.project],
                g.project.clone(),
                g.op,
                std::cmp::Reverse(g.count),
                g.kind.clone(),
            )
        };
        key(a).cmp(&key(b))
    });
    let data: std::collections::BTreeSet<&String> =
        section.projects.iter().flat_map(|p| &p.data).collect();
    plan.data = data.into_iter().cloned().collect();
    if groups.len() > SHOWN_GROUPS {
        groups.truncate(SHOWN_GROUPS);
        plan.partial = true;
    }
    plan.groups = groups;
    // Each project's numbers are the question's: only from a comment read
    // whole that adds up to the statuses, every project to its own.
    let own = |p: &Project| {
        let [destroy, replace, change, add] = p.ops;
        let printed = (
            add.saturating_add(replace),
            change,
            destroy.saturating_add(replace),
        );
        plan.runs
            .iter()
            .any(|r| r.name == p.id() && (r.add, r.change, r.destroy) == printed)
    };
    if adds_up && !section.capped && changed.iter().all(|p| own(p)) {
        plan.targets = targets(&changed, &plan.applied_ids);
    }
    plan.drift = section.projects.iter().any(|p| p.drift);
    // A project out of sight keeps its account: by its status's name.
    let hidden: Vec<String> = plan
        .stands
        .iter()
        .filter(|s| section.projects.iter().all(|p| p.id() != s.id))
        .filter_map(|s| environment(&s.id).map(str::to_owned))
        .collect();
    let envs: Vec<&str> = section
        .projects
        .iter()
        .filter_map(|p| environment(&p.dir))
        .chain(hidden.iter().map(String::as_str))
        .collect();
    if let Some(env) = envs.iter().find(|e| is_production(e)).or(envs.first()) {
        plan.env = Some((*env).to_owned());
        plan.production = envs.iter().any(|e| is_production(e));
        // The folders tell the accounts, whatever the projects are named.
        plan.envs = accounts(envs.into_iter());
    }
    // A plan status without a description may hide changes the comment shows.
    for run in plan
        .runs
        .iter_mut()
        .filter(|r| r.state == RunState::Skipped)
    {
        let Some(project) = section.projects.iter().find(|p| p.name == run.name) else {
            continue;
        };
        if !project.changes.is_empty() {
            let [destroy, replace, change, add] = project.ops;
            run.state = RunState::Queued;
            (run.add, run.change, run.destroy) = (
                add.saturating_add(replace),
                change,
                destroy.saturating_add(replace),
            );
            plan.runs_total = plan.runs_total.saturating_add(1);
        }
    }
    if plan.stage == Stage::PlanFailed {
        let locked: Vec<&Project> = section
            .projects
            .iter()
            .filter(|p| p.locked_by.is_some())
            .collect();
        let errors: Vec<&Project> = section
            .projects
            .iter()
            .filter(|p| p.error.is_some() && p.locked_by.is_none())
            .collect();
        plan.locked_by = locked.first().and_then(|p| p.locked_by);
        plan.error = errors
            .first()
            .or(locked.first())
            .and_then(|p| p.error.clone());
        // Only when every failure the statuses count is a lock in sight.
        let whole = !section.cut && !section.capped;
        if whole && plan.failed > 0 && locked.len() >= plan.failed as usize && errors.is_empty() {
            plan.stage = Stage::Locked;
        }
    }
}

/// With several projects changing, each one Atlantis can apply alone, by a
/// label of its own; every one or none, as "what is left" counts on them
/// (two workspaces of a folder share a label, a name may not be one word).
fn targets(changed: &[&Project], applied: &[String]) -> Vec<Target> {
    if changed.len() < 2 || changed.len() > MAX_RUNS {
        return Vec::new();
    }
    let labels: Vec<String> = changed.iter().map(|p| project_label(p)).collect();
    changed
        .iter()
        .zip(&labels)
        .map(|(project, label)| {
            if labels.iter().filter(|l| *l == label).count() > 1 {
                return None;
            }
            let command = ask::one("apply", project)?;
            let [destroy, replace, change, add] = project.ops;
            let env = environment(&project.dir).map(str::to_owned);
            let id = project.id();
            Some(Target {
                label: label.clone(),
                applied: applied.contains(&id),
                id,
                command,
                add: add.saturating_add(replace),
                change,
                destroy: destroy.saturating_add(replace),
                production: env.as_deref().is_some_and(is_production),
                env,
            })
        })
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default()
}

/// Why Atlantis refused an apply, from its words.
fn refusal(reason: &str) -> Refusal {
    let reason = reason.to_ascii_lowercase();
    if reason.contains("must be approved") {
        Refusal::Approval
    } else if reason.contains("must be mergeable") {
        Refusal::Mergeable
    } else if reason.contains("rebased") || reason.contains("diverged") {
        Refusal::Diverged
    } else if reason.contains("policies") {
        Refusal::Policies
    } else if reason.contains("locked") {
        Refusal::Locked
    } else {
        Refusal::Other
    }
}

/// What deserves care, the most serious first.
pub(super) fn alerts(plan: &Plan) -> Vec<Alert> {
    let mut out = Vec::new();
    let goes = plan.destroy > 0 || plan.replace > 0;
    if !plan.data.is_empty() {
        out.push(Alert::Data);
    } else if plan.production && goes {
        out.push(Alert::Production);
    }
    if plan.drift {
        out.push(Alert::Drift);
    }
    let failed = matches!(
        plan.stage,
        Stage::PlanFailed | Stage::Locked | Stage::ApplyFailed
    );
    if plan.partial && !failed {
        out.push(if plan.groups.is_empty() {
            Alert::NoDetail
        } else {
            Alert::Partial
        });
    }
    out
}

/// "production · components/compute/ec2/web": the environment and the
/// folders after the region, else the folder.
pub(super) fn project_label(project: &Project) -> String {
    let parts: Vec<&str> = project.dir.split('/').filter(|p| !p.is_empty()).collect();
    let label = match parts.iter().position(|p| is_region(p)) {
        Some(i) if i > 0 && i + 1 < parts.len() => {
            format!("{} · {}", parts[i - 1], parts[i + 1..].join("/"))
        }
        _ if !project.dir.is_empty() && project.dir != "." => project.dir.clone(),
        _ => project.name.clone(),
    };
    label.chars().take(MAX_NAME_CHARS).collect()
}
