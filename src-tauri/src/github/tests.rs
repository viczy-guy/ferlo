use super::*;
#[test]
fn error_details_are_bounded_single_lines() {
    assert_eq!(detail("\n\nfailed\nsecret"), "failed");
    assert_eq!(detail(&"é".repeat(300)).chars().count(), 200);
    assert!(!detail("a\tb").contains('\t'));
}
#[test]
fn a_failed_account_rests_alone_until_everything_is_forgotten() {
    let before = auth().generation;
    account_failed("Ana", "boom", before);
    assert_eq!(resting("ana").as_deref(), Some("boom"));
    assert_eq!(resting("bo"), None);
    // What a `gh` started before the failure brings back is not kept.
    assert!(auth().generation > before);
    forget_auth();
    assert_eq!(resting("ana"), None);
    // A check that began before "Refresh now" fails after it: no rest.
    account_failed("Ana", "old token", before);
    assert_eq!(resting("ana"), None);
}
#[test]
fn pipe_reads_are_bounded_even_if_input_is_larger() {
    assert_eq!(read_pipe(&b"abcdef"[..], 3).unwrap(), b"abcd");
}
#[test]
fn sign_in_reads_the_first_device_code_and_caps_stderr() {
    let (tx, rx) = mpsc::sync_channel(1);
    let stderr = b"\n! First copy your one-time code: ABCD-1234\nEFGH-5678\n";
    let output = task_output(&stderr[..], Some(tx)).unwrap().unwrap();
    assert_eq!(rx.try_recv().unwrap(), "ABCD-1234");
    assert_eq!(output.1, "! First copy your one-time code: ABCD-1234");

    let (tx, rx) = mpsc::sync_channel(1);
    let stderr = format!("{}\nABCD-1234", "x".repeat(MAX_DIAGNOSTICS as usize));
    task_output(stderr.as_bytes(), Some(tx)).unwrap();
    assert!(rx.try_recv().is_err());
}

#[test]
fn installer_diagnostics_keep_the_last_nonempty_line() {
    let output = task_output(&b"progress\nfailed\n  \n"[..], None)
        .unwrap()
        .unwrap();
    assert_eq!(output.1, "failed");
}

#[test]
fn a_review_goes_only_as_an_account_read_now_that_it_asks() {
    let asked = crate::review::asked();
    let summary = GithubSummary {
        login: "voce".into(),
        mine: vec![],
        mine_total: 0,
        review_requests: vec![asked.clone()],
        review_requests_total: 1,
        fetched_at_ms: 0,
        merged: vec![],
        approved_merged: vec![],
        marks: vec![],
        quotes: std::collections::BTreeMap::new(),
        failed_runs: vec![],
        notices: vec![],
        atlantis: vec![],
        ..GithubSummary::default()
    };
    let account = |login: &str, state: &'static str| AccountStatus {
        login: login.into(),
        active: true,
        shown: state != "hidden",
        state,
        message: None,
        summary: Some(summary.clone()),
        new_since_last_run: vec![],
    };
    let s = GithubState::new(
        Prefs {
            github: true,
            ..Prefs::default()
        },
        People::default(),
    );
    s.lock().status.enabled = true;
    s.lock().status.accounts = vec![account("Voce", "ok"), account("outra", "hidden")];
    let id = asked.node_id.as_str();
    assert_eq!(s.asking("voce", &asked.url, id), Some(asked.clone()));
    // Another pull request, another account, one hidden or resting, or GitHub off.
    assert_eq!(
        s.asking("voce", "https://github.com/acme/infra-live/pull/9", id),
        None
    );
    // Another pull request now at its address than the one the box showed.
    assert_eq!(s.asking("voce", &asked.url, "PR_kwDOOther"), None);
    assert_eq!(s.asking("ninguem", &asked.url, id), None);
    assert_eq!(s.asking("outra", &asked.url, id), None);
    s.lock().status.accounts[0].state = "resting";
    assert_eq!(s.asking("voce", &asked.url, id), None);
    s.lock().status.accounts[0].state = "ok";
    s.lock().status.enabled = false;
    assert_eq!(s.asking("voce", &asked.url, id), None);
}

