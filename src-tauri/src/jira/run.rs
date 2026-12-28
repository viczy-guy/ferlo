use super::*;

/// The talk line's question goes on conversation `on` (its first
/// question's id) only while that is the one on screen; else that one is
/// put away and a new one starts (0: always a new one). Checked here, under
/// the lock: the user may have switched conversations in the JiraBot.
pub(super) fn only_on(inner: &mut Inner, on: u64) {
    if inner.items.first().map(|item| item.id) != Some(on) {
        inner.put_away();
    }
}

pub(super) fn ask(
    app: &AppHandle,
    text: &str,
    model: &str,
    today: &str,
    instead_of: Option<u64>,
    on: Option<u64>,
    files: Vec<Attached>,
) -> Result<Asked, String> {
    let text = core::clean_ask(text).ok_or(INVALID)?;
    let day = today.len() == 10 && today.bytes().all(|b| b.is_ascii_digit() || b == b'-');
    if !day || !valid_model(model) {
        return Err(INVALID.into());
    }
    let model = if model.is_empty() { MODEL } else { model };
    let claude = requests::claude_path(app).ok_or(requests::MISSING_AGENT)?;
    let prefs = crate::prefs::load();
    let portuguese = crate::language::current(&prefs) == "pt";
    let state = app.state::<JiraState>();
    let (input, lines) = channel::<String>();
    // Read before the lock is held: 20 MB take a while. Only of the
    // conversation it goes on.
    let of = |inner: &Inner| {
        let first = inner.items.first().map(|item| item.id);
        first.filter(|first| on.is_none_or(|on| on == *first))
    };
    let (before, earlier) = {
        let inner = state.lock();
        let before = of(&inner);
        let kept = instead_of.map_or(inner.items.len(), |id| core::kept(&inner.items, id));
        let items = &inner.items[..if before.is_some() { kept } else { 0 }];
        let earlier: Vec<Attached> = items.iter().flat_map(|i| i.files.clone()).collect();
        (before, earlier)
    };
    let loaded = crate::attach::load(&files, earlier.iter())?;
    let first = input.clone();
    let (id, kept, conv, warm, message) = {
        let mut inner = state.lock();
        if inner.live.is_some() {
            return Err(BUSY.into());
        }
        // Another conversation opened meanwhile: those files are not its own.
        if of(&inner) != before {
            return Err(BUSY.into());
        }
        if let Some(on) = on {
            only_on(&mut inner, on);
        }
        inner.last += 1;
        let kept = instead_of.map_or(inner.items.len(), |id| core::kept(&inner.items, id));
        let message = core::first_message(&text, &inner.items[..kept], today, &inner.clouds);
        let id = inner.last;
        let mut item = Item::new(id, text);
        item.files = files;
        let run = Run::new(item)
            .knowing(&inner.sites_with(&prefs.jira_favs))
            .found_before(&inner.clouds);
        inner.live = Some(Live {
            run,
            input,
            at: (State::Reading, Instant::now()),
        });
        let conv = inner.items[..kept].first().map_or(id, |item| item.id);
        (id, kept, conv, inner.warm.take(), message)
    };
    let nonce = format!("{:032x}", requests::random_u128());
    let _ = first.send(ferlo_core::attach::into_line(message, &loaded, &nonce));
    drop(first);
    // Started ahead with another model or language, or gone: a new one.
    let warm = warm.and_then(|mut warm| {
        if warm.fits(model, portuguese) {
            return Some(warm);
        }
        cool(app, warm);
        None
    });
    let started = spawn(app, id, &claude, model, portuguese, lines, warm, || {
        // Only now: one that could not start leaves the conversation as it was.
        state.lock().items.truncate(kept);
        emit(app);
    });
    if started.is_err() {
        let mut inner = state.lock();
        if inner.live(id).is_some() {
            inner.live = None;
        }
    }
    started.map(|()| Asked { id, conv })
}

