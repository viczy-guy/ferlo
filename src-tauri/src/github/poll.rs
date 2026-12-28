use super::*;

/// `first`: the island's first answer from this account, which is not
/// news; every word it waits for is read before it (#260).
fn fetch_summary(
    gh: &Path,
    login: &str,
    off: &[String],
    first: bool,
) -> Result<GithubSummary, GhError> {
    let token = check_token(gh, login)?;
    let token = token.as_str();
    let response = graphql_with(gh, token, QUERY, &[])?;
    let mut summary = parse_summary(&response, crate::state::now_ms())
        .filter(|s| s.login.eq_ignore_ascii_case(login))
        .ok_or_else(|| GhError("unexpected response from gh".into()))?;
    // Turned off in Settings (#260): the island never hears of them.
    summary.off = off.to_vec();
    add_notices(gh, token, &mut summary, first);
    Ok(summary)
}

/// What the notices remember between checks (#131).
struct Memory {
    plans: PlanCache,
    /// Each account's failed actions, and what its notifications mark
    /// (#260), kept between reads and when one fails.
    runs: BTreeMap<String, Vec<FailedRun>>,
    /// Where each of them stood when last asked, by its key: one that is
    /// over never comes back because a later question failed.
    runs_now: BTreeMap<String, BTreeMap<String, RunNow>>,
    marks: BTreeMap<String, Vec<Mark>>,
    /// When each account may read its notifications again: GitHub's
    /// `X-Poll-Interval`, which "Refresh now" does not skip either.
    runs_due: BTreeMap<String, u64>,
    /// Each list's last ETag, and the wait GitHub asked for it: asked
    /// "changed?" with it, GitHub answers "not modified" at no cost of its
    /// limit (#260).
    etags: BTreeMap<String, String>,
    waits: BTreeMap<String, u64>,
    /// The words of the comments and reviews behind the notices (#260).
    quotes: QuoteCache,
    /// Which robots wrote on each pull request (#308).
    said: SaidCache,
}

static MEMORY: Mutex<Memory> = Mutex::new(Memory {
    plans: PlanCache::new(),
    runs: BTreeMap::new(),
    runs_now: BTreeMap::new(),
    marks: BTreeMap::new(),
    runs_due: BTreeMap::new(),
    etags: BTreeMap::new(),
    waits: BTreeMap::new(),
    quotes: QuoteCache::new(),
    said: SaidCache::new(),
});

