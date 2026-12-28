//! One conversation's history (#262), read only when you open it: what you
//! wrote and its answers, each command or file it touched folded into one
//! line, the helpers it called, what you allowed, the pull request it opened
//! and its errors. Only the last messages are kept while the file is read,
//! line after line: a conversation can run to hundreds of megabytes. A field
//! new or missing is let be; a line, or a Codex item, of another shape is
//! skipped.

use super::{is_id, own_words, words, Agent, Pull, MAX_ID, MAX_PATH, MAX_TIME};
use crate::github::is_github_url;
use crate::notes::markdown::{self, Doc};
use crate::notes::secrets::mask;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};

mod body;
mod codex;
mod plan;
mod read;
mod writing;

pub(crate) use body::hunks;
pub use body::{Body, Hunk};
pub use plan::{Plan, Todo, TodoState};
pub use writing::{Writing, WritingNow};

use body::Keep;
use read::{Head, Lenient, Lines, Parts, Text};

/// A message of yours, at most: the island is no reader for a book.
pub const MAX_TEXT: usize = 4_000;
/// An answer, at most.
pub const MAX_ANSWER: usize = 16_000;
/// What a command is for, in its agent's words, at most.
const MAX_SAY: usize = 120;
/// What a folded line names (a command's first line, a file), at most.
pub const MAX_WHAT: usize = 200;
/// A failure's first words, at most.
pub const MAX_ERROR: usize = 300;
/// The last messages one reading keeps, at most.
pub const MAX_WANTED: u32 = 10_000;
/// Entries kept for each message wanted, at most: a long run of tools with
/// no word between them keeps only its last ones.
const PER_MESSAGE: usize = 50;
/// What the steps did ([`Body`]), all together, at most: past it, the oldest
/// keep only their line.
const MAX_BODIES: usize = 256 << 10;

/// One thing in the history, in the order it happened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Entry {
    /// What you wrote; `image` when a picture came with it, or alone.
    You { text: String, image: bool },
    /// Its answer.
    Agent { text: String },
    /// A command it ran or a file it touched, on one line.
    Tool(Tool),
    /// A helper it called: its kind, what it was asked, how many steps it took.
    Helper {
        name: String,
        ask: String,
        steps: Option<u32>,
        ok: Option<bool>,
    },
    /// A pull request it opened.
    Pull(Pull),
    /// The agent's own failure (its API), not a command's.
    Error { text: String },
}

/// An [`Entry`] as the conversation shows it: when, and what it did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Step {
    #[serde(flatten)]
    pub entry: Entry,
    /// Its tool's own id: the same one while it is written ([`Writing`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// When it came, and when it ended, as the agent wrote them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<String>,
    /// What a command is for, in the agent's words ("Run the checkout tests").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub say: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<Body>,
    /// An answer, read as Markdown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub said: Option<Doc>,
}

impl Step {
    fn new(entry: Entry, at: Option<String>) -> Self {
        Self {
            entry,
            id: None,
            end: at.clone(),
            at,
            say: None,
            body: None,
            said: None,
        }
    }

