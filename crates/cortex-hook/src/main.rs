//! cortex-hook — the relay agents call on every hook event.
//!
//! Contract (see docs/PROTOCOL.md):
//! 1. Read one JSON event from stdin and inject `cortex_agent` (from `--agent`).
//! 2. Forward it, newline-terminated, to the Ferlo endpoint.
//! 3. For blocking events (a `PermissionRequest`, or the `PreToolUse` of
//!    `AskUserQuestion`), wait for one response line on the same connection
//!    and translate it to the agent's hook output.
//! 4. **Never block the agent on a failure**: if Ferlo is absent, slow or
//!    confusing, exit with code 0 and no output, so the agent proceeds exactly
//!    as if no hook was installed.
//! 5. **Block only what you chose** (#14): before a tool runs, the protection's
//!    notes, read from Ferlo's own folder, may deny it or have the agent ask;
//!    anything that cannot be read is no decision, as in 4.

mod guard;

use std::io::Read;
use std::time::Duration;

use serde_json::Value;

/// How long we wait for the user's decision before giving up (the agent's own
/// terminal then takes over). Long enough to read a multi-question card;
/// "Answer in terminal" hands it back sooner. Must stay below the `timeout`
/// the installer writes for blocking hooks (120 s).
const DECISION_TIMEOUT: Duration = Duration::from_secs(110);
/// A permission of a request asked from the island (ADR 0006): the app itself
/// answers "no" after 9 minutes (`ferlo_core::requests::CARD_WAIT_MS`), so
/// the relay waits a little longer. Must stay below the hook timeout Ferlo
/// gives Claude Code for that run (`ferlo_core::hooks::REQUEST_TIMEOUT`, 600 s).
const REQUEST_DECISION_TIMEOUT: Duration = Duration::from_secs(570);
/// How the relay marks the event it sends with the protection's verdict; never the payload's.
const PROTECTION_MARK: &str = "cortex_protection";
/// What a run Ferlo started carries (`ferlo_core::requests::ENV_VAR`).
const REQUEST_ENV: &str = "CORTEX_REQUEST";
/// The project Claude Code gives its hooks (#256).
const PROJECT_ENV: &str = "CLAUDE_PROJECT_DIR";
/// `ferlo_core::event::DEFAULT_AGENT`: an event without `--agent` is Claude Code's.
const CLAUDE_AGENT: &str = "claude-code";
/// Connect/write budget. If the app is running, this is milliseconds; if it is
/// not, connecting fails instantly anyway.
const IO_TIMEOUT: Duration = Duration::from_secs(2);
/// Stdin larger than this is hostile or broken. The same cap applies to the
/// line sent: it is `ferlo_core::event::MAX_EVENT_BYTES`, what the app accepts.
const MAX_STDIN: usize = 1_000_000;

fn main() {
    // Nothing in here may fail loudly: any problem means "behave as if Ferlo
    // did not exist".
    let _ = run();
}

/// The project to name in the event (#256): Claude Code's alone, so neither
/// with another agent's `--agent` nor with an invalid one, though an agent
/// started from inside Claude Code inherits its variable all the same.
fn project_dir(args: &[String], agent: Option<&str>, dir: Option<String>) -> Option<String> {
    dir.filter(|d| claude_code(args, agent) && !d.is_empty())
}

/// Surely Claude Code's: no `--agent`, or `--agent claude-code`.
fn claude_code(args: &[String], agent: Option<&str>) -> bool {
    agent.map_or(!args.iter().any(|a| a == "--agent"), |a| a == CLAUDE_AGENT)
}

