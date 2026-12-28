//! The steps on your computer and the push: what is looked at first, and Git
//! run as you would run it there.

use super::*;

/// How long Git has to end by itself, and take its lock away. Windows asks
/// nobody: Git says there, next time, which lock it found.
const GRACE: Duration = Duration::from_secs(5);
/// Files with no lines to show looked at, at most.
const MOST_HIDDEN: usize = 1_000;

pub(super) type Run<'a> = dyn Fn(&[&str], &[u8]) -> Result<String, Failed> + 'a;

/// The steps on your computer, and the push: `run` starts Git with your
/// hooks and settings, `git` only reads.
pub(super) fn in_git(job: &mut Job, git: &Git, what: What, run: &Run) -> Result<(), Failed> {
    let on = || -> Result<String, Failed> {
        let looked = look(&job.folder).map_err(code_of)?;
        looked.branch.ok_or(Failed::code(NO_BRANCH))
    };
    // The folder as it was when you looked: no other commit came in between.
    let still = |branch: &str| -> Result<(), Failed> {
        let same = on()? == branch && commit_of(git, "HEAD")? == job.at;
        same.then_some(()).ok_or(Failed::code(MOVED))
    };
    let names = |files: &[String]| files.join("\0").into_bytes();
    match what {
        What::Check => {
            let looked = look(&job.folder).map_err(code_of)?;
            let mut chosen: Vec<_> = looked.files;
            chosen.retain(|f| job.order.files.contains(&f.path));
            if chosen.is_empty() {
                return Err(Failed::code(NOTHING));
            }
            job.order.files = chosen.iter().map(|f| f.path.clone()).collect();
            job.view.files.clone_from(&job.order.files);
            job.view.added = chosen.iter().filter_map(|f| f.added).sum();
            job.view.removed = chosen.iter().filter_map(|f| f.removed).sum();
            let found = change_of(&job.folder, git, &chosen, &job.fine)?.1;
            leaked(job, git, found)
        }
        What::Branch => {
            // Made already, by a try that failed after it.
            if on()? == job.view.to {
                return still(&job.view.to);
            }
            still(&job.from)?;
            run(&["switch", "--no-track", "-c", &job.view.to], b"").map(drop)
        }
        What::Add => {
            still(&job.view.to)?;
            // Only what Git does not know yet: the commit takes the rest from
            // the folder, and what you had made ready of them stays if it fails.
            let looked = look(&job.folder).map_err(code_of)?;
            let new: Vec<String> = looked
                .files
                .into_iter()
                .filter(|f| f.state == Change::New && f.staged == Staged::No)
                .map(|f| f.path)
                .filter(|path| job.order.files.contains(path))
                .collect();
            if new.is_empty() {
                return Ok(());
            }
            run(
                &["add", "--pathspec-from-file=-", "--pathspec-file-nul"],
                &names(&new),
            )
            .map(drop)
        }
        What::Commit => {
            still(&job.view.to)?;
            // Only these, whatever else is waiting for a commit of yours.
            let did = run(
                &[
                    "commit",
                    "--only",
                    "-m",
                    &job.order.commit,
                    "--pathspec-from-file=-",
                    "--pathspec-file-nul",
                ],
                &names(&job.order.files),
            );
            let now = commit_of(git, "HEAD")?;
            if now == job.at {
                return did.map(drop).and(Err(Failed::code(NOTHING)));
            }
            // Stopped, or failed, once it was made: it is made all the same.
            let ours = commit_of(git, "HEAD^")? == job.at
                && (did.is_ok() || {
                    let said = git.ask(&["log", "-1", "--format=%s"]).unwrap_or_default();
                    let first = job.order.commit.lines().next().unwrap_or_default();
                    String::from_utf8_lossy(&said).trim() == first.trim()
                });
            if !ours {
                return Err(Failed::code(MOVED));
            }
            job.head = Some(now);
            Ok(())
        }
        What::Push => {
            if core::is_main(&job.view.to, &job.view.base) {
                return Err(Failed::code(MAIN));
            }
            // The commit made here, and never one that came after it.
            let head = match &job.head {
                Some(head) => head.clone(),
                None => {
                    still(&job.view.to)?;
                    job.at.clone()
                }
            };
            let branch = format!("refs/heads/{}", job.view.to);
            git.ask(&["merge-base", "--is-ancestor", &head, &branch])
                .map_err(|_| Failed::code(MOVED))?;
            // Everything that leaves, not only what was just committed; and
            // what leaves is exactly what was looked at.
            let found = leaves(job, git, &head)?;
            leaked(job, git, found)?;
            if leads_away(git, &job.url)? {
                return Err(Failed::code(NOT_GITHUB));
            }
            push(job, &head, run)?;
            // As if you had pushed it yourself; it is there either way.
            let seen = format!("refs/remotes/{}/{}", job.remote, job.view.to);
            let _ = run(&["update-ref", &seen, &head], b"");
            let up = format!("{}/{}", job.remote, job.view.to);
            let _ = run(&["branch", "--set-upstream-to", &up, &job.view.to], b"");
            Ok(())
        }
        What::Words | What::Pull | What::Ask => Ok(()),
    }
}

