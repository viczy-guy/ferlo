use super::*;
use serde_json::{json, Value};

const FOLDER: &str = "/home/ana/loja";

/// A history's entries alone, without what each did.
struct Lined {
    entries: Vec<Entry>,
    earlier: u32,
}

fn lined(history: History) -> Lined {
    Lined {
        entries: history.entries.into_iter().map(|s| s.entry).collect(),
        earlier: history.earlier,
    }
}

fn claude_steps(wanted: u32, lines: &[Value]) -> History {
    let mut scan = HistoryScan::new(wanted);
    for line in lines {
        scan.feed_claude(line.to_string().as_bytes());
    }
    scan.history()
}

fn codex_steps(lines: &[Value]) -> History {
    let mut scan = HistoryScan::new(30);
    for line in lines {
        scan.feed_codex(line.to_string().as_bytes());
    }
    scan.history()
}

fn claude(wanted: u32, lines: &[Value]) -> Lined {
    lined(claude_steps(wanted, lines))
}

fn codex(lines: &[Value]) -> Lined {
    lined(codex_steps(lines))
}

fn you(content: Value) -> Value {
    json!({"type": "user", "cwd": FOLDER, "message": {"role": "user", "content": content}})
}

fn it(content: Value) -> Value {
    json!({"type": "assistant", "cwd": FOLDER, "message": {"role": "assistant", "content": content}})
}

fn call(id: &str, name: &str, input: Value) -> Value {
    it(json!([{"type": "tool_use", "id": id, "name": name, "input": input}]))
}

fn answer(id: &str, error: bool, text: &str, outcome: Value) -> Value {
    let mut line = you(
        json!([{"type": "tool_result", "tool_use_id": id, "is_error": error, "content": text}]),
    );
    line["toolUseResult"] = outcome;
    line
}

fn ran(did: Did, what: &str, ok: Option<bool>) -> Entry {
    tool(did, what.into(), ok, None)
}

fn agent(text: &str) -> Entry {
    Entry::Agent { text: text.into() }
}

fn said(text: &str) -> Entry {
    Entry::You {
        text: text.into(),
        image: false,
    }
}

#[test]
fn a_claude_history_shows_your_words_its_answers_and_each_tool_on_a_line() {
    let history = claude(
        30,
        &[
            you(json!([
                {"type": "text", "text": "<ide_opened_file>The user opened cart.ts</ide_opened_file>"},
                {"type": "text", "text": "Fix the shipping test"}
            ])),
            it(
                json!([{"type": "thinking", "thinking": "…"}, {"type": "text", "text": "Looking."}]),
            ),
            call(
                "t1",
                "Read",
                json!({"file_path": format!("{FOLDER}/src/cart.ts")}),
            ),
            answer(
                "t1",
                false,
                "1 export…",
                json!({"type": "text", "file": {}}),
            ),
            call(
                "t2",
                "Bash",
                json!({"command": "npm test\nnpm run lint", "description": "Run"}),
            ),
            answer(
                "t2",
                true,
                "Exit code 1\n\nFAIL cart.spec.ts\n  expected 0\n  more",
                json!("Error: Exit code 1"),
            ),
            call(
                "t3",
                "Edit",
                json!({"file_path": format!("{FOLDER}/src/cart.ts"), "old_string": "a", "new_string": "b"}),
            ),
            answer(
                "t3",
                false,
                "ok",
                json!({"filePath": "x", "originalFile": "big", "structuredPatch": [
                    {"oldStart": 1, "lines": [" a", "-b", "+c", "+d", "\\ No newline"]}
                ]}),
            ),
            call(
                "t4",
                "Write",
                json!({"file_path": "/tmp/notes.md", "content": "a\nb\nc"}),
            ),
            answer(
                "t4",
                false,
                "ok",
                json!({"type": "create", "content": "a\nb\nc", "structuredPatch": []}),
            ),
            call("t5", "mcp__jira__search", json!({"query": 42})),
            json!({"type": "assistant", "isApiErrorMessage": true, "message": {"content": [{"type": "text", "text": "API Error: 529 overloaded"}]}}),
            it(json!([{"type": "text", "text": "  Fixed:\n\tthe zone\u{7} table.  "}])),
        ],
    );
    let edited = Tool {
        added: 2,
        removed: 1,
        ..match ran(Did::Edited, "src/cart.ts", Some(true)) {
            Entry::Tool(t) => t,
            _ => unreachable!(),
        }
    };
    let created = Tool {
        added: 3,
        ..match ran(Did::Created, "/tmp/notes.md", Some(true)) {
            Entry::Tool(t) => t,
            _ => unreachable!(),
        }
    };
    assert_eq!(
        history.entries,
        vec![
            said("Fix the shipping test"),
            agent("Looking."),
            ran(Did::Read, "src/cart.ts", Some(true)),
            tool(
                Did::Ran,
                "npm test …".into(),
                Some(false),
                Some("Exit code 1 · FAIL cart.spec.ts · expected 0".into())
            ),
            Entry::Tool(edited),
            Entry::Tool(created),
            ran(Did::Used, "mcp__jira__search", None),
            Entry::Error {
                text: "API Error: 529 overloaded".into()
            },
            agent("Fixed:\n\tthe zone table."),
        ]
    );
    assert_eq!(history.earlier, 0);
}

