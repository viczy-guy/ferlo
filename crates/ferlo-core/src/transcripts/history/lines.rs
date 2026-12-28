use super::*;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ClaudeLine {
    #[serde(rename = "type", default)]
    pub(super) kind: String,
    #[serde(default)]
    pub(super) cwd: Option<String>,
    #[serde(default)]
    pub(super) timestamp: Text,
    #[serde(default)]
    pub(super) is_meta: bool,
    #[serde(default)]
    pub(super) is_sidechain: bool,
    #[serde(default)]
    pub(super) is_compact_summary: bool,
    #[serde(default)]
    pub(super) is_api_error_message: bool,
    #[serde(default)]
    pub(super) message: Option<Message>,
    #[serde(default)]
    pub(super) tool_use_result: Option<Lenient<Outcome>>,
    #[serde(default)]
    pub(super) attachment: Option<Lenient<Attachment>>,
    #[serde(default)]
    pub(super) pr_number: Option<u64>,
    #[serde(default)]
    pub(super) pr_repository: Option<String>,
    #[serde(default)]
    pub(super) pr_url: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct Message {
    #[serde(default)]
    pub(super) content: Option<Parts>,
}

#[derive(Default, Deserialize)]
pub(super) struct Part {
    #[serde(rename = "type", default)]
    pub(super) kind: String,
    #[serde(default)]
    pub(super) text: Option<String>,
    #[serde(default)]
    pub(super) id: Option<String>,
    #[serde(default)]
    pub(super) name: Option<String>,
    #[serde(default)]
    pub(super) input: Option<Lenient<Input>>,
    #[serde(default)]
    pub(super) tool_use_id: Option<String>,
    #[serde(default)]
    pub(super) is_error: Option<bool>,
    #[serde(default)]
    pub(super) content: Option<Head>,
}

impl Part {
    pub(super) fn text(text: Option<String>) -> Self {
        Self {
            kind: "text".into(),
            text,
            ..Self::default()
        }
    }
}

/// What a tool was asked: only what is shown of it.
#[derive(Default, Deserialize)]
pub(super) struct Input {
    #[serde(default)]
    pub(super) command: Text,
    #[serde(default)]
    pub(super) file_path: Text,
    #[serde(default)]
    pub(super) notebook_path: Text,
    #[serde(default)]
    pub(super) pattern: Text,
    #[serde(default)]
    pub(super) url: Text,
    #[serde(default)]
    pub(super) query: Text,
    #[serde(default)]
    pub(super) subagent_type: Text,
    #[serde(default)]
    pub(super) description: Text,
    #[serde(default)]
    pub(super) old_string: Text,
    #[serde(default)]
    pub(super) new_string: Text,
    #[serde(default)]
    pub(super) content: Lines,
    #[serde(default)]
    pub(super) todos: Option<Vec<Lenient<plan::TodoInput>>>,
    #[serde(default)]
    pub(super) subject: Text,
    #[serde(default)]
    pub(super) status: Text,
    #[serde(rename = "taskId", default)]
    pub(super) task_id: Text,
}

/// Claude Code's own account of a tool's answer (`toolUseResult`).
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Outcome {
    #[serde(rename = "type", default)]
    pub(super) kind: Text,
    #[serde(default)]
    pub(super) structured_patch: Option<Vec<Patch>>,
    /// A file written whole: its lines.
    #[serde(default)]
    pub(super) content: Lines,
    #[serde(default)]
    pub(super) status: Text,
    #[serde(default)]
    pub(super) total_tool_use_count: Option<u64>,
    /// A command gone on in the background: it has no answer yet.
    #[serde(default)]
    pub(super) background_task_id: Text,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Patch {
    #[serde(default)]
    pub(super) old_start: usize,
    #[serde(default)]
    pub(super) new_start: usize,
    #[serde(default)]
    pub(super) lines: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Attachment {
    #[serde(rename = "type", default)]
    pub(super) kind: Text,
    #[serde(default)]
    pub(super) decision: Text,
    #[serde(default)]
    pub(super) hook_event: Text,
    #[serde(rename = "toolUseID", default)]
    pub(super) tool_use_id: Text,
    #[serde(default)]
    pub(super) command_mode: Text,
    #[serde(default)]
    pub(super) is_meta: Option<bool>,
    #[serde(default)]
    pub(super) prompt: Option<Parts>,
}