/// The failed actions, marks and plans behind the island's notices (#131,
/// #260), which `people::apply` makes of them (#308). A request that fails
/// costs only its own notices, never the summary.
fn add_notices(gh: &Path, token: &str, summary: &mut GithubSummary, first: bool) {
    let now = crate::state::now_ms();
    let login = summary.login.to_ascii_lowercase();
    // Two lists, each with its ETag: every unread notice, for the failed
    // actions; and those the user takes part in, for the marks (#260),
    // which the rest would push off a busy first page.
    let lists = [(login.clone(), false), (format!("{login}\nmarks"), true)];
    let (due, etags) = {
        let memory = MEMORY.lock().unwrap_or_else(|e| e.into_inner());
        let due = memory.runs_due.get(&login).is_none_or(|&at| now >= at);
        (
            due,
            lists
                .clone()
                .map(|(key, _)| memory.etags.get(&key).cloned()),
        )
    };
    let answers = due.then(|| {
        lists.clone().map(|(_, marks)| {
            let path = notifications_path(now, marks);
            let changed = etags[usize::from(marks)]
                .as_ref()
                .map(|etag| format!("If-None-Match: {etag}"));
            let mut args = vec!["api", "--include", "--hostname", "github.com"];
            if let Some(changed) = &changed {
                args.extend(["-H", changed.as_str()]);
            }
            args.push(&path);
            run_gh_answer(gh, &args, token)
        })
    });
    let mut memory = MEMORY.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(answers) = &answers {
        // A failed read (a 429, say) waits at least as long as a good one.
        let mut wait = POLL_SLOW_SECS;
        for ((key, marks), answer) in lists.iter().zip(answers) {
            let read = match answer {
                Ok(text) => {
                    let answer = read_answer(text).filter(|a| matches!(a.status, 200 | 304));
                    if answer.is_none() {
                        eprintln!("ferlo: notifications not read: unexpected response from gh");
                    }
                    answer
                }
                Err(GhError(err)) => {
                    eprintln!("ferlo: notifications not read: {err}");
                    None
                }
            };
            let Some(answer) = read else {
                continue;
            };
            // Not modified: what was read stands.
            if answer.status == 200 {
                if *marks {
                    memory.marks.insert(login.clone(), parse_marks(answer.body));
                } else {
                    memory
                        .runs
                        .insert(login.clone(), parse_failed_runs(answer.body));
                }
                match &answer.etag {
                    Some(etag) => memory.etags.insert(key.clone(), etag.clone()),
                    None => memory.etags.remove(key),
                };
            }
            let secs = answer.wait_secs(memory.waits.get(key).copied());
            memory.waits.insert(key.clone(), secs);
            wait = wait.max(secs);
        }
        memory
            .runs_due
            .insert(login.clone(), now.saturating_add(wait * 1000));
    }
    // GitHub keeps a failure's notice until it is read: the ones that passed
    // since, or whose branch is gone, are left out.
    let mut runs = memory.runs.get(&login).cloned().unwrap_or_default();
    if answers.is_some() && !runs.is_empty() {
        drop(memory);
        let read = graphql_partly(gh, token, &runs_query(runs.len()), &runs_fields(&runs))
            .ok()
            .and_then(|text| parse_runs_now(&text, &runs));
        memory = MEMORY.lock().unwrap_or_else(|e| e.into_inner());
        match read {
            Some(now) => {
                let known = memory.runs_now.entry(login.clone()).or_default();
                known.retain(|key, _| runs.iter().any(|run| run.key() == *key));
                for (run, now) in runs.iter().zip(now) {
                    // Over is for good: failing again there is another run, with its own notice.
                    let over = known.get(&run.key()) == Some(&RunNow::Over);
                    if now != RunNow::Unknown && !over {
                        known.insert(run.key(), now);
                    }
                }
            }
            None => eprintln!("ferlo: failed actions not checked"),
        }
    }
    if let Some(known) = memory.runs_now.get(&login) {
        runs.retain_mut(|run| match known.get(&run.key()) {
            Some(RunNow::Over) => false,
            Some(RunNow::Failed(page)) => {
                run.page = Some(page.clone());
                true
            }
            _ => true,
        });
    }
    summary.failed_runs = runs;
    summary.marks = memory.marks.get(&login).cloned().unwrap_or_default();
    // The words behind them (#260): a few a check, each once; the marks'
    // first, and all of them for the island's first answer, whose notices
    // are no news: one that waited for its words would ring after it.
    let paths: Vec<String> = summary
        .marks
        .iter()
        .filter_map(|mark| mark.comment.clone())
        .chain(summary.mine.iter().flat_map(|pull| {
            pull.changes
                .iter()
                .filter_map(|change| review_path(pull, change))
        }))
        .collect();
    let limit = if first {
        MAX_MARKS + MAX_QUOTE_FETCH
    } else {
        MAX_QUOTE_FETCH
    };
    let due = memory.quotes.due(&login, &paths, now, limit);
    if !due.is_empty() {
        drop(memory);
        let read: Vec<_> = due
            .iter()
            .map(|path| {
                let args = ["api", "--hostname", "github.com", path.as_str()];
                run_gh(gh, &args, Some(token))
                    .ok()
                    .and_then(|text| parse_quote(&text, &summary.login))
            })
            .collect();
        memory = MEMORY.lock().unwrap_or_else(|e| e.into_inner());
        for (path, quote) in due.iter().zip(read) {
            if quote.is_none() {
                eprintln!("ferlo: words of a GitHub notice not read");
            }
            memory.quotes.record(&login, path, quote, now);
        }
    }
    summary.quotes = memory.quotes.words(&login, &paths);
    // Only pull requests with an Atlantis run past its plan, changed since
    // their comments were read (#161); merged ones once applied, which an
    // apply merges before Ferlo may have read their plan.
    let applied = summary.merged.iter().filter(|p| {
        p.plan
            .as_ref()
            .is_some_and(|plan| plan.stage == Stage::Applied)
    });
    let due = memory.plans.due(
        &login,
        summary
            .mine
            .iter()
            .chain(&summary.review_requests)
            .chain(applied),
    );
    if !due.is_empty() {
        let urls: Vec<String> = due
            .iter()
            .enumerate()
            .map(|(i, entry)| format!("u{i}={}", entry.url))
            .collect();
        let authors: Vec<&str> = due.iter().map(|entry| entry.author.as_str()).collect();
        let read = graphql_with(gh, token, &plan_query(due.len()), &urls)
            .ok()
            .and_then(|text| parse_plans(&text, &authors));
        if read.is_none() {
            eprintln!("ferlo: pull request plans not read");
        }
        for (i, entry) in due.iter().enumerate() {
            let outcome = read.as_ref().map(|details| details[i].clone());
            memory.plans.record(
                &login,
                &entry.url,
                &entry.updated_at,
                &entry.planned_at,
                outcome,
                now,
            );
        }
    }
    // Merged ones too: an apply merges its pull request at once, and its
    // summary keeps the plan it applied (no new read for them).
    for pull in summary
        .mine
        .iter_mut()
        .chain(summary.review_requests.iter_mut())
        .chain(summary.merged.iter_mut())
    {
        if let Some(plan) = pull.plan.take() {
            let detail = memory.plans.detail(&login, &pull.url, &plan.planned_at);
            pull.plan = Some(with_detail(plan, detail));
        }
    }
    // The robots that wrote on the open ones (#308): those changed since they
    // were read, a few a check.
    let open = summary.mine.iter().chain(&summary.review_requests);
    let due = memory.said.due(&login, open, now);
    if !due.is_empty() {
        let urls: Vec<String> = due
            .iter()
            .enumerate()
            .map(|(i, (url, _))| format!("u{i}={url}"))
            .collect();
        // The other accounts' checks do not wait for this one.
        drop(memory);
        let read = graphql_with(gh, token, &said_query(due.len()), &urls)
            .ok()
            .and_then(|text| parse_said(&text, due.len()));
        if read.is_none() {
            eprintln!("ferlo: robots' comments not read");
        }
        memory = MEMORY.lock().unwrap_or_else(|e| e.into_inner());
        for (i, (url, updated_at)) in due.iter().enumerate() {
            let said = read.as_ref().and_then(|read| read[i].clone());
            memory.said.record(&login, url, updated_at, said, now);
        }
    }
    for pull in summary
        .mine
        .iter_mut()
        .chain(summary.review_requests.iter_mut())
    {
        let atlantis = pull.plan.as_ref().map(|plan| plan.author.as_str());
        let robots = std::mem::take(&mut pull.robots);
        pull.robots = belt(robots, memory.said.said(&login, &pull.url), atlantis);
    }
}

