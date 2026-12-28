//! The protection (#14): the notes Ferlo keeps in its own data folder, read
//! here before a tool runs, so they hold with Ferlo closed too and nothing
//! waits on the socket. What the notes do not hold, or any failure (no
//! file, one unreadable, too big, not this version's), is no decision.

use cortex_core::protection::{
    self, Blocked, Call, Kind, Level, Once, Place, Protection, Target, Why,
};
use serde_json::Value;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// What the notes say of a call.
#[derive(Debug, PartialEq, Eq)]
pub enum Guarded {
    /// A `PreToolUse` that does not run: what the agent is told, and the log's line.
    Deny {
        reason: String,
        line: Option<String>,
        dir: PathBuf,
    },
    /// A `PreToolUse` the agent's own permission prompt asks about, every time.
    Ask { reason: String },
    /// A `PermissionRequest` the notes hold: no Always rule answers it.
    Held(Level),
}

impl Guarded {
    /// How the event sent to the app is marked (`cortex_protection`).
    pub fn mark(&self) -> &'static str {
        match self {
            Self::Deny { .. } | Self::Held(Level::Block) => "block",
            Self::Ask { .. } | Self::Held(_) => "ask",
        }
    }

    /// A block goes to the log, where Ferlo shows it.
    pub fn record(&self) {
        if let Self::Deny {
            line: Some(line),
            dir,
            ..
        } = self
        {
            append(dir, line);
        }
    }
}

/// The notes' verdict for a Claude Code event, from Ferlo's own folder.
/// `take`: an "allow once" is used up here; a relay that stays silent only
/// reads it, the run's own relay takes it. `ours`: a run Ferlo started, where
/// sending to GitHub is asked about even when the notes leave it free: what
/// you ask for there, Ferlo sends itself (`cortex_core::pull`).
pub fn check(
    event: &Value,
    project: Option<&str>,
    now_ms: u64,
    take: bool,
    ours: bool,
) -> Option<Guarded> {
    let dir = super::endpoint::data_dir()?;
    let home = super::endpoint::home();
    check_in(
        &dir,
        home.as_deref(),
        &super::endpoint::path(),
        event,
        project,
        now_ms,
        take,
        ours,
    )
}

#[allow(clippy::too_many_arguments)]
fn check_in(
    dir: &Path,
    home: Option<&str>,
    socket: &str,
    event: &Value,
    project: Option<&str>,
    now_ms: u64,
    take: bool,
    ours: bool,
) -> Option<Guarded> {
    let before = match event.get("hook_event_name")?.as_str()? {
        "PreToolUse" => true,
        "PermissionRequest" => false,
        _ => return None,
    };
    let tool = event.get("tool_name")?.as_str()?;
    let session = event
        .get("session_id")?
        .as_str()
        .filter(|s| !s.is_empty())?;
    if tool == "AskUserQuestion" {
        return None;
    }
    let notes = read_bounded(&dir.join(protection::FILE), protection::MAX_BYTES)
        .and_then(|text| Protection::from_json(&text));
    if notes.is_none() && !ours {
        return None;
    }
    let notes = notes.unwrap_or_default();
    let input = event.get("tool_input").unwrap_or(&Value::Null);
    let call = Call {
        tool,
        input,
        cwd: event.get("cwd").and_then(Value::as_str),
        project,
    };
    let place = Place::new(home, dir, socket);
    let mut verdict = protection::verdict(&notes, Target::ClaudeCode, &call, &place);
    if ours && verdict.level == Level::Free && protection::sends(&call, &place) {
        verdict.level = Level::Ask;
        verdict.why = Some(Why::Kind(Kind::Push));
    }
    if verdict.level == Level::Free {
        return None;
    }
    if !before {
        return Some(Guarded::Held(verdict.level));
    }
    // Ferlo's own guard is never allowed once, whatever is in its folder.
    if verdict.why != Some(Why::Ferlo) && released(dir, session, &call, now_ms, take) {
        return None;
    }
    let reason = protection::reason(&notes, &verdict);
    Some(match verdict.level {
        Level::Block => Guarded::Deny {
            reason,
            line: Blocked::new(now_ms, super::CLAUDE_AGENT, session, &call, &verdict)
                .map(|b| b.line()),
            dir: dir.to_path_buf(),
        },
        _ => Guarded::Ask { reason },
    })
}