/// Claude Code for run `id`, what goes to it from `lines`; `started` once it
/// did. `warm`: the one started ahead, used in place of a new one.
#[allow(clippy::too_many_arguments)]
pub(super) fn spawn(
    app: &AppHandle,
    id: u64,
    claude: &Path,
    model: &str,
    portuguese: bool,
    lines: Receiver<String>,
    warm: Option<Warm>,
    started: impl FnOnce(),
) -> Result<(), String> {
    let (mut child, folder, key) = match warm {
        Some(warm) => (warm.child, warm.folder, warm.key),
        None => {
            let key = format!("jira:{id}");
            let (child, folder) = start(app, &key, claude, model, portuguese)?;
            (child, folder, key)
        }
    };
    started();
    if let Some(mut stdin) = child.stdin.take() {
        // Its own thread: a CLI busy printing must not stall this write. It
        // ends, and its input with it, once the run leaves its place.
        std::thread::spawn(move || {
            for line in lines {
                if writeln!(stdin, "{line}")
                    .and_then(|()| stdin.flush())
                    .is_err()
                {
                    break;
                }
            }
        });
    }
    let app = app.clone();
    std::thread::spawn(move || {
        follow(&app, id, &mut child, &folder);
        requests::once_ended(&app, &key);
        let _ = std::fs::remove_dir_all(&folder);
    });
    Ok(())
}

/// Claude Code with the JiraBot's arguments, in an empty folder of its own,
/// known to Ferlo as `key`: ended with it.
fn start(
    app: &AppHandle,
    key: &str,
    claude: &Path,
    model: &str,
    portuguese: bool,
) -> Result<(Child, PathBuf), String> {
    let folder = crate::explain::empty_folder()?;
    let args = core::jira_args(model, portuguese);
    requests::spawn_once(
        app,
        key,
        claude,
        &folder,
        &args,
        &[core::WAIT_FOR_TOOLS, core::WHOLE_ANSWERS],
    )
    .inspect_err(|_| {
        let _ = std::fs::remove_dir_all(&folder);
    })
    .map(|child| (child, folder))
}

/// One started ahead and not used: ended, its folder gone.
fn cool(app: &AppHandle, mut warm: Warm) {
    requests::kill_tree(warm.child.id(), true);
    let _ = warm.child.wait();
    requests::once_ended(app, &warm.key);
    let _ = std::fs::remove_dir_all(&warm.folder);
}

pub(super) fn warm(app: &AppHandle, model: &str) -> Result<(), String> {
    if !valid_model(model) {
        return Err(INVALID.into());
    }
    let model = if model.is_empty() { MODEL } else { model };
    let claude = requests::claude_path(app).ok_or(requests::MISSING_AGENT)?;
    let portuguese = crate::language::current(&crate::prefs::load()) == "pt";
    let state = app.state::<JiraState>();
    let old = {
        let mut inner = state.lock();
        if inner
            .warm
            .as_mut()
            .is_some_and(|w| w.fits(model, portuguese))
        {
            return Ok(());
        }
        inner.warm.take()
    };
    old.into_iter().for_each(|w| cool(app, w));
    let key = format!("jira:warm:{:032x}", requests::random_u128());
    let (child, folder) = start(app, &key, &claude, model, portuguese)?;
    let (timer, wait) = channel::<()>();
    let fresh = Warm {
        child,
        folder,
        key: key.clone(),
        model: model.to_owned(),
        portuguese,
        at: Instant::now(),
        _timer: timer,
    };
    // Two asked at once: the last stays.
    let replaced = state.lock().warm.replace(fresh);
    replaced.into_iter().for_each(|w| cool(app, w));
    let app = app.clone();
    std::thread::spawn(move || {
        if !matches!(wait.recv_timeout(WARM_WAIT), Err(RecvTimeoutError::Timeout)) {
            return;
        }
        let unused = {
            let state = app.state::<JiraState>();
            let mut inner = state.lock();
            let still = inner.warm.as_ref().is_some_and(|w| w.key == key);
            if still {
                inner.warm.take()
            } else {
                None
            }
        };
        unused.into_iter().for_each(|w| cool(&app, w));
    });
    Ok(())
}

/// Until its process is gone: what it prints, and how long it may take.
fn follow(app: &AppHandle, id: u64, child: &mut Child, folder: &Path) {
    // Only this run's own saved answers are read back, never another session's.
    let project = folder
        .canonicalize()
        .ok()
        .and_then(|real| real.to_str().map(core::project_folder));
    let reader = child.stdout.take().map(|pipe| {
        let app = app.clone();
        std::thread::spawn(move || read(&app, id, pipe, project))
    });
    let errors = child
        .stderr
        .take()
        .map(|pipe| std::thread::spawn(move || tail(pipe)));
    let mut left = None;
    while matches!(child.try_wait(), Ok(None)) {
        std::thread::sleep(Duration::from_millis(100));
        let ended = late(app, id);
        match ended {
            None => {}
            // It answered: it ends by itself.
            Some(State::Done) if left.get_or_insert_with(Instant::now).elapsed() < END_WAIT => {}
            Some(_) => {
                requests::kill_tree(child.id(), true);
                let _ = child.wait();
                break;
            }
        }
    }
    if let Some(reader) = reader {
        join_within(reader, END_WAIT);
    }
    let said = errors
        .and_then(|t| join_within(t, END_WAIT))
        .unwrap_or_default();
    let last = said.lines().rev().find(|l| !l.trim().is_empty());
    let why: String = last.unwrap_or_default().trim().chars().take(300).collect();
    change(app, id, |live| live.run.fail(&why));
}