#[test]
fn what_you_allowed_on_its_card_and_what_you_wrote_while_it_worked_are_shown() {
    let decision = |id: &str, decision: &str, event: &str| json!({"type": "attachment", "attachment": {"type": "hook_permission_decision", "decision": decision, "toolUseID": id, "hookEvent": event}});
    let queued = |mode: &str, meta: bool, prompt: &str| json!({"type": "attachment", "attachment": {"type": "queued_command", "commandMode": mode, "isMeta": meta, "prompt": prompt}});
    let history = claude(
        30,
        &[
            you(json!("Clean the build")),
            call("a", "Bash", json!({"command": "rm -rf dist"})),
            decision("a", "allow", "PermissionRequest"),
            answer("a", false, "", json!({"stdout": "", "stderr": ""})),
            call("b", "Bash", json!({"command": "rm -rf /"})),
            answer(
                "b",
                true,
                "Permission to use Bash has been denied.",
                json!("Error"),
            ),
            decision("b", "deny", "PermissionRequest"),
            call("c", "Bash", json!({"command": "ls"})),
            decision("c", "allow", "PreToolUse"),
            queued("prompt", false, "Also the cache"),
            queued("prompt", true, "<system-reminder>x</system-reminder>"),
            queued(
                "task-notification",
                false,
                "<task-notification>done</task-notification>",
            ),
        ],
    );
    let asked = |entry: Entry, asked: Option<bool>| match entry {
        Entry::Tool(tool) => Entry::Tool(Tool { asked, ..tool }),
        other => other,
    };
    assert_eq!(
        history.entries,
        vec![
            said("Clean the build"),
            asked(ran(Did::Ran, "rm -rf dist", Some(true)), Some(true)),
            // Refused: no failure line of its own.
            asked(ran(Did::Ran, "rm -rf /", Some(false)), Some(false)),
            // Another hook's say is not yours.
            ran(Did::Ran, "ls", None),
            said("Also the cache"),
        ]
    );
}

