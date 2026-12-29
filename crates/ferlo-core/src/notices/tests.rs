use super::marks::tests::{comment, notification};
use super::*;
use crate::github::Change;
use serde_json::json;

pub(crate) fn pull(repo: &str, number: u64) -> PullRequest {
    PullRequest {
        repo: repo.into(),
        number,
        title: "t".into(),
        url: format!("https://github.com/{repo}/pull/{number}"),
        draft: false,
        author: Some("pessoa-b".into()),
        checks: Checks::Pending,
        review: Review::Required,
        updated_at: String::new(),
        plan: None,
        head: format!("feat/{number}"),
        head_oid: String::new(),
        requested_at: None,
        requested_by: None,
        node_id: String::new(),
        additions: 0,
        deletions: 0,
        files: 0,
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

pub(crate) fn plan(stage: Stage, add: u32, destroy: u32) -> Plan {
    Plan {
        stage,
        add,
        change: 0,
        replace: 0,
        destroy,
        projects: 1,
        unchanged: 0,
        env: Some("pre-prod".into()),
        production: false,
        data: vec![],
        alerts: vec![],
        groups: vec![],
        partial: false,
        error: None,
        locked_by: None,
        comment_url: None,
        envs: vec![crate::atlantis::Env {
            name: "pre-prod".into(),
            production: false,
        }],
        live: None,
        runs: vec![],
        runs_hidden: 0,
        runs_done: 0,
        runs_total: 0,
        applied: None,
        targets: vec![],
        refused: None,
        refused_ids: vec![],
        can_plan: false,
        can_apply: false,
        applied_ids: vec![],
        left: Default::default(),
        stands: vec![],
        settled: false,
        apart: false,
        failed: 0,
        checks_failed: false,
        drift: false,
        at: "2026-11-25T10:00:00Z".into(),
        planned_at: "2026-11-25T10:00:00Z".into(),
        author: "atlantis-acme".into(),
        foreign: false,
    }
}

pub(crate) fn summary() -> GithubSummary {
    GithubSummary {
        login: "me".into(),
        mine: vec![],
        mine_total: 0,
        review_requests: vec![],
        review_requests_total: 0,
        fetched_at_ms: 0,
        merged: vec![],
        approved_merged: vec![],
        marks: vec![],
        quotes: BTreeMap::new(),
        failed_runs: vec![],
        notices: vec![],
        atlantis: vec![],
        ..GithubSummary::default()
    }
}

#[test]
fn each_kind_of_notice_comes_from_its_own_state() {
    let mut s = summary();
    let mut failing = pull("viczy-guy/ferlo", 128);
    failing.checks = Checks::Failing;
    failing.review = Review::Approved;
    let mut approved = pull("viczy-guy/ferlo", 130);
    approved.review = Review::Approved;
    approved.checks = Checks::Passing;
    approved.title = "Notices on the island, with a long title".into();
    let mut draft = approved.clone();
    draft.number = 131;
    draft.url.push('1');
    draft.draft = true;
    let mut pending = pull("viczy-guy/ferlo", 132);
    pending.review = Review::Approved;
    let mut destroys = pull("acme/infra", 482);
    destroys.plan = Some(plan(Stage::Planned, 0, 3));
    s.mine = vec![failing, approved, draft, pending];
    s.review_requests = vec![destroys];
    let run = |reference: &str| FailedRun {
        id: "27485366758".into(),
        repo: "viczy-guy/ferlo".into(),
        workflow: "CI".into(),
        reference: reference.into(),
        updated_at: "2026-11-23T16:38:01Z".into(),
        page: None,
    };
    // The second is #128 failing: its own notice says so.
    s.failed_runs = vec![run("main"), run("feat/128")];
    let notices = notices(&s);
    let found: Vec<_> = notices
        .iter()
        .map(|n| (n.kind, n.detail.as_str()))
        .collect();
    assert_eq!(
        found,
        [
            (NoticeKind::PlanDestroys, "infra #482 · pre-prod"),
            (NoticeKind::Failed, "ferlo #128 · checks"),
            (NoticeKind::Action, "ferlo · CI (main)"),
            (NoticeKind::Review, "infra #482 · pessoa-b"),
            (NoticeKind::Approved, "ferlo"),
            (NoticeKind::Approved, "ferlo"),
            (NoticeKind::Approved, "ferlo"),
        ]
    );
    // Approved and failing: both stand, so passing again announces nothing new.
    assert_eq!(notices[4].number, 128);
    assert_eq!(
        (notices[5].number, notices[5].title.as_str()),
        (130, "Notices on the island,…")
    );
    assert_eq!(
        notices[6].number, 132,
        "checks still running: approved all the same"
    );
    assert_eq!(notices[2].url, "https://github.com/viczy-guy/ferlo/actions");
    assert_eq!(
        notices[0].key,
        "plan:https://github.com/acme/infra/pull/482:2026-11-25T10:00:00Z"
    );
    assert!(
        notices[3].plan.is_none(),
        "the plan that destroys has its own notice"
    );
    // Atlantis failed on #128 and nothing else seemed to: its notice
    // speaks for the pull request, so a workflow that never started
    // (no check run to fail) is told by its own (#260).
    let mut s = s.clone();
    let mut failed_plan = plan(Stage::PlanFailed, 0, 0);
    failed_plan.checks_failed = false;
    s.mine[0].plan = Some(failed_plan);
    s.failed_runs = vec![run("feat/128")];
    let kinds: Vec<NoticeKind> = super::notices(&s).iter().map(|n| n.kind).collect();
    assert!(kinds.contains(&NoticeKind::Action) && !kinds.contains(&NoticeKind::Failed));
}

#[test]
fn the_atlantis_tab_lists_runs_going_then_locks_then_the_last_hour() {
    let now = 1_795_000_000_000;
    let ago = |minutes: u64| iso_utc(now - minutes * 60 * 1000);
    let with = |number: u64, stage: Stage, at: String| {
        let mut p = pull("acme/infra", number);
        let mut run = plan(stage, 1, 0);
        run.at = at;
        p.plan = Some(run);
        p
    };
    let mut s = summary();
    s.fetched_at_ms = now;
    s.mine = vec![
        with(1, Stage::Planned, ago(10)),
        // Running for long is still running.
        with(2, Stage::Planning, ago(300)),
        // A lock still waits, however long.
        with(3, Stage::Locked, ago(300)),
        // Not moved for an hour: only on the GitHub card.
        with(4, Stage::Planned, ago(61)),
        pull("acme/infra", 5),
    ];
    s.review_requests = vec![
        with(6, Stage::Applying, ago(2)),
        with(7, Stage::PlanFailed, ago(5)),
    ];
    s.merged = vec![
        with(8, Stage::Applied, ago(30)),
        with(9, Stage::Planned, ago(1)),
    ];
    let tab = watched(&s);
    let found: Vec<(u64, bool, bool)> = tab
        .iter()
        .map(|w| (w.pull.number, w.own, w.merged))
        .collect();
    assert_eq!(
        found,
        [
            (6, false, false),
            (2, true, false),
            (3, true, false),
            (7, false, false),
            (1, true, false),
            (8, true, true),
        ]
    );
    s.mine = (10..30).map(|n| with(n, Stage::Planning, ago(n))).collect();
    assert_eq!(watched(&s).len(), MAX_WATCHED);
}

#[test]
fn atlantis_runs_make_their_notices() {
    let now = 1_795_000_000_000;
    let mut s = summary();
    s.fetched_at_ms = now;
    let mut ready = pull("acme/infra", 1);
    ready.plan = Some(plan(Stage::Planned, 3, 0));
    let mut failed = pull("acme/infra", 2);
    failed.plan = Some(plan(Stage::PlanFailed, 0, 0));
    failed.checks = Checks::Failing;
    let mut locked = pull("acme/infra", 3);
    locked.plan = Some(plan(Stage::Locked, 0, 0));
    locked.checks = Checks::Failing;
    let mut planning = pull("acme/infra", 4);
    planning.plan = Some(plan(Stage::Planning, 1, 0));
    let mut apply_failed = pull("acme/infra", 5);
    apply_failed.plan = Some(plan(Stage::ApplyFailed, 1, 0));
    s.mine = vec![ready, failed, locked, planning, apply_failed];
    let mut applied = pull("acme/infra", 6);
    applied.plan = Some(plan(Stage::Applied, 1, 0));
    applied.plan.as_mut().unwrap().at = iso_utc(now - 30 * 60 * 1000);
    let mut long_ago = applied.clone();
    long_ago.url.push('0');
    long_ago.plan.as_mut().unwrap().at = iso_utc(now - 2 * 3600 * 1000);
    // Merged with its plan never applied: no longer news.
    let mut merged_unapplied = pull("acme/infra", 8);
    merged_unapplied.plan = Some(plan(Stage::Planned, 0, 2));
    s.merged = vec![applied, long_ago, merged_unapplied];
    let mut review = pull("acme/infra", 7);
    review.plan = Some(plan(Stage::Planned, 2, 0));
    s.review_requests = vec![review];
    let notices = notices(&s);
    let found: Vec<_> = notices.iter().map(|n| (n.kind, n.number)).collect();
    // Planning and a lock wait in the list; Atlantis says why the checks
    // fail; a create-only plan on a review rides on the review's notice.
    assert_eq!(
        found,
        [
            (NoticeKind::PlanReady, 1),
            (NoticeKind::PlanFailed, 2),
            (NoticeKind::ApplyFailed, 5),
            (NoticeKind::Applied, 6),
            (NoticeKind::Review, 7),
        ]
    );
    assert_eq!(notices[4].plan.as_ref().map(|p| p.add), Some(2));
    assert!(notices
        .iter()
        .all(|n| n.kind == NoticeKind::Review || n.plan.is_some()));
    // Another CI failing beside a lock still says so.
    s.mine[2].plan.as_mut().unwrap().checks_failed = true;
    let again: Vec<_> = super::notices(&s)
        .iter()
        .map(|n| (n.kind, n.number))
        .collect();
    assert!(again.contains(&(NoticeKind::Failed, 3)));
}

#[test]
fn a_long_title_is_cut_to_its_limit_without_a_space_before_the_ellipsis() {
    assert_eq!(short_title("Short"), "Short");
    let exact = "a".repeat(MAX_TITLE_CHARS);
    assert_eq!(short_title(&exact), exact);
    let long = short_title(&"é".repeat(40));
    assert_eq!(long.chars().count(), MAX_TITLE_CHARS);
    assert!(long.ends_with('…'));
    assert_eq!(
        short_title("Keep the color until a click, not a hover"),
        "Keep the color until a…"
    );
}

#[test]
fn plans_are_read_again_only_when_the_pull_request_changed_and_never_starve() {
    let mut cache = PlanCache::new();
    let mut pulls: Vec<PullRequest> = (1..=4).map(|n| pull("acme/infra", n)).collect();
    for p in &mut pulls {
        p.updated_at = "t1".into();
        p.plan = Some(plan(Stage::Planned, 1, 0));
    }
    // Still planning: nothing to read yet.
    pulls[3].plan = Some(plan(Stage::Planning, 0, 0));
    let detail = Detail::default();
    let due = cache.due("Me", &pulls);
    assert_eq!(due.len(), MAX_PLAN_FETCH);
    // #1 is read; reading #2 failed.
    assert_eq!(due[0].author, "atlantis-acme");
    cache.record(
        "me",
        &due[0].url,
        "t1",
        &due[0].planned_at,
        Some(Some(detail.clone())),
        10,
    );
    cache.record("me", &due[1].url, "t1", &due[1].planned_at, None, 10);
    let run = "2026-11-25T10:00:00Z";
    assert_eq!(cache.detail("ME", &pulls[0].url, run), Some(&detail));
    assert_eq!(cache.detail("me", &pulls[0].url, "another run"), None);
    // #3 was never tried: it goes before #2, which failed.
    let due: Vec<_> = cache.due("me", &pulls).into_iter().map(|d| d.url).collect();
    assert_eq!(due, [pulls[2].url.clone(), pulls[1].url.clone()]);
    // Once #3 is read, #2 comes first, and alone.
    cache.record("me", &pulls[2].url, "t1", run, Some(None), 15);
    let due: Vec<_> = cache.due("me", &pulls).into_iter().map(|d| d.url).collect();
    assert_eq!(due, [pulls[1].url.clone()]);
    // Too long for any answer: after a few failures in a row it waits
    // for the pull request to change.
    cache.record("me", &pulls[1].url, "t1", run, None, 16);
    cache.record("me", &pulls[1].url, "t1", run, None, 17);
    assert!(!cache
        .due("me", &pulls)
        .iter()
        .any(|d| d.url == pulls[1].url));
    // A change brings #1 back; a window without the plan keeps what was
    // known for the same run, not for another.
    pulls[0].updated_at = "t2".into();
    assert!(cache
        .due("me", &pulls)
        .iter()
        .any(|d| d.url == pulls[0].url));
    cache.record("me", &pulls[0].url, "t2", run, Some(None), 20);
    assert_eq!(cache.detail("me", &pulls[0].url, run), Some(&detail));
    cache.record("me", &pulls[0].url, "t3", "a new run", Some(None), 30);
    assert_eq!(cache.detail("me", &pulls[0].url, "a new run"), None);
    // Another account reads for itself.
    assert_eq!(cache.detail("other", &pulls[0].url, run), None);
    assert_eq!(cache.due("other", &pulls).len(), MAX_PLAN_FETCH);
}

#[test]
fn the_plan_cache_forgets_the_least_recently_read_first() {
    let mut cache = PlanCache::new();
    for i in 0..=MAX_PLANS as u64 {
        cache.record(
            "me",
            &format!("u{i}"),
            "t",
            "r",
            Some(Some(Detail::default())),
            i + 1,
        );
    }
    assert_eq!(cache.reads.len(), MAX_PLANS);
    assert_eq!(cache.detail("me", "u0", "r"), None);
    assert!(cache.detail("me", &format!("u{MAX_PLANS}"), "r").is_some());
}

#[test]
fn plan_comments_are_asked_through_variables_and_read_back_in_order() {
    assert_eq!(
            plan_query(2),
            "query($u0: URI!, $u1: URI!) { p0: resource(url: $u0) { ... on PullRequest { comments(last: 8) { nodes { body url createdAt author { login __typename } } } } } p1: resource(url: $u1) { ... on PullRequest { comments(last: 8) { nodes { body url createdAt author { login __typename } } } } } }"
        );
    let text = "Ran Plan for dir: `a` workspace: `default`\n```\n  # aws_s3_bucket.logs will be destroyed\n```";
    let atlantis = json!({"login": "Atlantis-Acme[bot]", "__typename": "Bot"});
    let other_app = json!({"login": "renovate[bot]", "__typename": "Bot"});
    let lookalike = json!({"login": "not-atlantis", "__typename": "User"});
    let response = json!({"data": {
        "p0": {"comments": {"nodes": [{"body": text, "url": "https://github.com/o/r/pull/1#c1", "createdAt": "2026-11-25T10:00:00Z", "author": atlantis}]}},
        "p1": null,
        "p2": {"comments": {"nodes": [{"body": "lgtm", "url": "https://github.com/o/r/pull/2#c1", "author": atlantis}]}},
        // Only the account that wrote the plan's status is Atlantis.
        "p3": {"comments": {"nodes": [{"body": text, "url": "https://github.com/o/r/pull/3#c1", "author": other_app}]}},
        "p4": {"comments": {"nodes": [{"body": text, "url": "https://github.com/o/r/pull/4#c1", "author": lookalike}]}}
    }});
    let authors = ["atlantis-acme[bot]"; 5];
    let read = parse_plans(&response.to_string(), &authors).unwrap();
    let plan = read[0].as_ref().unwrap().plan.as_ref().unwrap();
    assert_eq!(
        (plan.url.as_str(), plan.created_at.as_str()),
        ("https://github.com/o/r/pull/1#c1", "2026-11-25T10:00:00Z")
    );
    assert_eq!(plan.projects[0].changes.len(), 1);
    assert_eq!(
        (read[1].as_ref(), read[2].as_ref(), read[3].as_ref()),
        (None, None, None)
    );
    assert!(read[4].is_none());
    // Without the status's author, nothing is taken for Atlantis's.
    assert_eq!(parse_plans(&response.to_string(), &[""]), Some(vec![None]));
    assert_eq!(parse_plans("{\"errors\":[]}", &["a"]), None);
}

#[test]
fn only_unread_failed_runs_count_and_odd_entries_are_dropped() {
    let item = |reason: &str, unread: bool, title: &str, repo: &str| {
        json!({"id": "27485366758", "reason": reason, "unread": unread, "updated_at": "2026-11-23T16:38:01Z",
                   "subject": {"type": "CheckSuite", "title": title, "url": null},
                   "repository": {"full_name": repo}})
    };
    let list = json!([
        item(
            "ci_activity",
            true,
            "CI workflow run failed for main branch",
            "viczy-guy/ferlo"
        ),
        item(
            "ci_activity",
            true,
            "Release workflow run failed for v0.3.2 tag",
            "viczy-guy/ferlo"
        ),
        // An older failure of the same workflow on the same branch: one notice.
        item(
            "ci_activity",
            true,
            "CI workflow run failed for main branch",
            "viczy-guy/ferlo"
        ),
        item(
            "ci_activity",
            false,
            "CI workflow run failed for main branch",
            "viczy-guy/ferlo"
        ),
        item(
            "review_requested",
            true,
            "CI workflow run failed for main branch",
            "viczy-guy/ferlo"
        ),
        item(
            "ci_activity",
            true,
            "CI workflow run succeeded for main branch",
            "viczy-guy/ferlo"
        ),
        item(
            "ci_activity",
            true,
            "CI workflow run failed for main branch",
            "../etc"
        ),
    ]);
    let runs = parse_failed_runs(&list.to_string());
    let found: Vec<_> = runs
        .iter()
        .map(|r| (r.workflow.as_str(), r.reference.as_str()))
        .collect();
    assert_eq!(found, [("CI", "main"), ("Release", "v0.3.2")]);
    assert!(parse_failed_runs("{}").is_empty());
}

#[test]
fn a_failed_action_is_over_once_it_passed_or_its_branch_is_gone() {
    let run = |reference: &str| FailedRun {
        id: "1".into(),
        repo: "acme/shop".into(),
        workflow: "CI".into(),
        reference: reference.into(),
        updated_at: "2026-12-28T10:00:00Z".into(),
        page: None,
    };
    let at = std::cell::Cell::new(0);
    // Each one after the one before it.
    let suite = |workflow: &str, conclusion: Value, page: &str| {
        at.set(at.get() + 1);
        json!({"conclusion": conclusion, "updatedAt": format!("2026-12-28T10:00:{:02}Z", at.get()), "workflowRun": {"url": page, "workflow": {"name": workflow}}})
    };
    let commit = |suites: Value| json!({"target": {"checkSuites": {"nodes": suites}}});
    let page = "https://github.com/acme/shop/actions/runs/52308193024";
    let elsewhere = "https://evil.example/acme/shop/actions/runs/1";
    let cases = [
        // Its branch is gone.
        (
            json!({"branch": null, "tag": null, "pulls": {"nodes": []}}),
            RunNow::Over,
        ),
        // Not there because it is a fork's: its pull request is open.
        (
            json!({"branch": null, "tag": null, "pulls": {"nodes": [{"isCrossRepository": true}]}}),
            RunNow::Unknown,
        ),
        // Skipped or cancelled after the failure: the failure stands.
        (
            json!({"branch": commit(json!([suite("CI", json!("FAILURE"), page), suite("CI", json!("SKIPPED"), elsewhere), suite("CI", json!("CANCELLED"), elsewhere)])), "tag": null, "pulls": {"nodes": []}}),
            RunNow::Failed(page.into()),
        ),
        // Run again on the same commit, and passed.
        (
            json!({"branch": commit(json!([suite("CI", json!("FAILURE"), page), suite("CI", json!("SUCCESS"), page)])), "tag": null, "pulls": {"nodes": []}}),
            RunNow::Over,
        ),
        // Passed before it failed: what failed is not listed yet.
        (
            json!({"branch": commit(json!([{"conclusion": "SUCCESS", "updatedAt": "2026-12-28T10:00:00Z", "workflowRun": {"url": page, "workflow": {"name": "CI"}}}])), "tag": null, "pulls": {"nodes": []}}),
            RunNow::Unknown,
        ),
        // A fork's pull request from a branch named as one that is green here.
        (
            json!({"branch": commit(json!([suite("CI", json!("SUCCESS"), page)])), "tag": null, "pulls": {"nodes": [{"isCrossRepository": false}, {"isCrossRepository": true}]}}),
            RunNow::Unknown,
        ),
        // GitHub promises no order: the latest one counts, wherever it is listed.
        (
            json!({"branch": commit(json!([{"conclusion": "FAILURE", "updatedAt": "2026-12-28T11:00:00Z", "workflowRun": {"url": page, "workflow": {"name": "CI"}}}, suite("CI", json!("SUCCESS"), page)])), "tag": null, "pulls": {"nodes": []}}),
            RunNow::Failed(page.into()),
        ),
        // A tag of the same name: not told which one failed.
        (
            json!({"branch": commit(json!([suite("CI", json!("SUCCESS"), page)])), "tag": commit(json!([])), "pulls": {"nodes": []}}),
            RunNow::Unknown,
        ),
        // Another workflow passed: this one still failed, and its page is known.
        (
            json!({"branch": commit(json!([suite("CI", json!("FAILURE"), page), suite("Lint", json!("SUCCESS"), page)])), "tag": null, "pulls": {"nodes": []}}),
            RunNow::Failed(page.into()),
        ),
        // Running again: not told either way.
        (
            json!({"branch": commit(json!([suite("CI", Value::Null, page)])), "tag": null, "pulls": {"nodes": []}}),
            RunNow::Unknown,
        ),
        // An annotated tag.
        (
            json!({"branch": null, "tag": {"target": {"target": commit(json!([suite("CI", json!("SUCCESS"), page)]))["target"]}}, "pulls": {"nodes": []}}),
            RunNow::Over,
        ),
        // Nothing of its workflow there, a page that is not GitHub's, a repository that cannot be read.
        (
            json!({"branch": commit(json!([])), "tag": null, "pulls": {"nodes": []}}),
            RunNow::Unknown,
        ),
        (
            json!({"branch": commit(json!([suite("CI", json!("FAILURE"), elsewhere)])), "tag": null, "pulls": {"nodes": []}}),
            RunNow::Unknown,
        ),
        (Value::Null, RunNow::Unknown),
    ];
    let runs: Vec<_> = cases.iter().map(|_| run("fix/login")).collect();
    let data: serde_json::Map<String, Value> = cases
        .iter()
        .enumerate()
        .map(|(i, (repo, _))| (format!("r{i}"), repo.clone()))
        .collect();
    let read = parse_runs_now(
        &json!({"data": data, "errors": [{"type": "NOT_FOUND"}]}).to_string(),
        &runs,
    );
    assert_eq!(read, Some(cases.into_iter().map(|(_, now)| now).collect()));
    // Its branch could not be read: that is not gone.
    let refused = json!({"data": {"r0": {"branch": null, "tag": null, "pulls": {"nodes": []}}}, "errors": [{"path": ["r0", "branch"]}]});
    assert_eq!(
        parse_runs_now(&refused.to_string(), &runs[..1]),
        Some(vec![RunNow::Unknown])
    );
    assert_eq!(
        parse_runs_now("{\"message\":\"Bad credentials\"}", &runs),
        None
    );
    // Names go as variables, whole: a long branch asked by its first letters would look gone.
    let long = "a".repeat(120);
    assert!(runs_fields(&[run(&long)]).contains(&format!("b0=refs/heads/{long}")));
    assert!(!runs_query(1).contains("acme"));
}

#[test]
fn the_notices_window_starts_a_day_before_now() {
    assert_eq!(iso_utc(0), "1970-01-01T00:00:00Z");
    assert_eq!(iso_utc(1_795_451_881_000), "2026-11-23T16:38:01Z");
    assert_eq!(iso_utc(1_709_251_199_000), "2024-02-29T23:59:59Z");
    assert_eq!(iso_utc(951_868_800_000), "2000-03-01T00:00:00Z");
    assert_eq!(
        notifications_path(1_795_451_881_000, false),
        "notifications?since=2026-11-22T16:38:01Z&per_page=50"
    );
    assert_eq!(
        notifications_path(1_795_451_881_000, true),
        "notifications?participating=true&since=2026-11-22T16:38:01Z&per_page=50"
    );
}

#[test]
fn the_wait_github_asks_for_comes_with_the_status_the_etag_and_the_body() {
    let answer = "HTTP/2.0 200 OK\nContent-Type: application/json\r\nx-poll-interval: 120\r\nEtag: W/\"8f73\"\r\n\r\n[{\"id\":\"1\"}]";
    assert_eq!(
        read_answer(answer),
        Some(Answer {
            status: 200,
            poll_secs: Some(120),
            etag: Some("W/\"8f73\"".into()),
            body: "[{\"id\":\"1\"}]"
        })
    );
    // Nothing changed: GitHub says so, with no body, at no cost (#260);
    // silent about the wait, it keeps the one asked last.
    let same = read_answer("HTTP/2.0 304 Not Modified\r\nEtag: \"8f73\"\r\n\r\n").unwrap();
    assert_eq!(
        (same.status, same.etag.as_deref(), same.body),
        (304, Some("\"8f73\""), "")
    );
    assert_eq!((same.wait_secs(Some(300)), same.wait_secs(None)), (300, 60));
    // Absent, too short, too long or not a number: within the bounds.
    let wait = |headers: &str| {
        read_answer(&format!("HTTP/2.0 200 OK\n{headers}\n[]")).map(|a| a.wait_secs(Some(300)))
    };
    assert_eq!(wait(""), Some(60));
    assert_eq!(wait("X-Poll-Interval: 5\n"), Some(60));
    assert_eq!(wait("X-Poll-Interval: 999999\n"), Some(3600));
    assert_eq!(wait("X-Poll-Interval: soon\n"), Some(60));
    // An ETag that could not go back as it came is left out.
    for bad in ["8f73", "\"8f\n", "\"a b\"", "W/\"\"\"", "\""] {
        let text = format!("HTTP/2.0 200 OK\nETag: {bad}\n\n[]");
        assert_eq!(read_answer(&text).unwrap().etag, None, "{bad}");
    }
    // Headers that never end, or no status: not an answer.
    assert_eq!(read_answer("HTTP/2.0 200 OK\nX-Poll-Interval: 60"), None);
    assert_eq!(read_answer("X-Poll-Interval: 60\n\n[]"), None);
    assert_eq!(read_answer("HTTP/2.0 OK\n\n[]"), None);
    assert_eq!(read_answer("[]"), None);
}

#[test]
fn repository_names_are_owner_and_name_only() {
    assert!(is_repo_name("viczy-guy/ferlo"));
    assert!(is_repo_name("acme/infra.tf_v2"));
    for bad in [
        "cortex", "a/b/c", "../etc", "a/..", "a/", "/b", "a b/c", "a/b?x=1",
    ] {
        assert!(!is_repo_name(bad), "{bad}");
    }
}

#[test]
fn a_review_and_an_approval_name_their_person_for_the_photo() {
    let mut s = summary();
    let mut asked = pull("o/r", 1);
    asked.requested_by = Some("ana".into());
    let by_a_team = pull("o/r", 2);
    let mut approved = pull("o/r", 3);
    approved.review = Review::Approved;
    approved.approved_by = vec!["bruno".into(), "carla".into()];
    let mut nameless = pull("o/r", 4);
    nameless.review = Review::Approved;
    s.review_requests = vec![asked, by_a_team];
    s.mine = vec![approved, nameless];
    let by: Vec<(NoticeKind, u64, Option<String>)> = notices(&s)
        .into_iter()
        .map(|n| (n.kind, n.number, n.by))
        .collect();
    assert_eq!(
        by,
        [
            (NoticeKind::Review, 1, Some("ana".into())),
            // Nobody named asking (a team's request): who opened it.
            (NoticeKind::Review, 2, Some("pessoa-b".into())),
            (NoticeKind::Approved, 3, Some("bruno".into())),
            (NoticeKind::Approved, 4, None),
        ]
    );
}

fn keyed(key: &str) -> Notice {
    Notice {
        key: key.into(),
        kind: NoticeKind::Review,
        detail: String::new(),
        url: String::new(),
        number: 0,
        title: String::new(),
        plan: None,
        by: None,
        quote: None,
        at: None,
        file: None,
        line: None,
        reply: None,
    }
}

fn answered(keys: &[&str]) -> GithubSummary {
    GithubSummary {
        login: "ana".into(),
        mine: Vec::new(),
        mine_total: 0,
        review_requests: Vec::new(),
        review_requests_total: 0,
        fetched_at_ms: 0,
        merged: Vec::new(),
        approved_merged: Vec::new(),
        marks: Vec::new(),
        quotes: BTreeMap::new(),
        failed_runs: Vec::new(),
        notices: keys.iter().map(|k| keyed(k)).collect(),
        atlantis: Vec::new(),
        ..GithubSummary::default()
    }
}

#[test]
fn only_each_accounts_first_good_answer_names_what_came_while_closed() {
    let mut known = Known::new();
    remember(
        &mut known,
        [("Ana", &answered(&["review:a", "action:1:t"]))],
    );
    let mut run = LastRun::new(Some((known.clone(), true)));
    let long = format!("review:{}", "x".repeat(MAX_KNOWN_KEY));
    let now = [keyed("review:a"), keyed("approved:b"), keyed(&long)];
    // A failed answer is no answer: the account is compared later.
    assert!(run.news("ana", false, &now).is_empty());
    assert_eq!(run.news("ANA", true, &now), ["approved:b"]);
    assert!(run.news("ana", true, &[keyed("failed:c")]).is_empty());
    // An account the last run never heard from: its first answer is not news.
    assert!(run.news("Bo", true, &now).is_empty());
    let mut run = LastRun::new(Some((known.clone(), true)));
    run.forget();
    assert!(run.news("ana", true, &now).is_empty());
    assert!(LastRun::new(None).news("ana", true, &now).is_empty());
    assert_eq!(known_from_json(&known_to_json(&known)), Some((known, true)));
}

#[test]
fn a_quiet_one_that_tells_again_after_a_restart_is_no_news() {
    let mut s = answered(&["review:a"]);
    s.hushed = vec!["review:b".into()];
    let mut known = Known::new();
    remember(&mut known, [("ana", &s)]);
    let mut run = LastRun::new(Some((known, true)));
    let now = [keyed("review:a"), keyed("review:b"), keyed("review:c")];
    assert_eq!(run.news("ana", true, &now), ["review:c"]);
}

#[test]
fn a_file_saved_before_the_new_kinds_never_makes_them_news() {
    // Saved by 0.11: no mark, and no key of #260's kinds could be in it.
    let old = serde_json::json!({ "ana": ["review:a"] }).to_string();
    let mut run = LastRun::new(known_from_json(&old));
    let now = [
        keyed("review:a"),
        keyed("approved:b"),
        keyed("changes:https://github.com/o/r/pull/1:davi:2026-12-01T10:00:00Z"),
        keyed("assigned:5"),
    ];
    assert_eq!(run.news("ana", true, &now), ["approved:b"]);
}

#[test]
fn an_account_without_an_answer_keeps_what_it_had() {
    let mut known = Known::new();
    remember(
        &mut known,
        [
            ("ana", &answered(&["review:a"])),
            ("bo", &answered(&["failed:b"])),
        ],
    );
    // Only Ana answered this time.
    remember(&mut known, [("Ana", &answered(&["approved:c"]))]);
    assert_eq!(known["ana"], ["approved:c".to_owned()].into());
    assert_eq!(known["bo"], ["failed:b".to_owned()].into());
}

#[test]
fn saved_keys_are_capped_and_anything_else_reads_as_none() {
    let long = "x".repeat(MAX_KNOWN_KEY + 1);
    let many: Vec<String> = (0..MAX_KNOWN + 5).map(|i| format!("k{i}")).collect();
    let text = serde_json::json!({ "ana": many, "bo": ["b"] }).to_string();
    let (read, with_260) = known_from_json(&text).unwrap();
    assert_eq!(read["ana"].len(), MAX_KNOWN);
    assert!(read["bo"].is_empty() && !with_260);
    // The most that can be written can be read back.
    let widest: Known = (0..crate::github::MAX_ACCOUNTS)
        .map(|a| {
            let login = format!("{a}{}", "\"".repeat(MAX_KNOWN_LOGIN - 2));
            let keys = (0..MAX_KNOWN / crate::github::MAX_ACCOUNTS)
                .map(|i| format!("{a}{i:04}{}", "\"".repeat(MAX_KNOWN_KEY - 6)))
                .collect();
            (login, keys)
        })
        .collect();
    assert!(known_to_json(&widest).len() as u64 <= MAX_KNOWN_BYTES);
    let text = serde_json::json!({ "ana": ["ok", long] }).to_string();
    assert_eq!(
        known_from_json(&text).unwrap().0["ana"],
        ["ok".to_owned()].into()
    );
    for bad in ["", "[]", "{\"a\": [1]}", "null", "{\"a\": [\"b\"]"] {
        assert_eq!(known_from_json(bad), None, "{bad}");
    }
}

#[test]
fn marks_become_notices_with_their_words_under_keys_that_hold() {
    let mut s = summary();
    let comment_77 = json!("https://api.github.com/repos/o/loja-web/issues/comments/77");
    let marks = parse_marks(
        &json!([
            notification(
                "1",
                "mention",
                "PullRequest",
                "pulls/88",
                comment_77.clone()
            ),
            notification(
                "3",
                "author",
                "PullRequest",
                "pulls/91",
                json!("https://api.github.com/repos/o/loja-web/pulls/comments/78")
            ),
            notification("5", "assign", "PullRequest", "pulls/93", comment_77),
        ])
        .to_string(),
    );
    s.marks = marks;
    // Words not read yet: the mention shows, naming nobody; a comment
    // waits to know whose it is; an assignment has none to wait for.
    let kinds = |s: &GithubSummary| notices(s).iter().map(|n| n.kind).collect::<Vec<_>>();
    assert_eq!(kinds(&s), [NoticeKind::Mention, NoticeKind::Assigned]);
    assert_eq!(notices(&s)[0].key, "mention:1");
    let mention = "repos/o/loja-web/issues/comments/77".to_string();
    let on_line = "repos/o/loja-web/pulls/comments/78".to_string();
    let mut words = parse_quote(
        &comment("carla", "Isso quebra no Windows?").to_string(),
        "me",
    )
    .unwrap();
    words.file = Some("src/paths.rs".into());
    words.line = Some(42);
    s.quotes.insert(mention.clone(), None);
    s.quotes.insert(on_line.clone(), Some(words.clone()));
    let all = notices(&s);
    assert_eq!(
        kinds(&s),
        [
            NoticeKind::Mention,
            NoticeKind::Comment,
            NoticeKind::Assigned
        ]
    );
    // Words that could not be read: who and what stay out.
    assert_eq!(
        (all[0].key.as_str(), all[0].by.as_deref()),
        ("mention:1", None)
    );
    assert_eq!(all[0].url, "https://github.com/o/loja-web/pull/88");
    assert_eq!(all[0].detail, "loja-web #88");
    // Nothing to answer without words (#261); an assignment has none.
    assert_eq!((&all[0].reply, &all[2].reply), (&None, &None));
    let c = &all[1];
    assert_eq!(c.key, "comment:3:78");
    assert_eq!(
        (c.by.as_deref(), c.quote.as_deref()),
        (Some("carla"), Some("Isso quebra no Windows?"))
    );
    assert_eq!(
        (c.file.as_deref(), c.line),
        (Some("src/paths.rs"), Some(42))
    );
    assert_eq!(c.url, words.url);
    // A reply from its box goes to that line's conversation (#261).
    assert_eq!(
        c.reply,
        Some(crate::reply::Place::Line {
            repo: "o/loja-web".into(),
            number: 91,
            top: 77
        })
    );
    assert_eq!(
        (all[2].key.as_str(), all[2].detail.as_str()),
        ("assigned:5", "loja-web")
    );
    assert_eq!(all[2].at.as_deref(), Some("2026-12-05T10:00:00Z"));
    // A mention's words once they name the user, under the same key: it
    // never rings twice for them.
    let said = |by: &str, body: &str| parse_quote(&comment(by, body).to_string(), "me");
    s.quotes
        .insert(mention.clone(), said("bruno", "@me, 5 s não é pouco?"));
    let m = &notices(&s)[0];
    assert_eq!(
        (m.key.as_str(), m.by.as_deref()),
        ("mention:1", Some("bruno"))
    );
    assert_eq!(
        m.reply,
        Some(crate::reply::Place::Pull {
            comment: "IC_kwDOA1b2c35Rja3q".into()
        })
    );
    // A reply that names nobody, a bot's, your own: the mention stands, without them.
    let mut app = said("ci", "@me build ok").unwrap();
    app.bot = true;
    for quote in [said("bruno", "depois"), Some(app), said("me", "@me")] {
        s.quotes.insert(mention.clone(), quote);
        let m = &notices(&s)[0];
        assert_eq!((m.key.as_str(), m.by.as_deref()), ("mention:1", None));
    }
    // A team's mention takes words that name a team.
    s.marks[0].team = true;
    s.quotes
        .insert(mention.clone(), said("bruno", "@acme/infra olhem isso"));
    assert_eq!(notices(&s)[0].by.as_deref(), Some("bruno"));
    // Your own words, an app's or Atlantis's on your pull request (even
    // once merged, out of your open ones): no comment to tell.
    let mut own = words.clone();
    own.by = "Me".into();
    let mut app = words.clone();
    app.bot = true;
    let mut atlantis = words.clone();
    atlantis.by = "atlantis-acme".into();
    let mut planned = pull("o/loja-web", 91);
    planned.plan = Some(plan(Stage::Planned, 1, 0));
    for (open, merged) in [(vec![planned.clone()], vec![]), (vec![], vec![planned])] {
        (s.mine, s.merged) = (open, merged);
        for quote in [&own, &app, &atlantis] {
            s.quotes.insert(on_line.clone(), Some(quote.clone()));
            assert!(!kinds(&s).contains(&NoticeKind::Comment));
        }
    }
    // Words that came in a change request: its own notice tells them.
    let mut asked = pull("o/loja-web", 91);
    asked.changes = vec![Change {
        by: "carla".into(),
        at: None,
        review: Some(13),
    }];
    s.mine = vec![asked];
    s.merged = vec![];
    words.review = Some(13);
    s.quotes.insert(on_line.clone(), Some(words.clone()));
    assert!(!kinds(&s).contains(&NoticeKind::Comment));
    // Change requests turned off: the comment tells them instead.
    s.off = vec!["changes_requested".into()];
    assert!(kinds(&s).contains(&NoticeKind::Comment));
    assert!(!kinds(&s).contains(&NoticeKind::ChangesRequested));
    s.off.clear();
    words.review = Some(14);
    s.quotes.insert(on_line, Some(words));
    assert!(kinds(&s).contains(&NoticeKind::Comment));
}

#[test]
fn each_change_asked_on_your_pull_request_is_amber_with_its_words_once_read() {
    let mut s = summary();
    let mut asked = pull("o/loja-web", 94);
    let change = |by: &str, at: &str, review: u64| Change {
        by: by.into(),
        at: Some(at.into()),
        review: Some(review),
    };
    asked.changes = vec![
        change("davi", "2026-12-05T11:00:00Z", 13),
        change("ana", "2026-12-05T10:00:00Z", 12),
    ];
    s.mine = vec![asked.clone(), pull("o/loja-web", 95)];
    let all = notices(&s);
    assert_eq!(all.len(), 2);
    let n = &all[0];
    assert_eq!(n.kind, NoticeKind::ChangesRequested);
    assert_eq!(
        n.key,
        "changes:https://github.com/o/loja-web/pull/94:davi:2026-12-05T11:00:00Z"
    );
    assert_eq!((n.by.as_deref(), n.quote.as_deref()), (Some("davi"), None));
    assert_eq!(
        (n.detail.as_str(), n.url.as_str()),
        ("loja-web #94", asked.url.as_str())
    );
    let path = review_path(&asked, &asked.changes[0]).unwrap();
    assert_eq!(path, "repos/o/loja-web/pulls/94/reviews/13");
    let mut words = parse_quote(
        &comment("davi", "O menu fecha sozinho no celular.").to_string(),
        "me",
    )
    .unwrap();
    words.url = "https://github.com/o/loja-web/pull/94#pullrequestreview-13".into();
    s.quotes.insert(path, Some(words.clone()));
    let n = &notices(&s)[0];
    assert_eq!(n.quote.as_deref(), Some("O menu fecha sozinho no celular."));
    assert_eq!(n.url, words.url);
    // Davi's withdrawn: Ana's stands as it was, never told again.
    s.mine[0].changes.remove(0);
    assert_eq!(notices(&s)[0].key, all[1].key);
    // A repository name that could not be a path: no words asked.
    asked.repo = "o/../x".into();
    assert_eq!(review_path(&asked, &asked.changes[0]), None);
}

#[test]
fn a_pull_request_you_approved_is_news_for_an_hour_after_its_merge() {
    let hour = 60 * 60 * 1000;
    let mut s = summary();
    s.fetched_at_ms = 1_796_472_000_000; // 2026-12-05T12:00:00Z
    let merged = |number: u64, at: &str, plan: Option<Plan>| {
        let mut p = pull("o/infra-aws", number);
        p.merged_at = Some(at.into());
        p.merged_by = Some("ana".into());
        p.you_approved = true;
        p.plan = plan;
        p
    };
    let at = "2026-12-05T11:30:00Z";
    let mut applied = plan(Stage::Applied, 2, 0);
    applied.at = "2026-12-05T11:40:00Z".into();
    let mut no_changes = plan(Stage::Planned, 0, 0);
    no_changes.at = "2026-12-05T11:40:00Z".into();
    let mut yours = merged(420, at, Some(applied.clone()));
    yours.merged_by = Some("Me".into());
    let mut yours_unapplied = merged(421, at, Some(plan(Stage::Planned, 1, 0)));
    yours_unapplied.merged_by = Some("me".into());
    s.approved_merged = vec![
        merged(412, at, Some(applied)),
        merged(413, at, Some(plan(Stage::Planned, 2, 0))),
        merged(414, at, Some(plan(Stage::ApplyFailed, 2, 0))),
        merged(415, at, Some(no_changes)),
        merged(416, at, None),
        merged(417, "2026-12-05T10:59:59Z", None),
        // Failed, locked or still planning: nothing was applied.
        merged(418, at, Some(plan(Stage::PlanFailed, 0, 0))),
        merged(419, at, Some(plan(Stage::Locked, 1, 0))),
        merged(422, at, Some(plan(Stage::Planning, 0, 0))),
        merged(423, at, Some(plan(Stage::Applying, 1, 0))),
        // Merged by you: only when its plan was never applied.
        yours,
        yours_unapplied,
    ];
    let all = notices(&s);
    let told: Vec<(u64, NoticeKind)> = all.iter().map(|n| (n.number, n.kind)).collect();
    assert_eq!(
        told,
        [
            (412, NoticeKind::Merged),
            (413, NoticeKind::MergedUnapplied),
            (414, NoticeKind::MergedUnapplied),
            (415, NoticeKind::Merged),
            (416, NoticeKind::Merged),
            (418, NoticeKind::MergedUnapplied),
            (419, NoticeKind::MergedUnapplied),
            (422, NoticeKind::MergedUnapplied),
            (423, NoticeKind::Merged),
            (421, NoticeKind::MergedUnapplied),
        ]
    );
    let n = &all[0];
    assert_eq!(n.key, "merged:https://github.com/o/infra-aws/pull/412");
    assert_eq!(
        (n.detail.as_str(), n.by.as_deref()),
        ("infra-aws", Some("ana"))
    );
    assert_eq!(n.at.as_deref(), Some("2026-12-05T11:30:00Z"));
    assert_eq!(n.plan.as_ref().map(|p| p.stage), Some(Stage::Applied));
    s.fetched_at_ms += hour;
    assert!(notices(&s).is_empty());
}

#[test]
fn notices_turned_off_are_left_out_and_the_rest_stay() {
    let mut s = summary();
    let mut asked = pull("o/r", 1);
    asked.changes = vec![Change {
        by: "davi".into(),
        at: None,
        review: None,
    }];
    asked.checks = Checks::Failing;
    s.mine = vec![asked];
    let off: Vec<String> = vec!["changes_requested".into(), "nonsense".into()];
    let kinds = |notices: &[Notice]| notices.iter().map(|n| n.kind).collect::<Vec<_>>();
    let mut all = notices(&s);
    keep_switched_on(&mut all, &off);
    assert_eq!(kinds(&all), [NoticeKind::Failed]);
    // The summary's own switches leave out the same.
    s.off = off;
    assert_eq!(kinds(&notices(&s)), [NoticeKind::Failed]);
}

#[test]
fn the_new_notices_each_have_a_switch_and_the_rest_none() {
    let switches: Vec<&str> = [
        NoticeKind::Mention,
        NoticeKind::Comment,
        NoticeKind::ChangesRequested,
        NoticeKind::Assigned,
        NoticeKind::Merged,
        NoticeKind::MergedUnapplied,
    ]
    .iter()
    .filter_map(|kind| kind.switch())
    .collect();
    assert_eq!(
        switches,
        [
            "mention",
            "comment",
            "changes_requested",
            "assigned",
            "merged",
            "merged"
        ]
    );
    assert!(switches.iter().all(|name| is_notice_switch(name)));
    assert_eq!(NoticeKind::Review.switch(), None);
    assert!(!is_notice_switch("review") && !is_notice_switch(""));
}

#[test]
fn a_pull_request_of_yours_is_news_for_an_hour_after_it_was_opened() {
    let now = 1_795_000_000_000;
    let mut s = summary();
    s.fetched_at_ms = now;
    let mut new = pull("acme/infra", 275);
    new.created_at = Some(iso_utc(now - 10 * 60 * 1000));
    let mut old = pull("acme/infra", 270);
    old.created_at = Some(iso_utc(now - 2 * 3600 * 1000));
    let unknown = pull("acme/infra", 271);
    s.mine = vec![new, old, unknown];
    let opened: Vec<_> = notices(&s)
        .into_iter()
        .filter(|n| n.kind == NoticeKind::Opened)
        .collect();
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0].number, 275);
    assert!(opened[0].key.starts_with("opened:"));
    assert_eq!(NoticeKind::Opened.switch(), None);
}
