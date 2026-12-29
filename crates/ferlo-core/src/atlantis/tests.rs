use super::*;
use serde_json::json;

const AT: &str = "2026-11-25T10:00:00Z";
const POSTED: &str = "2026-11-25T09:59:58Z";

fn status(context: &str, state: &str, description: &str, at: &str) -> Value {
    json!({"context": context, "state": state, "description": description, "createdAt": at, "creator": {"login": "atlantis-acme[bot]"}})
}

fn comment<'a>(body: &'a str, url: &'a str) -> Comment<'a> {
    Comment {
        body,
        url,
        created_at: POSTED,
    }
}

#[test]
fn the_environment_is_the_folder_before_the_region() {
    assert_eq!(
        environment("infraestructure/aws/production/sa-east-1/eks"),
        Some("production")
    );
    assert_eq!(
        environment("infraestructure_aws_pre-prod_sa-east-1_compute_ec2"),
        Some("pre-prod")
    );
    assert_eq!(
        environment("infraestructure/aws/network/us-east-1/vpc"),
        Some("network")
    );
    // A root folder or a sub-folder sharing a production name is no environment.
    assert_eq!(
        environment("infraestructure/aws/pre-prod/sa-east-1/networking/vpc"),
        Some("pre-prod")
    );
    // Without a region, a production folder anywhere.
    assert_eq!(environment("live/prd/vpc"), Some("prd"));
    assert_eq!(environment("live/staging/vpc"), None);
    assert!(is_production("Production") && !is_production("pre-prod"));
    assert!(!is_production("networking"));
    assert!(is_region("us-gov-west-1") && !is_region("pre-prod") && !is_region("sa-east-1a"));
}

fn names(envs: &[Env]) -> Vec<&str> {
    envs.iter().map(|e| e.name.as_str()).collect()
}

/// A status with its live log, by the account that runs Atlantis.
fn job(context: &str, state: &str, description: &str, at: &str) -> Value {
    let mut s = status(context, state, description, at);
    s["targetUrl"] = json!(format!("https://atlantis.acme.dev/jobs/{}", context.len()));
    s
}

#[test]
fn a_running_plan_tells_what_runs_now_and_only_its_own_projects() {
    const START: &str = "2026-11-25T10:00:00Z";
    const EARLIER: &str = "2026-11-25T09:00:00Z";
    let preparing = json!([
        status("atlantis/plan", "PENDING", "Plan in progress...", START),
        job(
            "atlantis/pre_workflow_hook: graph",
            "PENDING",
            "in progress...",
            "2026-11-25T10:00:02Z"
        ),
        // The previous run's, not yet planned again.
        job(
            "atlantis/plan: live_pre-prod_sa-east-1_data_rds",
            "SUCCESS",
            "Plan: 1 to add, 0 to change, 0 to destroy.",
            EARLIER
        ),
    ]);
    let plan = from_statuses(&preparing).unwrap();
    let live = plan.live.as_ref().unwrap();
    assert!(live.preparing && live.project.is_none());
    assert_eq!(live.since, "2026-11-25T10:00:02Z");
    assert!(live
        .url
        .as_deref()
        .unwrap()
        .starts_with("https://atlantis.acme.dev/jobs/"));
    assert!(plan.runs.is_empty());
    assert_eq!(names(&plan.envs), ["pre-prod"]);

    let planning = json!([
        status("atlantis/plan", "PENDING", "Plan in progress...", START),
        job(
            "atlantis/pre_workflow_hook: graph",
            "SUCCESS",
            "succeeded.",
            "2026-11-25T10:02:30Z"
        ),
        job(
            "atlantis/plan: live_pre-prod_sa-east-1_data_rds",
            "SUCCESS",
            "Plan: 1 to add, 2 to change, 0 to destroy.",
            "2026-11-25T10:02:50Z"
        ),
        job(
            "atlantis/plan: live_production_sa-east-1_web",
            "SUCCESS",
            "No changes. Your infrastructure matches the configuration.",
            "2026-11-25T10:03:05Z"
        ),
        job(
            "atlantis/plan: live_network_us-east-1_vpc",
            "PENDING",
            "Plan in progress...",
            "2026-11-25T10:03:06Z"
        ),
        job(
            "atlantis/plan: live_staging_sa-east-1_old",
            "SUCCESS",
            "Plan: 9 to add, 0 to change, 0 to destroy.",
            EARLIER
        ),
    ]);
    let plan = from_statuses(&planning).unwrap();
    let live = plan.live.as_ref().unwrap();
    assert!(!live.preparing);
    assert_eq!(live.project.as_deref(), Some("live_network_us-east-1_vpc"));
    assert_eq!(live.since, "2026-11-25T10:03:06Z");
    assert!(live.url.is_some());
    let runs: Vec<(&str, RunState, u32, u32)> = plan
        .runs
        .iter()
        .map(|r| (r.label.as_str(), r.state, r.add, r.change))
        .collect();
    // Running first, then what is done in the order it ran; the earlier
    // run's project is not part of this one.
    assert_eq!(
        runs,
        [
            ("vpc", RunState::Running, 0, 0),
            ("data_rds", RunState::Done, 1, 2),
            ("web", RunState::Done, 0, 0),
        ]
    );
    // Every account, production first.
    assert_eq!(
        names(&plan.envs),
        ["production", "network", "pre-prod", "staging"]
    );
    let production: Vec<bool> = plan.envs.iter().map(|e| e.production).collect();
    assert_eq!(production, [true, true, false, false]);
    assert_eq!(plan.env.as_deref(), Some("production"));
    assert!(plan.runs.iter().all(|r| r.url.is_some()));
}

#[test]
fn an_apply_lists_each_planned_project_queued_running_done_or_skipped() {
    const PLANNED: &str = "2026-11-25T10:05:00Z";
    let applying = json!([
        status(
            "atlantis/plan",
            "SUCCESS",
            "3/3 projects planned successfully.",
            PLANNED
        ),
        job(
            "atlantis/plan: a/production/sa-east-1/rds",
            "SUCCESS",
            "Plan: 1 to add, 0 to change, 0 to destroy.",
            "2026-11-25T10:04:00Z"
        ),
        job(
            "atlantis/plan: a/production/sa-east-1/web",
            "SUCCESS",
            "",
            "2026-11-25T10:04:20Z"
        ),
        job(
            "atlantis/plan: a/production/sa-east-1/dns",
            "SUCCESS",
            "No changes. Your infrastructure matches the configuration.",
            "2026-11-25T10:04:40Z"
        ),
        job(
            "atlantis/plan: a/production/sa-east-1/iam",
            "SUCCESS",
            "Plan: 0 to add, 1 to change, 0 to destroy.",
            "2026-11-25T10:04:50Z"
        ),
        status(
            "atlantis/apply",
            "PENDING",
            "Apply in progress...",
            "2026-11-25T10:20:00Z"
        ),
        job(
            "atlantis/pre_workflow_hook: graph",
            "SUCCESS",
            "succeeded.",
            "2026-11-25T10:22:30Z"
        ),
        job(
            "atlantis/apply: a/production/sa-east-1/rds",
            "SUCCESS",
            "Apply succeeded.",
            "2026-11-25T10:22:50Z"
        ),
        job(
            "atlantis/apply: a/production/sa-east-1/iam",
            "PENDING",
            "Apply in progress...",
            "2026-11-25T10:22:51Z"
        ),
    ]);
    let plan = from_statuses(&applying).unwrap();
    assert_eq!(plan.stage, Stage::Applying);
    assert_eq!(
        plan.live.as_ref().unwrap().project.as_deref(),
        Some("a/production/sa-east-1/iam")
    );
    let runs: Vec<(&str, RunState)> = plan
        .runs
        .iter()
        .map(|r| (r.label.as_str(), r.state))
        .collect();
    // A plan without a description may still have changes: queued until the apply ends.
    assert_eq!(
        runs,
        [
            ("iam", RunState::Running),
            ("web", RunState::Queued),
            ("rds", RunState::Done),
            ("dns", RunState::Skipped),
        ]
    );
    let mut applied = applying.as_array().unwrap().clone();
    applied[5] = status(
        "atlantis/apply",
        "SUCCESS",
        "2/2 projects applied successfully.",
        "2026-11-25T10:23:10Z",
    );
    applied[8] = job(
        "atlantis/apply: a/production/sa-east-1/iam",
        "SUCCESS",
        "Apply succeeded.",
        "2026-11-25T10:23:05Z",
    );
    let plan = from_statuses(&Value::Array(applied)).unwrap();
    assert_eq!((plan.stage, plan.live.is_none()), (Stage::Applied, true));
    let states: Vec<RunState> = plan.runs.iter().map(|r| r.state).collect();
    assert_eq!(
        states,
        [
            RunState::Done,
            RunState::Done,
            RunState::Skipped,
            RunState::Skipped
        ]
    );
}