fn run() -> Option<()> {
    // `args()` panics on an argument that is not UTF-8; such a name is invalid anyway.
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.into_string().unwrap_or_default())
        .collect();
    let agent = parse_agent_arg(args.iter().cloned());
    let project = project_dir(&args, agent.as_deref(), std::env::var(PROJECT_ENV).ok());
    let request = parse_request_arg(args.iter().cloned());
    let decision_timeout = if request.is_some() {
        REQUEST_DECISION_TIMEOUT
    } else {
        DECISION_TIMEOUT
    };

    // One deadline for everything (stdin, connect, write, the decision), on
    // every platform: no read or connect below can outlive it. Exiting here
    // is the contract's "exit 0 with no output".
    std::thread::spawn(move || {
        std::thread::sleep(decision_timeout + IO_TIMEOUT);
        std::process::exit(0);
    });

    let mut raw = String::new();
    std::io::stdin()
        .take(MAX_STDIN as u64 + 1)
        .read_to_string(&mut raw)
        .ok()?;
    if raw.len() > MAX_STDIN {
        return None;
    }
    let marked_run = std::env::var(REQUEST_ENV).is_ok_and(|v| is_request_id(&v));
    let silent = stays_silent(marked_run, request.as_deref());

    let mut event: Value = serde_json::from_str(&raw).ok()?;
    // Only Claude Code's: no other agent's hooks are Ferlo's yet (#14).
    let guarded = claude_code(&args, agent.as_deref())
        .then(|| guard::check(&event, project.as_deref(), now_ms(), !silent, marked_run))
        .flatten();
    // Silent, the notes still hold: a Claude Code started inside a Ferlo
    // run has only these hooks, not the run's own. Said, not told to Ferlo
    // nor logged: the run's own relay does that for the run's events.
    if silent {
        if let Some(output) = guarded.as_ref().and_then(guarded_output) {
            println!("{output}");
        }
        return None;
    }
    let obj = event.as_object_mut()?;

    if let Some(name) = agent {
        obj.insert("cortex_agent".into(), Value::String(name));
    }
    if let Some(id) = request {
        obj.insert("cortex_request".into(), Value::String(id));
    }
    // The relay's to name, never the payload's.
    obj.remove("cortex_project");
    if let Some(dir) = project {
        obj.insert("cortex_project".into(), Value::String(dir));
    }
    obj.remove(PROTECTION_MARK);
    if let Some(guarded) = &guarded {
        obj.insert(PROTECTION_MARK.into(), Value::String(guarded.mark().into()));
        // Said before anything can wait: the decision holds with Ferlo closed.
        if let Some(output) = guarded_output(guarded) {
            println!("{output}");
        }
        guarded.record();
    }

    let blocking = blocking_kind(&event);
    let line = outgoing_line(&mut event)?;

    let response = transport::send(&line, blocking.is_some(), decision_timeout)?;

    if let Some(kind) = blocking {
        let response: Value = serde_json::from_str(response?.trim()).ok()?;
        if let Some(output) = hook_output(kind, &event, &response) {
            println!("{output}");
        }
    }
    Some(())
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// `--agent <name>` → validated agent name. Anything invalid is ignored.
fn parse_agent_arg(mut args: impl Iterator<Item = String>) -> Option<String> {
    while let Some(arg) = args.next() {
        if arg == "--agent" {
            let name = args.next()?;
            let valid = !name.is_empty()
                && name.len() <= 24
                && name
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
            return valid.then_some(name);
        }
    }
    None
}

/// `--request <id>`: Ferlo's own hook for a request asked from the island
/// (ADR 0006). Only an id shaped as `ferlo_core::requests::is_request_id`
/// wants it (a lower-case UUID); anything else is ignored.
fn parse_request_arg(mut args: impl Iterator<Item = String>) -> Option<String> {
    while let Some(arg) = args.next() {
        if arg == "--request" {
            let id = args.next()?;
            return is_request_id(&id).then_some(id);
        }
    }
    None
}

/// Must stay in sync with `ferlo_core::requests::is_request_id`.
fn is_request_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_digit() || (b'a'..=b'f').contains(&b),
        })
}

/// Inside a run Ferlo started, the hooks you installed stay silent: Ferlo
/// gave that run its own (`--request`), which carry each event once. Silent
/// is not unguarded: a blocking note still answers.
fn stays_silent(marked_run: bool, request: Option<&str>) -> bool {
    marked_run && request.is_none()
}

/// The two events where the agent waits for the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Blocking {
    /// `PermissionRequest`: allow or deny a tool call.
    Permission,
    /// `PreToolUse` of `AskUserQuestion`: answer a question.
    Question,
}

/// Must stay in sync with `ferlo_core::HookEvent::is_blocking`, and with
/// what `HookEvent::parse` accepts: an event the app refuses (no session)
/// would leave the agent waiting for an answer that never comes (#245).
fn blocking_kind(event: &Value) -> Option<Blocking> {
    event
        .get("session_id")?
        .as_str()
        .filter(|id| !id.is_empty())?;
    let name = event.get("hook_event_name")?.as_str()?;
    let tool = event.get("tool_name").and_then(Value::as_str);
    match (name, tool) {
        ("PermissionRequest", _) => Some(Blocking::Permission),
        ("PreToolUse", Some("AskUserQuestion")) => Some(Blocking::Question),
        _ => None,
    }
}

