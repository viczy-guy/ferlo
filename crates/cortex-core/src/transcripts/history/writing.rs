//! What an agent Ferlo runs writes at this moment (25/12), before its file
//! has it: Claude's words and code piece by piece (`stream_event`, asked for
//! with `--include-partial-messages`), and the command the Codex began. Read
//! into the same [`Step`] its history shows once it is whole.

use super::*;
use serde_json::Value;

/// Kept of one piece, at most: a file longer than this stops showing there
/// as it is written, and comes whole at its end.
const MAX_WRITING: usize = 256 << 10;

#[derive(Debug, Default)]
pub struct Writing {
    piece: Option<Piece>,
}

#[derive(Debug)]
struct Piece {
    /// A tool's id; none for words or a thought.
    id: Option<String>,
    kind: Kind,
    text: String,
    done: bool,
}

#[derive(Debug)]
enum Kind {
    Thought,
    Words,
    /// Claude's, by its name: its text is the JSON of what it asks, so far.
    Tool(String),
    /// The Codex's, already whole.
    Command,
}

/// `done`: whole, so its file is about to say it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WritingNow {
    /// `None` while it thinks.
    pub step: Option<Step>,
    pub done: bool,
}

impl Writing {
    /// One line Claude printed; `true` when it was a piece of what it writes.
    pub fn feed_claude(&mut self, line: &str) -> bool {
        // Most lines are not: they are not read twice.
        if !line.contains("\"stream_event\"") {
            return false;
        }
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            return false;
        };
        let text = |at: &str| value.pointer(at).and_then(Value::as_str);
        if text("/type") != Some("stream_event") {
            return false;
        }
        // A helper's words are not the conversation's.
        if text("/parent_tool_use_id").is_some() {
            return true;
        }
        match text("/event/type") {
            Some("content_block_start") => {
                let kind = match text("/event/content_block/type") {
                    Some("text") => Kind::Words,
                    Some("tool_use") => Kind::Tool(
                        text("/event/content_block/name")
                            .unwrap_or_default()
                            .chars()
                            .take(MAX_WHAT)
                            .collect(),
                    ),
                    _ => Kind::Thought,
                };
                self.piece = Some(Piece {
                    id: text("/event/content_block/id")
                        .filter(|id| id.len() <= MAX_ID)
                        .map(Into::into),
                    kind,
                    text: String::new(),
                    done: false,
                });
            }
            Some("content_block_delta") => {
                let more = text("/event/delta/text").or(text("/event/delta/partial_json"));
                if let (Some(piece), Some(more)) = (&mut self.piece, more) {
                    if piece.text.len() + more.len() <= MAX_WRITING {
                        piece.text.push_str(more);
                    }
                }
            }
            Some("content_block_stop") => {
                if let Some(piece) = &mut self.piece {
                    piece.done = true;
                }
            }
            _ => {}
        }
        true
    }

    /// One line the Codex printed: the command it begins, gone once it ends.
    pub fn feed_codex(&mut self, line: &str) {
        if !line.contains("\"command_execution\"") {
            return;
        }
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            return;
        };
        let text = |at: &str| value.pointer(at).and_then(Value::as_str);
        self.piece = match (text("/type"), text("/item/command")) {
            (Some("item.started"), Some(command)) => Some(Piece {
                id: None,
                kind: Kind::Command,
                text: crate::requests::unwrap_shell(command)
                    .chars()
                    .take(MAX_WRITING / 4)
                    .collect(),
                done: false,
            }),
            _ => None,
        };
    }

    /// As the history would show it, its last lines when it is long.
    pub fn now(&self, folder: &str) -> Option<WritingNow> {
        let piece = self.piece.as_ref()?;
        let step = match &piece.kind {
            Kind::Thought => None,
            Kind::Words if piece.text.trim().is_empty() => None,
            Kind::Words => Some(Step::new(
                Entry::Agent {
                    text: cut(&piece.text, MAX_ANSWER),
                },
                None,
            )),
            Kind::Tool(name) => {
                let input = serde_json::from_value(whole(&piece.text)).unwrap_or_default();
                let (entry, say, body) = claude_tool(name, input, Some(folder), Keep::Last);
                Some(Step {
                    say,
                    body,
                    ..Step::new(entry, None)
                })
            }
            Kind::Command => Some(Step {
                body: Some(Body::ran(&piece.text, None)),
                ..Step::new(
                    tool(Did::Ran, mask(&first_line(&piece.text)), None, None),
                    None,
                )
            }),
        };
        let step = step.map(|mut step| {
            step.id.clone_from(&piece.id);
            step.read();
            step
        });
        Some(WritingNow {
            step,
            done: piece.done,
        })
    }
}