#[test]
fn a_helper_is_one_block_with_what_it_was_asked_and_its_steps() {
    let history = claude(
        30,
        &[
            you(json!("Audit both accounts")),
            call(
                "h1",
                "Agent",
                json!({"subagent_type": "Explore", "description": "Find the network module", "prompt": "long"}),
            ),
            answer(
                "h1",
                false,
                "found",
                json!({"status": "completed", "agentId": "a1", "totalToolUseCount": 7, "content": [{"type": "text", "text": "x"}]}),
            ),
            call(
                "h2",
                "Task",
                json!({"description": "Watch the build", "run_in_background": true}),
            ),
            answer(
                "h2",
                false,
                "launched",
                json!({"status": "async_launched", "agentId": "a2"}),
            ),
            // An older version: no status, done once answered.
            call("h3", "Task", json!({"description": "Count the tests"})),
            answer("h3", false, "42", json!({"agentId": "a3"})),
            // Its own lines, from older versions: its block says them.
            json!({"type": "assistant", "isSidechain": true, "message": {"content": [{"type": "text", "text": "helper words"}]}}),
        ],
    );
    assert_eq!(
        history.entries,
        vec![
            said("Audit both accounts"),
            Entry::Helper {
                name: "Explore".into(),
                ask: "Find the network module".into(),
                steps: Some(7),
                ok: Some(true)
            },
            Entry::Helper {
                name: "general-purpose".into(),
                ask: "Watch the build".into(),
                steps: None,
                ok: None
            },
            Entry::Helper {
                name: "general-purpose".into(),
                ask: "Count the tests".into(),
                steps: None,
                ok: Some(true)
            },
        ]
    );
}

#[test]
fn a_command_gone_on_in_the_background_has_no_answer_yet() {
    let history = claude(
        30,
        &[
            you(json!("Run the server")),
            call("b1", "Bash", json!({"command": "npm run dev"})),
            answer(
                "b1",
                false,
                "Command running in background",
                json!({"stdout": "", "stderr": "", "interrupted": false, "backgroundTaskId": "bg1", "timedOutAfterMs": 120000}),
            ),
            call("b2", "Bash", json!({"command": "npm test"})),
            answer(
                "b2",
                true,
                "failed",
                json!({"stdout": "", "stderr": "", "backgroundTaskId": "bg2"}),
            ),
        ],
    );
    assert_eq!(
        history.entries[1..],
        [
            ran(Did::Ran, "npm run dev", None),
            tool(
                Did::Ran,
                "npm test".into(),
                Some(false),
                Some("failed".into())
            ),
        ]
    );
}

#[test]
fn a_long_run_of_tools_with_no_word_between_keeps_its_last_ones() {
    let mut lines = vec![you(json!("Fix every test"))];
    for n in 0..120 {
        lines.push(call(
            &format!("r{n}"),
            "Bash",
            json!({"command": format!("step {n}")}),
        ));
    }
    let history = claude(2, &lines);
    assert_eq!(history.entries.len(), 2 * PER_MESSAGE);
    assert_eq!(history.entries[0], ran(Did::Ran, "step 20", None));
    // Your message went with the oldest of them: counted among the earlier ones.
    assert_eq!(history.earlier, 1);
}

#[test]
fn only_the_last_messages_are_kept_and_the_earlier_ones_counted() {
    let mut lines = Vec::new();
    for n in 1..=4 {
        lines.push(you(json!(format!("ask {n}"))));
        lines.push(call(
            &format!("t{n}"),
            "Bash",
            json!({"command": format!("step {n}")}),
        ));
        lines.push(it(json!([{"type": "text", "text": format!("done {n}")}])));
    }
    // An answer to a tool let go: nothing to mark.
    lines.push(answer("t1", false, "late", json!({})));
    lines.push(answer("t4", false, "ok", json!({})));
    let history = claude(3, &lines);
    assert_eq!(
        history.entries,
        vec![
            agent("done 3"),
            said("ask 4"),
            ran(Did::Ran, "step 4", Some(true)),
            agent("done 4"),
        ]
    );
    assert_eq!(history.earlier, 5);
    // All of it, when it fits.
    let all = claude(100, &lines);
    assert_eq!((all.entries.len(), all.earlier), (12, 0));
}