/// `answered`: the accounts the island has an answer from already.
fn fetch_account(
    gh: &Path,
    account: GhAccount,
    hidden: &[String],
    off: &[String],
    answered: &[String],
) -> AccountStatus {
    let shown = account_is_shown(hidden, &account.login);
    let (state, message, summary) = if !shown {
        ("hidden", None, None)
    } else if !account.valid {
        ("signed_out", Some("sign in again".into()), None)
    } else if let Some(message) = resting(&account.login) {
        // Failed less than a minute ago: it keeps its last answer meanwhile.
        ("error", Some(message), None)
    } else {
        let first = !answered
            .iter()
            .any(|login| login.eq_ignore_ascii_case(&account.login));
        let generation = auth().generation;
        match fetch_summary(gh, &account.login, off, first) {
            Ok(summary) => ("ok", None, Some(summary)),
            Err(GhError(message)) => {
                account_failed(&account.login, &message, generation);
                ("error", Some(message), None)
            }
        }
    };
    AccountStatus {
        login: account.login,
        active: account.active,
        shown,
        state,
        message,
        summary,
        new_since_last_run: Vec::new(),
    }
}

enum PollResult {
    Missing(Option<&'static str>),
    Accounts(Vec<AccountStatus>),
}

fn poll(
    hidden: &[String],
    off: &[String],
    answered: &[String],
    current: impl Fn() -> bool,
) -> Result<PollResult, GhError> {
    let Some(gh) = find_gh() else {
        return Ok(PollResult::Missing(installer().map(|(name, _)| name)));
    };
    let text = auth_status(&gh)?;
    let accounts =
        parse_accounts(&text).ok_or_else(|| GhError("unexpected response from gh".into()))?;
    let mut results = Vec::with_capacity(accounts.len());
    for account in accounts {
        if !current() {
            break;
        }
        results.push(fetch_account(&gh, account, hidden, off, answered));
    }
    Ok(PollResult::Accounts(results))
}

/// Where the notice keys of the last check are kept between launches (#157).
const KNOWN_FILE: &str = "github-notices.json";

/// The notice keys the last run saw, and whether it knew #260's kinds;
/// `None` without a readable file.
fn load_known() -> Option<(Known, bool)> {
    let path = crate::hooks::data_dir().ok()?.join(KNOWN_FILE);
    match crate::files::read_bounded(&path, MAX_KNOWN_BYTES) {
        Ok(Some(text)) => known_from_json(&text),
        _ => None,
    }
}

fn save_known(keys: &Known) -> Result<(), String> {
    crate::files::write_private(
        &crate::hooks::data_dir()?.join(KNOWN_FILE),
        known_to_json(keys).as_bytes(),
    )
    .map_err(|e| e.to_string())
}

pub async fn poller(app: AppHandle) {
    let state = app.state::<GithubState>();
    // What the last run saw: the first answers after launch name what came
    // while Ferlo was closed (#157). Not once the user changed anything
    // (turning GitHub on, showing an account), which is no coming back.
    let launch_revision = state.lock().revision;
    let loaded = if state.enabled() { load_known() } else { None };
    let mut saved = loaded
        .as_ref()
        .map(|(known, _)| known.clone())
        .unwrap_or_default();
    let mut last_run = LastRun::new(loaded);
    loop {
        let request = {
            let inner = state.lock();
            // No "checking" here: turning on and launching already show it, and
            // every 5 s the dot and the account count would blink.
            if inner.status.enabled && inner.running.is_none() {
                Some((
                    inner.revision,
                    inner.prefs.github_hidden.clone(),
                    inner.prefs.github_notices_off.clone(),
                    inner
                        .status
                        .accounts
                        .iter()
                        .filter(|a| {
                            a.summary.is_some()
                                && !inner
                                    .read_all_words
                                    .iter()
                                    .any(|login| login.eq_ignore_ascii_case(&a.login))
                        })
                        .map(|a| a.login.clone())
                        .collect::<Vec<_>>(),
                ))
            } else {
                None
            }
        };
        let Some((revision, hidden, off, answered)) = request else {
            state.wake.notified().await;
            continue;
        };
        let handle = app.clone();
        let asked_ms = crate::state::now_ms();
        let result = tauri::async_runtime::spawn_blocking(move || {
            poll(&hidden, &off, &answered, || {
                handle.state::<GithubState>().lock().revision == revision
            })
        })
        .await
        .unwrap_or_else(|_| Err(GhError("gh worker failed".into())));
        let mut seen_now = None;
        let applied = {
            let mut inner = state.lock();
            if inner.revision == revision {
                if let Ok(PollResult::Accounts(accounts)) = &result {
                    inner.read_all_words.retain(|login| {
                        !accounts
                            .iter()
                            .any(|a| a.state == "ok" && a.login.eq_ignore_ascii_case(login))
                    });
                }
                let status = &mut inner.status;
                status.installer = None;
                match result {
                    Ok(PollResult::Accounts(mut accounts)) => {
                        status.message = None;
                        for account in accounts
                            .iter_mut()
                            .filter(|a| a.shown && a.summary.is_none())
                        {
                            account.summary = status
                                .accounts
                                .iter_mut()
                                .find(|old| old.login.eq_ignore_ascii_case(&account.login))
                                .and_then(|old| old.summary.take());
                        }
                        for account in &mut accounts {
                            if let Some(summary) = &mut account.summary {
                                people::apply(summary, &status.people);
                            }
                        }
                        if revision != launch_revision {
                            last_run.forget();
                        }
                        for account in &mut accounts {
                            if let Some(summary) = &account.summary {
                                account.new_since_last_run = last_run.news(
                                    &account.login,
                                    account.state == "ok",
                                    &summary.notices,
                                );
                            }
                        }
                        if accounts.iter().any(|a| a.state == "ok") {
                            state.answered_ms.store(asked_ms, Ordering::Relaxed);
                        }
                        status.state = overall_state(accounts.iter().map(|a| a.state));
                        status.accounts = accounts;
                        if status.state == "error" {
                            status.message = Some("GitHub requests failed".into());
                        }
                        let mut known = saved.clone();
                        remember(
                            &mut known,
                            status
                                .accounts
                                .iter()
                                .filter(|a| a.shown)
                                .filter_map(|a| Some((a.login.as_str(), a.summary.as_ref()?))),
                        );
                        seen_now = Some(known);
                    }
                    Ok(PollResult::Missing(installer)) => {
                        status.state = "no_gh";
                        status.message = Some("GitHub CLI (gh) not found".into());
                        status.accounts.clear();
                        status.installer = installer;
                    }
                    Err(GhError(message)) => {
                        status.state = "error";
                        status.message = Some(message);
                    }
                }
                inner.emit(&app);
                true
            } else {
                false
            }
        };
        if !applied {
            state.wake.notified().await;
            continue;
        }
        if let Some(known) = seen_now.filter(|known| *known != saved) {
            let write = known.clone();
            match tauri::async_runtime::spawn_blocking(move || save_known(&write)).await {
                Ok(Ok(())) => saved = known,
                Ok(Err(err)) => {
                    eprintln!("ferlo: GitHub notices not kept for the next launch: {err}")
                }
                Err(_) => eprintln!("ferlo: GitHub notices not kept for the next launch"),
            }
        }
        // The photos of the people and the robots in sight (#90, #308),
        // beside the checks.
        let faces: Vec<Face> = state
            .lock()
            .status
            .accounts
            .iter()
            .filter(|a| a.shown)
            .filter_map(|a| a.summary.as_ref())
            .flat_map(faces)
            .collect();
        crate::photos::fetch_soon(&app, faces);
        crate::analysis::look(&app);
        // Woken every POLL_SECS to look whether anybody is (#157): somebody
        // coming back is seen within 5 s.
        let failing = state.lock().status.state == "error";
        let mut slept = 0;
        loop {
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(POLL_SECS)) => {}
                _ = state.wake.notified() => break,
            }
            slept += POLL_SECS;
            if poll_due(slept, crate::away::away_now(), failing) {
                break;
            }
        }
    }
}
