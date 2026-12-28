//! A request's run: its turn in the queue, its process, what it prints, its
//! end, and the island told along the way.

use super::*;

/// Start what waits, while fewer than [`MAX_RUNNING`] run.
pub(super) fn pump(app: &AppHandle) {
    let jobs = take_turns(&app.state::<RequestsState>());
    start_taken(app, jobs);
}

/// Start the jobs whose turn was taken, then what waits: one that could not
/// start freed its turn, and nothing else would give it to the next (only
/// a run's end does). A loop, so failures in a row never pile up.
pub(super) fn start_taken(app: &AppHandle, mut jobs: Vec<Job>) {
    while !jobs.is_empty() {
        emit_view(app);
        for job in jobs {
            spawn(app, job);
        }
        jobs = take_turns(&app.state::<RequestsState>());
    }
}

/// What waits and may run now, out of the queue. A request is counted as
/// running from this moment, and is said to start: its CLI may take seconds
/// to get ready.
pub(super) fn take_turns(state: &RequestsState) -> Vec<Job> {
    let mut inner = state.lock();
    let mut jobs = Vec::new();
    while !inner.closing && inner.running.len() < MAX_RUNNING {
        let Some(job) = inner.queue.pop_front() else {
            break;
        };
        inner.running.insert(
            job.id.clone(),
            Running {
                pid: None,
                stopped: false,
                writing: Writing::default(),
            },
        );
        if let Some(record) = inner.saved.log.iter_mut().find(|r| r.id == job.id) {
            record.state = RunState::Running;
        }
        jobs.push(job);
    }
    jobs
}

fn spawn(app: &AppHandle, job: Job) {
    let state = app.state::<RequestsState>();
    let (path, stopped) = {
        let inner = state.lock();
        let stopped = inner.closing || inner.running.get(&job.id).is_none_or(|r| r.stopped);
        (inner.found.get(&job.agent).cloned().flatten(), stopped)
    };
    let started = match path {
        // Stopped, or Ferlo quitting, before it started: it never does.
        _ if stopped => Err(String::new()),
        None => Err(MISSING_AGENT.to_owned()),
        // The folder you trusted, still: not another one a link now points at.
        Some(_) if folder_of(&job.folder).as_deref() != Ok(job.folder.as_str()) => {
            Err(FOLDER_CHANGED.to_owned())
        }
        // Begun elsewhere, and at work there again since it was asked: not over it.
        Some(_)
            if job.outside
                && job.resume.as_deref().and_then(|session| {
                    crate::transcripts::may_continue(app, known(job.agent), session, &job.folder)
                }) != Some(true) =>
        {
            Err(CHAT_BUSY.to_owned())
        }
        Some(path) => start_process(&path, &job),
    };
    let mut child = match started {
        Ok(child) => child,
        Err(error) => {
            let mut inner = state.lock();
            let stopped = inner.running.remove(&job.id).is_some_and(|r| r.stopped);
            if let Some(record) = inner.saved.log.iter_mut().find(|r| r.id == job.id) {
                let never_started = error.is_empty();
                if !stopped && !never_started {
                    record.error = Some(error);
                }
                record.finish(now_ms(), stopped || never_started, "");
            }
            persist(&inner.saved);
            drop(inner);
            emit_view(app);
            emit_done(app, &job.id);
            return;
        }
    };
    app.state::<AppState>().open_request(&job.id);
    {
        let mut inner = state.lock();
        let closing = inner.closing;
        let stopped = match inner.running.get_mut(&job.id) {
            Some(running) => {
                running.pid = Some(child.id());
                running.stopped || closing
            }
            None => true,
        };
        if stopped {
            // Stopped while it started: it ends now, and is told as stopped.
            kill_tree(child.id(), true);
        } else if let Some(record) = inner.saved.log.iter_mut().find(|r| r.id == job.id) {
            record.state = RunState::Running;
            if let Some(session) = &job.resume {
                record.session = Some(session.clone());
            }
        }
    }
    emit_view(app);
    let stdin = child.stdin.take();
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let app = app.clone();
    std::thread::spawn(move || {
        if let Some(mut stdin) = stdin {
            let files: Vec<String> = job
                .files
                .iter()
                .map(|(file, _)| file.to_string_lossy().into_owned())
                .collect();
            let note = job.pull.as_ref().map_or("", |_| cortex_core::pull::NOTE);
            let prompt = job.prompt.clone() + &cortex_core::attach::told_paths(&files) + note;
            // Its own thread: a CLI busy printing must not stall this write.
            std::thread::spawn(move || {
                let _ = stdin.write_all(prompt.as_bytes());
            });
        }
        let errors = stderr.map(|pipe| std::thread::spawn(move || tail(pipe)));
        let reader = stdout.map(|pipe| {
            let app = app.clone();
            let job = job.clone();
            std::thread::spawn(move || follow(&app, &job, pipe))
        });
        let _ = child.wait();
        let said = errors
            .and_then(|t| join_within(t, DRAIN))
            .unwrap_or_default();
        if let Some(reader) = reader {
            join_within(reader, DRAIN);
        }
        finish(&app, &job, &said);
    });
}