#[test]
fn the_pull_request_shows_once_and_odd_lines_are_skipped() {
    let link = json!({"type": "pr-link", "prNumber": 252, "prRepository": "ana/loja", "prUrl": "https://github.com/ana/loja/pull/252"});
    let mut scan = HistoryScan::new(30);
    for line in [
        b"{not json".to_vec(),
        b"[1, 2]".to_vec(),
        json!({"type": "user", "message": {"content": {"odd": true}}}).to_string().into_bytes(),
        json!({"type": "assistant", "message": {"content": [7, "x", {"type": "text", "text": "Opened."}]}}).to_string().into_bytes(),
        link.to_string().into_bytes(),
        link.to_string().into_bytes(),
        json!({"type": "pr-link", "prNumber": 1, "prRepository": "x/y", "prUrl": "https://evil.example/pull/1"}).to_string().into_bytes(),
        json!({"type": "attachment", "attachment": "plain"}).to_string().into_bytes(),
    ] {
        scan.feed_claude(&line);
    }
    assert_eq!(
        lined(scan.history()).entries,
        vec![
            agent("Opened."),
            Entry::Pull(Pull {
                repo: "ana/loja".into(),
                number: 252,
                url: "https://github.com/ana/loja/pull/252".into()
            }),
        ]
    );
}

#[test]
fn a_codex_history_folds_its_commands_and_file_changes() {
    let item = |item: Value| json!({"type": "event_msg", "payload": {"type": "item_completed", "item": item}});
    let history = codex(&[
        json!({"type": "session_meta", "payload": {"id": "019a", "cwd": FOLDER}}),
        item(
            json!({"type": "UserMessage", "content": [{"type": "text", "text": "Why does the build fail?", "text_elements": []}, {"type": "local_image", "path": "/tmp/a.png"}]}),
        ),
        item(
            json!({"type": "AgentMessage", "phase": "commentary", "content": [{"type": "Text", "text": "Reading."}]}),
        ),
        item(
            json!({"type": "CommandExecution", "command": ["/bin/zsh", "-lc", "sed -n 1,80p src/app.ts"], "parsed_cmd": [{"type": "read", "cmd": "sed", "name": "app.ts", "path": format!("{FOLDER}/src/app.ts")}], "status": "completed", "exit_code": 0, "aggregated_output": "…"}),
        ),
        item(
            json!({"type": "CommandExecution", "command": ["/bin/zsh", "-lc", "npm run build"], "parsed_cmd": [{"type": "unknown", "cmd": "npm run build"}], "status": "failed", "exit_code": 2, "aggregated_output": "\nerror TS2304: Cannot find name 'x'.\n"}),
        ),
        item(
            json!({"type": "FileChange", "status": "completed", "changes": {
                format!("{FOLDER}/src/app.ts"): {"type": "update", "unified_diff": "--- a/src/app.ts\n+++ b/src/app.ts\n@@ -1,2 +1,3 @@\n-old\n---dashes\n+new\n+more\n+++plus\n", "move_path": null},
                format!("{FOLDER}/src/new.ts"): {"type": "add", "content": "a\nb"},
                format!("{FOLDER}/src/old.ts"): {"type": "delete", "content": "gone"}
            }}),
        ),
        item(
            json!({"type": "McpToolCall", "server": "jira", "tool": "search", "status": "completed", "result": {"content": [], "isError": true}}),
        ),
        item(
            json!({"type": "Extension", "kind": "web.search", "action": {"type": "search", "query": "ts2304", "queries": ["ts2304"]}}),
        ),
        item(json!({"type": "Reasoning", "summary_text": ["thinking"]})),
        item(
            json!({"type": "AgentMessage", "phase": "final_answer", "content": [{"type": "Text", "text": "Fixed the import."}]}),
        ),
        // An older version's events, once the items came: not again.
        json!({"type": "event_msg", "payload": {"type": "agent_message", "message": "Fixed the import."}}),
    ]);
    let counted = |entry: Entry, added: u32, removed: u32| match entry {
        Entry::Tool(tool) => Entry::Tool(Tool {
            added,
            removed,
            ..tool
        }),
        other => other,
    };
    assert_eq!(
        history.entries,
        vec![
            Entry::You {
                text: "Why does the build fail?".into(),
                image: true
            },
            agent("Reading."),
            ran(Did::Read, "src/app.ts", Some(true)),
            tool(
                Did::Ran,
                "npm run build".into(),
                Some(false),
                Some("Exit code 2 · error TS2304: Cannot find name 'x'.".into())
            ),
            counted(ran(Did::Edited, "src/app.ts", Some(true)), 3, 2),
            counted(ran(Did::Created, "src/new.ts", Some(true)), 2, 0),
            ran(Did::Deleted, "src/old.ts", Some(true)),
            ran(Did::Used, "jira.search", Some(false)),
            ran(Did::Searched, "ts2304", Some(true)),
            agent("Fixed the import."),
        ]
    );
    // An older version's file: its messages as events.
    let older = codex(&[
        json!({"type": "event_msg", "payload": {"type": "user_message", "message": "Hello"}}),
        json!({"type": "event_msg", "payload": {"type": "agent_message", "message": "Hi."}}),
        json!({"type": "event_msg", "payload": {"type": "error", "message": "stream disconnected"}}),
    ]);
    assert_eq!(
        older.entries,
        vec![
            said("Hello"),
            agent("Hi."),
            Entry::Error {
                text: "stream disconnected".into()
            }
        ]
    );
}

