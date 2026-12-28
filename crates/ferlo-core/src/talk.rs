//! "Fale com o Ferlo" (20/12): one line under the pointer. What it is, read
//! with no AI: a reminder (the tasks read it), a word for the music, a
//! question (a fast model answers it, with no tools), or work for an agent.
//! Since 21/12 it does the rest from there too: what it knows, the JiraBot,
//! the ObsidianBot, a quick note, a task, Cleanup and PRs. What changes
//! something waits for a click; approving is never done there, and deleting
//! only by the JiraBot or the ObsidianBot, on its red card (23/12).
//! Since 22/12 what the rules do not take goes to the model, which only
//! chooses steps from a closed list ([`Step`]); Ferlo runs each one. Since
//! 23/12 it changes Ferlo itself too: its Settings ([`settings`]), the bots
//! and your own agents, at once and with Desfazer, only when the line you
//! typed asks for a change ([`unbacked`]).

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;

use crate::explain::{answer, answer_args};
use crate::notes::secrets::mask;
use crate::protection::{Kind, Level};

pub mod chats;
pub mod settings;
use crate::tasks::clock::{At, Day, Time};
use crate::tasks::{words as task_words, Priority, Repeat, View, When};

mod intent;
mod prompt;
mod read;
#[cfg(test)]
mod tests;

pub use intent::*;
pub use prompt::*;
pub use read::*;

/// What was written on the line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Intent {
    Remind,
    Music {
        play: Play,
    },
    Question,
    Work,
    /// "o que você sabe fazer?": the list.
    Help,
    /// For the JiraBot: a card, a page, a key ("PROJ-12"), a comment.
    Jira,
    /// For the ObsidianBot; `organize`, it asks how first, in Notas.
    Notes {
        organize: bool,
    },
    /// "anota: …": a quick note, its words.
    Note {
        text: String,
    },
    /// "cria tarefa …": what goes to the tasks (`text`) and how they read
    /// it, shown before it is made, on a click.
    Task {
        text: String,
        title: String,
        priority: Priority,
        day: Option<Day>,
        time: Option<Time>,
    },
    /// Cleanup.
    Clean,
    /// PRs, that one when numbered; approving stays yours.
    Pr {
        number: Option<u32>,
        approve: bool,
    },
    /// Cues of two different actions (22/12): no single rule takes it, the
    /// model splits it into steps. Only with Ferlo's AI on.
    Many,
    /// It points at what was said before ("abre ela", "e o outro card?",
    /// "manda isso pro JiraBot também", 23/12): the model reads it with the
    /// conversation. Only with Ferlo's AI on and earlier turns.
    Follow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Play {
    Play,
    Pause,
    Next,
    Previous,
}

/// The longest question sent, in characters.
pub const MAX_QUESTION: usize = 2_000;
/// The longest answer kept, in characters.
const MAX_ANSWER: usize = 1_200;

const REMIND: [&str; 8] = [
    "lembra", "lembre", "lembrar", "lembrete", "avisa", "avise", "remind", "reminder",
];
const ASKING: [&str; 22] = [
    "o",
    "que",
    "como",
    "por",
    "porque",
    "qual",
    "quais",
    "quando",
    "onde",
    "quem",
    "quanto",
    "what",
    "how",
    "why",
    "which",
    "when",
    "where",
    "who",
    "explica",
    "explain",
    "resume",
    "summarize",
];