#[test]
fn a_live_log_is_kept_only_from_the_account_that_runs_atlantis_and_over_https() {
    let mut forged = job("atlantis/plan: a", "PENDING", "Plan in progress...", AT);
    forged["creator"]["login"] = json!("someone-else");
    let mut plain = job("atlantis/plan: b", "SUCCESS", "", AT);
    plain["targetUrl"] = json!("http://atlantis.acme.dev/jobs/1");
    let mut spaced = job("atlantis/plan: c", "SUCCESS", "", AT);
    spaced["targetUrl"] = json!("https://atlantis.acme.dev/jobs/1 x");
    let plan = from_statuses(&json!([
        status("atlantis/plan", "PENDING", "Plan in progress...", AT),
        forged,
        plain,
        spaced,
    ]))
    .unwrap();
    // Another account's status for a project is not read at all (#163).
    assert_eq!(plan.runs.len(), 2);
    assert!(plan.runs.iter().all(|r| r.url.is_none()));
    assert_eq!(plan.live.as_ref().unwrap().url, None);
    assert!(!plan.has_link("https://atlantis.acme.dev/jobs/1"));
    let plan = from_statuses(&json!([
        status("atlantis/plan", "PENDING", "Plan in progress...", AT),
        job("atlantis/plan: a", "PENDING", "Plan in progress...", AT),
    ]))
    .unwrap();
    let url = plan.runs[0].url.clone().unwrap();
    assert!(plan.has_link(&url) && !plan.has_link("https://atlantis.acme.dev/jobs/0"));
}

#[test]
fn a_live_log_needs_an_account_named_for_atlantis_and_a_job_path() {
    let by = |login: &str, mut s: Value| {
        s["creator"]["login"] = json!(login);
        s
    };
    let plan = from_statuses(&json!([
        by(
            "deploy-bot",
            status("atlantis/plan", "PENDING", "Plan in progress...", AT)
        ),
        by(
            "deploy-bot",
            job("atlantis/plan: a", "PENDING", "Plan in progress...", AT)
        ),
    ]))
    .unwrap();
    assert_eq!(plan.runs[0].url, None);
    let mut elsewhere = job("atlantis/plan: a", "PENDING", "Plan in progress...", AT);
    elsewhere["targetUrl"] = json!("https://atlantis.acme.dev/login");
    let plan = from_statuses(&json!([
        status("atlantis/plan", "PENDING", "Plan in progress...", AT),
        elsewhere,
    ]))
    .unwrap();
    assert_eq!(plan.runs[0].url, None);
    assert!(is_job_url("https://ci.acme.dev:8443/atlantis/jobs/7"));
    assert!(!is_job_url("https:///jobs/7") && !is_job_url("https://jobs.acme.dev"));
    assert!(!is_job_url(
        "https://atlantis.acme.dev@elsewhere.dev/jobs/1"
    ));
    assert!(!is_job_url("https://atlantis.acme.dev/login?next=/jobs/1"));
}

#[test]
fn a_hook_left_pending_by_an_earlier_run_is_not_this_runs_preparation() {
    const START: &str = "2026-11-25T10:00:00Z";
    let stale = json!([
        status("atlantis/plan", "PENDING", "Plan in progress...", START),
        job(
            "atlantis/pre_workflow_hook: graph",
            "PENDING",
            "in progress...",
            "2026-11-25T09:00:00Z"
        ),
    ]);
    let live = from_statuses(&stale).unwrap().live.unwrap();
    assert!(!live.preparing);
    assert_eq!(live.since, START);
    // A project that began after the hook: the preparation is over.
    let moved_on = json!([
        status("atlantis/plan", "PENDING", "Plan in progress...", START),
        job(
            "atlantis/pre_workflow_hook: graph",
            "PENDING",
            "in progress...",
            "2026-11-25T10:00:02Z"
        ),
        job(
            "atlantis/plan: a",
            "PENDING",
            "Plan in progress...",
            "2026-11-25T10:02:40Z"
        ),
    ]);
    let live = from_statuses(&moved_on).unwrap().live.unwrap();
    assert_eq!(
        (live.preparing, live.project.as_deref()),
        (false, Some("a"))
    );
    // A time not in GitHub's form: no panic, the hook counts.
    let odd = json!([
        status("atlantis/plan", "PENDING", "Plan in progress...", ""),
        job(
            "atlantis/pre_workflow_hook: graph",
            "PENDING",
            "in progress...",
            "2026-11-25T10:00:02+00:00"
        ),
    ]);
    assert!(from_statuses(&odd).unwrap().live.unwrap().preparing);
}

#[test]
fn an_apply_in_parts_keeps_what_an_earlier_part_applied() {
    let plan = from_statuses(&json!([
        status(
            "atlantis/plan",
            "SUCCESS",
            "2/2 projects planned successfully.",
            "2026-11-25T10:05:00Z"
        ),
        job(
            "atlantis/plan: a",
            "SUCCESS",
            "Plan: 1 to add, 0 to change, 0 to destroy.",
            "2026-11-25T10:04:00Z"
        ),
        job(
            "atlantis/plan: b",
            "SUCCESS",
            "Plan: 0 to add, 2 to change, 0 to destroy.",
            "2026-11-25T10:04:30Z"
        ),
        // `atlantis apply -p a`, then `-p b`, running now.
        job(
            "atlantis/apply: a",
            "SUCCESS",
            "Apply succeeded.",
            "2026-11-25T10:20:30Z"
        ),
        status(
            "atlantis/apply",
            "PENDING",
            "Apply in progress...",
            "2026-11-25T10:30:00Z"
        ),
        job(
            "atlantis/apply: b",
            "PENDING",
            "Apply in progress...",
            "2026-11-25T10:32:40Z"
        ),
    ]))
    .unwrap();
    let states: Vec<(&str, RunState)> = plan
        .runs
        .iter()
        .map(|r| (r.name.as_str(), r.state))
        .collect();
    assert_eq!(states, [("b", RunState::Running), ("a", RunState::Done)]);
    assert_eq!((plan.runs_done, plan.runs_total), (1, 2));
    assert_eq!(plan.live.unwrap().project.as_deref(), Some("b"));
    // The apply stopped with b left pending, then ended: b did not finish.
    let ended = from_statuses(&json!([
        status(
            "atlantis/plan",
            "SUCCESS",
            "2/2 projects planned successfully.",
            "2026-11-25T10:05:00Z"
        ),
        job(
            "atlantis/plan: b",
            "SUCCESS",
            "Plan: 0 to add, 2 to change, 0 to destroy.",
            "2026-11-25T10:04:30Z"
        ),
        job(
            "atlantis/apply: b",
            "PENDING",
            "Apply in progress...",
            "2026-11-25T10:32:40Z"
        ),
        job(
            "atlantis/apply: c",
            "SUCCESS",
            "Apply succeeded.",
            "2026-11-25T10:40:00Z"
        ),
        status(
            "atlantis/apply",
            "SUCCESS",
            "1/1 projects applied successfully.",
            "2026-11-25T10:41:00Z"
        ),
    ]))
    .unwrap();
    assert_eq!(ended.stage, Stage::Applied);
    let b = ended.runs.iter().find(|r| r.name == "b").unwrap();
    assert_eq!(b.state, RunState::Queued);
}

