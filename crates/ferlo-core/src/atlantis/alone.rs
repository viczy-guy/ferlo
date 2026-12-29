//! Each project of a plan by itself: Atlantis plans one alone (`atlantis
//! plan -p name`) and keeps the others' plans, and applies one alone even
//! when another failed. A plan is then the latest word on each project, out
//! of several comments.

use super::*;

/// One project of a plan, and what may be asked for it alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Alone {
    #[serde(flatten)]
    pub target: Target,
    /// The comment that plans it alone: "atlantis plan -p name".
    pub plan: String,
    /// Atlantis threw its plan away, as another project failed: it is planned
    /// again before it is applied.
    pub unsaved: bool,
    pub can_plan: bool,
    pub can_apply: bool,
}

/// The latest plan with the projects it left as they were, each as its last
/// plan before it said, while that is the one its own status tells of.
pub(super) fn whole(latest: &Section, earlier: &[Section], plan: &Plan) -> Section {
    let mut all = latest.clone();
    let missing = |all: &Section| {
        let here = |s: &&Stand| all.projects.iter().any(|p| p.id() == s.id);
        plan.stands.iter().any(|s| !here(&s))
    };
    // A server that merges by itself keeps every plan or none: once one
    // failed, the ones before it are gone too.
    let every_or_none = [latest]
        .into_iter()
        .chain(earlier)
        .any(|s| s.projects.iter().any(|p| p.unsaved));
    let fails = |s: &Section| s.projects.iter().any(|p| p.error.is_some());
    let mut gone = every_or_none && fails(latest);
    for section in earlier.iter().rev() {
        if !missing(&all) {
            break;
        }
        for project in &section.projects {
            let id = project.id();
            if plan.still_planned(&id, &section.created_at)
                && all.projects.iter().all(|p| p.id() != id)
            {
                all.projects.push(Project {
                    unsaved: project.unsaved || gone,
                    ..project.clone()
                });
                all.capped |= section.capped;
            }
        }
        gone |= every_or_none && fails(section);
    }
    all
}

/// Whether an apply of all of it would do something else than its statuses
/// tell: a plan with changes was thrown away, or was made before one of only
/// some projects and is out of sight.
pub(super) fn apart(section: &Section, plan: &Plan) -> bool {
    let mut open = plan
        .stands
        .iter()
        .filter(|s| s.counts.is_some() && s.applied != Some(true));
    let some_only = section.projects.len() < plan.stands.len() && !section.cut;
    open.any(|s| match section.projects.iter().find(|p| p.id() == s.id) {
        Some(project) => project.unsaved,
        None => some_only,
    })
}