fn commit_of(git: &Git, name: &str) -> Result<String, Failed> {
    let out = git
        .ask(&["rev-parse", "--verify", name])
        .map_err(|_| Failed::code(MOVED))?;
    Ok(String::from_utf8_lossy(&out).trim().to_owned())
}

/// The lines that look like a credential in all that `head` has and GitHub
/// does not: each commit's change, what a merge itself changed, the files
/// told apart from text by a rule of the repository, and the messages.
fn leaves(job: &Job, git: &Git, head: &str) -> Result<Vec<Leak>, Failed> {
    let log = |args: &[&str]| -> Result<String, Failed> {
        let mut all = [&["log", "--no-renames", "--no-color"], args, &[head]].concat();
        // Only what GitHub said it has is left out.
        all.push("--not");
        all.extend(job.known.iter().map(String::as_str));
        let out = git.ask(&all).map_err(|_| Failed::code(TOO_BIG))?;
        Ok(String::from_utf8_lossy(&out).into_owned())
    };
    let messages = log(&["--format=%h%n%B%x00"])?;
    for message in messages.split('\0') {
        let (name, words) = message.trim_start().split_once('\n').unwrap_or_default();
        if core::told(words) {
            return Err(Failed::said(LEAK_TEXT, &format!("commit {name}")));
        }
    }
    let mut shown = vec![
        "-p",
        "--cc",
        "--format=",
        "-U0",
        "--src-prefix=a/",
        "--dst-prefix=b/",
    ];
    shown.extend(&DIFF[1..]);
    let mut found = core::leaks(&log(&shown)?, &job.fine);
    // "-\t-\tpath": it has no lines to show. A picture, or a text the repository asks not to be compared.
    // `-m`: a merge says so only when asked, for each side.
    let counts = log(&["-m", "--numstat", "--format=", "-z"])?;
    let hidden: BTreeSet<&str> = counts
        .split('\0')
        .filter_map(|line| line.trim_start_matches('\n').strip_prefix("-\t-\t"))
        .collect();
    if hidden.is_empty() {
        return Ok(found);
    }
    let raw = log(&["-m", "--raw", "--no-abbrev", "--format=", "-z"])?;
    let mut parts = raw.split('\0');
    let mut looked = BTreeSet::new();
    while let (Some(change), Some(path)) = (parts.next(), parts.next()) {
        // ":100644 100644 <before> <after> M"
        let Some(blob) = change.split(' ').nth(3) else {
            continue;
        };
        let none = blob.bytes().all(|b| b == b'0');
        if none || !hidden.contains(path) || !looked.insert(blob) {
            continue;
        }
        if looked.len() > MOST_HIDDEN {
            return Err(Failed::code(TOO_BIG));
        }
        // shortcut: one over what Git may answer here (16 MB) stops it, a picture too; look at its first bytes once somebody has one.
        let bytes = git
            .ask(&["cat-file", "blob", blob])
            .map_err(|_| Failed::code(TOO_BIG))?;
        if let Some(text) = text_in(&bytes) {
            found.extend(core::leaks_in(path, &text, &job.fine));
        }
    }
    Ok(found)
}