#[test]
fn a_partial_apply_leaves_the_changes_it_skipped_queued_not_without_changes() {
    let plan = from_statuses(&json!([
        status(
            "atlantis/plan",
            "SUCCESS",
            "2/2 projects planned successfully.",
            "2026-11-25T10:05:00Z"
        ),
        job(
            "atlantis/plan: a",
            "SUCCESS",
            "Plan: 1 to add, 0 to change, 0 to destroy.",
            "2026-11-25T10:04:00Z"
        ),
        job(
            "atlantis/plan: b",
            "SUCCESS",
            "Plan: 0 to add, 2 to change, 0 to destroy.",
            "2026-11-25T10:04:30Z"
        ),
        status(
            "atlantis/apply",
            "SUCCESS",
            "1/1 projects applied successfully.",
            "2026-11-25T10:21:00Z"
        ),
        job(
            "atlantis/apply: a",
            "SUCCESS",
            "Apply succeeded.",
            "2026-11-25T10:20:30Z"
        ),
    ]))
    .unwrap();
    let states: Vec<(&str, RunState)> = plan
        .runs
        .iter()
        .map(|r| (r.name.as_str(), r.state))
        .collect();
    assert_eq!(states, [("b", RunState::Queued), ("a", RunState::Done)]);
    assert_eq!((plan.runs_done, plan.runs_total), (1, 2));
}

#[test]
fn the_comments_folders_tell_the_accounts_of_projects_named_by_hand() {
    let plan = from_statuses(&json!([
        status(
            "atlantis/plan",
            "SUCCESS",
            "1/1 projects planned successfully.",
            AT
        ),
        job(
            "atlantis/plan: dns",
            "SUCCESS",
            "Plan: 1 to add, 0 to change, 0 to destroy.",
            AT
        ),
    ]))
    .unwrap();
    assert!(plan.envs.is_empty());
    let section = Section {
        url: "https://github.com/o/r/pull/1#c1".into(),
        created_at: POSTED.into(),
        projects: vec![
            Project {
                name: "dns".into(),
                dir: "live/production/sa-east-1/dns".into(),
                ..Project::default()
            },
            Project {
                name: "cdn".into(),
                dir: "live/staging/sa-east-1/cdn".into(),
                ..Project::default()
            },
        ],
        ..Section::default()
    };
    let detail = Detail {
        earlier: vec![],
        plan: Some(section),
        apply: None,
        completed: vec![],
    };
    let plan = with_detail(plan, Some(&detail));
    assert_eq!(names(&plan.envs), ["production", "staging"]);
    assert!(plan.envs[0].production && !plan.envs[1].production);
}

#[test]
fn a_plan_status_without_a_description_takes_its_changes_from_the_comment() {
    let plan = from_statuses(&json!([
        status(
            "atlantis/plan",
            "SUCCESS",
            "1/1 projects planned successfully.",
            AT
        ),
        job("atlantis/plan: web", "SUCCESS", "", AT),
        status(
            "atlantis/apply",
            "SUCCESS",
            "0/0 projects applied.",
            "2026-11-25T10:20:00Z"
        ),
        job(
            "atlantis/apply: other",
            "SUCCESS",
            "Apply succeeded.",
            "2026-11-25T10:19:00Z"
        ),
    ]))
    .unwrap();
    let web = plan.runs.iter().find(|r| r.name == "web").unwrap();
    assert_eq!(web.state, RunState::Skipped);
    let mut project = Project {
        name: "web".into(),
        dir: "live/staging/sa-east-1/web".into(),
        ops: [0, 1, 0, 2],
        ..Project::default()
    };
    project.changes.insert(
        (Op::Add, "aws_instance".into()),
        (2, "aws_instance.web".into()),
    );
    let detail = Detail {
        earlier: vec![],
        plan: Some(Section {
            url: "https://github.com/o/r/pull/1#c1".into(),
            created_at: POSTED.into(),
            projects: vec![project],
            ..Section::default()
        }),
        apply: None,
        completed: vec![],
    };
    let total = plan.runs_total;
    let plan = with_detail(plan, Some(&detail));
    let web = plan.runs.iter().find(|r| r.name == "web").unwrap();
    assert_eq!((web.state, web.add, web.destroy), (RunState::Queued, 3, 1));
    assert_eq!(plan.runs_total, total + 1);
}

#[test]
fn a_long_run_lists_its_first_projects_and_counts_the_rest() {
    let mut statuses = vec![status("atlantis/plan", "SUCCESS", "", AT)];
    for i in 0..MAX_RUNS + 5 {
        statuses.push(job(&format!("atlantis/plan: p{i}"), "SUCCESS", "", AT));
    }
    let plan = from_statuses(&Value::Array(statuses)).unwrap();
    assert_eq!((plan.runs.len(), plan.runs_hidden), (MAX_RUNS, 5));
    assert_eq!(plan.projects as usize, MAX_RUNS + 5);
    // Progress counts every project, the ones cut out of the list too.
    assert_eq!(
        (plan.runs_done as usize, plan.runs_total as usize),
        (MAX_RUNS + 5, MAX_RUNS + 5)
    );
    assert_eq!(run_label("x_prod_sa-east-1_my_service"), "my_service");
    assert_eq!(run_label("live/staging/vpc"), "live/staging/vpc");
}