/// "Allow once", for this exact call (its whole input, in its folder): used
/// up here when `take`. Only one relay can take the file, so two calls at
/// once never both pass. Taken, it is kept under another name: the installed
/// relay, silent in a run Ferlo started, reads either and lets the call by,
/// while the run's own relay, which takes it, decides.
fn released(dir: &Path, session: &str, call: &Call<'_>, now_ms: u64, take: bool) -> bool {
    let (detail, cut) = protection::detail(call.tool, call.input);
    if cut {
        return false;
    }
    let digest = protection::digest(call.tool, call.input, call.cwd);
    let folder = dir.join(protection::ONCE_DIR);
    let path = folder.join(protection::once_name(session, call.tool, &digest));
    // A name the app clears once spent, like any other.
    let taken = folder.join(protection::once_name(
        session,
        call.tool,
        &format!("{digest}:taken"),
    ));
    let allows = |path: &Path| {
        read_bounded(path, protection::MAX_ONCE_BYTES)
            .and_then(|t| Once::from_json(&t))
            .is_some_and(|once| once.allows(session, call.tool, &detail, &digest, now_ms))
    };
    if take {
        allows(&path) && std::fs::rename(&path, &taken).is_ok()
    } else {
        allows(&path) || allows(&taken)
    }
}

/// One line at the end of the log; the log put aside first when it is full.
/// Never through a link: the line goes nowhere but Ferlo's own file.
fn append(dir: &Path, line: &str) {
    let path = dir.join(protection::LOG);
    if std::fs::symlink_metadata(&path).is_ok_and(|m| !m.file_type().is_file()) {
        return;
    }
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > protection::MAX_LOG_BYTES) {
        let _ = std::fs::rename(&path, dir.join(protection::LOG_OLD));
    }
    let mut options = std::fs::OpenOptions::new();
    options.append(true).create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    if let Ok(mut file) = options.open(&path) {
        let _ = file.write_all(line.as_bytes());
    }
}