/// One step the model chose (22/12), checked here: the island runs it as its
/// own buttons do. Reading and opening run by themselves; a task, a note, an
/// agent's conversation, a review request and a change to a task wait for a
/// click. A setting, a favorite, an agent of yours and a stricter security
/// rule are changed at once, with Desfazer (23/12). Approving and an agent's
/// permission are never steps, and a looser rule only opens its page;
/// deleting is a jira or a notes step, on that bot's red card with Allow, or
/// a task, an agent of yours or conversations, on a red card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Step {
    /// A task or a reminder, read as the tasks read it, made on a click.
    Task {
        text: String,
        title: String,
        priority: Priority,
        day: Option<Day>,
        time: Option<Time>,
    },
    /// A quick note, kept on a click.
    Note {
        text: String,
    },
    /// For the ObsidianBot.
    Notes {
        text: String,
    },
    /// For the JiraBot.
    Jira {
        text: String,
    },
    /// Work for a coding agent: its prompt, sent on a click.
    Agent {
        text: String,
    },
    /// That pull request, by its number or else its name; the list with neither.
    Pr {
        number: Option<u32>,
        name: Option<String>,
    },
    /// A page of the island, opened by itself (23/12).
    Open {
        page: Page,
    },
    /// One of your tasks, named in words: the island finds it (asks which
    /// when several match), and it changes on your click.
    TaskDone {
        text: String,
    },
    /// Moved to tomorrow.
    TaskLater {
        text: String,
    },
    /// Its day, its hour, how it repeats, its priority (23/12): `to`, as the
    /// tasks read it; the rest is how they do, shown on its card.
    TaskEdit {
        text: String,
        to: String,
        day: Option<Day>,
        time: Option<Time>,
        repeat: Option<Repeat>,
        priority: Option<Priority>,
        undated: bool,
        /// Now, which `to` was read at: its "amanhã" stays that day.
        at: At,
    },
    TaskRename {
        text: String,
        to: String,
    },
    /// Written at the end of its description.
    TaskNote {
        text: String,
        to: String,
    },
    /// One more step in it.
    TaskStep {
        text: String,
        to: String,
    },
    /// Done, back to open.
    TaskReopen {
        text: String,
    },
    /// On its red card.
    TaskDelete {
        text: String,
    },
    /// A note, by its name: opened once the island finds it.
    OpenNote {
        text: String,
    },
    /// A Jira card or a Confluence page, by its key or its title.
    OpenCard {
        text: String,
    },
    /// Asking these people to review that pull request of yours, on a click.
    Review {
        number: Option<u32>,
        names: Vec<String>,
    },
    Analysis {
        number: Option<u32>,
    },
    Clean,
    Music {
        play: Play,
    },
    /// A setting of Ferlo's changed ([`settings::checked`]).
    Set {
        key: String,
        value: String,
    },
    /// Settings, on that page: what only you change there.
    Settings {
        page: String,
    },
    /// A card, a page or (`note`) a note into your favorites, or out of them.
    Fav {
        text: String,
        note: bool,
        on: bool,
    },
    /// An agent of yours made, changed or, on its red card, deleted.
    AgentMake {
        text: String,
        guide: Draft,
    },
    AgentChange {
        text: String,
        guide: Draft,
    },
    AgentDelete {
        text: String,
    },
    /// The earlier conversations of those deleted, on a red card; only the
    /// ones older than `days`, when given.
    ChatsDelete {
        of: Vec<Chatty>,
        days: Option<u32>,
    },
    /// A security rule: stricter, it changes; looser, the island only opens its page.
    Protect {
        rule: Kind,
        level: Level,
    },
}

/// Who has conversations to delete.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Chatty {
    Jira,
    Obsidian,
    Ferlo,
}

/// What the line says of an agent of yours; the rest is the island's to fill.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Draft {
    pub name: Option<String>,
    /// One of [`crate::guides::GUIDE_BASES`].
    pub base: Option<String>,
    /// A model by its name ("opus"): the island finds it in its agent's menu.
    pub model: Option<String>,
    pub color: Option<String>,
    pub read_only: Option<bool>,
    pub instructions: Option<String>,
}

/// "base: codex; model: opus; color: violet; read_only: yes; instructions: …",
/// each once and only what it knows; the instructions come last, whole.
fn draft(to: &str) -> Draft {
    let mut out = Draft::default();
    let low = to.to_ascii_lowercase();
    let (head, instructions) = match low.find("instructions:") {
        Some(at) => (&to[..at], Some(to[at + "instructions:".len()..].trim())),
        None => (to, None),
    };
    out.instructions = instructions.filter(|i| !i.is_empty()).map(str::to_owned);
    for part in head.split(';') {
        let Some((key, value)) = part.split_once(':') else {
            continue;
        };
        let value = value.trim();
        let word = value.to_lowercase();
        let one = |all: &[&str]| all.contains(&word.as_str()).then(|| word.clone());
        match key.trim().to_lowercase().as_str() {
            "name" if !value.is_empty() => out.name = Some(value.to_owned()),
            "base" => out.base = one(&crate::guides::GUIDE_BASES),
            "color" => out.color = one(&crate::guides::GUIDE_COLORS),
            "model" => out.model = Some(word).filter(|m| crate::requests::is_slug(m)),
            "read_only" => {
                out.read_only = match word.as_str() {
                    "yes" | "true" => Some(true),
                    "no" | "false" => Some(false),
                    _ => None,
                }
            }
            _ => {}
        }
    }
    out
}