#[test]
fn the_statuses_tell_the_stage_and_the_counts() {
    assert_eq!(
        from_statuses(&json!([status("ci/test", "SUCCESS", "", "t")])),
        None
    );
    let planning = json!([
        status("atlantis/plan", "PENDING", "Plan in progress...", AT),
        status(
            "atlantis/plan: a_production_sa-east-1_x",
            "SUCCESS",
            "Plan: 2 to add, 1 to change, 1 to destroy.",
            AT
        ),
        status(
            "atlantis/plan: b_pre-prod_sa-east-1_y",
            "PENDING",
            "Plan in progress...",
            AT
        ),
    ]);
    let plan = from_statuses(&planning).unwrap();
    assert_eq!(
        (
            plan.stage,
            plan.projects,
            plan.add,
            plan.change,
            plan.destroy
        ),
        (Stage::Planning, 1, 2, 1, 1)
    );
    assert_eq!(
        (plan.env.as_deref(), plan.production),
        (Some("production"), true)
    );
    let planned = json!([
        status(
            "atlantis/plan",
            "SUCCESS",
            "2/2 projects planned successfully.",
            AT
        ),
        status(
            "atlantis/plan: a",
            "SUCCESS",
            "Plan: 1 to import, 3 to add, 0 to change, 0 to destroy.",
            AT
        ),
        status(
            "atlantis/plan: b",
            "SUCCESS",
            "No changes. Your infrastructure matches the configuration.",
            AT
        ),
        status("atlantis/plan: c", "SUCCESS", "", AT),
        status(
            "atlantis/pre_workflow_hook: graph",
            "FAILURE",
            "failed.",
            AT
        ),
    ]);
    let plan = from_statuses(&planned).unwrap();
    assert_eq!(
        (plan.stage, plan.projects, plan.unchanged, plan.add),
        (Stage::Planned, 3, 2, 3)
    );
    assert_eq!((plan.at.as_str(), plan.checks_failed), (AT, false));
    assert_eq!(plan.alerts, [Alert::NoDetail]);
    let failed = json!([
        status(
            "atlantis/plan",
            "FAILURE",
            "1/2 projects planned successfully.",
            AT
        ),
        status("atlantis/plan: a", "FAILURE", "Plan failed.", AT),
        status("ci/lint", "FAILURE", "", AT),
    ]);
    let plan = from_statuses(&failed).unwrap();
    assert_eq!(
        (plan.stage, plan.failed, plan.checks_failed),
        (Stage::PlanFailed, 1, true)
    );
    // Counts at the limit saturate, never overflow.
    let huge = json!([
        status("atlantis/plan", "SUCCESS", "", AT),
        status(
            "atlantis/plan: a",
            "SUCCESS",
            "Plan: 4294967295 to add, 1 to change, 0 to destroy.",
            AT
        ),
        status(
            "atlantis/plan: b",
            "SUCCESS",
            "Plan: 9 to add, 0 to change, 0 to destroy.",
            AT
        ),
    ]);
    assert_eq!(from_statuses(&huge).unwrap().add, u32::MAX);
}

#[test]
fn an_apply_counts_after_the_plan_with_projects_of_its_own() {
    let run = |apply: &str, description: &str, apply_at: &str, project: Option<&str>| {
        let mut statuses = vec![
            status("atlantis/plan", "SUCCESS", "", AT),
            status("atlantis/apply", apply, description, apply_at),
        ];
        if let Some(at) = project {
            statuses.push(status(
                "atlantis/apply: a",
                "SUCCESS",
                "Apply succeeded.",
                at,
            ));
        }
        from_statuses(&Value::Array(statuses)).unwrap().stage
    };
    let later = "2026-11-25T10:05:00Z";
    assert_eq!(
        run("PENDING", "Apply in progress...", later, None),
        Stage::Applying
    );
    assert_eq!(
        run(
            "SUCCESS",
            "1/1 projects applied successfully.",
            later,
            Some(later)
        ),
        Stage::Applied
    );
    assert_eq!(run("FAILURE", "", later, Some(later)), Stage::ApplyFailed);
    // Nothing to apply: Atlantis marks it done with no project.
    assert_eq!(
        run("SUCCESS", "0/0 projects applied successfully.", AT, None),
        Stage::Planned
    );
    // Some projects applied, the rest still planned.
    assert_eq!(
        run(
            "PENDING",
            "1/3 projects applied successfully.",
            later,
            Some(later)
        ),
        Stage::Planned
    );
    // A plan run again later wins.
    assert_eq!(
        run(
            "FAILURE",
            "",
            "2026-11-25T09:00:00Z",
            Some("2026-11-25T09:00:00Z")
        ),
        Stage::Planned
    );
}

const SINGLE: &str = "Ran Plan for project: `web` dir: `infraestructure/aws/pre-prod/sa-east-1/compute/web` workspace: `default`

<details><summary>Show Output</summary>

```diff
16:47:01.511 STDOUT terraform: Note: Objects have changed outside of Terraform
16:47:01.512 STDOUT terraform:   # aws_instance.this[0] has changed
16:47:01.600 STDOUT terraform:   # aws_instance.this[0] will be destroyed
16:47:01.601 STDOUT terraform:   # aws_security_group.this[0] will be destroyed
16:47:01.602 STDOUT terraform:   # module.sg.aws_vpc_security_group_ingress_rule.this[\"rdp a.b\"] will be destroyed
16:47:01.603 STDOUT terraform:   # module.sg.aws_vpc_security_group_ingress_rule.this[\"ssh\"] will be destroyed
16:47:01.604 STDOUT terraform:   # data.aws_iam_policy_document.x will be read during apply
16:47:01.605 STDOUT terraform: Plan: 0 to add, 0 to change, 4 to destroy.
```
</details>

Plan: 0 to add, 0 to change, 4 to destroy.";

#[test]
fn a_single_project_plan_reads_its_changes_and_drift() {
    let detail = read_comments(&[
        comment("lgtm", "https://github.com/a/b/pull/1#c0"),
        comment(SINGLE, "https://github.com/a/b/pull/1#c1"),
    ]);
    let plan = detail.plan.unwrap();
    assert_eq!(
        (
            plan.url.as_str(),
            plan.created_at.as_str(),
            plan.cut,
            plan.projects.len()
        ),
        ("https://github.com/a/b/pull/1#c1", POSTED, false, 1)
    );
    let project = &plan.projects[0];
    assert_eq!(
        (project.name.as_str(), project.drift, project.no_changes),
        ("web", true, false)
    );
    assert_eq!(project.ops, [4, 0, 0, 0]);
    assert_eq!(
        project.changes[&(
            Op::Destroy,
            "aws_vpc_security_group_ingress_rule".to_owned()
        )],
        (
            2,
            "module.sg.aws_vpc_security_group_ingress_rule.this[\"rdp a.b\"]".to_owned()
        )
    );
    assert_eq!(project.changes.len(), 3);
    assert!(detail.apply.is_none());
}

#[test]
fn several_projects_continued_comments_and_a_failed_apply_are_read() {
    let first = "Ran Plan for 2 projects:\n\n1. project: `a` dir: `x/production/sa-east-1/db` workspace: `default`\n1. project: `b` dir: `x/pre-prod/sa-east-1/app` workspace: `default`\n\n---\n### 1. project: `a` dir: `x/production/sa-east-1/db` workspace: `default`\n<details><summary>Show Output</summary>\n\n```diff\n10:00:00.000 STDOUT terraform:   # aws_db_instance.orders must be replaced\n```\n</details>\n**Warning**: Output length greater than max comment size. Continued in next comment.\n";
    let second = "Continued plan output from previous comment.\n<details><summary>Show Output</summary>\n\n```diff\n10:00:00.000 STDOUT terraform:   # aws_db_parameter_group.orders will be updated in-place\n```\n</details>\n\nPlan: 1 to add, 1 to change, 1 to destroy.\n\n---\n### 2. project: `b` dir: `x/pre-prod/sa-east-1/app` workspace: `default`\n```diff\nNo changes. Your infrastructure matches the configuration.\n```\n---\n### Plan Summary\n";
    let apply = "Ran Apply for project: `a` dir: `x/production/sa-east-1/db` workspace: `default`\n\n**Apply Error**\n<details><summary>Show Output</summary>\n\n```\nrunning terragrunt\n10:00:00.000 STDERR terraform: │ Error: creating RDS DB Instance: quota exceeded\n```\n</details>";
    let detail = read_comments(&[
        comment(first, "https://github.com/a/b/pull/2#c1"),
        comment(second, "https://github.com/a/b/pull/2#c2"),
        comment(apply, "https://github.com/a/b/pull/2#c3"),
    ]);
    let plan = detail.plan.unwrap();
    assert_eq!(plan.projects.len(), 2);
    assert_eq!(plan.projects[0].changes.len(), 2);
    assert!(plan.projects[1].no_changes);
    let apply = detail.apply.unwrap();
    assert_eq!(
        apply.projects[0].error.as_deref(),
        Some("creating RDS DB Instance: quota exceeded")
    );
    // Only the end of a long plan in reach: still read, marked cut.
    let detail = read_comments(&[comment(second, "https://github.com/a/b/pull/2#c2")]);
    assert!(detail.plan.unwrap().cut);
}