/// The words in a file; `None` for a picture or a program. Windows writes
/// some texts in UTF-16, which are half zeros.
fn text_in(bytes: &[u8]) -> Option<String> {
    let wide = |from: fn([u8; 2]) -> u16| {
        let units = bytes[2..].as_chunks::<2>().0.iter().map(|b| from(*b));
        char::decode_utf16(units)
            .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect()
    };
    match bytes {
        [0xff, 0xfe, ..] if bytes.contains(&0) => Some(wide(u16::from_le_bytes)),
        [0xfe, 0xff, ..] if bytes.contains(&0) => Some(wide(u16::from_be_bytes)),
        _ if bytes.contains(&0) => None,
        _ => Some(String::from_utf8_lossy(bytes).into_owned()),
    }
}

/// A rule of your settings for this very address: it would win over Ferlo's
/// own, and the branch would go elsewhere.
fn leads_away(git: &Git, url: &str) -> Result<bool, Failed> {
    let config = git.ask(&["config", "--list", "-z"]).map_err(code_of)?;
    Ok(String::from_utf8_lossy(&config).split('\0').any(|entry| {
        entry.split_once('\n').is_some_and(|(key, value)| {
            key.starts_with("url.") && key.ends_with("insteadof") && value == url
        })
    }))
}

/// Stops at the first line that looks like a credential.
pub(super) fn leaked(job: &mut Job, git: &Git, found: Vec<Leak>) -> Result<(), Failed> {
    let Some(mut first) = found.into_iter().next() else {
        return Ok(());
    };
    match first.top.strip_prefix(&git.prefix) {
        Some(name) => first.file = name.to_owned(),
        None => first.outside = true,
    }
    job.view.leak = Some(first);
    Err(Failed::code(LEAK))
}

/// What the change of `files` says, credentials covered, and the lines that
/// look like one.
pub(super) fn change_of(
    folder: &Path,
    git: &Git,
    files: &[cortex_core::project::Changed],
    fine: &[(String, String)],
) -> Result<(String, Vec<Leak>), Failed> {
    let (new, old): (Vec<_>, Vec<_>) = files.iter().partition(|f| f.state == Change::New);
    let mut text = String::new();
    let mut found = Vec::new();
    if !old.is_empty() {
        let mut args = [
            &DIFF[..],
            &["-U0", "--src-prefix=a/", "--dst-prefix=b/", "HEAD", "--"],
        ]
        .concat();
        args.extend(old.iter().map(|f| f.path.as_str()));
        let diff = git.ask(&args).map_err(|_| Failed::code(TOO_BIG))?;
        let diff = String::from_utf8_lossy(&diff);
        found.extend(core::leaks(&diff, fine));
        text.push_str(&mask(&diff));
    }
    for file in new {
        text.push_str(&format!("\n+++ {} (new file)\n", file.path));
        // A link goes as its own few words, never as what it points at.
        let Ok(real) = existing(folder, &file.path) else {
            continue;
        };
        let mut bytes = Vec::new();
        std::fs::File::open(real)
            .and_then(|f| f.take(LOOKED_AT).read_to_end(&mut bytes))
            .map_err(|e| Failed::said(STEP, &e.to_string()))?;
        let Some(whole) = text_in(&bytes) else {
            continue;
        };
        found.extend(core::leaks_in(
            &format!("{}{}", git.prefix, file.path),
            &whole,
            fine,
        ));
        if text.len() < core::MAX_CHANGE * 4 {
            text.push_str(&mask(&whole));
        }
    }
    Ok((text, found))
}