/// The line for the app, or `None` when it would be dropped there for its
/// size: better to hand the request to the terminal now than to wait for a
/// card that will never appear. The project the relay named goes first: the
/// event matters more than its badge (#256).
fn outgoing_line(event: &mut Value) -> Option<String> {
    let mut line = serde_json::to_string(event).ok()?;
    if line.len() > MAX_STDIN {
        event.as_object_mut()?.remove("cortex_project")?;
        return outgoing_line(event);
    }
    line.push('\n');
    Some(line)
}

/// Translate Ferlo's response line into the agent's hook output, following
/// the Claude Code hooks reference (code.claude.com/docs/en/hooks). This and
/// [`guarded_output`] are the only places that encode those schemas.
///
/// `None` means "print nothing": the agent asks in its own terminal, which is
/// always a safe outcome. That is what happens for `ask` and for anything
/// malformed.
fn hook_output(kind: Blocking, event: &Value, response: &Value) -> Option<Value> {
    let decision = response.get("decision")?.as_str()?;
    match (kind, decision) {
        (Blocking::Permission, "allow") => Some(serde_json::json!({
            "hookSpecificOutput": {
                "hookEventName": "PermissionRequest",
                "decision": { "behavior": "allow" }
            }
        })),
        (Blocking::Permission, "deny") => Some(serde_json::json!({
            "hookSpecificOutput": {
                "hookEventName": "PermissionRequest",
                "decision": { "behavior": "deny", "message": "Denied from Ferlo." }
            }
        })),
        (Blocking::Question, "allow") => {
            // The tool only runs without prompting when the original
            // `questions` are echoed back together with the `answers`.
            let questions = event.get("tool_input")?.get("questions")?;
            let answers = response.get("answers")?.as_object()?;
            if answers.is_empty() || !answers.values().all(Value::is_string) {
                return None;
            }
            Some(serde_json::json!({
                "hookSpecificOutput": {
                    "hookEventName": "PreToolUse",
                    "permissionDecision": "allow",
                    "updatedInput": { "questions": questions, "answers": answers }
                }
            }))
        }
        _ => None,
    }
}

/// The protection's verdict as a `PreToolUse` decision ("PreToolUse decision
/// control" in the hooks reference): `deny` stops the call and its reason is
/// shown to the agent; `ask` is the agent's own permission prompt, its reason
/// shown to you. A permission the notes hold prints nothing: the app reads
/// its mark.
fn guarded_output(guarded: &guard::Guarded) -> Option<Value> {
    let (decision, reason) = match guarded {
        guard::Guarded::Deny { reason, .. } => ("deny", reason),
        guard::Guarded::Ask { reason } => ("ask", reason),
        guard::Guarded::Held(_) => return None,
    };
    Some(serde_json::json!({
        "hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": decision,
            "permissionDecisionReason": reason
        }
    }))
}

/// Platform transport. Returns `Some(response)` on success; the inner Option
/// is the decision line (only read for blocking sends).
mod transport {
    use super::IO_TIMEOUT;
    use std::io::{BufRead, BufReader};
    use std::time::Duration;

    /// Send one line; optionally read one line back, waiting up to `wait`.
    pub fn send(line: &str, read_response: bool, wait: Duration) -> Option<Option<String>> {
        let stream = connect()?;
        send_on(stream, line, read_response, wait)
    }

    fn send_on<S: std::io::Read + std::io::Write + SetTimeouts>(
        mut stream: S,
        line: &str,
        read_response: bool,
        wait: Duration,
    ) -> Option<Option<String>> {
        stream.set_write_deadline(IO_TIMEOUT);
        stream.write_all(line.as_bytes()).ok()?;
        stream.flush().ok()?;

        if !read_response {
            return Some(None);
        }
        stream.set_read_deadline(wait);
        let mut reader = BufReader::new(stream);
        let mut response = String::new();
        reader.read_line(&mut response).ok()?;
        if response.is_empty() {
            return None;
        }
        Some(Some(response))
    }

    pub trait SetTimeouts {
        fn set_read_deadline(&mut self, d: std::time::Duration);
        fn set_write_deadline(&mut self, d: std::time::Duration);
    }