/// Every output line, through the agent's reader, into the record.
fn follow(app: &AppHandle, job: &Job, pipe: impl Read) {
    let mut reader = BufReader::new(pipe);
    let mut line = Vec::new();
    loop {
        line.clear();
        match (&mut reader)
            .take(MAX_LINE as u64 + 1)
            .read_until(b'\n', &mut line)
        {
            Ok(0) | Err(_) => return,
            // Too long to be an event: the rest of it is skipped unread.
            Ok(_) if line.len() > MAX_LINE => {
                if line.last() != Some(&b'\n') && !skip_line(&mut reader) {
                    return;
                }
            }
            Ok(_) => {
                let text = String::from_utf8_lossy(&line);
                if writes(app, job, text.trim()) {
                    continue;
                }
                let updates = match job.agent {
                    Agent::ClaudeCode => core::read_claude(text.trim()),
                    Agent::Codex => core::read_codex(text.trim()),
                };
                if !updates.is_empty() {
                    on_updates(app, job, &updates);
                }
            }
        }
    }
}

/// A piece of what it writes at this moment: kept for whoever looks
/// ([`requests_writing`]), told to nobody. `true` when the line is only that.
fn writes(app: &AppHandle, job: &Job, line: &str) -> bool {
    let state = app.state::<RequestsState>();
    let mut inner = state.lock();
    let Some(running) = inner.running.get_mut(&job.id) else {
        return false;
    };
    match job.agent {
        Agent::ClaudeCode => running.writing.feed_claude(line),
        Agent::Codex => {
            running.writing.feed_codex(line);
            false
        }
    }
}

/// What request `id` writes at this moment, its conversation open in the
/// island: asked a few times a second while it is, and never told otherwise.
#[tauri::command]
pub fn requests_writing(id: String, state: State<'_, RequestsState>) -> Option<WritingNow> {
    let inner = state.lock();
    let folder = &inner.saved.log.iter().find(|r| r.id == id)?.folder;
    inner.running.get(&id)?.writing.now(folder)
}

/// Consume up to the next line break, keeping nothing. `false` at the end.
pub(crate) fn skip_line(reader: &mut impl BufRead) -> bool {
    loop {
        let (found, used) = match reader.fill_buf() {
            Ok([]) | Err(_) => return false,
            Ok(buf) => match buf.iter().position(|b| *b == b'\n') {
                Some(at) => (true, at + 1),
                None => (false, buf.len()),
            },
        };
        reader.consume(used);
        if found {
            return true;
        }
    }
}

