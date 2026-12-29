use super::*;

pub(crate) fn find_gh() -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(path) = std::env::var_os("CORTEX_GH") {
        let p = PathBuf::from(path);
        if p.is_file() {
            return Some(p);
        }
    }
    let name = if cfg!(windows) { "gh.exe" } else { "gh" };
    let mut paths: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).map(|p| p.join(name)).collect())
        .unwrap_or_default();
    paths.extend(
        [
            "/opt/homebrew/bin/gh",
            "/usr/local/bin/gh",
            "/usr/bin/gh",
            "/home/linuxbrew/.linuxbrew/bin/gh",
            "/snap/bin/gh",
        ]
        .map(PathBuf::from),
    );
    #[cfg(windows)]
    for (var, tail) in [
        ("ProgramFiles", "GitHub CLI\\gh.exe"),
        ("LOCALAPPDATA", "Programs\\GitHub CLI\\gh.exe"),
    ] {
        if let Some(p) = std::env::var_os(var) {
            paths.push(PathBuf::from(p).join(tail));
        }
    }
    paths.into_iter().find(|p| p.is_file())
}
pub(super) fn installer() -> Option<(&'static str, PathBuf)> {
    #[cfg(target_os = "macos")]
    {
        ["/opt/homebrew/bin/brew", "/usr/local/bin/brew"]
            .into_iter()
            .map(PathBuf::from)
            .find(|p| p.is_file())
            .map(|p| ("brew", p))
    }
    #[cfg(windows)]
    {
        let path = std::env::var_os("PATH").unwrap_or_default();
        std::env::split_paths(&path)
            .map(|p| p.join("winget.exe"))
            .chain(
                std::env::var_os("LOCALAPPDATA")
                    .map(|p| PathBuf::from(p).join(r"Microsoft\WindowsApps\winget.exe")),
            )
            .find(|p| p.is_file())
            .map(|p| ("winget", p))
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    None
}

#[derive(Debug)]
pub(crate) struct GhError(pub(crate) String);

pub(super) fn detail(s: &str) -> String {
    s.lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("gh failed")
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(200)
        .collect()
}
pub(crate) fn no_console(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    #[cfg(not(windows))]
    let _ = command;
}
pub(super) fn read_pipe(pipe: impl Read, cap: u64) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    pipe.take(cap + 1).read_to_end(&mut bytes)?;
    Ok(bytes)
}
pub(super) fn child_command(path: &Path) -> Command {
    let mut command = Command::new(path);
    for name in [
        "GH_TOKEN",
        "GITHUB_TOKEN",
        "GH_ENTERPRISE_TOKEN",
        "GITHUB_ENTERPRISE_TOKEN",
        "GH_HOST",
    ] {
        command.env_remove(name);
    }
    command
        .env("GH_PROMPT_DISABLED", "1")
        .env("NO_COLOR", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .env("CLICOLOR", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    no_console(&mut command);
    command
}

pub(crate) fn run_gh(gh: &Path, args: &[&str], token: Option<&str>) -> Result<String, GhError> {
    let (success, output, errors) = gh_output(gh, args, token)?;
    if !success {
        // Credential-bearing commands must never surface child diagnostics.
        let message = if token.is_some() {
            "GitHub request failed".into()
        } else if args.starts_with(&["auth", "token"]) {
            "gh returned no usable token".into()
        } else {
            detail(&String::from_utf8_lossy(&errors))
        };
        return Err(GhError(message));
    }
    String::from_utf8(output).map_err(|_| GhError("unexpected response from gh".into()))
}

/// A `gh api --include` read asked "changed?" (#260): GitHub's "not
/// modified" (304) makes `gh` fail, and its output is GitHub's answer all
/// the same. Its diagnostics are never surfaced either.
pub(super) fn run_gh_answer(gh: &Path, args: &[&str], token: &str) -> Result<String, GhError> {
    let (success, output, _) = gh_output(gh, args, Some(token))?;
    let text =
        String::from_utf8(output).map_err(|_| GhError("unexpected response from gh".into()))?;
    if success || read_answer(&text).is_some_and(|answer| answer.status == 304) {
        Ok(text)
    } else {
        Err(GhError("GitHub request failed".into()))
    }
}

/// Whether `gh` exited well, and what it wrote, both bounded. The photos'
/// `curl` runs the same way (#90).
pub(crate) fn gh_output(
    gh: &Path,
    args: &[&str],
    token: Option<&str>,
) -> Result<(bool, Vec<u8>, Vec<u8>), GhError> {
    let mut command = child_command(gh);
    command.args(args);
    if let Some(token) = token {
        command.env("GH_TOKEN", token);
    }
    output_within(command, GH_TIMEOUT, MAX_STDOUT)
}

/// As [`gh_output`], for an answer that is long and slow to come: a job's log.
pub(crate) fn gh_output_most(
    gh: &Path,
    args: &[&str],
    token: &str,
    within: Duration,
    most: u64,
) -> Result<(bool, Vec<u8>, Vec<u8>), GhError> {
    let mut command = child_command(gh);
    command.args(args).env("GH_TOKEN", token);
    output_within(command, within, most)
}

/// `command` run to its end, at most `within`: whether it exited well, and
/// what it wrote. Its pipes are its caller's to ask for.
pub(crate) fn output_within(
    mut command: Command,
    within: Duration,
    most: u64,
) -> Result<(bool, Vec<u8>, Vec<u8>), GhError> {
    let fail = |e: std::io::Error| GhError(detail(&e.to_string()));
    let mut child = command.spawn().map_err(fail)?;
    drop(command);
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| GhError("missing gh stdout".into()))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| GhError("missing gh stderr".into()))?;
    let (out_tx, out_rx) = mpsc::sync_channel(1);
    let (err_tx, err_rx) = mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let _ = out_tx.send(read_pipe(stdout, most));
    });
    std::thread::spawn(move || {
        let _ = err_tx.send(read_pipe(stderr, MAX_DIAGNOSTICS));
    });
    let start = Instant::now();
    let mut pause = Duration::from_millis(3);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) if start.elapsed() < within => {
                std::thread::sleep(pause);
                pause = (pause * 2).min(Duration::from_millis(50));
            }
            other => {
                let _ = child.kill();
                let _ = child.wait();
                break Err(match other {
                    Err(e) => fail(e),
                    _ => GhError("gh timed out".into()),
                });
            }
        }
    };
    let status = status?;
    // Credential helpers may inherit a pipe: never wait beyond the same deadline.
    let receive = |rx: mpsc::Receiver<std::io::Result<Vec<u8>>>| {
        rx.recv_timeout(within.saturating_sub(start.elapsed()))
            .map_err(|_| GhError("gh output timed out".into()))?
            .map_err(fail)
    };
    let output = receive(out_rx)?;
    let errors = receive(err_rx)?;
    if output.len() as u64 > most {
        return Err(GhError("gh response too large".into()));
    }
    Ok((status.success(), output, errors))
}
/// `gh`'s accounts and each one's token, kept for [`KEEP_AUTH`]; and the
/// accounts whose check failed, which rest a minute before the next.
pub(super) struct Auth {
    accounts: Option<(Instant, String)>,
    tokens: BTreeMap<String, (Instant, String)>,
    failed: BTreeMap<String, (Instant, String)>,
    /// Each forgetting counts: what a `gh` started before it brings back is
    /// not kept.
    pub(super) generation: u64,
}

