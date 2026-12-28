//! Ferlo's conversations (23/12): what you said on the talk line and what
//! Ferlo answered, one under the other, kept on this computer only. With a
//! new line the model gets the last turns, so "abre ela" or "e o outro
//! card?" point at something. Each text is masked ([`mask`]) before it is
//! kept or sent, and capped.

use serde::{Deserialize, Serialize};

use crate::kept::{self, Kept};
use crate::notes::secrets::mask;

pub use crate::kept::{MAX_BYTES, MAX_CHATS};

/// Turns kept of one conversation: its last ones.
pub const MAX_TURNS: usize = 60;
/// Each text kept, in characters, and the lines a turn did.
const MAX_TEXT: usize = 2_000;
const MAX_DID: usize = 6;
/// Turns the model gets with a new line, and each text's length there.
pub const HISTORY: usize = 10;
const HISTORY_TEXT: usize = 600;
const MAX_TITLE: usize = 80;

/// One turn: what you said, Ferlo's answer, and what each step did or what
/// a bot answered.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turn {
    pub me: String,
    #[serde(default)]
    pub said: String,
    #[serde(default)]
    pub did: Vec<String>,
    /// What was attached to it (23/12).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<crate::attach::Attached>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chat {
    /// When it began, in ms: its name.
    pub id: u64,
    /// When it last changed.
    pub at_ms: u64,
    pub turns: Vec<Turn>,
    /// Starred: it does not go by itself.
    #[serde(default)]
    pub star: bool,
}

impl Kept for Chat {
    fn at_ms(&self) -> u64 {
        self.at_ms
    }
    fn star(&self) -> bool {
        self.star
    }
}

/// A conversation in the list: its first line is its title.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Listed {
    pub id: u64,
    pub title: String,
    pub at_ms: u64,
    pub star: bool,
}

/// The file: the conversations, the newest first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chats {
    #[serde(default)]
    chats: Vec<Chat>,
}

/// `text` masked, its control characters but line breaks as spaces, cut at
/// `max` characters. Spaces first, so `export<TAB>TOKEN=…` keeps the gap the
/// detector looks for; masked before it is cut: a key cut in half would no
/// longer look like one.
fn capped(text: &str, max: usize) -> String {
    // Masking reads each line: a huge text is cut well past `max` first.
    let head: String = text
        .chars()
        .map(|c| if c == '\n' || !c.is_control() { c } else { ' ' })
        .take(max * 4)
        .collect();
    let masked = mask(head.trim());
    if masked.chars().count() <= max {
        return masked;
    }
    let cut: String = masked.chars().take(max).collect();
    format!("{}…", cut.trim_end())
}

/// On one line: what goes to the model.
fn one_line(text: &str, max: usize) -> String {
    capped(&text.split_whitespace().collect::<Vec<_>>().join(" "), max)
}

fn clean(turn: &Turn) -> Turn {
    Turn {
        me: capped(&turn.me, MAX_TEXT),
        said: capped(&turn.said, MAX_TEXT),
        did: turn
            .did
            .iter()
            .map(|did| capped(did, MAX_TEXT))
            .filter(|did| !did.is_empty())
            .take(MAX_DID)
            .collect(),
        files: turn
            .files
            .iter()
            .filter(|file| crate::attach::came_ms(&file.id).is_some())
            .take(crate::attach::MAX_FILES)
            .map(|file| crate::attach::Attached {
                name: capped(&crate::attach::safe_name(&file.name), MAX_TITLE),
                ..file.clone()
            })
            .collect(),
    }
}

/// Its first line, as you wrote it (masked).
pub fn title(chat: &Chat) -> String {
    let first = chat.turns.first().map_or("", |turn| turn.me.as_str());
    one_line(first.lines().next().unwrap_or(""), MAX_TITLE)
}