/// The thread's result if it ends within `wait`; else it is left behind.
pub(crate) fn join_within<T>(handle: JoinHandle<T>, wait: Duration) -> Option<T> {
    let started = Instant::now();
    while !handle.is_finished() {
        if started.elapsed() >= wait {
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    handle.join().ok()
}

fn start_process(path: &Path, job: &Job) -> Result<std::process::Child, String> {
    let start = match &job.resume {
        Some(session) => Start::Resume(session),
        None => Start::New(&job.id),
    };
    let mut args = match job.agent {
        Agent::ClaudeCode => {
            let relay = crate::hooks::hook_binary_path()?;
            if !relay.is_file() {
                return Err(MISSING_RELAY.into());
            }
            let settings = cortex_core::hooks::request_settings(
                &relay.to_string_lossy(),
                &job.id,
                job.ultracode,
            )
            .to_string();
            core::claude_args(&job.model, job.mode, &job.effort, start, &settings)
        }
        Agent::Codex => {
            // Listed where it will run: a server the folder's own settings
            // add must be turned off too.
            let mcp = run_quiet(
                path,
                &["mcp", "list", "--json"],
                Path::new(&job.folder),
                None,
                Duration::from_secs(10),
            )
            .and_then(|list| core::codex_mcp_servers(&list))
            .ok_or(CODEX_MCP)?;
            core::codex_args(&job.model, job.mode, &job.effort, &job.folder, start, &mcp)
        }
    };
    match job.agent {
        // It may read what you attached, in Ferlo's folder, without a card for it.
        Agent::ClaudeCode => {
            for dir in job.files.iter().filter_map(|(file, _)| file.parent()) {
                args.extend(["--add-dir".into(), dir.to_string_lossy().into_owned()]);
            }
        }
        Agent::Codex => {
            let pictures: Vec<String> = job
                .files
                .iter()
                .filter(|(_, picture)| *picture)
                .map(|(file, _)| file.to_string_lossy().into_owned())
                .collect();
            cortex_core::attach::codex_pictures(&mut args, &pictures);
        }
    }
    let mut command = Command::new(path);
    command
        .args(args)
        .current_dir(&job.folder)
        .env(core::ENV_VAR, &job.id)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command.env("PATH", agent_path());
    // Claude Code asks you on a card (its hooks); Codex has nobody to ask.
    if job.agent == Agent::Codex && !job.pushes {
        let remotes = crate::project::Git::of(Path::new(&job.folder))
            .and_then(|git| git.ask(&["config", "--get-regexp", r"^remote\..*\.(push)?url$"]))
            .map(|out| String::from_utf8_lossy(&out).into_owned())
            .unwrap_or_default();
        command.env(
            cortex_core::pull::NO_PUSH,
            cortex_core::pull::no_push(&remotes),
        );
    }
    // Dev aid: the agent's own home (its sign-in) while Ferlo runs from a
    // throwaway one.
    #[cfg(debug_assertions)]
    if let Some(home) = std::env::var_os("CORTEX_DEV_AGENT_HOME") {
        command.env("HOME", home);
    }
    #[cfg(unix)]
    {
        // Its own process group: Stop ends the agent and what it started.
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    crate::github::no_console(&mut command);
    command.spawn().map_err(|e| e.to_string())
}

/// What one line of output said: into the record, and for Codex onto the
/// island as session events. A request already over takes nothing more.
fn on_updates(app: &AppHandle, job: &Job, updates: &[Update]) {
    let state = app.state::<RequestsState>();
    let (emit, island) = {
        let mut inner = state.lock();
        let Some(record) = inner.saved.log.iter_mut().find(|r| r.id == job.id) else {
            return;
        };
        if record.state.is_over() {
            return;
        }
        let mut events = Vec::new();
        for update in updates {
            record.apply(update);
            if job.agent == Agent::Codex {
                events.extend(core::codex_events(
                    &job.id,
                    &job.folder,
                    &job.prompt,
                    record.session.as_deref(),
                    update,
                ));
            }
        }
        // Under the same lock as the record: a late line never brings a
        // session back after its request ended. AppState never waits on this
        // lock, so the order is safe.
        let board = app.state::<AppState>();
        for event in &events {
            board.apply_event(event);
        }
        // Its steps and its answer so far are drawn by nobody while it works:
        // the whole view, four times a second, was the island's to read for nothing (23/12).
        let telling = updates.iter().any(|u| {
            matches!(
                u,
                Update::Result { .. } | Update::Error(_) | Update::Session(_)
            )
        });
        (telling, !events.is_empty())
    };
    if island {
        crate::server::emit_state(app);
    }
    if emit {
        emit_view(app);
    }
}

fn finish(app: &AppHandle, job: &Job, said: &str) {
    let state = app.state::<RequestsState>();
    let (session, review, ended) = {
        let mut inner = state.lock();
        let stopped = inner.running.remove(&job.id).is_some_and(|r| r.stopped);
        let closing = inner.closing;
        let (session, review) = match inner.saved.log.iter_mut().find(|r| r.id == job.id) {
            Some(record) => {
                record.finish(now_ms(), stopped, said);
                let review = !closing && record.wants_review();
                if review {
                    record.review = Some(Review {
                        state: ReviewState::Running,
                        points: Vec::new(),
                        error: None,
                        dismissed: false,
                    });
                }
                let review = review.then(|| record.clone());
                (record.session.clone(), review)
            }
            None => (None, None),
        };
        // Kept in memory for "Review now" (20/12), only its conversation's latest: never in the log.
        let chat = inner
            .saved
            .log
            .iter()
            .find(|r| r.id == job.id)
            .map(|r| r.chat_id().to_owned());
        for other in &mut inner.saved.log {
            if other.id != job.id && Some(other.chat_id()) == chat.as_deref() {
                other.changes = String::new();
            }
        }
        persist(&inner.saved);
        let ended = inner.saved.log.iter().find(|r| r.id == job.id).cloned();
        (session, review, ended)
    };
    if let Some(record) = review {
        start_review(app, record);
    }
    let board = app.state::<AppState>();
    board.close_request(&job.id);
    if let Some(event) = session.and_then(|s| core::session_end(job.agent, &s)) {
        board.apply_event(&event);
        crate::server::emit_state(app);
    }
    // Before anybody hears it is over: a message waiting for that goes after the pull request.
    if let (Some(typed), Some(record)) = (&job.pull, ended) {
        let said = state.chat_said(&record);
        crate::pull::asked(app, &record, typed, said);
    }
    emit_view(app);
    emit_done(app, &job.id);
    pump(app);
}

pub(super) fn emit_done(app: &AppHandle, id: &str) {
    let record = app
        .state::<RequestsState>()
        .lock()
        .saved
        .log
        .iter()
        .find(|r| r.id == id)
        .cloned();
    if let Some(record) = record {
        let _ = app.emit(DONE_EVENT, record);
    }
}

/// The last [`STDERR_KEEP`] bytes a CLI wrote on its error output.
pub(crate) fn tail(mut pipe: impl Read) -> String {
    let mut kept: VecDeque<u8> = VecDeque::new();
    let mut chunk = [0u8; 4096];
    while let Ok(read) = pipe.read(&mut chunk) {
        if read == 0 {
            break;
        }
        kept.extend(&chunk[..read]);
        let over = kept.len().saturating_sub(STDERR_KEEP);
        kept.drain(..over);
    }
    String::from_utf8_lossy(kept.make_contiguous()).into_owned()
}