static AUTH: Mutex<Auth> = Mutex::new(Auth {
    accounts: None,
    tokens: BTreeMap::new(),
    failed: BTreeMap::new(),
    generation: 0,
});

/// The kept auth, nothing past its time.
pub(super) fn auth() -> MutexGuard<'static, Auth> {
    let mut auth = AUTH.lock().unwrap_or_else(|e| e.into_inner());
    auth.tokens.retain(|_, (at, _)| at.elapsed() < KEEP_AUTH);
    auth.failed
        .retain(|_, (at, _)| at.elapsed() < Duration::from_secs(POLL_SLOW_SECS));
    if auth
        .accounts
        .as_ref()
        .is_some_and(|(at, _)| at.elapsed() >= KEEP_AUTH)
    {
        auth.accounts = None;
    }
    auth
}

/// Forget `gh`'s accounts, tokens and failures: the next check asks `gh`
/// again, for every account.
pub(crate) fn forget_auth() {
    let mut auth = auth();
    auth.accounts = None;
    auth.tokens.clear();
    auth.failed.clear();
    auth.generation += 1;
}

/// One account's check failed (a token gone bad, an account signed out
/// meanwhile): its token goes, `gh` is asked its accounts again, and the
/// account rests a minute. The others keep theirs. Not when everything was
/// forgotten since the check began (`generation`): the next one starts afresh.
pub(super) fn account_failed(login: &str, message: &str, generation: u64) {
    let key = login.to_ascii_lowercase();
    let mut auth = auth();
    if auth.generation != generation {
        return;
    }
    auth.accounts = None;
    auth.tokens.remove(&key);
    auth.failed
        .insert(key, (Instant::now(), message.to_owned()));
    auth.generation += 1;
}