impl Chats {
    /// One that cannot be read is an error, so it is not written over.
    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| format!("cannot read the conversations: {e}"))
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn list(&self) -> Vec<Listed> {
        self.chats
            .iter()
            .map(|chat| Listed {
                id: chat.id,
                title: title(chat),
                at_ms: chat.at_ms,
                star: chat.star,
            })
            .collect()
    }

    pub fn get(&self, id: u64) -> Option<&Chat> {
        self.chats.iter().find(|chat| chat.id == id)
    }

    /// Kept in its place by when it changed, in place of the one with its
    /// id, still starred if that one was: its last turns, each text masked and
    /// capped. One with nothing said is not kept. One whole conversation
    /// always fits the file (a test checks it), so it is never refused.
    pub fn put(&mut self, chat: &Chat) {
        let star = chat.star || self.get(chat.id).is_some_and(|one| one.star);
        self.chats.retain(|one| one.id != chat.id);
        let from = chat.turns.len().saturating_sub(MAX_TURNS);
        let turns: Vec<Turn> = chat.turns[from..]
            .iter()
            .map(clean)
            .filter(|turn| !turn.me.is_empty())
            .collect();
        if turns.is_empty() {
            return;
        }
        self.chats.push(Chat {
            id: chat.id,
            at_ms: chat.at_ms,
            turns,
            star,
        });
        self.trim(0, 0);
        while self.chats.len() > 1 && self.to_json().len() as u64 > MAX_BYTES {
            let stars: Vec<bool> = self.chats.iter().map(Kept::star).collect();
            self.chats.remove(kept::oldest(&stars));
        }
    }

    /// Without the ones past their `days` (0: none is).
    pub fn trim(&mut self, days: u16, now_ms: u64) {
        kept::trim(&mut self.chats, days, now_ms);
    }

    pub fn star(&mut self, id: u64, on: bool) {
        if let Some(chat) = self.chats.iter_mut().find(|chat| chat.id == id) {
            chat.star = on;
        }
    }

    /// Taken out: given back for its Undo.
    pub fn delete(&mut self, id: u64) -> Option<Chat> {
        let at = self.chats.iter().position(|chat| chat.id == id)?;
        Some(self.chats.remove(at))
    }
}