/// `head` to its branch on GitHub, over HTTPS with the account's own token
/// from `gh`: whatever login this computer's Git has, and with nothing to
/// type. Never forced: what GitHub has and this does not is not lost.
pub(super) fn push(job: &Job, head: &str, run: &Run) -> Result<(), Failed> {
    let gh = github::find_gh().ok_or(Failed::code(NO_GH))?;
    let helper = format!("credential.helper={}", helper(&gh, &job.view.login));
    // This address leads to itself, whatever your settings make of GitHub's:
    // the longest one that fits wins.
    let own = |rule: &str| format!("url.{0}.{rule}={0}", job.url);
    let (fetched, pushed) = (own("insteadOf"), own("pushInsteadOf"));
    let to = format!("{head}:refs/heads/{}", job.view.to);
    run(
        &[
            "-c",
            // The ones of your settings are not asked.
            "credential.helper=",
            "-c",
            &helper,
            "-c",
            &fetched,
            "-c",
            &pushed,
            "push",
            "--no-follow-tags",
            "--recurse-submodules=no",
            &job.url,
            &to,
        ],
        b"",
    )
    .map(drop)
}

/// Git asks `gh` itself: the token is in no argument, file or variable that
/// a hook of the repository could read. Asked for another place than
/// github.com over HTTPS, it says nothing.
pub(super) fn helper(gh: &Path, login: &str) -> String {
    let gh = gh.to_string_lossy().replace('\'', r"'\''");
    format!("!f() {{ test \"$1\" = get || exit 0; at=; while IFS= read -r l && test -n \"$l\"; do case \"$l\" in protocol=https) at=\"s$at\";; host=github.com) at=\"${{at}}h\";; esac; done; test \"$at\" = sh || exit 0; unset GH_TOKEN GITHUB_TOKEN; echo username=x-access-token; echo \"password=$('{gh}' auth token --hostname github.com --user {login})\"; }}; f")
}

/// Git as you would run it in a terminal there (your hooks, your name, your
/// signature), but with nobody to ask; what it printed.
pub(super) fn work(
    app: &AppHandle,
    key: &str,
    git: &Git,
    args: &[&str],
    stdin: &[u8],
) -> Result<String, Failed> {
    let all: Vec<String> = ["--no-pager", "--literal-pathspecs"]
        .iter()
        .chain(args)
        .map(|a| (*a).to_owned())
        .collect();
    let vars = [
        ("GIT_TERMINAL_PROMPT", "0"),
        ("GIT_EDITOR", "true"),
        ("SSH_ASKPASS_REQUIRE", "never"),
        ("GCM_INTERACTIVE", "never"),
    ];
    // Stopped while Git was only asked something: nothing more starts.
    if app.state::<PullState>().stopped(key) {
        return Err(Failed::code(STOPPED));
    }
    let key = run_key(key);
    let mut child = requests::spawn_once(app, &key, &git.program, &git.folder, &all, &vars)
        .map_err(|e| Failed::said(STEP, &e))?;
    if let Some(mut pipe) = child.stdin.take() {
        let stdin = stdin.to_owned();
        std::thread::spawn(move || {
            let _ = pipe.write_all(&stdin);
        });
    }
    let out = child
        .stdout
        .take()
        .map(|pipe| std::thread::spawn(move || requests::tail(pipe)));
    let err = child
        .stderr
        .take()
        .map(|pipe| std::thread::spawn(move || requests::tail(pipe)));
    let started = Instant::now();
    let ended = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status.success()),
            Ok(None) if started.elapsed() < WORK => std::thread::sleep(Duration::from_millis(30)),
            _ => {
                // Asked to end first: killed, Git leaves its lock behind.
                requests::kill_tree(child.id(), false);
                let asked = Instant::now();
                while matches!(child.try_wait(), Ok(None)) && asked.elapsed() < GRACE {
                    std::thread::sleep(Duration::from_millis(50));
                }
                requests::kill_tree(child.id(), true);
                let _ = child.wait();
                break None;
            }
        }
    };
    requests::once_ended(app, &key);
    let said = |pipe: Option<std::thread::JoinHandle<String>>| {
        pipe.and_then(|t| requests::join_within(t, Duration::from_secs(2)))
            .unwrap_or_default()
    };
    let (out, err) = (said(out), said(err));
    match ended {
        Some(true) => Ok(out),
        Some(false) => Err(Failed::said(
            STEP,
            if err.trim().is_empty() { &out } else { &err },
        )),
        None => Err(Failed::code(TOO_LONG)),
    }
}