/// The whole file, or `None` when it is missing, unreadable or larger than `max`.
fn read_bounded(path: &Path, max: u64) -> Option<String> {
    let file = std::fs::File::open(path).ok()?;
    if file.metadata().ok()?.len() > max {
        return None;
    }
    let mut text = String::new();
    file.take(max + 1).read_to_string(&mut text).ok()?;
    (text.len() as u64 <= max).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct Dir(PathBuf);

    impl Dir {
        fn new(label: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("ferlo-guard-{label}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
        fn notes(&self, notes: &Protection) {
            std::fs::write(self.0.join(protection::FILE), notes.to_json()).unwrap();
        }
        fn check(&self, event: &Value, now: u64) -> Option<Guarded> {
            self.check_as(event, now, true)
        }
        fn check_as(&self, event: &Value, now: u64, take: bool) -> Option<Guarded> {
            self.check_in_run(event, now, take, false)
        }
        fn check_in_run(&self, event: &Value, now: u64, take: bool, ours: bool) -> Option<Guarded> {
            check_in(
                &self.0,
                Some("/home/me"),
                "/home/me/cortex.sock",
                event,
                Some("/work/app"),
                now,
                take,
                ours,
            )
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn pre(command: &str) -> Value {
        json!({"hook_event_name": "PreToolUse", "session_id": "s1", "cwd": "/work/app",
            "tool_name": "Bash", "tool_input": {"command": command}})
    }

    #[test]
    fn a_run_of_ferlos_asks_before_it_sends_anything_to_github() {
        let dir = Dir::new("ours");
        for command in [
            "git push",
            "gh pr create --fill",
            "cd x && git push origin y",
        ] {
            let ask = dir.check_in_run(&pre(command), 1, true, true);
            assert!(matches!(ask, Some(Guarded::Ask { .. })), "{command}");
            assert_eq!(dir.check(&pre(command), 1), None, "{command}");
        }
        assert_eq!(dir.check_in_run(&pre("git status"), 1, true, true), None);
    }

    #[test]
    fn without_notes_or_with_broken_ones_there_is_no_decision() {
        let dir = Dir::new("none");
        assert_eq!(dir.check(&pre("cat .env"), 1), None);
        std::fs::write(dir.0.join(protection::FILE), "{not json").unwrap();
        assert_eq!(dir.check(&pre("cat .env"), 1), None);
        std::fs::write(
            dir.0.join(protection::FILE),
            " ".repeat(protection::MAX_BYTES as usize + 1),
        )
        .unwrap();
        assert_eq!(dir.check(&pre("cat .env"), 1), None);
        // All free, as Ferlo comes.
        dir.notes(&Protection::default());
        assert_eq!(dir.check(&pre("cat .env"), 1), None);
    }

    #[test]
    fn a_block_is_told_logged_and_can_be_allowed_once() {
        let dir = Dir::new("block");
        dir.notes(&Protection::default().recommended());
        let blocked = dir.check(&pre("cat .env"), 7).unwrap();
        assert_eq!(blocked.mark(), "block");
        let Guarded::Deny { reason, line, .. } = &blocked else {
            panic!("not blocked: {blocked:?}");
        };
        assert!(reason.starts_with("Ferlo blocked this: reading passwords and keys"));
        blocked.record();
        blocked.record();
        let log = std::fs::read_to_string(dir.0.join(protection::LOG)).unwrap();
        assert_eq!(log, format!("{0}{0}", line.as_deref().unwrap()));
        let entries = protection::blocked_from_log(&log);
        assert_eq!(entries[0].detail, "cat .env");

        // Allowed once: this call passes one time, then it is blocked again.
        let once = Once::of(&entries[0], 10).unwrap();
        let folder = dir.0.join(protection::ONCE_DIR);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(once.file_name()), once.to_json()).unwrap();
        assert!(matches!(
            dir.check(&pre("cat .env "), 11),
            Some(Guarded::Deny { .. })
        ));
        assert_eq!(dir.check(&pre("cat .env"), 11), None);
        assert!(matches!(
            dir.check(&pre("cat .env"), 12),
            Some(Guarded::Deny { .. })
        ));
        // Its permission, if Claude Code asks one, gets no Always.
        let mut asked = pre("cat .env");
        asked["hook_event_name"] = json!("PermissionRequest");
        assert_eq!(dir.check(&asked, 13), Some(Guarded::Held(Level::Block)));
    }

    /// The exception for the block `event` gets, as the app writes it.
    fn allow_once(dir: &Dir, event: &Value, now: u64) -> Once {
        let blocked = dir.check(event, now).unwrap();
        let Guarded::Deny {
            line: Some(line), ..
        } = &blocked
        else {
            panic!("not blocked: {blocked:?}");
        };
        let once = Once::of(&protection::blocked_from_log(line)[0], now).unwrap();
        let folder = dir.0.join(protection::ONCE_DIR);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(once.file_name()), once.to_json()).unwrap();
        once
    }

    #[test]
    fn allowing_once_lets_only_the_same_whole_call_in_the_same_folder_pass() {
        let dir = Dir::new("whole");
        let write = |content: &str, cwd: &str| {
            json!({"hook_event_name": "PreToolUse", "session_id": "s1", "cwd": cwd,
                "tool_name": "Write", "tool_input": {"file_path": "/etc/hosts", "content": content}})
        };
        let mut hosts = Protection::default().recommended();
        hosts.notes[0].files = vec!["/etc/hosts".into()];
        dir.notes(&hosts);
        allow_once(&dir, &write("127.0.0.1 a", "/work/app"), 1);
        // The same file, other contents or another folder: still blocked.
        assert!(matches!(
            dir.check(&write("0.0.0.0 bank", "/work/app"), 2),
            Some(Guarded::Deny { .. })
        ));
        assert!(matches!(
            dir.check(&write("127.0.0.1 a", "/work/other"), 2),
            Some(Guarded::Deny { .. })
        ));
        assert_eq!(dir.check(&write("127.0.0.1 a", "/work/app"), 2), None);
        assert!(matches!(
            dir.check(&write("127.0.0.1 a", "/work/app"), 3),
            Some(Guarded::Deny { .. })
        ));
    }

    #[test]
    fn in_a_run_ferlo_started_the_silent_relay_lets_an_allowed_once_call_by_whichever_runs_first() {
        let dir = Dir::new("two-relays");
        let cat = json!({"hook_event_name": "PreToolUse", "session_id": "s1", "cwd": "/work/app",
            "tool_name": "Bash", "tool_input": {"command": "cat .env"}});
        dir.notes(&Protection::default().recommended());
        // The installed relay (silent) before the run's own, then after it.
        allow_once(&dir, &cat, 1);
        assert_eq!(dir.check_as(&cat, 2, false), None);
        assert_eq!(dir.check_as(&cat, 2, true), None);
        allow_once(&dir, &cat, 3);
        assert_eq!(dir.check_as(&cat, 4, true), None);
        assert_eq!(dir.check_as(&cat, 4, false), None);
        // Used up: the run's own relay blocks the call again, whatever the silent one says.
        assert!(matches!(
            dir.check_as(&cat, 5, true),
            Some(Guarded::Deny { .. })
        ));
        // A silent relay alone never uses it up, and never lets a call by without one.
        let other = Dir::new("two-relays-none");
        other.notes(&Protection::default().recommended());
        assert!(matches!(
            other.check_as(&cat, 1, false),
            Some(Guarded::Deny { .. })
        ));
    }

    #[test]
    fn a_search_is_logged_by_its_pattern_and_path_and_allowed_once_whole() {
        let dir = Dir::new("search");
        dir.notes(&Protection::default().recommended());
        let glob = |pattern: &str| {
            json!({"hook_event_name": "PreToolUse", "session_id": "s1", "cwd": "/work/app",
                "tool_name": "Glob", "tool_input": {"path": "/work/app", "pattern": pattern}})
        };
        let once = allow_once(&dir, &glob("**/.env"), 1);
        assert_eq!(once.detail, "pattern: **/.env\npath: /work/app");
        assert!(matches!(
            dir.check(&glob("**/.env.local"), 2),
            Some(Guarded::Deny { .. })
        ));
        assert_eq!(dir.check(&glob("**/.env"), 2), None);
    }

    #[test]
    fn an_exception_ferlo_never_gives_is_not_taken() {
        let dir = Dir::new("forged");
        dir.notes(&Protection::default().recommended());
        let folder = dir.0.join(protection::ONCE_DIR);
        std::fs::create_dir_all(&folder).unwrap();
        // One that lasts past what Ferlo ever gives.
        let once = allow_once(&dir, &pre("cat .env"), 1);
        let forever = Once {
            until_ms: u64::MAX,
            ..once
        };
        std::fs::write(folder.join(forever.file_name()), forever.to_json()).unwrap();
        assert!(matches!(
            dir.check(&pre("cat .env"), 2),
            Some(Guarded::Deny { .. })
        ));
        // One for Ferlo's own notes: its guard is never allowed once.
        // Bash's own way to write a path, on Windows too: there a `\` is an escape.
        let file = dir.0.join(protection::FILE).display().to_string();
        let own = format!("cat {}", file.replace('\\', "/"));
        let event = pre(&own);
        let input = &event["tool_input"];
        let forged = Once {
            session: "s1".into(),
            tool: "Bash".into(),
            detail: own.clone(),
            digest: protection::digest("Bash", input, Some("/work/app")),
            until_ms: 5,
        };
        std::fs::write(folder.join(forged.file_name()), forged.to_json()).unwrap();
        let Some(Guarded::Deny { reason, .. }) = dir.check(&event, 2) else {
            panic!("Ferlo's own notes were let through");
        };
        assert!(reason.contains("Ferlo's own"));
        assert!(folder.join(forged.file_name()).exists());
    }

    #[test]
    fn ask_is_the_agents_own_prompt_and_questions_are_left_alone() {
        let dir = Dir::new("ask");
        dir.notes(&Protection::default().recommended());
        let asked = dir.check(&pre("terraform apply"), 1).unwrap();
        assert_eq!(asked.mark(), "ask");
        assert!(matches!(asked, Guarded::Ask { .. }));
        assert_eq!(dir.check(&pre("cargo test"), 1), None);
        let question = json!({"hook_event_name": "PreToolUse", "session_id": "s1", "tool_name": "AskUserQuestion", "tool_input": {"command": "cat .env"}});
        assert_eq!(dir.check(&question, 1), None);
        let stop = json!({"hook_event_name": "PostToolUse", "session_id": "s1", "tool_name": "Bash", "tool_input": {"command": "cat .env"}});
        assert_eq!(dir.check(&stop, 1), None);
    }

    #[cfg(unix)]
    #[test]
    fn the_log_is_never_written_through_a_link() {
        let dir = Dir::new("link");
        let elsewhere = dir.0.join("elsewhere");
        std::fs::write(&elsewhere, "mine\n").unwrap();
        std::os::unix::fs::symlink(&elsewhere, dir.0.join(protection::LOG)).unwrap();
        append(&dir.0, "line\n");
        assert_eq!(std::fs::read_to_string(&elsewhere).unwrap(), "mine\n");
    }
}