/// Every project of the plan that a comment can name, of a plan of several;
/// none until the plan's own comment is read.
pub(super) fn alone(plan: &Plan, detail: &Detail) -> Vec<Alone> {
    let Some(latest) = detail
        .plan
        .as_ref()
        .filter(|s| same_run(&s.created_at, &plan.planned_at))
    else {
        return Vec::new();
    };
    if plan.stands.len() < 2 {
        return Vec::new();
    }
    let all = whole(latest, &detail.earlier, plan);
    let known = |p: &&Project| plan.stands.iter().any(|s| s.id == p.id());
    all.projects
        .iter()
        .filter(known)
        .filter_map(|project| {
            let id = project.id();
            let env = environment(&project.dir).or_else(|| environment(&project.name));
            let [destroy, replace, change, add] = project.ops;
            let n = Applied {
                add: add.saturating_add(replace),
                change,
                destroy: destroy.saturating_add(replace),
            };
            Some(Alone {
                plan: ask::one("plan", project)?,
                unsaved: project.unsaved,
                can_plan: ask::can_plan_one(plan, &id),
                can_apply: ask::can_apply_one(plan, &id, project.unsaved, n),
                target: Target {
                    label: project_label(project),
                    command: ask::one("apply", project)?,
                    applied: plan.applied_ids.contains(&id),
                    id,
                    add: n.add,
                    change: n.change,
                    destroy: n.destroy,
                    production: env.is_some_and(is_production),
                    env: env.map(str::to_owned),
                },
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::ask::{comment, Ask};
    use super::*;
    use serde_json::{json, Value};

    const BOT: &str = "atlantis-acme[bot]";
    const FIRST: &str = "2026-11-25T10:00:00Z";
    const APPLIED: &str = "2026-11-25T10:10:00Z";
    const AGAIN: &str = "2026-11-25T10:20:00Z";

    fn status(context: &str, state: &str, description: &str, at: &str) -> Value {
        json!({"context": context, "state": state, "description": description, "createdAt": at, "creator": {"login": BOT}})
    }

    /// Three projects: "a" adds one, "b" as asked, "c" changes nothing.
    fn statuses(plan: (&str, &str), b: (&str, &str, &str), more: &[Value]) -> Plan {
        let mut all = vec![
            status("atlantis/plan", plan.0, "", plan.1),
            status(
                "atlantis/plan: a",
                "SUCCESS",
                "Plan: 1 to add, 0 to change, 0 to destroy.",
                FIRST,
            ),
            status("atlantis/plan: b", b.0, b.1, b.2),
            status(
                "atlantis/plan: c",
                "SUCCESS",
                "No changes. Your infrastructure matches the configuration.",
                FIRST,
            ),
        ];
        all.extend_from_slice(more);
        from_statuses(&Value::Array(all)).unwrap()
    }

    const NOT_SAVED: &str = "This plan was not saved because one or more projects failed and automerge requires all plans pass.";

    fn first_plan(after: &str) -> String {
        format!("Ran Plan for 3 projects:\n\n### 1. project: `a` dir: `live/production/sa-east-1/a` workspace: `default`\n```diff\n  # aws_instance.a will be created\n```\n{after}\n### 2. project: `b` dir: `live/staging/sa-east-1/b` workspace: `default`\n**Plan Error**\n```\nError: no such module\n```\n### 3. project: `c` dir: `live/staging/sa-east-1/c` workspace: `default`\n```diff\nNo changes. Your infrastructure matches the configuration.\n```\n### Plan Summary\n\n3 projects, 1 with changes, 1 with no changes, 1 failed\n")
    }
    const B_ALONE: &str = "Ran Plan for project: `b` dir: `live/staging/sa-east-1/b` workspace: `default`\n```diff\n  # aws_instance.b will be created\n  # aws_instance.c will be created\n```\n";
    const B_FAILS: &str = "Ran Plan for project: `b` dir: `live/staging/sa-east-1/b` workspace: `default`\n**Plan Error**\n```\nError: still no such module\n```\n";
    const B_PLANNED: (&str, &str, &str) = (
        "SUCCESS",
        "Plan: 2 to add, 0 to change, 0 to destroy.",
        AGAIN,
    );

    fn said<'a>(comments: &[(&'a str, &'a str)]) -> Vec<Comment<'a>> {
        comments
            .iter()
            .map(|(body, created_at)| Comment {
                body,
                url: "https://github.com/acme/live/pull/3#issuecomment-1",
                created_at,
            })
            .collect()
    }

    /// (id, saved, may be planned, may be applied) of each.
    fn asks(all: &[Alone]) -> Vec<(&str, bool, bool, bool)> {
        all.iter()
            .map(|a| (a.target.id.as_str(), !a.unsaved, a.can_plan, a.can_apply))
            .collect()
    }

    #[test]
    fn one_that_failed_is_planned_alone_and_the_others_are_applied_meanwhile() {
        let plan = statuses(("FAILURE", FIRST), ("FAILURE", "Plan failed.", FIRST), &[]);
        let text = first_plan("");
        let comments = said(&[(&text, FIRST)]);
        let plan = with_detail(plan, Some(&read_comments(&comments)));
        assert_eq!(plan.stage, Stage::PlanFailed);
        let all = alone(&plan, &read_comments(&comments));
        assert_eq!(
            asks(&all),
            [
                ("a", true, true, true),
                ("b", true, true, false),
                ("c", true, true, false)
            ]
        );
        let ask = |ask, project| comment(&plan, ask, Some(project), &all);
        assert_eq!(ask(Ask::Plan, "b").as_deref(), Some("atlantis plan -p b"));
        assert_eq!(ask(Ask::Apply, "a").as_deref(), Some("atlantis apply -p a"));
        // Nothing to apply, or no plan to: never a comment, nor of all of it.
        assert_eq!(ask(Ask::Apply, "b"), None);
        assert_eq!(ask(Ask::Apply, "c"), None);
        assert_eq!(comment(&plan, Ask::Apply, None, &all), None);
        assert_eq!(comment(&plan, Ask::Plan, Some("a"), &[]), None, "not read");
    }

    #[test]
    fn a_plan_of_one_keeps_the_others_and_what_was_applied_of_them() {
        let applied = [
            status(
                "atlantis/apply",
                "PENDING",
                "2/3 projects applied successfully.",
                APPLIED,
            ),
            status("atlantis/apply: a", "SUCCESS", "Apply succeeded.", APPLIED),
        ];
        let plan = statuses(("SUCCESS", AGAIN), B_PLANNED, &applied);
        // Only the two of b are left to create.
        let left = |add| Applied {
            add,
            ..Applied::default()
        };
        assert_eq!((plan.stage, plan.left), (Stage::Planned, left(2)));
        let text = first_plan("");
        let comments = said(&[(&text, FIRST), (B_ALONE, AGAIN)]);
        let plan = with_detail(plan, Some(&read_comments(&comments)));
        assert!(plan.can_apply && !plan.partial);
        // Production is still there, though the last comment is of staging.
        assert!(plan.production && plan.envs.len() == 2);
        assert_eq!(
            plan.targets.iter().map(|t| t.applied).collect::<Vec<_>>(),
            [false, true]
        );
        let all = alone(&plan, &read_comments(&comments));
        assert_eq!(
            asks(&all),
            [
                ("b", true, true, true),
                ("a", true, false, false),
                ("c", true, true, false)
            ]
        );
        let sheets = sheets(&comments, &plan).unwrap();
        let of: Vec<_> = sheets
            .projects
            .iter()
            .map(|p| (p.id.as_str(), p.at.as_str()))
            .collect();
        assert_eq!(of, [("b", AGAIN), ("a", FIRST), ("c", FIRST)]);
        assert!(!sheets.projects[0].told.failed && sheets.alone == all);
        // Its first plan out of sight: what all of it would do is not known.
        let only = read_comments(&said(&[(B_ALONE, AGAIN)]));
        let applied_none = statuses(("SUCCESS", AGAIN), B_PLANNED, &[]);
        assert!(!with_detail(applied_none.clone(), Some(&only)).can_apply);
        // Nor with two of the three in sight.
        let two = B_ALONE.replace("Ran Plan for project: `b` dir: `live/staging/sa-east-1/b` workspace: `default`", "Ran Plan for 2 projects:\n\n### 1. project: `c` dir: `live/staging/sa-east-1/c` workspace: `default`\n```diff\nNo changes. Your infrastructure matches the configuration.\n```\n### 2. project: `b` dir: `live/staging/sa-east-1/b` workspace: `default`");
        let two = read_comments(&said(&[(&two, AGAIN)]));
        assert_eq!(two.plan.as_ref().map(|s| s.projects.len()), Some(2));
        assert!(!with_detail(applied_none, Some(&two)).can_apply);
        // The last one applied, all of it is.
        let last = [
            status(
                "atlantis/apply",
                "SUCCESS",
                "3/3 projects applied successfully.",
                "2026-11-25T10:30:00Z",
            ),
            status("atlantis/apply: a", "SUCCESS", "Apply succeeded.", APPLIED),
            status(
                "atlantis/apply: b",
                "SUCCESS",
                "Apply succeeded.",
                "2026-11-25T10:29:00Z",
            ),
        ];
        let plan = statuses(("SUCCESS", AGAIN), B_PLANNED, &last);
        assert_eq!(
            (plan.stage, plan.left, plan.runs_done),
            (Stage::Applied, left(0), 2)
        );
    }

    #[test]
    fn a_plan_atlantis_threw_away_is_never_applied() {
        let text = first_plan(NOT_SAVED);
        // It keeps every plan or none, and b failed.
        let failed = statuses(("FAILURE", FIRST), ("FAILURE", "Plan failed.", FIRST), &[]);
        let comments = said(&[(&text, FIRST)]);
        let all = alone(&failed, &read_comments(&comments));
        assert_eq!(asks(&all)[0], ("a", false, true, false));
        // b planned alone since: only its own plan is there to apply.
        let comments = said(&[(&text, FIRST), (B_ALONE, AGAIN)]);
        let detail = read_comments(&comments);
        let plan = with_detail(statuses(("SUCCESS", AGAIN), B_PLANNED, &[]), Some(&detail));
        assert!(plan.can_plan && !plan.can_apply);
        let all = alone(&plan, &detail);
        assert_eq!(
            asks(&all)[..2],
            [("b", true, true, true), ("a", false, true, false)]
        );
        // a planned alone, then b failing alone: a's is gone with it.
        let a = "Ran Plan for project: `a` dir: `live/production/sa-east-1/a` workspace: `default`\n```diff\n  # aws_instance.a will be created\n```\n";
        let mid = "2026-11-25T10:15:00Z";
        let comments = said(&[(&text, FIRST), (a, mid), (B_FAILS, AGAIN)]);
        let plan = statuses(("FAILURE", AGAIN), ("FAILURE", "Plan failed.", AGAIN), &[]);
        let all = alone(&plan, &read_comments(&comments));
        assert_eq!(
            asks(&all)[..2],
            [("b", true, true, false), ("a", false, true, false)]
        );
    }

    #[test]
    fn an_apply_that_failed_is_planned_again_first_unless_atlantis_refused_it() {
        let text = first_plan("");
        let failed = [
            status(
                "atlantis/apply",
                "FAILURE",
                "1/3 projects applied successfully.",
                APPLIED,
            ),
            status("atlantis/apply: a", "FAILURE", "Apply failed.", APPLIED),
        ];
        let b = ("SUCCESS", "No changes.", FIRST);
        let plan = statuses(("SUCCESS", FIRST), b, &failed);
        let comments = said(&[(&text, FIRST)]);
        let detail = read_comments(&comments);
        let mut plan = with_detail(plan, Some(&detail));
        assert_eq!(asks(&alone(&plan, &detail))[0], ("a", true, true, false));
        // Another one refused says nothing of it, alone nor with the rest.
        plan.refused = Some(Refusal::Approval);
        plan.refused_ids = vec!["b".into()];
        assert_eq!(asks(&alone(&plan, &detail))[0], ("a", true, true, false));
        assert!(!ask::can_apply(&plan));
        plan.refused_ids = vec!["a".into()];
        assert_eq!(asks(&alone(&plan, &detail))[0], ("a", true, true, true));
        assert!(ask::can_apply(&plan));
        // Something running, or a status someone else wrote: nothing is asked.
        let mut runs = plan.clone();
        runs.stage = Stage::Applying;
        assert_eq!(asks(&alone(&runs, &detail))[0], ("a", true, false, false));
        plan.author = "someone".into();
        assert_eq!(asks(&alone(&plan, &detail))[0], ("a", true, true, false));
    }
}