fn two_projects() -> (Value, Detail) {
    let statuses = json!([
        status(
            "atlantis/plan",
            "SUCCESS",
            "2/2 projects planned successfully.",
            AT
        ),
        status(
            "atlantis/plan: a",
            "SUCCESS",
            "Plan: 1 to add, 1 to change, 1 to destroy.",
            AT
        ),
        status(
            "atlantis/plan: b",
            "SUCCESS",
            "Plan: 2 to add, 0 to change, 0 to destroy.",
            AT
        ),
    ]);
    let text = "Ran Plan for 2 projects:\n### 1. project: `a` dir: `x/production/sa-east-1/data/rds` workspace: `default`\n```diff\n  # aws_db_instance.orders must be replaced\n  # aws_db_parameter_group.orders will be updated in-place\n```\n### 2. project: `b` dir: `x/pre-prod/sa-east-1/app` workspace: `default`\n```diff\n  # aws_instance.a will be created\n  # aws_instance.b will be created\n```\n";
    let detail = read_comments(&[comment(text, "https://github.com/a/b/pull/3#c1")]);
    (statuses, detail)
}

#[test]
fn the_detail_tells_replacements_apart_groups_by_project_and_flags_data_and_production() {
    let (statuses, detail) = two_projects();
    let plan = with_detail(from_statuses(&statuses).unwrap(), Some(&detail));
    assert_eq!(
        (
            plan.add,
            plan.change,
            plan.replace,
            plan.destroy,
            plan.partial
        ),
        (2, 1, 1, 0, false)
    );
    assert_eq!(
        (plan.env.as_deref(), plan.production),
        (Some("production"), true)
    );
    assert_eq!(
        (plan.data.as_slice(), plan.alerts.as_slice()),
        (
            ["aws_db_instance".to_owned()].as_slice(),
            [Alert::Data].as_slice()
        )
    );
    assert_eq!(
        plan.groups[0].project.as_deref(),
        Some("production · data/rds")
    );
    assert_eq!(
        plan.groups.last().unwrap().project.as_deref(),
        Some("pre-prod · app")
    );
    let rds = plan
        .groups
        .iter()
        .find(|g| g.kind == "aws_db_instance")
        .unwrap();
    assert_eq!(
        (rds.project.as_deref(), rds.op, rds.count),
        (Some("production · data/rds"), Op::Replace, 1)
    );
    assert_eq!(
        plan.comment_url.as_deref(),
        Some("https://github.com/a/b/pull/3#c1")
    );
}

#[test]
fn a_comment_of_another_run_or_out_of_step_counts_is_not_taken_for_this_one() {
    let (statuses, detail) = two_projects();
    // Posted for a run minutes before: none of it shows.
    let mut older = detail.clone();
    older.plan.as_mut().unwrap().created_at = "2026-11-25T09:50:00Z".into();
    let plan = with_detail(from_statuses(&statuses).unwrap(), Some(&older));
    assert_eq!(
        (
            plan.groups.len(),
            plan.comment_url.as_deref(),
            plan.alerts.as_slice()
        ),
        (0, None, [Alert::NoDetail].as_slice())
    );
    // Counts that do not add up: the statuses' stand, the list is partial.
    let stale = json!([
        status("atlantis/plan", "SUCCESS", "", AT),
        status(
            "atlantis/plan: a",
            "SUCCESS",
            "Plan: 5 to add, 0 to change, 3 to destroy.",
            AT
        ),
    ]);
    let plan = with_detail(from_statuses(&stale).unwrap(), Some(&detail));
    assert_eq!(
        (plan.add, plan.replace, plan.destroy, plan.partial),
        (5, 0, 3, true)
    );
    // More going in the comment than the statuses say: the comment wins.
    let short = json!([
        status("atlantis/plan", "SUCCESS", "", AT),
        status(
            "atlantis/plan: a",
            "SUCCESS",
            "Plan: 3 to add, 1 to change, 0 to destroy.",
            AT
        ),
    ]);
    let plan = with_detail(from_statuses(&short).unwrap(), Some(&detail));
    assert_eq!((plan.replace, plan.destroy), (1, 0));
}

#[test]
fn a_plan_failed_on_locks_alone_waits_and_another_failure_says_why() {
    let statuses = |failed: usize| {
        let mut all = vec![status("atlantis/plan", "FAILURE", "", AT)];
        for i in 0..failed {
            all.push(status(
                &format!("atlantis/plan: p{i}"),
                "FAILURE",
                "Plan failed.",
                AT,
            ));
        }
        Value::Array(all)
    };
    let locked = "Ran Plan for dir: `live/prd/dns` workspace: `default`\n\n**Plan Error**\n```\nThis project is currently locked by an unapplied plan from pull #331. To continue, delete the lock from #331 or apply that plan and merge the pull request.\n```";
    let detail = read_comments(&[comment(locked, "https://github.com/a/b/pull/4#c")]);
    let plan = with_detail(from_statuses(&statuses(1)).unwrap(), Some(&detail));
    assert_eq!((plan.stage, plan.locked_by), (Stage::Locked, Some(331)));
    // Two failures, one lock in sight: the other may be a real error.
    let plan = with_detail(from_statuses(&statuses(2)).unwrap(), Some(&detail));
    assert_eq!(plan.stage, Stage::PlanFailed);
    let failed = "Ran Plan for dir: `live/prd/dns` workspace: `default`\n\n**Plan Failed**: Can't plan your project unless you apply its dependencies";
    let detail = read_comments(&[comment(failed, "https://github.com/a/b/pull/4#c")]);
    let plan = with_detail(from_statuses(&statuses(1)).unwrap(), Some(&detail));
    assert_eq!(plan.stage, Stage::PlanFailed);
    assert_eq!(
        plan.error.as_deref(),
        Some("Can't plan your project unless you apply its dependencies")
    );
}

#[test]
fn a_fence_inside_the_plan_output_does_not_end_its_block() {
    // A heredoc in the plan holds a fence of its own, indented with the output.
    let text = "Ran Plan for dir: `a` workspace: `default`\n```diff\n  # aws_ssm_document.doc will be updated in-place\n      content = <<-EOT\n          ```bash\n\t```\n      EOT\n  # aws_db_instance.main will be destroyed\n```\n";
    let detail = read_comments(&[comment(text, "https://github.com/a/b/pull/5#c")]);
    let project = &detail.plan.as_ref().unwrap().projects[0];
    assert_eq!(project.ops[Op::Destroy as usize], 1);
    assert_eq!(project.ops[Op::Change as usize], 1);
}