/// Why `login`'s check failed less than a minute ago, if it did.
pub(super) fn resting(login: &str) -> Option<String> {
    auth()
        .failed
        .get(&login.to_ascii_lowercase())
        .map(|(_, message)| message.clone())
}

/// `gh auth status`, as it was a few minutes ago at most. Kept only when
/// every account answered: one that could not (offline, say) is asked again.
pub(super) fn auth_status(gh: &Path) -> Result<String, GhError> {
    let generation = {
        let auth = auth();
        if let Some((_, text)) = &auth.accounts {
            return Ok(text.clone());
        }
        auth.generation
    };
    let text = run_gh(gh, AUTH_STATUS, None)?;
    let good = parse_accounts(&text).is_some_and(|accounts| accounts.iter().all(|a| a.valid));
    let mut auth = auth();
    if good && auth.generation == generation {
        auth.accounts = Some((Instant::now(), text.clone()));
    }
    Ok(text)
}

/// The account's token for the checks, as it was a few minutes ago at most.
pub(crate) fn check_token(gh: &Path, login: &str) -> Result<String, GhError> {
    let key = login.to_ascii_lowercase();
    let generation = {
        let auth = auth();
        if let Some((_, token)) = auth.tokens.get(&key) {
            return Ok(token.clone());
        }
        auth.generation
    };
    let token = account_token(gh, login)?;
    let mut auth = auth();
    if auth.generation == generation {
        auth.tokens.insert(key, (Instant::now(), token.clone()));
    }
    Ok(token)
}

/// The account's token from `gh`, for the environment of the calls that
/// need it: [`check_token`] keeps it a few minutes for the reads; any other
/// caller uses it once.
pub(crate) fn account_token(gh: &Path, login: &str) -> Result<String, GhError> {
    if !is_valid_login(login) {
        return Err(GhError("invalid GitHub login".into()));
    }
    let token = run_gh(
        gh,
        &["auth", "token", "--hostname", "github.com", "--user", login],
        None,
    )
    .map_err(|_| GhError("gh returned no usable token".into()))?;
    let token = token.trim();
    if !is_valid_token(token) {
        return Err(GhError("gh returned no usable token".into()));
    }
    Ok(token.to_owned())
}

/// One GraphQL read as `login`, each of `fields` ("name=value") as plain
/// text: `-f`, never `-F`, which reads files.
pub(crate) fn graphql(
    gh: &Path,
    login: &str,
    query: &str,
    fields: &[String],
) -> Result<String, GhError> {
    let token = check_token(gh, login)?;
    graphql_with(gh, &token, query, fields)
}

pub(crate) fn graphql_with(
    gh: &Path,
    token: &str,
    query: &str,
    fields: &[String],
) -> Result<String, GhError> {
    let query = format!("query={query}");
    run_gh(gh, &graphql_args(&query, fields), Some(token))
}

/// As [`graphql`], for an answer of up to `most` bytes.
pub(crate) fn graphql_most(
    gh: &Path,
    login: &str,
    query: &str,
    fields: &[String],
    most: u64,
) -> Result<String, GhError> {
    let token = check_token(gh, login)?;
    let query = format!("query={query}");
    let args = graphql_args(&query, fields);
    let (ok, output, _) = gh_output_most(gh, &args, &token, 3 * GH_TIMEOUT, most)?;
    // As `run_gh`: what `gh` says of a failure is never surfaced.
    if !ok {
        return Err(GhError("GitHub request failed".into()));
    }
    String::from_utf8(output).map_err(|_| GhError("unexpected response from gh".into()))
}

/// As [`graphql_with`], with what GitHub did answer when it refuses a part:
/// `gh` fails then too. Its diagnostics are never surfaced either.
pub(crate) fn graphql_partly(
    gh: &Path,
    token: &str,
    query: &str,
    fields: &[String],
) -> Result<String, GhError> {
    let query = format!("query={query}");
    let (_, output, _) = gh_output(gh, &graphql_args(&query, fields), Some(token))?;
    String::from_utf8(output).map_err(|_| GhError("unexpected response from gh".into()))
}

fn graphql_args<'a>(query: &'a str, fields: &'a [String]) -> Vec<&'a str> {
    let mut args = vec!["api", "graphql", "--hostname", "github.com", "-f", query];
    for field in fields {
        args.extend(["-f", field]);
    }
    args
}
