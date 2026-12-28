//! The JiraBot's earlier conversations (21/12): "+" puts the one on screen
//! away instead of dropping it, and its row brings it back. Kept in Ferlo's
//! own file since 23/12 ([`to_values`]): what was asked, what it answered
//! and which changes were made, never the text of a change nor of a card.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::seen::host_of;
use super::{Item, State};
use crate::kept::{self, Kept};

/// A conversation put away, as its card shows it.
#[derive(Debug, Clone, Serialize)]
pub struct Past {
    /// Its first question's id: how the island names it.
    pub id: u64,
    /// Its first question.
    pub ask: String,
    /// How its last question ended.
    pub state: State,
    /// When its last question ended.
    pub at_ms: u64,
    pub star: bool,
    #[serde(skip)]
    pub items: Vec<Item>,
}

impl Kept for Past {
    fn at_ms(&self) -> u64 {
        self.at_ms
    }
    fn star(&self) -> bool {
        self.star
    }
}

/// A conversation in the file.
#[derive(Serialize, Deserialize)]
struct Chat {
    at_ms: u64,
    #[serde(default)]
    star: bool,
    turns: Vec<Turn>,
}

/// A question in the file: what the island draws of it, and its answer as it
/// wrote it, for the next question.
#[derive(Serialize, Deserialize)]
struct Turn {
    #[serde(flatten)]
    item: Item,
    #[serde(default)]
    said: String,
}

/// The conversations as the file keeps them.
pub fn to_values(past: Vec<Past>) -> Vec<Value> {
    past.into_iter()
        .filter_map(|one| {
            let turns = one.items.into_iter().map(|item| {
                let mut item = item.ended();
                item.proposals.clear();
                for change in &mut item.changes {
                    change.text = None;
                    change.rows.clear();
                }
                Turn {
                    said: item.said.clone(),
                    item,
                }
            });
            let chat = Chat {
                at_ms: one.at_ms,
                star: one.star,
                turns: turns.collect(),
            };
            serde_json::to_value(chat).ok()
        })
        .collect()
}

/// The ones the file kept, and whether each could be read: one that cannot
/// is left out, and the file is not to be written over.
pub fn from_values(chats: Vec<Value>) -> (Vec<Past>, bool) {
    let mut past = Vec::new();
    let mut whole = true;
    for chat in chats {
        let Ok(chat) = serde_json::from_value::<Chat>(chat) else {
            whole = false;
            continue;
        };
        let items = chat.turns.into_iter().map(|turn| Item {
            said: turn.said,
            ..turn.item.ended()
        });
        put_away(&mut past, items.collect(), chat.at_ms, chat.star);
    }
    (past, whole)
}

/// The sites their answers link to: yours, as they were when it read them.
pub fn sites(past: &[Past]) -> BTreeSet<String> {
    past.iter()
        .flat_map(|one| &one.items)
        .flat_map(|item| {
            let lines = item.answer.iter().chain(&item.after);
            let links = lines.flat_map(|l| &l.pieces).filter_map(|p| p.url.as_ref());
            links.chain(item.changes.iter().filter_map(|c| c.url.as_ref()))
        })
        .filter_map(|url| host_of(url).map(str::to_owned))
        .collect()
}

/// `items`, the conversation on screen, put away as the newest; an empty one goes nowhere.
pub fn put_away(past: &mut Vec<Past>, items: Vec<Item>, at_ms: u64, star: bool) {
    let (Some(first), Some(last)) = (items.first(), items.last()) else {
        return;
    };
    let (id, ask, state) = (first.id, first.ask.clone(), last.state);
    past.insert(
        0,
        Past {
            id,
            ask,
            state,
            at_ms,
            star,
            items,
        },
    );
    kept::trim(past, 0, 0);
}