#[test]
fn what_goes_keeps_its_place_when_a_comment_has_too_much() {
    let mut text = String::from("Ran Plan for dir: `a` workspace: `default`\n```diff\n");
    for i in 0..MAX_GROUPS + 5 {
        text.push_str(&format!("  # aws_thing_{i}.x will be created\n"));
    }
    text.push_str("  # aws_s3_bucket.logs will be destroyed\n```\n");
    let detail = read_comments(&[comment(&text, "https://github.com/a/b/pull/5#c")]);
    let section = detail.plan.as_ref().unwrap();
    assert!(section.capped);
    assert_eq!(
        section.projects[0].ops[Op::Add as usize] as usize,
        MAX_GROUPS + 5
    );
    let statuses = json!([
        status("atlantis/plan", "SUCCESS", "", AT),
        status(
            "atlantis/plan: a",
            "SUCCESS",
            &format!(
                "Plan: {} to add, 0 to change, 1 to destroy.",
                MAX_GROUPS + 5
            ),
            AT
        ),
    ]);
    let plan = with_detail(from_statuses(&statuses).unwrap(), Some(&detail));
    assert_eq!(
        (plan.destroy, plan.partial, plan.data.as_slice()),
        (1, true, ["aws_s3_bucket".to_owned()].as_slice())
    );
    assert_eq!(plan.groups[0].kind, "aws_s3_bucket");
    assert_eq!(plan.groups.len(), SHOWN_GROUPS);
}

#[test]
fn the_review_pass_cases_hold() {
    // Who Atlantis is comes with the plan's status.
    let one = json!([status("atlantis/plan", "SUCCESS", "", AT)]);
    assert_eq!(from_statuses(&one).unwrap().author, "atlantis-acme[bot]");
    // An apply status in the same second as the plan is no apply.
    let same = json!([
        status("atlantis/plan", "SUCCESS", "", AT),
        status(
            "atlantis/apply",
            "SUCCESS",
            "1/1 projects applied successfully.",
            AT
        ),
        status("atlantis/apply: a", "SUCCESS", "Apply succeeded.", AT),
    ]);
    assert_eq!(from_statuses(&same).unwrap().stage, Stage::Planned);
    // The window: up to 30 s before the run's last status, 10 s after.
    assert!(same_run("2026-11-25T09:59:30Z", AT) && !same_run("2026-11-25T09:59:29Z", AT));
    assert!(same_run("2026-11-25T10:00:10Z", AT) && !same_run("2026-11-25T10:00:11Z", AT));
    // The data at risk survives any cap on the groups.
    let mut text = String::from("Ran Plan for dir: `a` workspace: `default`\n```diff\n");
    for i in 0..MAX_DANGER_GROUPS + 2 {
        text.push_str(&format!("  # aws_thing_{i}.x will be destroyed\n"));
    }
    text.push_str("  # aws_s3_bucket.logs will be destroyed\n```\n");
    let detail = read_comments(&[comment(&text, "https://github.com/a/b/pull/6#c")]);
    let section = detail.plan.as_ref().unwrap();
    assert!(
        section.capped
            && section
                .projects
                .iter()
                .any(|p| p.data.contains("aws_s3_bucket"))
    );
    // A cut comment raises what goes, and a lock needs the whole comment.
    let continued = "Continued plan output from previous comment.\n```diff\n  # aws_db_instance.a will be destroyed\n```\nThis project is currently locked by an unapplied plan from pull #9.";
    let detail = read_comments(&[comment(continued, "https://github.com/a/b/pull/7#c")]);
    let creates = json!([
        status("atlantis/plan", "SUCCESS", "", AT),
        status(
            "atlantis/plan: a",
            "SUCCESS",
            "Plan: 2 to add, 0 to change, 0 to destroy.",
            AT
        ),
    ]);
    let plan = with_detail(from_statuses(&creates).unwrap(), Some(&detail));
    assert_eq!(
        (plan.add, plan.destroy, plan.data.as_slice()),
        (2, 1, ["aws_db_instance".to_owned()].as_slice())
    );
    let failed = json!([
        status("atlantis/plan", "FAILURE", "", AT),
        status("atlantis/plan: a", "FAILURE", "", AT)
    ]);
    assert_eq!(
        with_detail(from_statuses(&failed).unwrap(), Some(&detail)).stage,
        Stage::PlanFailed
    );
}