/// How it ended, once it did; past its time, it ends here.
fn late(app: &AppHandle, id: u64) -> Option<State> {
    let state = app.state::<JiraState>();
    let mut inner = state.lock();
    let Some(live) = inner.live(id) else {
        let ended = inner.items.iter().find(|i| i.id == id).map(|i| i.state);
        // Cleared: whatever it was, it is over.
        return Some(ended.unwrap_or(State::Stopped));
    };
    let now = live.run.item.state;
    if live.at.0 != now {
        live.at = (now, Instant::now());
    }
    let wait = match now {
        State::Asking => Duration::from_millis(CARD_WAIT_MS),
        State::Changing => CHANGE_WAIT,
        _ => READ_WAIT,
    };
    if live.at.1.elapsed() < wait {
        return None;
    }
    if now == State::Asking {
        live.run.refuse();
        live.run.item.error = Some(LATE.into());
    } else {
        live.run.fail(core::TIMEOUT);
    }
    let ended = live.run.item.state;
    let alerted = inner.settle();
    drop(inner);
    emit(app);
    emit_docs(app);
    if alerted {
        emit_alerts(app);
    }
    Some(ended)
}

fn read(app: &AppHandle, id: u64, pipe: impl Read, project: Option<String>) {
    let mut reader = BufReader::new(pipe);
    let mut line = Vec::new();
    loop {
        line.clear();
        match (&mut reader).take(MAX_LINE).read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) if line.len() as u64 == MAX_LINE && line.last() != Some(&b'\n') => {
                if !skip_line(&mut reader) {
                    return;
                }
            }
            Ok(_) => {
                let text = String::from_utf8_lossy(&line);
                let whole = project.as_deref().and_then(|project| {
                    core::with_saved(text.trim(), |path| read_saved(path, project))
                });
                let text = whole.as_deref().unwrap_or(text.trim());
                change(app, id, |live| {
                    if let Some(answer) = live.run.read(text) {
                        let _ = live.input.send(answer);
                    }
                });
            }
        }
    }
}

/// The file Claude Code saved a long answer to: only one of its own, in a
/// `tool-results` folder under its `projects`, a plain file, never past
/// `MAX_SAVED`. Any other path the line names is not read.
fn read_saved(path: &str, project: &str) -> Option<String> {
    let root = crate::transcripts::claude_home()?
        .join("projects")
        .canonicalize()
        .ok()?
        .join(project);
    let path = Path::new(path);
    let meta = std::fs::symlink_metadata(path).ok()?;
    if !path.is_absolute() || !meta.file_type().is_file() || meta.len() > core::MAX_SAVED {
        return None;
    }
    let real = path.canonicalize().ok()?;
    // projects/<this run's folder>/<session>/tool-results/<file>
    let results = real.parent()?;
    if results.file_name()? != "tool-results" || results.parent()?.parent()? != root {
        return None;
    }
    let mut text = String::new();
    std::fs::File::open(&real)
        .ok()?
        .take(core::MAX_SAVED)
        .read_to_string(&mut text)
        .ok()?;
    Some(text)
}

/// Something came to the one running, and the island sees it.
pub(super) fn change(app: &AppHandle, id: u64, to: impl FnOnce(&mut Live)) {
    let (panel, alerted) = {
        let state = app.state::<JiraState>();
        let mut inner = state.lock();
        let panel = inner.doc.as_ref().is_some_and(|l| l.run.item.id == id);
        let Some(live) = inner.live(id) else { return };
        to(live);
        (panel, inner.settle())
    };
    if alerted {
        emit_alerts(app);
    } else if panel {
        emit_docs(app);
    }
    if !panel {
        emit(app);
    }
}