/// The conversation `id` back on screen, the one there (ended at `at_ms`)
/// put away in its place: when the one back ended, and whether it is
/// starred; `None` when it is not kept.
pub fn reopen(
    past: &mut Vec<Past>,
    items: &mut Vec<Item>,
    id: u64,
    at_ms: u64,
    star: bool,
) -> Option<(u64, bool)> {
    let at = past.iter().position(|p| p.id == id)?;
    let back = past.remove(at);
    put_away(past, std::mem::replace(items, back.items), at_ms, star);
    Some((back.at_ms, back.star))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn talk(ids: &[u64]) -> Vec<Item> {
        ids.iter()
            .map(|id| {
                let mut item = Item::new(*id, format!("q{id}"));
                item.state = State::Done;
                item
            })
            .collect()
    }

    #[test]
    fn a_conversation_put_away_is_named_by_its_first_question_and_dated_by_its_end() {
        let mut past = Vec::new();
        let mut items = talk(&[3, 4]);
        items[1].state = State::Failed;
        put_away(&mut past, items, 50, false);
        assert_eq!(past.len(), 1);
        assert_eq!(
            (
                past[0].id,
                past[0].ask.as_str(),
                past[0].state,
                past[0].at_ms
            ),
            (3, "q3", State::Failed, 50)
        );
        assert_eq!(past[0].items.len(), 2);
    }

    #[test]
    fn an_empty_conversation_is_not_put_away() {
        let mut past = Vec::new();
        put_away(&mut past, Vec::new(), 1, false);
        assert!(past.is_empty());
    }

    #[test]
    fn the_newest_comes_first_and_the_oldest_is_forgotten() {
        let mut past = Vec::new();
        for id in 1..=kept::MAX_CHATS as u64 + 2 {
            put_away(&mut past, talk(&[id]), id, false);
        }
        assert_eq!(past.len(), kept::MAX_CHATS);
        assert_eq!(past[0].id, kept::MAX_CHATS as u64 + 2);
        assert_eq!(past.last().map(|p| p.id), Some(3));
    }

    #[test]
    fn reopening_swaps_it_with_the_one_on_screen() {
        let mut past = Vec::new();
        put_away(&mut past, talk(&[1, 2]), 10, false);
        let mut items = talk(&[5]);
        assert_eq!(
            reopen(&mut past, &mut items, 1, 20, false),
            Some((10, false))
        );
        assert_eq!(items.iter().map(|i| i.id).collect::<Vec<_>>(), [1, 2]);
        assert_eq!((past.len(), past[0].id, past[0].at_ms), (1, 5, 20));
    }

    #[test]
    fn reopening_from_an_empty_screen_puts_nothing_away() {
        let mut past = Vec::new();
        put_away(&mut past, talk(&[1]), 10, false);
        let mut items = Vec::new();
        assert_eq!(
            reopen(&mut past, &mut items, 1, 20, false),
            Some((10, false))
        );
        assert!(past.is_empty() && items.len() == 1);
    }

    #[test]
    fn one_not_kept_changes_nothing() {
        let mut past = Vec::new();
        put_away(&mut past, talk(&[1]), 10, false);
        let mut items = talk(&[5]);
        assert_eq!(reopen(&mut past, &mut items, 9, 20, false), None);
        assert_eq!((past.len(), items[0].id), (1, 5));
    }

    #[test]
    fn a_conversation_kept_in_the_file_comes_back_as_it_was_told() {
        let mut items = talk(&[3, 4]);
        items[0].said = "O **PROJ-12** está parado".into();
        items[0].answer = crate::jira::read_answer(
            "[PROJ-12](https://acme.atlassian.net/browse/PROJ-12)",
            &BTreeSet::from(["acme.atlassian.net".to_owned()]),
        );
        // Cut by Ferlo closing: never shown as still at it.
        items[1].state = State::Reading;
        let mut past = Vec::new();
        put_away(&mut past, items, 50, true);
        let text = kept::to_file(to_values(past));
        let (back, whole) = from_values(kept::from_file(&text).unwrap());
        assert!(whole);
        assert_eq!((back[0].id, back[0].at_ms, back[0].star), (3, 50, true));
        assert_eq!(back[0].items[0].said, "O **PROJ-12** está parado");
        assert_eq!(back[0].items[1].state, State::Failed);
        assert_eq!(back[0].items[1].error.as_deref(), Some(crate::jira::CLOSED));
        assert_eq!(sites(&back), BTreeSet::from(["acme.atlassian.net".into()]));
    }

    #[test]
    fn one_the_file_has_broken_is_left_out_and_the_others_come_back() {
        let mut past = Vec::new();
        put_away(&mut past, talk(&[1]), 10, false);
        let mut chats = to_values(past);
        chats.push(serde_json::json!({ "at_ms": "yesterday" }));
        let (back, whole) = from_values(chats);
        assert_eq!((back.len(), whole), (1, false));
    }
}