/// The island's pages a step opens, by the names the island gives them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Page {
    /// Home.
    Notices,
    Tasks,
    Notes,
    Jira,
    Atlantis,
    Prs,
    Cleanup,
    /// What Ferlo can use, and what is connected.
    Catalog,
    Music,
    Agents,
    Settings,
    /// Ferlo's own page, where you talk to it.
    Ferlo,
}

/// A page by the name the model wrote, in English or Portuguese.
fn page(name: &str) -> Option<Page> {
    Some(match words(name).join(" ").as_str() {
        "home" | "inicio" => Page::Notices,
        "tasks" | "tarefas" => Page::Tasks,
        "notes" | "notas" => Page::Notes,
        "jira" | "confluence" => Page::Jira,
        "atlantis" => Page::Atlantis,
        "prs" | "pull requests" => Page::Prs,
        "cleanup" | "limpeza" => Page::Cleanup,
        "catalog" | "catalogo" | "integrations" | "integracoes" => Page::Catalog,
        "music" | "musica" => Page::Music,
        "agents" | "agentes" => Page::Agents,
        "settings" | "ajustes" => Page::Settings,
        "ferlo" => Page::Ferlo,
        _ => return None,
    })
}

/// Ferlo's answer: a sentence of what it does, or the answer to a question;
/// `work`, the question needs an agent at the code (reading it, running
/// something); `steps`, what Ferlo does for it; `dropped`, a delete the line
/// itself never asked for was left out (the island says so). `asks`, the line
/// itself asks for a change: one that has a way back goes at once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Said {
    pub answer: String,
    pub work: bool,
    pub steps: Vec<Step>,
    pub dropped: bool,
    pub asks: bool,
}

/// The most steps kept of one line: "reagenda as atrasadas" is one for each.
pub const MAX_STEPS: usize = 12;
/// The longest text of a step, in characters.
const MAX_STEP: usize = 500;
/// The largest pull request number taken.
const MAX_NUMBER: u64 = 999_999;
/// Who is asked for a review, at most, and each name's length.
const MAX_NAMES: usize = 10;
const MAX_NAME: usize = 60;

/// The answer's shape, for Claude Code and for Codex alike. Strict, as
/// Codex's structured output wants it: every field required, nothing else.
pub const SCHEMA: &str = r#"{"type":"object","properties":{"answer":{"type":"string"},"work":{"type":"boolean"},"steps":{"type":"array","items":{"type":"object","properties":{"do":{"type":"string","enum":["task","note","notes","jira","agent","pr","review","analysis","clean","music","open","task_done","task_later","task_edit","task_rename","task_note","task_step","task_reopen","task_delete","open_note","open_card","set","settings","fav","unfav","agent_make","agent_change","agent_delete","chats_delete","protect"]},"text":{"type":"string"},"to":{"type":["string","null"]},"number":{"type":["integer","null"]}},"required":["do","text","to","number"],"additionalProperties":false}}},"required":["answer","work","steps"],"additionalProperties":false}"#;

/// Ferlo's own model when you talk to it (20/12, decision 40): the fast one
/// unless chosen; "none" leaves only what it understands by itself. Since
/// 23/12 Opus too, or a Codex model, kept as [`CODEX_MODEL`] and its id.
pub const TALK_MODELS: [&str; 4] = ["haiku", "sonnet", "opus", "none"];
pub const DEFAULT_TALK_MODEL: &str = "haiku";
pub const CODEX_MODEL: &str = "codex:";