#[test]
fn the_resume_command_quotes_the_folder_for_the_shell_and_never_passes_an_option() {
    let id = "0b3a6f2e-1c2d-4e5f-8a9b-0c1d2e3f4a5b";
    assert_eq!(
        resume_command(Agent::Claude, "/home/ana/it's $(here)", id, false).as_deref(),
        Some(
            r"cd '/home/ana/it'\''s $(here)' && claude --resume 0b3a6f2e-1c2d-4e5f-8a9b-0c1d2e3f4a5b"
        )
    );
    assert_eq!(
        resume_command(Agent::Codex, "C:\\Users\\ana\\it’s [x]", "019a", true).as_deref(),
        Some("Set-Location -LiteralPath 'C:\\Users\\ana\\it’’s [x]' -ErrorAction Stop; codex resume 019a")
    );
    // No folder: it would go on wherever it is typed.
    assert_eq!(resume_command(Agent::Codex, "", "019a", false), None);
    for bad in ["--dangerously-skip-permissions", "-r", "", "a b", "a;b"] {
        assert_eq!(resume_args(Agent::Claude, bad), None, "{bad}");
        assert_eq!(
            resume_command(Agent::Claude, "/x", bad, false),
            None,
            "{bad}"
        );
    }
    assert_eq!(resume_args(Agent::Codex, "019a"), Some(["resume", "019a"]));
}

fn diff(old: usize, new: usize, lines: &[&str], more: usize) -> Option<Body> {
    Some(Body::Diff {
        hunks: vec![Hunk {
            old,
            new,
            lines: lines.iter().map(|&l| l.into()).collect(),
        }],
        more,
    })
}

fn out(command: Option<&str>, lines: &[&str], more: usize) -> Option<Body> {
    Some(Body::Out {
        command: command.map(Into::into),
        lines: lines.iter().map(|&l| l.into()).collect(),
        more,
    })
}

