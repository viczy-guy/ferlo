//! The agent's own list of what is to do (25/12): Claude Code writes it
//! whole (`TodoWrite`) or one task at a time (`TaskCreate`, `TaskUpdate`).
//! The Codex's does not come in its file.

use super::super::words;
use super::read::Text;
use super::Input;
use serde::{Deserialize, Serialize};

/// Its tasks, at most, and a task's words.
const MAX_TODOS: usize = 30;
const MAX_WORDS: usize = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TodoState {
    Waiting,
    Now,
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Todo {
    pub text: String,
    pub state: TodoState,
    /// Its number in the list ("3"), and the call that made it until its answer says it.
    #[serde(skip)]
    id: String,
    #[serde(skip)]
    call: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Plan {
    pub todos: Vec<Todo>,
    /// When it last changed, as the agent wrote it.
    pub at: Option<String>,
    /// Tasks made one at a time so far: the next one's number, until its answer says it.
    #[serde(skip)]
    made: usize,
}

#[derive(Default, Deserialize)]
pub(super) struct TodoInput {
    #[serde(default)]
    content: Text,
    #[serde(default)]
    status: Text,
}

fn state(status: &Text) -> TodoState {
    match status.0.as_deref() {
        Some("completed") => TodoState::Done,
        Some("in_progress") => TodoState::Now,
        _ => TodoState::Waiting,
    }
}

impl Plan {
    /// A call to one of the list's tools; `false` for any other tool.
    pub(super) fn asked(
        &mut self,
        name: &str,
        input: &Input,
        call: Option<&str>,
        now: &Option<String>,
    ) -> bool {
        let text = |text: &Text| words(text.0.as_deref().unwrap_or_default(), MAX_WORDS);
        match name {
            "TodoWrite" => {
                self.todos = input
                    .todos
                    .iter()
                    .flatten()
                    .filter_map(|todo| todo.0.as_ref())
                    .take(MAX_TODOS)
                    .map(|todo| Todo {
                        text: text(&todo.content),
                        state: state(&todo.status),
                        id: String::new(),
                        call: None,
                    })
                    .collect();
            }
            "TaskCreate" => {
                // The last list was over: this begins another.
                if self.todos.iter().all(|t| t.state == TodoState::Done) {
                    self.todos.clear();
                }
                self.made += 1;
                if self.todos.len() < MAX_TODOS {
                    self.todos.push(Todo {
                        text: text(&input.subject),
                        state: TodoState::Waiting,
                        id: self.made.to_string(),
                        call: call.map(Into::into),
                    });
                }
            }
            "TaskUpdate" => {
                let id = input.task_id.0.as_deref().unwrap_or_default();
                if input.status.0.as_deref() == Some("deleted") {
                    self.todos.retain(|t| t.id != id);
                } else if let Some(todo) = self.todos.iter_mut().find(|t| t.id == id) {
                    if input.status.0.is_some() {
                        todo.state = state(&input.status);
                    }
                    if input.subject.0.is_some() {
                        todo.text = text(&input.subject);
                    }
                }
            }
            "TaskList" | "TaskGet" => return true,
            _ => return false,
        }
        self.at.clone_from(now);
        true
    }

    /// "Task #7 created successfully": the number the next updates name it by.
    pub(super) fn answered(&mut self, call: &str, answer: &str) {
        let Some(todo) = self
            .todos
            .iter_mut()
            .find(|t| t.call.as_deref() == Some(call))
        else {
            return;
        };
        let number: String = answer
            .split_once('#')
            .map(|(_, rest)| rest.chars().take_while(char::is_ascii_digit).collect())
            .unwrap_or_default();
        if !number.is_empty() {
            todo.id = number;
        }
        todo.call = None;
    }
}