    #[cfg(unix)]
    fn connect() -> Option<std::os::unix::net::UnixStream> {
        std::os::unix::net::UnixStream::connect(super::endpoint::path()).ok()
    }

    #[cfg(unix)]
    impl SetTimeouts for std::os::unix::net::UnixStream {
        fn set_read_deadline(&mut self, d: std::time::Duration) {
            let _ = self.set_read_timeout(Some(d));
        }
        fn set_write_deadline(&mut self, d: std::time::Duration) {
            let _ = self.set_write_timeout(Some(d));
        }
    }

    #[cfg(windows)]
    fn connect() -> Option<std::fs::File> {
        // Named pipes accept plain file opens on the client side. Opening fails
        // instantly when the pipe (the app) does not exist.
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(super::endpoint::path())
            .ok()
    }

    #[cfg(windows)]
    impl SetTimeouts for std::fs::File {
        // Pipe reads honor the server's lifetime; Ferlo answers or closes.
        fn set_read_deadline(&mut self, _d: std::time::Duration) {}
        fn set_write_deadline(&mut self, _d: std::time::Duration) {}
    }
}

/// Endpoint resolution. `CORTEX_SOCKET` always wins (SSH tunnels, tests).
mod endpoint {
    use std::path::PathBuf;

    /// As `home` in src-tauri/src/hooks.rs.
    pub fn home() -> Option<String> {
        std::env::var("HOME")
            .or_else(|_| std::env::var("USERPROFILE"))
            .ok()
            .filter(|h| !h.is_empty())
    }

