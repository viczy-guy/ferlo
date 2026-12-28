use super::*;

pub(crate) fn open_in_browser(url: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let mut command = Command::new("open");
    #[cfg(target_os = "linux")]
    let mut command = Command::new("xdg-open");
    #[cfg(windows)]
    let mut command = {
        let mut c = Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    };
    command
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    no_console(&mut command);
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
type TaskOutput = Option<(Instant, String)>;

pub(super) fn task_output(
    pipe: impl Read,
    mut codes: Option<mpsc::SyncSender<String>>,
) -> std::io::Result<TaskOutput> {
    let mut pipe = BufReader::new(pipe);
    let sign_in = codes.is_some();
    let mut remaining = MAX_DIAGNOSTICS as usize;
    let mut diagnostic = None;
    let mut line = Vec::new();
    let mut record = |line: &[u8]| {
        let text = String::from_utf8_lossy(line);
        if let Some(code) = codes.as_ref().and_then(|_| device_code(&text)) {
            if let Some(tx) = codes.take() {
                let _ = tx.send(code);
            }
        }
        if !text.trim().is_empty() && (!sign_in || diagnostic.is_none()) {
            diagnostic = Some((Instant::now(), detail(&text)));
        }
    };
    loop {
        let bytes = pipe.fill_buf()?;
        if bytes.is_empty() {
            record(&line);
            break;
        }
        let end = bytes.iter().position(|&b| b == b'\n');
        let len = end.map_or(bytes.len(), |i| i + 1);
        let capacity = MAX_DIAGNOSTICS as usize - line.len();
        let count = len.min(capacity).min(remaining);
        line.extend_from_slice(&bytes[..count]);
        pipe.consume(len);
        if sign_in {
            remaining -= count;
        }
        if (end.is_some() || remaining == 0) && !line.is_empty() {
            record(&line);
            line.clear();
        }
    }
    Ok(diagnostic)
}

pub(super) enum Operation {
    Install,
    SignIn,
}

pub(super) fn run_task(
    app: &AppHandle,
    mut command: Command,
    operation: Operation,
    cancel: &AtomicBool,
) -> Result<bool, String> {
    let (timeout, timeout_message) = match operation {
        Operation::Install => (Duration::from_secs(15 * 60), "installation timed out"),
        Operation::SignIn => (Duration::from_secs(16 * 60), "sign-in timed out"),
    };
    let sign_in = matches!(operation, Operation::SignIn);
    if cancel.load(Ordering::Relaxed) {
        return Ok(false);
    }
    let mut child = command.spawn().map_err(|e| detail(&e.to_string()))?;
    let (code_tx, code_rx) = mpsc::sync_channel(1);
    let (out_tx, out_rx) = mpsc::sync_channel(1);
    let (err_tx, err_rx) = mpsc::sync_channel(1);
    if let Some(stdout) = child.stdout.take() {
        std::thread::spawn(move || {
            let _ = out_tx.send(task_output(stdout, None));
        });
    }
    if let Some(stderr) = child.stderr.take() {
        std::thread::spawn(move || {
            let _ = err_tx.send(task_output(stderr, sign_in.then_some(code_tx)));
        });
    }
    let state = app.state::<GithubState>();
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if !cancel.load(Ordering::Relaxed) && start.elapsed() < timeout => {
                if let Ok(code) = code_rx.try_recv() {
                    let open = {
                        let mut inner = state.lock();
                        if cancel.load(Ordering::Relaxed) {
                            false
                        } else {
                            inner.status.task = Task::SigningIn { code: Some(code) };
                            inner.emit(app);
                            true
                        }
                    };
                    if open {
                        let _ = open_in_browser(DEVICE_URL);
                    }
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            result => {
                let _ = child.kill();
                let status = child.wait();
                return match result {
                    Err(e) => Err(detail(&e.to_string())),
                    _ if status.is_ok_and(|status| status.success()) => Ok(true),
                    _ if cancel.load(Ordering::Relaxed) => Ok(false),
                    _ => Err(timeout_message.into()),
                };
            }
        }
    };
    if status.success() {
        return Ok(true);
    }
    if cancel.load(Ordering::Relaxed) {
        return Ok(false);
    }
    // An installer descendant can inherit a pipe after the command exits.
    let deadline = (start + timeout).min(Instant::now() + Duration::from_millis(500));
    let last = |rx: mpsc::Receiver<std::io::Result<TaskOutput>>| {
        rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .ok()?
            .ok()?
    };
    let stderr = last(err_rx);
    let output = if sign_in {
        stderr
    } else {
        stderr
            .into_iter()
            .chain(last(out_rx))
            .max_by_key(|(at, _)| *at)
    };
    Err(output.map_or_else(
        || {
            if sign_in {
                "GitHub sign-in failed".into()
            } else {
                "GitHub CLI installation failed".into()
            }
        },
        |(_, line)| line,
    ))
}

pub(super) fn sign_in(
    app: &AppHandle,
    gh: &Path,
    previous: Option<String>,
    cancel: &AtomicBool,
) -> Result<(), String> {
    // Resolve the actual active account even before the initial poll, or when
    // the active account is outside the capped list shown in Settings.
    if cancel.load(Ordering::Relaxed) {
        return Ok(());
    }
    let text = run_gh(gh, AUTH_STATUS, None).map_err(|GhError(message)| message)?;
    let active = active_account(&text).ok_or("unexpected response from gh")?;
    let previous = match (active, previous) {
        (Some(active), Some(previous)) if active.eq_ignore_ascii_case(&previous) => Some(previous),
        (active, _) => active,
    };
    let mut command = child_command(gh);
    command.args([
        "auth",
        "login",
        "--web",
        "--hostname",
        "github.com",
        "--git-protocol",
        "https",
        "--skip-ssh-key",
    ]);
    let result = run_task(app, command, Operation::SignIn, cancel);
    let succeeded = matches!(result, Ok(true));
    if let Some(previous) = previous {
        let restore = || -> Result<(), GhError> {
            let auth = run_gh(gh, AUTH_STATUS, None)?;
            let exists = has_account(&auth, &previous)
                .ok_or_else(|| GhError("unexpected response from gh".into()))?;
            // A canceled or timed-out process can have already saved the new account.
            let active_changed = !succeeded
                && active_account(&auth)
                    .flatten()
                    .is_some_and(|active| !active.eq_ignore_ascii_case(&previous));
            if exists && (succeeded || active_changed) {
                run_gh(
                    gh,
                    &[
                        "auth",
                        "switch",
                        "--hostname",
                        "github.com",
                        "--user",
                        &previous,
                    ],
                    None,
                )?;
            }
            Ok(())
        };
        let restored = restore();
        if succeeded {
            restored.map_err(|_| "could not restore the previous active GitHub account")?;
        }
    }
    result.map(|_| ())
}

pub(super) fn start_task(
    app: &AppHandle,
    state: &GithubState,
    operation: Operation,
    work: impl FnOnce(&AppHandle, Option<String>, &AtomicBool) -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    let mut inner = state.lock();
    if !inner.status.enabled {
        return Err("GitHub integration is off".into());
    }
    if inner.running.is_some() || !matches!(inner.status.task, Task::Idle | Task::Failed { .. }) {
        return Err("a GitHub task is already running".into());
    }
    if matches!(operation, Operation::Install) && inner.status.installer.is_none() {
        return Err("GitHub CLI installer is unavailable".into());
    }
    let previous = inner
        .status
        .accounts
        .iter()
        .find(|a| a.active && is_valid_login(&a.login))
        .map(|a| a.login.clone());
    let cancel = Arc::new(AtomicBool::new(false));
    let app_handle = app.clone();
    std::thread::Builder::new()
        .spawn({
            let cancel = Arc::clone(&cancel);
            move || {
                let state = app_handle.state::<GithubState>();
                // Wait for the initial task state to be published.
                drop(state.lock());
                let result = work(&app_handle, previous, &cancel);
                forget_auth();
                let mut inner = state.lock();
                inner.running = None;
                if !cancel.load(Ordering::Relaxed) {
                    inner.status.task = match result {
                        Ok(()) => Task::Idle,
                        Err(message) => Task::Failed { message },
                    };
                    inner.emit(&app_handle);
                }
                state.wake.notify_one();
            }
        })
        .map_err(|e| detail(&e.to_string()))?;
    inner.running = Some(cancel);
    inner.status.task = match operation {
        Operation::SignIn => Task::SigningIn { code: None },
        Operation::Install => Task::Installing,
    };
    inner.revision += 1;
    inner.emit(app);
    Ok(())
}