#[test]
fn what_a_repositorys_list_alone_showed_is_read_and_nothing_writes_to_it() {
    let login = "so-lista";
    let pull = ferlo_core::github::PullRequest {
        repo: "loja/site".into(),
        ..crate::review::asked()
    };
    let s = GithubState::new(Prefs::default(), People::default());
    s.lock().status.enabled = true;
    s.lock().status.accounts = vec![AccountStatus {
        login: login.into(),
        active: true,
        shown: true,
        state: "ok",
        message: None,
        summary: Some(GithubSummary::default()),
        new_since_last_run: vec![],
    }];
    let id = pull.node_id.as_str();
    assert!(crate::review::readable(&s, login, &pull.url, id).is_none());
    let repo = ferlo_core::repos::Repo {
        name: pull.repo.clone(),
        id: "R_1".into(),
        about: None,
        private: true,
        archived: false,
        language: None,
        pushed_at: None,
    };
    crate::repos::keep(login, &[repo], true);
    crate::repos::keep_pulls(login, [&pull].into_iter());
    assert!(crate::review::readable(&s, login, &pull.url, id).is_some());
    assert!(crate::runs::shows(&s, login, &pull.repo));
    // The gates of a comment, a merge, a review and a job run again.
    assert!(crate::review::in_sight(&s, login, &pull.url, id).is_none());
    assert!(s.asking(login, &pull.url, id).is_none() && s.yours(login, &pull.url, id).is_none());
    assert!(!crate::runs::told(&s, login, &pull.repo));
    // Another account, or this one no longer read: nothing.
    assert!(crate::review::readable(&s, "voce", &pull.url, id).is_none());
    s.lock().status.accounts[0].state = "hidden";
    assert!(crate::review::readable(&s, login, &pull.url, id).is_none());
    assert!(!crate::runs::shows(&s, login, &pull.repo));
}

#[test]
fn a_reply_goes_only_beside_a_comment_an_account_read_now_showed() {
    use ferlo_core::notices::{notices, parse_marks, parse_quote};
    use ferlo_core::reply::Place;
    let mut summary = GithubSummary {
        login: "voce".into(),
        mine: vec![],
        mine_total: 0,
        review_requests: vec![],
        review_requests_total: 0,
        fetched_at_ms: 0,
        merged: vec![],
        approved_merged: vec![],
        marks: vec![],
        quotes: std::collections::BTreeMap::new(),
        failed_runs: vec![],
        notices: vec![],
        atlantis: vec![],
        ..GithubSummary::default()
    };
    summary.marks = parse_marks(
            &serde_json::json!([{
                "id": "3", "unread": true, "reason": "author", "updated_at": "2026-12-05T10:00:00Z",
                "repository": {"full_name": "o/r"},
                "subject": {"title": "Fila", "type": "PullRequest", "url": "https://api.github.com/repos/o/r/pulls/91", "latest_comment_url": "https://api.github.com/repos/o/r/pulls/comments/78"},
            }])
            .to_string(),
        );
    let url = "https://github.com/o/r/pull/91#discussion_r78";
    summary.quotes.insert(
            "repos/o/r/pulls/comments/78".into(),
            parse_quote(
                &serde_json::json!({"id": 78, "user": {"login": "carla", "type": "User"}, "body": "Quebra?", "html_url": url})
                    .to_string(),
                "voce",
            ),
        );
    summary.notices = notices(&summary);
    let account = |login: &str, state: &'static str| AccountStatus {
        login: login.into(),
        active: true,
        shown: state != "hidden",
        state,
        message: None,
        summary: Some(summary.clone()),
        new_since_last_run: vec![],
    };
    let s = GithubState::new(
        Prefs {
            github: true,
            ..Prefs::default()
        },
        People::default(),
    );
    s.lock().status.enabled = true;
    s.lock().status.accounts = vec![account("Voce", "ok"), account("outra", "hidden")];
    let key = "comment:3:78";
    let line = Place::Line {
        repo: "o/r".into(),
        number: 91,
        top: 78,
    };
    assert_eq!(s.reply_place("voce", key, url), Some(line));
    // Another comment than the box showed, another account, one hidden or resting, or GitHub off.
    assert_eq!(
        s.reply_place("voce", key, "https://github.com/o/r/pull/91#discussion_r79"),
        None
    );
    assert_eq!(s.reply_place("voce", "comment:3:79", url), None);
    assert_eq!(s.reply_place("ninguem", key, url), None);
    assert_eq!(s.reply_place("outra", key, url), None);
    s.lock().status.accounts[0].state = "resting";
    assert_eq!(s.reply_place("voce", key, url), None);
    s.lock().status.accounts[0].state = "ok";
    s.lock().status.enabled = false;
    assert_eq!(s.reply_place("voce", key, url), None);
}

#[test]
fn initial_state_has_no_accounts() {
    let s = GithubState::new(Prefs::default(), People::default());
    let s = s.inner.lock().unwrap();
    assert!(!s.status.enabled);
    assert_eq!(s.status.state, "off");
    assert!(s.status.accounts.is_empty());
}