    /// Ferlo's data folder: must stay in sync with `data_dir` in src-tauri/src/hooks.rs.
    #[cfg(target_os = "macos")]
    pub fn data_dir() -> Option<PathBuf> {
        Some(
            PathBuf::from(home()?)
                .join("Library")
                .join("Application Support")
                .join("Cortex"),
        )
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    pub fn data_dir() -> Option<PathBuf> {
        match std::env::var_os("XDG_DATA_HOME").filter(|d| !d.is_empty()) {
            Some(dir) => Some(PathBuf::from(dir).join("cortex")),
            None => Some(
                PathBuf::from(home()?)
                    .join(".local")
                    .join("share")
                    .join("cortex"),
            ),
        }
    }

    #[cfg(windows)]
    pub fn data_dir() -> Option<PathBuf> {
        // The Microsoft Store's copy keeps its folder elsewhere (#340).
        let relay = std::env::current_exe().ok();
        if let Some(dir) = relay.as_deref().and_then(ferlo_core::store::folder_of) {
            return Some(dir.to_path_buf());
        }
        match std::env::var_os("LOCALAPPDATA").filter(|d| !d.is_empty()) {
            Some(dir) => Some(PathBuf::from(dir).join("Cortex")),
            None => Some(
                PathBuf::from(home()?)
                    .join("AppData")
                    .join("Local")
                    .join("Cortex"),
            ),
        }
    }

    pub fn path() -> String {
        if let Ok(p) = std::env::var("CORTEX_SOCKET") {
            if !p.is_empty() {
                return p;
            }
        }
        default_path()
    }

    #[cfg(target_os = "macos")]
    fn default_path() -> String {
        let home = std::env::var("HOME").unwrap_or_default();
        format!("{home}/Library/Application Support/Cortex/cortex.sock")
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    fn default_path() -> String {
        match std::env::var("XDG_RUNTIME_DIR") {
            Ok(dir) if !dir.is_empty() => format!("{dir}/cortex.sock"),
            _ => {
                let home = std::env::var("HOME").unwrap_or_default();
                format!("{home}/.cortex/cortex.sock")
            }
        }
    }

    #[cfg(windows)]
    fn default_path() -> String {
        let user = std::env::var("USERNAME").unwrap_or_else(|_| "default".into());
        format!(r"\\.\pipe\cortex-{user}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_arg_is_a_lower_case_uuid_or_nothing() {
        let id = "0b5a7c1e-3f2d-4a6b-8c9d-0e1f2a3b4c5d";
        let parse = |args: &[&str]| parse_request_arg(args.iter().map(|s| s.to_string()));
        assert_eq!(parse(&["--request", id]), Some(id.into()));
        assert_eq!(parse(&["--agent", "x", "--request", id]), Some(id.into()));
        assert_eq!(parse(&["--request", &id.to_uppercase()]), None);
        assert_eq!(
            parse(&["--request", "0b5a7c1e-3f2d-4a6b-8c9d-0e1f2a3b4c5"]),
            None
        );
        assert_eq!(
            parse(&["--request", "0b5a7c1e;3f2d-4a6b-8c9d-0e1f2a3b4c5d"]),
            None
        );
        assert_eq!(parse(&["--request"]), None);
        assert_eq!(parse(&[]), None);
    }

    #[test]
    fn inside_a_run_ferlo_started_only_its_own_hooks_speak() {
        let id = Some("0b5a7c1e-3f2d-4a6b-8c9d-0e1f2a3b4c5d");
        assert!(is_request_id("0b5a7c1e-3f2d-4a6b-8c9d-0e1f2a3b4c5d"));
        assert!(!is_request_id("1"));
        assert!(stays_silent(true, None));
        assert!(!stays_silent(true, id));
        assert!(!stays_silent(false, None));
        assert!(!stays_silent(false, id));
        assert!(REQUEST_DECISION_TIMEOUT > DECISION_TIMEOUT);
        assert!(REQUEST_DECISION_TIMEOUT.as_secs() + IO_TIMEOUT.as_secs() < 600);
    }

    #[test]
    fn only_claude_codes_project_is_named() {
        let dir = || Some("/work/app".to_owned());
        let named = |args: &[&str], dir: Option<String>| {
            let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
            project_dir(&args, parse_agent_arg(args.iter().cloned()).as_deref(), dir)
        };
        assert_eq!(named(&[], dir()).as_deref(), Some("/work/app"));
        assert_eq!(
            named(&["--agent", "claude-code"], dir()).as_deref(),
            Some("/work/app")
        );
        assert_eq!(named(&["--agent", "codex"], dir()), None);
        // An invalid name is not Claude Code's, though the app reads it as such.
        assert_eq!(named(&["--agent", "Bad Name"], dir()), None);
        assert_eq!(named(&[], Some(String::new())), None);
        assert_eq!(named(&[], None), None);
    }

    #[test]
    fn agent_arg_is_validated() {
        let parse = |args: &[&str]| parse_agent_arg(args.iter().map(|s| s.to_string()));
        assert_eq!(parse(&["--agent", "my-tool"]), Some("my-tool".into()));
        assert_eq!(parse(&["--agent", "BAD"]), None);
        assert_eq!(parse(&["--agent"]), None);
        assert_eq!(parse(&[]), None);
        assert_eq!(
            parse(&["--other", "x", "--agent", "ok2"]),
            Some("ok2".into())
        );
    }

    #[test]
    fn only_approvals_and_questions_block() {
        let kind = |json: &str| blocking_kind(&serde_json::from_str(json).unwrap());
        assert_eq!(
            kind(r#"{"hook_event_name":"PermissionRequest","session_id":"s"}"#),
            Some(Blocking::Permission)
        );
        assert_eq!(
            kind(
                r#"{"hook_event_name":"PreToolUse","tool_name":"AskUserQuestion","session_id":"s"}"#
            ),
            Some(Blocking::Question)
        );
        assert_eq!(
            kind(r#"{"hook_event_name":"PreToolUse","tool_name":"Bash","session_id":"s"}"#),
            None
        );
        assert_eq!(kind(r#"{"hook_event_name":"Stop","session_id":"s"}"#), None);
        // The app refuses an event with no session: nothing would answer it.
        assert_eq!(kind(r#"{"hook_event_name":"PermissionRequest"}"#), None);
        assert_eq!(
            kind(r#"{"hook_event_name":"PermissionRequest","session_id":""}"#),
            None
        );
        assert_eq!(
            kind(r#"{"hook_event_name":"PermissionRequest","session_id":7}"#),
            None
        );
    }

    #[test]
    fn permission_output_follows_the_hooks_reference() {
        let event = serde_json::json!({});
        let out = |d: &str| {
            hook_output(
                Blocking::Permission,
                &event,
                &serde_json::json!({ "decision": d }),
            )
        };
        assert_eq!(
            out("allow").unwrap()["hookSpecificOutput"]["decision"]["behavior"],
            "allow"
        );
        assert_eq!(
            out("deny").unwrap()["hookSpecificOutput"]["decision"]["behavior"],
            "deny"
        );
        // `ask` and anything unexpected print nothing: the terminal decides.
        assert!(out("ask").is_none());
        assert!(out("yes").is_none());
    }

    #[test]
    fn the_protections_verdict_follows_the_pre_tool_use_reference() {
        let deny = guard::Guarded::Deny {
            reason: "no".into(),
            line: None,
            dir: std::path::PathBuf::new(),
        };
        let out = guarded_output(&deny).unwrap();
        let specific = &out["hookSpecificOutput"];
        assert_eq!(specific["hookEventName"], "PreToolUse");
        assert_eq!(specific["permissionDecision"], "deny");
        assert_eq!(specific["permissionDecisionReason"], "no");
        let ask = guard::Guarded::Ask {
            reason: "sure?".into(),
        };
        assert_eq!(
            guarded_output(&ask).unwrap()["hookSpecificOutput"]["permissionDecision"],
            "ask"
        );
        let held = guard::Guarded::Held(ferlo_core::protection::Level::Ask);
        assert!(guarded_output(&held).is_none());
    }

    #[test]
    fn question_output_echoes_questions_with_answers() {
        let event = serde_json::json!({
            "tool_input": { "questions": [{ "question": "Which framework?" }] }
        });
        let response = serde_json::json!({
            "decision": "allow",
            "answers": { "Which framework?": "React" }
        });
        let out = hook_output(Blocking::Question, &event, &response).unwrap();
        let specific = &out["hookSpecificOutput"];
        assert_eq!(specific["hookEventName"], "PreToolUse");
        assert_eq!(specific["permissionDecision"], "allow");
        assert_eq!(
            specific["updatedInput"]["questions"],
            event["tool_input"]["questions"]
        );
        assert_eq!(
            specific["updatedInput"]["answers"]["Which framework?"],
            "React"
        );

        // An allow without answers must not let the tool run unanswered.
        let bare = serde_json::json!({ "decision": "allow" });
        assert!(hook_output(Blocking::Question, &event, &bare).is_none());
        let ask = serde_json::json!({ "decision": "ask" });
        assert!(hook_output(Blocking::Question, &event, &ask).is_none());
    }

    #[test]
    fn a_line_the_app_would_drop_is_not_sent() {
        let padded = |len: usize| {
            let event = serde_json::json!({ "hook_event_name": "Stop", "pad": "" });
            let empty = serde_json::to_string(&event).unwrap().len();
            serde_json::json!({ "hook_event_name": "Stop", "pad": "x".repeat(len - empty) })
        };
        let line = outgoing_line(&mut padded(MAX_STDIN)).unwrap();
        assert_eq!(line.len(), MAX_STDIN + 1); // the newline is not part of the event
        assert!(outgoing_line(&mut padded(MAX_STDIN + 1)).is_none());
        // At the cap, the event goes without the project the relay named.
        let mut named = padded(MAX_STDIN);
        named["cortex_project"] = serde_json::json!("/work/app");
        let line = outgoing_line(&mut named).unwrap();
        assert_eq!(line.len(), MAX_STDIN + 1);
        assert!(!line.contains("cortex_project"));
    }

    #[cfg(unix)]
    #[test]
    fn end_to_end_against_a_fake_server() {
        use std::io::{BufRead, BufReader, Write};
        use std::os::unix::net::UnixListener;

        let dir = std::env::temp_dir().join(format!("ferlo-hook-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let sock = dir.join("test.sock");
        let listener = UnixListener::bind(&sock).unwrap();

        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let mut stream = stream;
            stream.write_all(b"{\"decision\":\"allow\"}\n").unwrap();
            line
        });

        std::env::set_var("CORTEX_SOCKET", sock.to_str().unwrap());
        let event = "{\"hook_event_name\":\"PermissionRequest\",\"session_id\":\"s\"}\n";
        let response = transport::send(event, true, DECISION_TIMEOUT)
            .unwrap()
            .unwrap();
        assert!(response.contains("\"allow\""));

        let received = server.join().unwrap();
        assert!(received.contains("PermissionRequest"));
        std::env::remove_var("CORTEX_SOCKET");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn absent_app_fails_fast_and_quiet() {
        std::env::set_var("CORTEX_SOCKET", "/nonexistent/cortex.sock");
        let started = std::time::Instant::now();
        assert!(transport::send("{}\n", false, DECISION_TIMEOUT).is_none());
        assert!(started.elapsed() < std::time::Duration::from_millis(50));
        std::env::remove_var("CORTEX_SOCKET");
    }
}