/// The conversation so far, for the model: its last turns, oldest first,
/// each text on one line, masked and capped. Empty when there is none.
pub fn history(turns: &[Turn]) -> String {
    let from = turns.len().saturating_sub(HISTORY);
    turns[from..]
        .iter()
        .map(|turn| {
            let mut out = format!("You: {}", one_line(&turn.me, HISTORY_TEXT));
            if !turn.said.trim().is_empty() {
                out.push_str(&format!("\nFerlo: {}", one_line(&turn.said, HISTORY_TEXT)));
            }
            for did in turn.did.iter().take(MAX_DID) {
                out.push_str(&format!("\n- {}", one_line(did, HISTORY_TEXT)));
            }
            out
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(me: &str) -> Turn {
        Turn {
            files: vec![],
            me: me.into(),
            said: "Feito.".into(),
            did: vec![],
        }
    }

    fn chat(id: u64, at_ms: u64, turns: Vec<Turn>) -> Chat {
        Chat {
            id,
            at_ms,
            turns,
            star: false,
        }
    }

    #[test]
    fn a_conversation_is_kept_newest_first_and_saved_again_in_its_place() {
        let mut all = Chats::default();
        all.put(&chat(1, 10, vec![turn("abre o PROJ-12")]));
        all.put(&chat(2, 20, vec![turn("toca")]));
        all.put(&chat(
            1,
            30,
            vec![turn("abre o PROJ-12"), turn("e o outro card?")],
        ));
        let list = all.list();
        assert_eq!(list.iter().map(|l| l.id).collect::<Vec<_>>(), vec![1, 2]);
        assert_eq!(list[0].title, "abre o PROJ-12");
        assert_eq!(all.get(1).unwrap().turns.len(), 2);
        let back = Chats::from_json(&all.to_json()).unwrap();
        assert_eq!(back, all);
    }

    #[test]
    fn a_conversation_with_nothing_said_is_not_kept() {
        let mut all = Chats::default();
        all.put(&chat(1, 10, vec![]));
        all.put(&chat(2, 10, vec![turn("   ")]));
        assert!(all.list().is_empty());
        // Its only turn undone: saved empty, it goes from the file.
        all.put(&chat(3, 10, vec![turn("oi")]));
        all.put(&chat(3, 11, vec![]));
        assert!(all.list().is_empty());
    }

    #[test]
    fn thirty_conversations_and_sixty_turns_each_are_kept_at_most() {
        let mut all = Chats::default();
        for id in 0..(MAX_CHATS as u64 + 5) {
            all.put(&chat(id, id, vec![turn("oi")]));
        }
        assert_eq!(all.list().len(), MAX_CHATS);
        // The oldest went.
        assert!(all.get(0).is_none() && all.get(MAX_CHATS as u64 + 4).is_some());
        let many: Vec<Turn> = (0..MAX_TURNS + 7)
            .map(|n| turn(&format!("linha {n}")))
            .collect();
        all.put(&chat(100, 100, many));
        let kept = &all.get(100).unwrap().turns;
        assert_eq!(kept.len(), MAX_TURNS);
        assert_eq!(kept[0].me, "linha 7");
    }

    #[test]
    fn a_starred_conversation_stays_starred_when_it_goes_on_and_past_its_days() {
        let mut all = Chats::default();
        all.put(&chat(1, 10, vec![turn("a")]));
        all.put(&chat(2, 11, vec![turn("b")]));
        all.star(1, true);
        all.put(&chat(1, 12, vec![turn("a"), turn("c")]));
        assert!(all.list()[0].star);
        all.trim(7, 8 * 24 * 60 * 60 * 1000);
        assert_eq!(all.list().iter().map(|l| l.id).collect::<Vec<_>>(), [1]);
        all.star(1, false);
        all.trim(7, 8 * 24 * 60 * 60 * 1000);
        assert!(all.list().is_empty());
    }

    #[test]
    fn credentials_are_masked_before_they_are_kept() {
        let mut all = Chats::default();
        let key = format!("ghp_{}", "a".repeat(36));
        all.put(&chat(
            1,
            1,
            vec![Turn {
                files: vec![],
                me: format!("guarda o token {key}"),
                said: "password: hunter22".into(),
                did: vec![format!("JiraBot: {key}")],
            }],
        ));
        let json = all.to_json();
        assert!(!json.contains(&key) && !json.contains("hunter22"), "{json}");
        // A tab before the name is a gap, not nothing: still masked.
        let mut tabbed = Chats::default();
        tabbed.put(&chat(
            2,
            2,
            vec![turn("export\tTOKEN=abcdef123456 e\r\nsenha:\tqwerty99")],
        ));
        let json = tabbed.to_json();
        assert!(
            !json.contains("abcdef123456") && !json.contains("qwerty99"),
            "{json}"
        );
        assert!(!history(&tabbed.get(2).unwrap().turns).contains("abcdef123456"));
        assert!(json.contains(crate::notes::secrets::MASK));
        assert!(!all.list()[0].title.contains(&key));
    }

    #[test]
    fn each_text_is_capped_and_a_key_cut_by_the_cap_is_still_masked() {
        let key = format!("ghp_{}", "b".repeat(36));
        // The key straddles the cap: masked first, it never shows in part.
        let me = format!("{} {key}", "x".repeat(MAX_TEXT - 10));
        let kept = clean(&Turn {
            files: vec![],
            me,
            said: "\u{7}ok\nfim".into(),
            did: (0..10).map(|n| format!("passo {n}")).collect(),
        });
        assert!(kept.me.chars().count() <= MAX_TEXT + 1);
        assert!(!kept.me.contains("bbbbbbbbbb"), "{}", kept.me);
        assert_eq!(kept.said, "ok\nfim");
        assert_eq!(kept.did.len(), MAX_DID);
    }

    #[test]
    fn the_worst_whole_conversation_still_fits_the_file() {
        let wide = "😀".repeat(MAX_TEXT);
        let full = Turn {
            files: vec![],
            me: wide.clone(),
            said: wide.clone(),
            did: vec![wide.clone(); MAX_DID],
        };
        let mut all = Chats::default();
        all.put(&chat(1, 1, vec![full.clone(); MAX_TURNS]));
        all.put(&chat(2, 2, vec![full; MAX_TURNS]));
        assert!(all.to_json().len() as u64 <= MAX_BYTES);
        // The newest stays; the older one went to make room.
        assert!(all.get(2).is_some() && all.get(1).is_none());
    }

    #[test]
    fn a_deleted_conversation_comes_back_whole_for_its_undo() {
        let mut all = Chats::default();
        all.put(&chat(1, 10, vec![turn("a")]));
        all.put(&chat(2, 20, vec![turn("b")]));
        let gone = all.delete(1).unwrap();
        assert!(all.get(1).is_none() && all.delete(1).is_none());
        all.put(&gone);
        assert_eq!(
            all.list().iter().map(|l| l.id).collect::<Vec<_>>(),
            vec![2, 1]
        );
    }

    #[test]
    fn a_file_that_cannot_be_read_is_an_error_and_unknown_fields_are_ignored() {
        assert!(Chats::from_json("not json").is_err());
        let read = Chats::from_json(
            r#"{"chats":[{"id":1,"at_ms":2,"turns":[{"me":"oi","new":true}]}],"later":1}"#,
        )
        .unwrap();
        assert_eq!(read.get(1).unwrap().turns[0].said, "");
    }

    #[test]
    fn the_model_gets_the_last_ten_turns_on_one_line_each_and_masked() {
        let mut turns: Vec<Turn> = (0..12).map(|n| turn(&format!("linha {n}"))).collect();
        turns.push(Turn {
            files: vec![],
            me: "abre\nela".into(),
            said: String::new(),
            did: vec![
                format!("JiraBot: {}", "y".repeat(900)),
                "password: s3cr3t!".into(),
            ],
        });
        let block = history(&turns);
        assert!(!block.contains("linha 2\n") && block.starts_with("You: linha 3\nFerlo: Feito."));
        assert!(block.ends_with(&format!(
            "You: abre ela\n- JiraBot: {}…\n- password: {}",
            "y".repeat(HISTORY_TEXT - 9),
            crate::notes::secrets::MASK
        )));
        assert!(history(&[]).is_empty());
    }
}