/// What a JSON object cut anywhere already says: what is open is closed, and
/// a key still without its value is let go.
fn whole(cut: &str) -> Value {
    let (mut open, mut quoted, mut escaped) = (Vec::new(), false, false);
    // Where its last whole value ended, at the first level.
    let mut safe = 0;
    for (at, c) in cut.char_indices() {
        if quoted {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => quoted = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => quoted = true,
            '{' => open.push('}'),
            '[' => open.push(']'),
            '}' | ']' => {
                open.pop();
            }
            ',' if open.len() == 1 => safe = at,
            _ => {}
        }
    }
    let close: String = open.iter().rev().collect();
    let mut text = cut;
    if quoted {
        // An escape is six characters at most (`\u00e9`): one cut is let go.
        for _ in 0..7 {
            if let Ok(value) = serde_json::from_str(&format!("{text}\"{close}")) {
                return value;
            }
            let Some((at, _)) = text.char_indices().next_back() else {
                break;
            };
            text = &text[..at];
        }
    } else if let Ok(value) = serde_json::from_str(&format!("{cut}{close}")) {
        return value;
    }
    let safe = if safe == 0 { "{" } else { &cut[..safe] };
    serde_json::from_str(&format!("{safe}}}")).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn piece(event: Value) -> String {
        json!({"type": "stream_event", "event": event, "parent_tool_use_id": null}).to_string()
    }

    fn begin(block: Value) -> String {
        piece(json!({"type": "content_block_start", "index": 1, "content_block": block}))
    }

    fn more(delta: Value) -> String {
        piece(json!({"type": "content_block_delta", "index": 1, "delta": delta}))
    }

    #[test]
    fn a_json_cut_anywhere_says_what_it_already_has() {
        let full = r#"{"file_path":"/a/b.ts","replace_all":false,"new_string":"const é = \"x\";\n\tif (a, b) {}"}"#;
        let end: Value = serde_json::from_str(full).unwrap();
        for (at, _) in full.char_indices().skip(1) {
            let value = whole(&full[..at]);
            for (key, said) in value.as_object().expect(&full[..at]) {
                let (Some(said), Some(end)) = (said.as_str(), end[key].as_str()) else {
                    continue;
                };
                assert!(end.starts_with(said), "{key} at {at}: {said}");
            }
        }
        assert_eq!(whole(full), end);
        assert_eq!(whole("not json"), json!({}));
    }

    #[test]
    fn code_shows_as_claude_writes_it_and_goes_by_its_own_id() {
        let mut writing = Writing::default();
        assert!(!writing.feed_claude(r#"{"type":"assistant"}"#));
        assert_eq!(writing.now("/loja"), None);
        writing.feed_claude(&begin(
            json!({"type": "tool_use", "id": "t1", "name": "Edit", "input": {}}),
        ));
        writing.feed_claude(&more(json!({"type": "input_json_delta", "partial_json": "{\"file_path\":\"/loja/src/a.ts\",\"old_string\":\"let a;\",\"new_string\":\"let a = 1;\\nlet"})));
        let now = writing.now("/loja").unwrap();
        let step = now.step.unwrap();
        assert!(!now.done);
        assert_eq!(step.id.as_deref(), Some("t1"));
        assert_eq!(step.entry, tool(Did::Edited, "src/a.ts".into(), None, None));
        assert_eq!(
            step.body,
            Some(Body::Diff {
                hunks: vec![Hunk {
                    old: 0,
                    new: 0,
                    lines: vec!["-let a;".into(), "+let a = 1;".into(), "+let".into()]
                }],
                more: 0
            })
        );
        writing.feed_claude(&piece(json!({"type": "content_block_stop", "index": 1})));
        assert!(writing.now("/loja").unwrap().done);
    }

    #[test]
    fn words_show_as_they_come_and_a_helpers_do_not() {
        let mut writing = Writing::default();
        writing.feed_claude(&begin(json!({"type": "thinking", "thinking": ""})));
        assert_eq!(
            writing.now(""),
            Some(WritingNow {
                step: None,
                done: false
            })
        );
        writing.feed_claude(&begin(json!({"type": "text", "text": ""})));
        writing.feed_claude(&more(
            json!({"type": "text_delta", "text": "**Fixed** the "}),
        ));
        let mut helper: Value =
            serde_json::from_str(&more(json!({"type": "text_delta", "text": "helper"}))).unwrap();
        helper["parent_tool_use_id"] = json!("h1");
        assert!(writing.feed_claude(&helper.to_string()));
        let step = writing.now("").unwrap().step.unwrap();
        assert_eq!(
            step.entry,
            Entry::Agent {
                text: "**Fixed** the".into()
            }
        );
        assert_eq!(step.said.map(|doc| doc.blocks.len()), Some(1));
    }

    #[test]
    fn the_codex_shows_the_command_it_runs_until_it_ends() {
        let mut writing = Writing::default();
        let item = |kind: &str| {
            json!({"type": kind, "item": {"id": "item_1", "type": "command_execution", "command": "/bin/zsh -lc 'npm test'"}}).to_string()
        };
        writing.feed_codex(&item("item.started"));
        let step = writing.now("/loja").unwrap().step.unwrap();
        assert_eq!(step.entry, tool(Did::Ran, "npm test".into(), None, None));
        writing.feed_codex(&item("item.completed"));
        assert_eq!(writing.now("/loja"), None);
    }
}