    /// An answer's Markdown, read once.
    fn read(&mut self) {
        if let (Entry::Agent { text }, None) = (&self.entry, &self.said) {
            self.said = Some(markdown::render(text, &|_| None));
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Tool {
    pub did: Did,
    pub what: String,
    /// Done, failed, or no answer yet (still running, or cut).
    pub ok: Option<bool>,
    pub added: u32,
    pub removed: u32,
    /// You allowed it, or refused it, when it asked (Claude Code's hooks: Ferlo's card).
    pub asked: Option<bool>,
    /// Why it failed: its first words.
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Did {
    Ran,
    Read,
    Edited,
    Created,
    Deleted,
    Searched,
    Fetched,
    Used,
}

/// The last messages and what came between them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct History {
    pub entries: Vec<Step>,
    /// Messages before the first shown: "Show the earlier ones".
    pub earlier: u32,
    /// The agent's own list of what is to do, as it last left it.
    pub plan: Option<Plan>,
}

/// A conversation's file read so far, keeping its last `wanted` messages.
#[derive(Debug)]
pub struct HistoryScan {
    wanted: usize,
    entries: VecDeque<Step>,
    /// The size of their bodies, about.
    bodies: usize,
    /// When the line being read was written.
    now: Option<String>,
    plan: Plan,
    /// Messages among `entries`.
    kept: usize,
    earlier: u32,
    /// Entries let go before `entries[0]`.
    gone: usize,
    /// Each tool's entry by its id, counted from the first ever.
    tools: HashMap<String, usize>,
    pulls: HashSet<String>,
    /// Where it ran: paths in it are shown from there.
    folder: Option<String>,
    /// The Codex writes its messages as items now; older versions as events.
    codex_items: bool,
}

impl HistoryScan {
    pub fn new(wanted: u32) -> Self {
        Self {
            wanted: wanted.clamp(1, MAX_WANTED) as usize,
            entries: VecDeque::new(),
            bodies: 0,
            now: None,
            plan: Plan::default(),
            kept: 0,
            earlier: 0,
            gone: 0,
            tools: HashMap::new(),
            pulls: HashSet::new(),
            folder: None,
            codex_items: false,
        }
    }

    /// What was read so far: more lines can be fed after.
    pub fn history(&mut self) -> History {
        self.lighten(MAX_BODIES);
        self.entries.iter_mut().for_each(Step::read);
        History {
            entries: self.entries.iter().cloned().collect(),
            earlier: self.earlier,
            plan: Some(self.plan.clone()).filter(|plan| !plan.todos.is_empty()),
        }
    }

    /// Whether an answer of it names this address: only one it says is opened.
    pub fn says(&self, url: &str) -> bool {
        self.entries
            .iter()
            .any(|step| matches!(&step.entry, Entry::Agent { text } if text.contains(url)))
    }

    /// What the steps did, within `budget`: the oldest go first.
    fn lighten(&mut self, budget: usize) {
        let mut size = 0;
        for step in self.entries.iter_mut().rev() {
            let own = step.body.as_ref().map_or(0, Body::size);
            if size + own > budget {
                step.body = None;
            } else {
                size += own;
            }
        }
        self.bodies = size;
    }

    fn set_body(&mut self, at: usize, body: Option<Body>) {
        let Some(step) = at
            .checked_sub(self.gone)
            .and_then(|at| self.entries.get_mut(at))
        else {
            return;
        };
        self.bodies += body.as_ref().map_or(0, Body::size);
        step.body = body;
        // Now and then: a file of hundreds of megabytes never holds them all.
        if self.bodies > 4 * MAX_BODIES {
            self.lighten(MAX_BODIES);
        }
    }

    /// One line of a Claude Code conversation's file.
    pub fn feed_claude(&mut self, line: &[u8]) {
        let Ok(line) = serde_json::from_slice::<ClaudeLine>(line) else {
            return;
        };
        // A helper's own lines (older versions kept them here): its block says it.
        if line.is_sidechain {
            return;
        }
        self.now = line.timestamp.0.filter(|t| t.len() <= MAX_TIME);
        match line.kind.as_str() {
            "pr-link" => {
                if let (Some(number), Some(repo), Some(url)) =
                    (line.pr_number, line.pr_repository, line.pr_url)
                {
                    self.pull(Pull { repo, number, url });
                }
            }
            "attachment" => {
                if let Some(Lenient(Some(attachment))) = line.attachment {
                    self.attachment(attachment);
                }
            }
            kind @ ("user" | "assistant") => {
                if self.folder.is_none() {
                    self.folder = line.cwd.filter(|c| !c.is_empty() && c.len() <= MAX_PATH);
                }
                let parts = line.message.and_then(|m| m.content).unwrap_or_default().0;
                if kind == "assistant" {
                    self.answered(parts, line.is_api_error_message);
                } else if !(line.is_meta || line.is_compact_summary) {
                    self.said(parts, line.tool_use_result.and_then(|o| o.0));
                }
            }
            _ => {}
        }
    }

    /// Kept, letting go of the oldest message (and what came after it,
    /// until the next) past `wanted`; its index from the first ever.
    fn push(&mut self, entry: Entry) -> usize {
        if is_message(&entry) {
            self.kept += 1;
        }
        self.entries.push_back(Step::new(entry, self.now.clone()));
        while self.kept > self.wanted {
            while let Some(gone) = self.entries.pop_front() {
                self.gone += 1;
                if is_message(&gone.entry) {
                    self.kept -= 1;
                    self.earlier = self.earlier.saturating_add(1);
                    break;
                }
            }
            while self.entries.front().is_some_and(|e| !is_message(&e.entry)) {
                self.entries.pop_front();
                self.gone += 1;
            }
        }
        while self.entries.len() > self.wanted.saturating_mul(PER_MESSAGE) {
            if let Some(gone) = self.entries.pop_front() {
                self.gone += 1;
                if is_message(&gone.entry) {
                    self.kept -= 1;
                    self.earlier = self.earlier.saturating_add(1);
                }
            }
        }
        // The ids of tools let go, now and then: the map stays the size of what is kept.
        if self.tools.len() > 2 * self.entries.len() + 64 {
            let gone = self.gone;
            self.tools.retain(|_, at| *at >= gone);
        }
        self.gone + self.entries.len() - 1
    }

    /// A tool's entry, while it is kept.
    fn tool_mut(&mut self, id: &str) -> Option<&mut Step> {
        let at = self.tools.get(id)?.checked_sub(self.gone)?;
        self.entries.get_mut(at)
    }

    /// Your turn: your words (Claude Code's own blocks left out), or a
    /// tool's answer, never both as a message.
    fn said(&mut self, parts: Vec<Part>, mut outcome: Option<Outcome>) {
        let (mut texts, mut image, mut tool) = (Vec::new(), false, false);
        for part in parts {
            match part.kind.as_str() {
                "tool_result" => {
                    tool = true;
                    self.result(&part, outcome.take());
                }
                "image" | "local_image" => image = true,
                kind if kind.eq_ignore_ascii_case("text") => {
                    if let Some(words) = part.text.as_deref().and_then(own_words) {
                        texts.push(words.to_owned());
                    }
                }
                _ => {}
            }
        }
        if !tool && (!texts.is_empty() || image) {
            self.push(Entry::You {
                text: cut(&texts.join("\n\n"), MAX_TEXT),
                image,
            });
        }
    }

    /// Its turn: its words, and the tools it called, in their order.
    fn answered(&mut self, parts: Vec<Part>, failed: bool) {
        let mut texts = Vec::new();
        for part in parts {
            if part.kind == "tool_use" {
                self.words(&mut texts, failed);
                let input = part.input.and_then(|i| i.0).unwrap_or_default();
                let name = part.name.as_deref().unwrap_or_default();
                let id = part.id.filter(|id| id.len() <= MAX_ID);
                // Its own list: shown as the plan, not as a step.
                if self.plan.asked(name, &input, id.as_deref(), &self.now) {
                    continue;
                }
                let (entry, say, body) =
                    claude_tool(name, input, self.folder.as_deref(), Keep::First);
                let at = self.push(entry);
                if let Some(step) = self.entries.back_mut() {
                    step.say = say;
                    step.id = id.clone();
                }
                self.set_body(at, body);
                if let Some(id) = id {
                    self.tools.insert(id, at);
                }
            } else if part.kind.eq_ignore_ascii_case("text") {
                texts.extend(part.text.filter(|t| !t.trim().is_empty()));
            }
        }
        self.words(&mut texts, failed);
    }

    fn words(&mut self, texts: &mut Vec<String>, failed: bool) {
        if texts.is_empty() {
            return;
        }
        let text = cut(&texts.join("\n\n"), MAX_ANSWER);
        texts.clear();
        self.push(if failed {
            Entry::Error { text }
        } else {
            Entry::Agent { text }
        });
    }

    /// A tool's answer: done or failed, and what it changed.
    fn result(&mut self, part: &Part, outcome: Option<Outcome>) {
        let failed = part.is_error.unwrap_or(false);
        let error = part
            .content
            .as_ref()
            .map(|head| mask(&error_words(&head.text)));
        let id = part.tool_use_id.as_deref().unwrap_or_default();
        if let Some(head) = &part.content {
            self.plan.answered(id, &head.text);
        }
        let now = self.now.clone();
        let Some(step) = self.tool_mut(id) else {
            return;
        };
        step.end = now;
        let mut body = None;
        match &mut step.entry {
            Entry::Tool(tool) => {
                // Gone on in the background (asked to, or past its time): no answer yet.
                let later = outcome
                    .as_ref()
                    .is_some_and(|o| o.background_task_id.0.is_some());
                tool.ok = (failed || !later).then_some(!failed);
                if failed && tool.asked != Some(false) {
                    tool.error = error.filter(|e| !e.is_empty());
                }
                body = match (tool.did, &part.content) {
                    // Still at it, in the background: what it says is not its output.
                    (Did::Ran, _) if later && !failed => None,
                    (Did::Ran, Some(printed)) => match &step.body {
                        Some(Body::Out {
                            command: Some(command),
                            ..
                        }) => Some(Body::ran(command, Some(printed))),
                        _ => None,
                    },
                    (Did::Read | Did::Searched | Did::Fetched | Did::Used, Some(seen)) => {
                        Body::seen(seen)
                    }
                    _ => None,
                };
                let outcome = outcome.unwrap_or_default();
                let (added, removed) = outcome
                    .structured_patch
                    .iter()
                    .flatten()
                    .flat_map(|hunk| &hunk.lines)
                    .fold((0u32, 0u32), |(a, r), line| match line.as_bytes().first() {
                        Some(b'+') => (a.saturating_add(1), r),
                        Some(b'-') => (a, r.saturating_add(1)),
                        _ => (a, r),
                    });
                (tool.added, tool.removed) = (added, removed);
                match outcome.kind.0.as_deref() {
                    Some("create") => {
                        tool.did = Did::Created;
                        if added == 0 {
                            tool.added = u32::try_from(outcome.content.count).unwrap_or(u32::MAX);
                            body = Body::whole(&outcome.content, Keep::First);
                        }
                    }
                    Some("update") if tool.did == Did::Created => tool.did = Did::Edited,
                    _ => {}
                }
                if added > 0 || removed > 0 {
                    body =
                        Body::diff(
                            outcome
                                .structured_patch
                                .into_iter()
                                .flatten()
                                .map(|h| Hunk {
                                    old: h.old_start,
                                    new: h.new_start,
                                    lines: h.lines,
                                }),
                        );
                }
            }
            Entry::Helper { ok, steps, .. } => {
                let outcome = outcome.unwrap_or_default();
                *ok = if failed {
                    Some(false)
                } else {
                    // Started in the background (`async_launched`), it is not done
                    // yet; an older version says nothing of it.
                    match outcome.status.0.as_deref() {
                        None | Some("completed") => Some(true),
                        Some(_) => None,
                    }
                };
                *steps = outcome
                    .total_tool_use_count
                    .map(|n| u32::try_from(n).unwrap_or(u32::MAX));
            }
            _ => {}
        }
        if let (Some(_), Some(&at)) = (&body, self.tools.get(id)) {
            self.set_body(at, body);
        }
    }

    fn attachment(&mut self, attachment: Attachment) {
        match attachment.kind.0.as_deref() {
            // Asked through a hook (Ferlo's card) and answered there.
            Some("hook_permission_decision")
                if attachment.hook_event.0.as_deref() == Some("PermissionRequest") =>
            {
                let allowed = match attachment.decision.0.as_deref() {
                    Some("allow") => true,
                    Some("deny") => false,
                    _ => return,
                };
                let id = attachment.tool_use_id.0.unwrap_or_default();
                if let Some(Entry::Tool(tool)) = self.tool_mut(&id).map(|step| &mut step.entry) {
                    tool.asked = Some(allowed);
                    // The refusal says it: no failure of its own.
                    if !allowed {
                        tool.error = None;
                    }
                }
            }
            // What you wrote while it worked: it reached it mid-turn.
            Some("queued_command")
                if attachment.command_mode.0.as_deref() == Some("prompt")
                    && !attachment.is_meta.unwrap_or(false) =>
            {
                self.said(attachment.prompt.unwrap_or_default().0, None);
            }
            _ => {}
        }
    }

    /// Shown once, where it was first linked.
    fn pull(&mut self, pull: Pull) {
        if is_github_url(&pull.url)
            && pull.repo.len() <= MAX_PATH
            && self.pulls.insert(pull.url.clone())
        {
            self.push(Entry::Pull(pull));
        }
    }
}

fn is_message(entry: &Entry) -> bool {
    matches!(entry, Entry::You { .. } | Entry::Agent { .. })
}

fn tool(did: Did, what: String, ok: Option<bool>, error: Option<String>) -> Entry {
    Entry::Tool(Tool {
        did,
        what,
        ok,
        added: 0,
        removed: 0,
        asked: None,
        error: error.filter(|e| !e.is_empty()),
    })
}

/// Claude Code's tools, by name; one not known is "Used", named. With what
/// a command is for, and what it is about to do.
fn claude_tool(
    name: &str,
    input: Input,
    folder: Option<&str>,
    keep: Keep,
) -> (Entry, Option<String>, Option<Body>) {
    let path = |path: Text| shown_path(&path.0.unwrap_or_default(), folder);
    let line = |text: Text| first_line(&text.0.unwrap_or_default());
    let (mut say, mut body) = (None, None);
    match name {
        "Bash" => {
            say = Some(words(input.description.0.as_deref().unwrap_or(""), MAX_SAY))
                .filter(|say| !say.is_empty());
            body = input.command.0.as_deref().map(|c| Body::ran(c, None));
        }
        "Edit" => {
            let text = |text: &Text| text.0.clone().unwrap_or_default();
            body = Body::asked(&text(&input.old_string), &text(&input.new_string), keep);
        }
        "Write" => body = Body::whole(&input.content, keep),
        _ => {}
    }
    let (did, what) = match name {
        "Bash" => (Did::Ran, mask(&line(input.command))),
        "Read" => (Did::Read, path(input.file_path)),
        "Edit" | "MultiEdit" => (Did::Edited, path(input.file_path)),
        "NotebookEdit" => (Did::Edited, path(input.notebook_path)),
        // Its answer says when it was an update.
        "Write" => (Did::Created, path(input.file_path)),
        "Glob" | "Grep" => (Did::Searched, line(input.pattern)),
        "WebSearch" => (Did::Searched, line(input.query)),
        "WebFetch" => (Did::Fetched, line(input.url)),
        "Agent" | "Task" => {
            let kind = line(input.subagent_type);
            let helper = Entry::Helper {
                name: if kind.is_empty() {
                    "general-purpose".into()
                } else {
                    kind
                },
                ask: line(input.description),
                steps: None,
                ok: None,
            };
            return (helper, None, None);
        }
        _ => (Did::Used, words(name, MAX_WHAT)),
    };
    (tool(did, what, None, None), say, body)
}

/// What continues the conversation from a terminal, as "Copy the command"
/// gives it: its folder quoted for the shell (PowerShell on Windows).
/// `None` for an id that could pass for an option, or with no folder: it
/// would go on wherever it is typed.
pub fn resume_command(agent: Agent, folder: &str, id: &str, windows: bool) -> Option<String> {
    let args = resume_args(agent, id)?;
    if folder.is_empty() {
        return None;
    }
    let program = match agent {
        Agent::Claude => "claude",
        Agent::Codex => "codex",
    };
    let run = format!("{program} {}", args.join(" "));
    Some(if windows {
        // Inside single quotes PowerShell reads only a quote, straight or curly: doubled.
        let mut quoted = String::with_capacity(folder.len() + 2);
        for c in folder.chars() {
            quoted.push(c);
            if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') {
                quoted.push(c);
            }
        }
        // Stopped there when the folder is gone: never the agent elsewhere.
        format!("Set-Location -LiteralPath '{quoted}' -ErrorAction Stop; {run}")
    } else {
        format!("cd '{}' && {run}", folder.replace('\'', r"'\''"))
    })
}

/// The agent's arguments that continue the conversation `id`: an id, never
/// an option (it starts with a letter or a digit).
pub fn resume_args(agent: Agent, id: &str) -> Option<[&str; 2]> {
    let plain = is_id(id) && id.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric);
    plain.then_some(match agent {
        Agent::Claude => ["--resume", id],
        Agent::Codex => ["resume", id],
    })
}

/// A path from the conversation's folder when it is in it. Letter by letter
/// as it is: the file of that name opens beside the conversation.
fn shown_path(path: &str, folder: Option<&str>) -> String {
    let inside = folder
        .filter(|f| !f.is_empty())
        .and_then(|f| path.strip_prefix(f.trim_end_matches(['/', '\\'])))
        .and_then(|rest| rest.strip_prefix(['/', '\\']))
        .filter(|rest| !rest.is_empty());
    // As Git says it, on Windows too.
    let windows = inside.is_some() && folder.is_some_and(|f| f.contains('\\'));
    let shown = inside.unwrap_or(path).chars().filter(|c| !c.is_control());
    shown
        .map(|c| if windows && c == '\\' { '/' } else { c })
        .take(MAX_PATH)
        .collect()
}

/// The first line said, "…" after it when more followed.
fn first_line(text: &str) -> String {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let Some(first) = lines.next() else {
        return String::new();
    };
    let mut shown = words(first, MAX_WHAT);
    if lines.next().is_some() && !shown.ends_with('…') {
        shown.push_str(" …");
    }
    shown
}

/// Its text as written, line breaks kept, at most `max` characters.
fn cut(text: &str, max: usize) -> String {
    let clean: String = text
        .trim()
        .chars()
        .filter(|&c| c == '\n' || c == '\t' || !c.is_control())
        .collect();
    if clean.chars().count() <= max {
        return clean;
    }
    let mut cut: String = clean.chars().take(max.saturating_sub(1)).collect();
    cut.truncate(cut.trim_end().len());
    cut.push('…');
    cut
}

/// A failure's first lines, on one.
fn error_words(text: &str) -> String {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(3)
        .collect();
    words(&lines.join(" · "), MAX_ERROR)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ClaudeLine {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    cwd: Option<String>,
    #[serde(default)]
    timestamp: Text,
    #[serde(default)]
    is_meta: bool,
    #[serde(default)]
    is_sidechain: bool,
    #[serde(default)]
    is_compact_summary: bool,
    #[serde(default)]
    is_api_error_message: bool,
    #[serde(default)]
    message: Option<Message>,
    #[serde(default)]
    tool_use_result: Option<Lenient<Outcome>>,
    #[serde(default)]
    attachment: Option<Lenient<Attachment>>,
    #[serde(default)]
    pr_number: Option<u64>,
    #[serde(default)]
    pr_repository: Option<String>,
    #[serde(default)]
    pr_url: Option<String>,
}

#[derive(Deserialize)]
struct Message {
    #[serde(default)]
    content: Option<Parts>,
}

#[derive(Default, Deserialize)]
struct Part {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    input: Option<Lenient<Input>>,
    #[serde(default)]
    tool_use_id: Option<String>,
    #[serde(default)]
    is_error: Option<bool>,
    #[serde(default)]
    content: Option<Head>,
}

impl Part {
    fn text(text: Option<String>) -> Self {
        Self {
            kind: "text".into(),
            text,
            ..Self::default()
        }
    }
}

/// What a tool was asked: only what is shown of it.
#[derive(Default, Deserialize)]
struct Input {
    #[serde(default)]
    command: Text,
    #[serde(default)]
    file_path: Text,
    #[serde(default)]
    notebook_path: Text,
    #[serde(default)]
    pattern: Text,
    #[serde(default)]
    url: Text,
    #[serde(default)]
    query: Text,
    #[serde(default)]
    subagent_type: Text,
    #[serde(default)]
    description: Text,
    #[serde(default)]
    old_string: Text,
    #[serde(default)]
    new_string: Text,
    #[serde(default)]
    content: Lines,
    #[serde(default)]
    todos: Option<Vec<Lenient<plan::TodoInput>>>,
    #[serde(default)]
    subject: Text,
    #[serde(default)]
    status: Text,
    #[serde(rename = "taskId", default)]
    task_id: Text,
}

/// Claude Code's own account of a tool's answer (`toolUseResult`).
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Outcome {
    #[serde(rename = "type", default)]
    kind: Text,
    #[serde(default)]
    structured_patch: Option<Vec<Patch>>,
    /// A file written whole: its lines.
    #[serde(default)]
    content: Lines,
    #[serde(default)]
    status: Text,
    #[serde(default)]
    total_tool_use_count: Option<u64>,
    /// A command gone on in the background: it has no answer yet.
    #[serde(default)]
    background_task_id: Text,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Patch {
    #[serde(default)]
    old_start: usize,
    #[serde(default)]
    new_start: usize,
    #[serde(default)]
    lines: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Attachment {
    #[serde(rename = "type", default)]
    kind: Text,
    #[serde(default)]
    decision: Text,
    #[serde(default)]
    hook_event: Text,
    #[serde(rename = "toolUseID", default)]
    tool_use_id: Text,
    #[serde(default)]
    command_mode: Text,
    #[serde(default)]
    is_meta: Option<bool>,
    #[serde(default)]
    prompt: Option<Parts>,
}

#[cfg(test)]
mod tests;