#[test]
fn each_step_says_when_it_ran_what_it_is_for_and_what_it_did() {
    let at = |mut line: Value, time: &str| {
        line["timestamp"] = json!(time);
        line
    };
    let history = claude_steps(
        30,
        &[
            at(you(json!("Fix it")), "2026-12-25T10:00:00.000Z"),
            at(
                call(
                    "t1",
                    "Bash",
                    json!({"command": "npm test -- cart", "description": "Run the cart tests"}),
                ),
                "2026-12-25T10:00:02.000Z",
            ),
            at(
                answer(
                    "t1",
                    false,
                    "ok 1\nok 2\n\n",
                    json!({"stdout": "ok 1\nok 2"}),
                ),
                "2026-12-25T10:00:09.000Z",
            ),
            call(
                "t2",
                "Edit",
                json!({"file_path": format!("{FOLDER}/a.ts"), "old_string": "let a", "new_string": "let b"}),
            ),
            answer(
                "t2",
                false,
                "ok",
                json!({"structuredPatch": [{"oldStart": 7, "newStart": 9, "lines": [" x", "-let a", "+let b", "\\ No newline at end of file"]}]}),
            ),
            call(
                "t3",
                "Edit",
                json!({"file_path": "b.ts", "old_string": "1", "new_string": "2\n3"}),
            ),
            call("t4", "Read", json!({"file_path": "c.ts"})),
            answer("t4", false, "1\tone\n2\ttwo", json!({})),
            it(json!([{"type": "text", "text": "Done: **b**."}])),
        ],
    );
    let [_, ran, edited, asked, read, said] = history.entries.as_slice() else {
        panic!("{:?}", history.entries);
    };
    assert_eq!(ran.say.as_deref(), Some("Run the cart tests"));
    assert_eq!(ran.id.as_deref(), Some("t1"));
    assert_eq!(ran.at.as_deref(), Some("2026-12-25T10:00:02.000Z"));
    assert_eq!(ran.end.as_deref(), Some("2026-12-25T10:00:09.000Z"));
    assert_eq!(
        ran.body,
        out(Some("npm test -- cart"), &["ok 1", "ok 2"], 0)
    );
    assert_eq!(edited.body, diff(7, 9, &[" x", "-let a", "+let b"], 0));
    // Not through yet: what it asked, its place unknown.
    assert_eq!(asked.body, diff(0, 0, &["-1", "+2", "+3"], 0));
    assert_eq!(read.body, out(None, &["1\tone", "2\ttwo"], 0));
    assert_eq!(said.said.as_ref().map(|doc| doc.blocks.len()), Some(1));
}

#[test]
fn a_credential_is_covered_in_what_a_step_did() {
    let token = format!("ghp_{}", "a1B2".repeat(9));
    let history = claude_steps(
        30,
        &[
            you(json!("Set it")),
            call(
                "t1",
                "Bash",
                json!({"command": format!("export TOKEN={token}")}),
            ),
            answer("t1", false, &format!("saved {token}"), json!({})),
            call(
                "t2",
                "Write",
                json!({"file_path": ".env", "content": format!("API_KEY={token}")}),
            ),
        ],
    );
    let said = serde_json::to_string(&history).unwrap();
    assert!(!said.contains(&token), "{said}");
    assert!(said.contains("••••••••"));
}

#[test]
fn a_long_change_or_output_says_how_much_was_left_out_and_old_ones_keep_only_their_line() {
    let long: Vec<String> = (1..=400).map(|n| format!("line {n}")).collect();
    let mut lines = vec![you(json!("Write it"))];
    for n in 0..140 {
        let id = format!("w{n}");
        lines.push(call(
            &id,
            "Write",
            json!({"file_path": "big.txt", "content": long.join("\n")}),
        ));
        lines.push(it(json!([{"type": "text", "text": "Next."}])));
    }
    lines.push(call("r", "Bash", json!({"command": "cat big.txt"})));
    lines.push(answer("r", false, &long.join("\n"), json!({})));
    let history = claude_steps(300, &lines);
    let last = history.entries.last().unwrap();
    let Some(Body::Out { lines, more, .. }) = &last.body else {
        panic!("{last:?}");
    };
    assert_eq!((lines.len(), *more), (60, 340));
    assert_eq!(lines.last().map(String::as_str), Some("line 400"));
    let written = |step: &Step| match &step.body {
        Some(Body::Diff { hunks, more }) => Some((hunks[0].lines.len(), *more)),
        _ => None,
    };
    let kept: Vec<_> = history.entries.iter().filter_map(written).collect();
    assert_eq!(kept.last(), Some(&(160, 240)));
    assert!(kept.len() < 140, "{}", kept.len());
    let size: usize = history
        .entries
        .iter()
        .filter_map(|s| s.body.as_ref())
        .map(Body::size)
        .sum();
    assert!(size <= MAX_BODIES);
}