#[test]
fn odd_lines_and_times_are_left_alone() {
    assert_eq!(
        change_line("# (because aws_x.y is not in configuration) will be destroyed"),
        None
    );
    assert_eq!(change_line("+ #!/bin/bash will be created"), None);
    assert_eq!(
        resource_type("module.a[\"x.y\"].module.b.aws_s3_bucket.logs"),
        "aws_s3_bucket"
    );
    assert_eq!(
        resource_type("module.a[\"x]y.z\"].aws_s3_bucket.logs"),
        "aws_s3_bucket"
    );
    assert_eq!(resource_type("data.aws_ami.ubuntu"), "aws_ami");
    assert_eq!(
        without_log_prefix("10:00:00.000 STDOUT terraform:   # x will be created"),
        "  # x will be created"
    );
    assert_eq!(
        without_log_prefix("Note: Objects have changed"),
        "Note: Objects have changed"
    );
    assert_eq!(
        locked_by("locked by an unapplied plan from pull #12."),
        Some(12)
    );
    assert_eq!(
        plan_counts("Plan: 1 to add, 2 to change, 3 to destroy."),
        Some((1, 2, 3))
    );
    assert_eq!(plan_counts("Plan: lots"), None);
    assert_eq!(epoch_secs("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(epoch_secs(AT), Some(1_795_600_800));
    assert_eq!(epoch_secs("2000-02-29T23:59:59Z"), Some(951_868_799));
    for bad in [
        "",
        "2026-11-25 10:00:00Z",
        "2026-13-25T10:00:00Z",
        "2026-11-25T10:00:+0Z",
    ] {
        assert_eq!(epoch_secs(bad), None, "{bad}");
    }
    assert!(same_run(POSTED, AT) && !same_run("2026-11-25T09:55:00Z", AT) && !same_run("", AT));
    let fake = Comment {
        body: "Ran Plan for dir: `a` workspace: `b`",
        url: "javascript:alert(1)",
        created_at: POSTED,
    };
    assert!(read_comments(&[fake]).plan.is_none());
}

#[test]
fn an_applied_plan_says_what_terraform_did_in_every_part() {
    const PLANNED: &str = "2026-11-25T10:05:00Z";
    let plan = from_statuses(&json!([
        status(
            "atlantis/plan",
            "SUCCESS",
            "2/2 projects planned successfully.",
            PLANNED
        ),
        job(
            "atlantis/plan: a",
            "SUCCESS",
            "Plan: 1 to add, 0 to change, 0 to destroy.",
            "2026-11-25T10:04:00Z"
        ),
        job(
            "atlantis/plan: b",
            "SUCCESS",
            "Plan: 1 to add, 2 to change, 1 to destroy.",
            "2026-11-25T10:04:30Z"
        ),
        // `atlantis apply -p a`, then `-p b`.
        job(
            "atlantis/apply: a",
            "SUCCESS",
            "Apply succeeded.",
            "2026-11-25T10:20:30Z"
        ),
        job(
            "atlantis/apply: b",
            "SUCCESS",
            "Apply succeeded.",
            "2026-11-25T10:32:40Z"
        ),
        status(
            "atlantis/apply",
            "SUCCESS",
            "2/2 projects applied successfully.",
            "2026-11-25T10:33:00Z"
        ),
    ]))
    .unwrap();
    assert_eq!((plan.stage, plan.runs_done), (Stage::Applied, 2));
    let url = "https://github.com/o/r/pull/1#issuecomment-1";
    let at = |body, created_at| Comment {
        body,
        url,
        created_at,
    };
    // An earlier plan's apply, then this plan's two parts: the second
    // behind Terragrunt's log prefix, with an import Ferlo leaves out.
    let older = at(
            "Ran Apply for dir: `a` workspace: `default`\n\n```\nApply complete! Resources: 9 added, 0 changed, 0 destroyed.\n```",
            "2026-11-24T18:00:00Z",
        );
    let part_a = at(
            "Ran Apply for dir: `a` workspace: `default`\n\n```\naws_sqs_queue.jobs: Creating...\n\nApply complete! Resources: 1 added, 0 changed, 0 destroyed.\n```",
            "2026-11-25T10:20:28Z",
        );
    let part_b = at(
            "Ran Apply for dir: `b` workspace: `default`\n\n```\n10:32:39.511 STDOUT terraform: Apply complete! Resources: 1 imported, 1 added, 2 changed, 1 destroyed.\n```",
            "2026-11-25T10:32:38Z",
        );
    // A plan comment posted after it that quotes an end is no apply's.
    let quoted = at(
            "Ran Plan for dir: `a` workspace: `default`\n\n```\n+ note = \"Apply complete! Resources: 7 added, 0 changed, 0 destroyed.\"\n```",
            "2026-11-25T10:25:00Z",
        );
    let detail = read_comments(&[older, part_a, quoted, part_b]);
    let applied = with_detail(plan.clone(), Some(&detail)).applied;
    assert_eq!(
        applied,
        Some(Applied {
            add: 2,
            change: 2,
            destroy: 1
        })
    );
    // One part out of the comments read: the plan's counts stand in,
    // even when the other prints an end per unit (a run-all).
    let detail = read_comments(&[part_b]);
    assert_eq!(with_detail(plan.clone(), Some(&detail)).applied, None);
    let run_all = at(
            "Ran Apply for dir: `b` workspace: `default`\n\n```\nApply complete! Resources: 1 added, 0 changed, 0 destroyed.\nApply complete! Resources: 0 added, 2 changed, 0 destroyed.\n```",
            "2026-11-25T10:32:38Z",
        );
    let detail = read_comments(&[run_all]);
    assert_eq!(detail.completed[0].projects, 1);
    assert_eq!(with_detail(plan.clone(), Some(&detail)).applied, None);
    // Its units' ends in two comments: still one project.
    let split = at(
            "Ran Apply for dir: `b` workspace: `default`\n\n```\nApply complete! Resources: 1 added, 0 changed, 0 destroyed.\n```",
            "2026-11-25T10:32:30Z",
        );
    let rest = at(
            "Continued apply output from previous comment.\n```\nApply complete! Resources: 0 added, 2 changed, 0 destroyed.\n```",
            "2026-11-25T10:32:38Z",
        );
    let detail = read_comments(&[split, rest]);
    assert_eq!(detail.completed.len(), 2);
    assert_eq!(with_detail(plan, Some(&detail)).applied, None);
}

#[test]
fn an_apply_end_is_read_with_a_color_code_after_it_and_never_guessed() {
    assert_eq!(
        apply_complete("Apply complete! Resources: 2 added, 1 changed, 0 destroyed.\u{1b}[0m"),
        Some(Applied {
            add: 2,
            change: 1,
            destroy: 0
        })
    );
    assert_eq!(
        apply_complete("Apply complete! Resources: 0 added, 0 changed, 3 destroyed, 1 forgotten."),
        Some(Applied {
            add: 0,
            change: 0,
            destroy: 3
        })
    );
    assert_eq!(
        apply_complete("Apply complete! Resources: many added."),
        None
    );
    assert_eq!(apply_complete("Apply complete! Resources: 2 added"), None);
    assert_eq!(
        apply_complete("Plan: 1 to add, 0 to change, 0 to destroy."),
        None
    );
}

#[test]
fn a_cut_comment_that_shows_more_replaced_tells_the_adds_apart() {
    let plan = from_statuses(&json!([
        status(
            "atlantis/plan",
            "SUCCESS",
            "1/1 projects planned successfully.",
            AT
        ),
        job(
            "atlantis/plan: web",
            "SUCCESS",
            "Plan: 3 to add, 0 to change, 3 to destroy.",
            AT
        ),
    ]))
    .unwrap();
    let detail = Detail {
        earlier: vec![],
        plan: Some(Section {
            url: "https://github.com/o/r/pull/1#c1".into(),
            created_at: POSTED.into(),
            projects: vec![Project {
                ops: [1, 3, 0, 0],
                ..Project::default()
            }],
            cut: true,
            ..Section::default()
        }),
        ..Detail::default()
    };
    let plan = with_detail(plan, Some(&detail));
    assert_eq!(
        (plan.add, plan.replace, plan.destroy, plan.partial),
        (0, 3, 1, true)
    );
}

#[test]
fn several_projects_can_each_be_applied_alone_once() {
    let (statuses, detail) = two_projects();
    let plan = with_detail(from_statuses(&statuses).unwrap(), Some(&detail));
    let targets: Vec<_> = plan
        .targets
        .iter()
        .map(|t| {
            let counts = (t.add, t.change, t.destroy);
            (
                t.label.as_str(),
                t.id.as_str(),
                t.command.as_str(),
                counts,
                t.production,
                t.applied,
            )
        })
        .collect();
    assert_eq!(
        targets,
        [
            (
                "production · data/rds",
                "a",
                "atlantis apply -p a",
                (1, 1, 1),
                true,
                false
            ),
            (
                "pre-prod · app",
                "b",
                "atlantis apply -p b",
                (2, 0, 0),
                false,
                false
            ),
        ]
    );
    // Applied alone since the plan: not again.
    let mut later = statuses.clone();
    later.as_array_mut().unwrap().push(status(
        "atlantis/apply: a",
        "SUCCESS",
        "Apply succeeded.",
        "2026-11-25T10:05:00Z",
    ));
    let plan = with_detail(from_statuses(&later).unwrap(), Some(&detail));
    let applied: Vec<bool> = plan.targets.iter().map(|t| t.applied).collect();
    assert_eq!(
        (plan.stage, applied.as_slice()),
        (Stage::Planned, [true, false].as_slice())
    );
    assert!(plan.can_plan && plan.can_apply);
    // Every project or none: one whose name is not one word takes the list away.
    let text = "Ran Plan for 2 projects:\n### 1. project: `a` dir: `x/production/sa-east-1/data/rds` workspace: `default`\n```diff\n  # aws_db_instance.orders must be replaced\n  # aws_db_parameter_group.orders will be updated in-place\n```\n### 2. project: `b;c` dir: `x/pre-prod/sa-east-1/app` workspace: `default`\n```diff\n  # aws_instance.a will be created\n  # aws_instance.b will be created\n```\n";
    let odd = read_comments(&[comment(text, "https://github.com/a/b/pull/3#c1")]);
    assert_eq!(odd.plan.as_ref().map(|s| s.projects.len()), Some(2));
    assert!(with_detail(from_statuses(&statuses).unwrap(), Some(&odd))
        .targets
        .is_empty());
    // Nor from a comment that does not add up to the statuses.
    let mut more = statuses.clone();
    more.as_array_mut().unwrap()[2] = status(
        "atlantis/plan: b",
        "SUCCESS",
        "Plan: 2 to add, 0 to change, 1 to destroy.",
        AT,
    );
    assert!(with_detail(from_statuses(&more).unwrap(), Some(&detail))
        .targets
        .is_empty());
    // Projects without a name go by their folder and workspace, as their statuses do.
    let unnamed = header("### 1. dir: `envs/prod/iam` workspace: `blue`").unwrap();
    assert_eq!(
        (
            unnamed.name.as_str(),
            unnamed.named,
            unnamed.id(),
            ask::one("apply", &unnamed)
        ),
        (
            "envs/prod/iam",
            false,
            "envs/prod/iam/blue".to_owned(),
            Some("atlantis apply -d envs/prod/iam -w blue".to_owned())
        )
    );
    // One project changing: the whole apply is that one.
    let one = "Ran Plan for project: `a` dir: `x/pre-prod/sa-east-1/app` workspace: `default`\n```diff\n  # aws_instance.a will be created\n```\n";
    let detail = read_comments(&[comment(one, "https://github.com/a/b/pull/3#c1")]);
    let plan = with_detail(from_statuses(&statuses).unwrap(), Some(&detail));
    assert!(plan.targets.is_empty());
}

#[test]
fn a_projects_numbers_come_only_from_atlantis_and_each_must_match_its_own() {
    let (statuses, detail) = two_projects();
    // Anyone who may push can post a project's status: never read.
    let someone = |context: &str, description: &str, at: &str| json!({"context": context, "state": "SUCCESS", "description": description, "createdAt": at, "creator": {"login": "someone"}});
    let mut forged = statuses.clone();
    forged.as_array_mut().unwrap()[1] = someone(
        "atlantis/plan: a",
        "Plan: 0 to add, 0 to change, 0 to destroy.",
        AT,
    );
    let plan = from_statuses(&forged).unwrap();
    assert_eq!(
        (plan.add, plan.change, plan.destroy, plan.projects),
        (2, 0, 0, 1)
    );
    // The comment still says what goes; no project alone, and no apply:
    // what it would do is not known.
    let plan = with_detail(plan, Some(&detail));
    assert_eq!(
        (plan.add, plan.change, plan.replace, plan.destroy),
        (2, 1, 1, 0)
    );
    assert!(plan.targets.is_empty());
    assert!(plan.can_plan && !plan.can_apply);
    let mut later = statuses.clone();
    later.as_array_mut().unwrap().push(someone(
        "atlantis/apply: a",
        "Apply succeeded.",
        "2026-11-25T10:05:00Z",
    ));
    let plan = with_detail(from_statuses(&later).unwrap(), Some(&detail));
    assert_eq!(plan.targets.len(), 2);
    assert!(plan.targets.iter().all(|t| !t.applied));
    assert!(!plan.can_apply);
    // The totals add up, but a destroy read in the wrong project: none alone.
    let text = "Ran Plan for 2 projects:\n### 1. project: `a` dir: `x/production/sa-east-1/data/rds` workspace: `default`\n```diff\n  # aws_db_instance.orders will be created\n  # aws_db_parameter_group.orders will be updated in-place\n```\n### 2. project: `b` dir: `x/pre-prod/sa-east-1/app` workspace: `default`\n```diff\n  # aws_instance.a will be created\n  # aws_instance.b will be created\n  # aws_instance.old will be destroyed\n```\n";
    let swapped = read_comments(&[comment(text, "https://github.com/a/b/pull/3#c1")]);
    let plan = with_detail(from_statuses(&statuses).unwrap(), Some(&swapped));
    assert_eq!((plan.add, plan.change, plan.destroy), (3, 1, 1));
    assert!(plan.targets.is_empty());
}

#[test]
fn an_apply_atlantis_refused_keeps_its_plan_and_says_why() {
    const LATER: &str = "2026-11-25T10:05:00Z";
    let statuses = json!([
        status(
            "atlantis/plan",
            "SUCCESS",
            "1/1 projects planned successfully.",
            AT
        ),
        status(
            "atlantis/plan: a",
            "SUCCESS",
            "Plan: 1 to add, 0 to change, 0 to destroy.",
            AT
        ),
        status(
            "atlantis/apply",
            "FAILURE",
            "0/1 projects applied successfully.",
            LATER
        ),
        status("atlantis/apply: a", "FAILURE", "Apply failed.", LATER),
    ]);
    let plan_text = "Ran Plan for project: `a` dir: `x/pre-prod/sa-east-1/app` workspace: `default`\n```diff\n  # aws_instance.a will be created\n```\n";
    let read = |apply: &str| {
        let detail = read_comments(&[
            comment(plan_text, "https://github.com/a/b/pull/4#c1"),
            Comment {
                body: apply,
                url: "https://github.com/a/b/pull/4#c2",
                created_at: "2026-11-25T10:04:58Z",
            },
        ]);
        with_detail(from_statuses(&statuses).unwrap(), Some(&detail))
    };
    let refused = |reason: &str| {
        read(&format!("Ran Apply for project: `a` dir: `x/pre-prod/sa-east-1/app` workspace: `default`\n\n**Apply Failed**: {reason}\n"))
    };
    for (reason, why) in [
            ("Pull request must be approved according to the project's approval rules before running apply.", Refusal::Approval),
            ("Pull request must be approved by at least one person other than the author before running apply.", Refusal::Approval),
            ("Pull request must be mergeable before running apply.", Refusal::Mergeable),
            ("Default branch must be rebased onto pull request before running apply.", Refusal::Diverged),
            ("All policies must pass for project before running apply.", Refusal::Policies),
            ("Something new.", Refusal::Other),
        ] {
            let plan = refused(reason);
            assert_eq!((plan.stage, plan.refused, plan.error.as_deref()), (Stage::ApplyFailed, Some(why), Some(reason)));
            // Its plan stands: applied again once that is met.
            assert_eq!(ask::comment(&plan, ask::Ask::Apply, None, &[]).as_deref(), Some("atlantis apply"));
            assert!(plan.can_plan && plan.can_apply);
        }
    // Only Atlantis's words, outside a block, and from a comment read whole.
    let output = read("Ran Apply for project: `a` dir: `x/pre-prod/sa-east-1/app` workspace: `default`\n\n**Apply Error**\n```\n**Apply Failed**: Pull request must be approved\n```\n");
    assert_eq!(output.refused, None);
    let cut = read("Continued apply output from previous comment.\n### 2. project: `b` dir: `x/pre-prod/sa-east-1/b` workspace: `default`\n\n**Apply Failed**: Pull request must be approved by at least one person other than the author before running apply.\n");
    assert_eq!((cut.stage, cut.refused), (Stage::ApplyFailed, None));
    assert!(!cut.can_apply);
    // Terraform's own error: nothing refused, the plan is spent.
    let failed = read("Ran Apply for project: `a` dir: `x/pre-prod/sa-east-1/app` workspace: `default`\n\n**Apply Error**\n```\nError: creating EC2 Instance: quota exceeded\n```\n");
    assert_eq!(
        (failed.refused, failed.error.as_deref()),
        (None, Some("creating EC2 Instance: quota exceeded"))
    );
    assert_eq!(ask::comment(&failed, ask::Ask::Apply, None, &[]), None);
    assert!(failed.can_plan && !failed.can_apply);
}