#[test]
fn its_plan_is_the_list_it_last_left_and_no_step() {
    let states = |history: &History| -> Vec<(String, TodoState)> {
        history
            .plan
            .iter()
            .flat_map(|p| &p.todos)
            .map(|t| (t.text.clone(), t.state))
            .collect()
    };
    let whole = claude_steps(
        30,
        &[
            you(json!("Do both")),
            call(
                "p1",
                "TodoWrite",
                json!({"todos": [{"content": "One", "status": "completed"}, {"content": "Two", "status": "in_progress"}, 7]}),
            ),
        ],
    );
    assert_eq!(whole.entries.len(), 1);
    assert_eq!(
        states(&whole),
        [
            ("One".into(), TodoState::Done),
            ("Two".into(), TodoState::Now)
        ]
    );
    let mut lines = vec![
        call("c1", "TaskCreate", json!({"subject": "Find it"})),
        // Its number comes in the answer: a list begun in another file goes on from there.
        answer(
            "c1",
            false,
            "Task #7 created successfully: Find it",
            json!({}),
        ),
        call("c2", "TaskCreate", json!({"subject": "Fix it"})),
        answer(
            "c2",
            false,
            "Task #8 created successfully: Fix it",
            json!({}),
        ),
        call(
            "u1",
            "TaskUpdate",
            json!({"taskId": "7", "status": "completed"}),
        ),
        call(
            "u2",
            "TaskUpdate",
            json!({"taskId": "8", "status": "in_progress"}),
        ),
    ];
    assert_eq!(
        states(&claude_steps(30, &lines)),
        [
            ("Find it".into(), TodoState::Done),
            ("Fix it".into(), TodoState::Now)
        ]
    );
    // All done, the next task begins another list.
    lines.push(call(
        "u3",
        "TaskUpdate",
        json!({"taskId": "8", "status": "completed"}),
    ));
    lines.push(call("c3", "TaskCreate", json!({"subject": "Ship it"})));
    assert_eq!(
        states(&claude_steps(30, &lines)),
        [("Ship it".into(), TodoState::Waiting)]
    );
}

#[test]
fn the_codex_steps_show_their_lines_too() {
    let item = |item: Value| json!({"type": "event_msg", "timestamp": "2026-12-25T10:00:00Z", "payload": {"type": "item_completed", "item": item}});
    let history = codex_steps(&[
        item(
            json!({"type": "CommandExecution", "command": ["/bin/zsh", "-lc", "npm test"], "status": "completed", "exit_code": 0, "aggregated_output": "ok"}),
        ),
        item(
            json!({"type": "FileChange", "status": "completed", "changes": {
                "a.ts": {"type": "update", "unified_diff": "@@ -3,2 +4,2 @@ fn a\n x\n-1\n+2\n"}
            }}),
        ),
    ]);
    assert_eq!(history.entries[0].body, out(Some("npm test"), &["ok"], 0));
    assert_eq!(history.entries[1].body, diff(3, 4, &[" x", "-1", "+2"], 0));
    assert_eq!(
        history.entries[1].at.as_deref(),
        Some("2026-12-25T10:00:00Z")
    );
}

#[test]
fn only_an_address_an_answer_says_is_one_of_the_conversation() {
    let mut scan = HistoryScan::new(30);
    for line in [
        you(json!("See https://you.example")),
        it(json!([{"type": "text", "text": "It is at https://docs.example/a."}])),
    ] {
        scan.feed_claude(line.to_string().as_bytes());
    }
    assert!(scan.says("https://docs.example/a"));
    assert!(!scan.says("https://you.example"));
}

#[test]
fn a_file_of_the_folder_keeps_its_name_letter_by_letter() {
    let long = format!("{}/a  b.ts", "deep".repeat(80));
    assert_eq!(shown_path(&format!("/w/{long}"), Some("/w")), long);
    assert_eq!(
        shown_path(r"C:\w\src\a.ts", Some(r"C:\w")),
        "src/a.ts",
        "as Git says it"
    );
    assert_eq!(shown_path("/w/a\\b.ts", Some("/w")), "a\\b.ts");
    assert_eq!(shown_path(r"D:\x\a.ts", Some(r"C:\w")), r"D:\x\a.ts");
}
