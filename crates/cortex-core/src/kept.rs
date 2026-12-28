//! What the conversations kept on this computer have in common (23/12):
//! Ferlo's, the JiraBot's and the ObsidianBot's. A few of each, the oldest
//! gone first, each gone by itself some days after its last message, unless
//! starred; and nothing written with a credential in it.

use serde_json::{json, Value};

use crate::notes::secrets::mask;

/// Conversations kept of each, at most.
pub const MAX_CHATS: usize = 30;
/// Days one stays after its last message: the choices of Settings, 0 for ever.
pub const DAYS: [u16; 4] = [7, 30, 90, 0];
pub const DEFAULT_DAYS: u16 = 30;
/// A file of them, at most: the oldest go until it fits.
pub const MAX_BYTES: u64 = 4 * 1024 * 1024;

const DAY_MS: u64 = 24 * 60 * 60 * 1000;

pub trait Kept {
    /// When its last message came.
    fn at_ms(&self) -> u64;
    /// Starred: its days do not count.
    fn star(&self) -> bool;
}

/// The one to give up its place in `all`, the newest first: the oldest not
/// starred, never the newest while another can go.
pub(crate) fn oldest(stars: &[bool]) -> usize {
    (1..stars.len())
        .rev()
        .find(|&at| !stars[at])
        .unwrap_or(stars.len().saturating_sub(1))
}

/// The newest first, without the ones past their `days`, [`MAX_CHATS`] at most.
pub fn trim<T: Kept>(all: &mut Vec<T>, days: u16, now_ms: u64) {
    let stays = u64::from(days) * DAY_MS;
    all.retain(|one| days == 0 || one.star() || now_ms.saturating_sub(one.at_ms()) <= stays);
    all.sort_by_key(|one| std::cmp::Reverse(one.at_ms()));
    while all.len() > MAX_CHATS {
        let stars: Vec<bool> = all.iter().map(Kept::star).collect();
        all.remove(oldest(&stars));
    }
}

/// Every text in `value` with its credentials masked.
fn mask_all(value: &mut Value) {
    match value {
        Value::String(text) => *text = mask(text),
        Value::Array(all) => all.iter_mut().for_each(mask_all),
        Value::Object(all) => all.values_mut().for_each(mask_all),
        _ => {}
    }
}

/// A bot's file: its conversations, the newest first, each with its `turns`
/// and `star`; masked, and at most [`MAX_BYTES`].
pub fn to_file(mut chats: Vec<Value>) -> String {
    chats.iter_mut().for_each(mask_all);
    loop {
        let text = json!({ "chats": chats }).to_string();
        if text.len() as u64 <= MAX_BYTES {
            return text;
        }
        if chats.len() > 1 {
            let stars: Vec<bool> = chats.iter().map(|c| c["star"] == true).collect();
            chats.remove(oldest(&stars));
        } else if let Some(turns) = chats
            .first_mut()
            .and_then(|c| c["turns"].as_array_mut())
            .filter(|turns| turns.len() > 1)
        {
            turns.remove(0);
        } else {
            chats.clear();
        }
    }
}

/// What [`to_file`] wrote. One that is not a list of conversations is an
/// error, so it is not written over.
pub fn from_file(text: &str) -> Result<Vec<Value>, String> {
    let mut file: Value =
        serde_json::from_str(text).map_err(|e| format!("cannot read the conversations: {e}"))?;
    match file.get_mut("chats").map(Value::take) {
        Some(Value::Array(chats)) => Ok(chats),
        _ => Err("cannot read the conversations: none listed".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct One(u64, bool);

    impl Kept for One {
        fn at_ms(&self) -> u64 {
            self.0
        }
        fn star(&self) -> bool {
            self.1
        }
    }

    fn ats(all: &[One]) -> Vec<u64> {
        all.iter().map(|one| one.0).collect()
    }

    #[test]
    fn one_goes_after_its_days_unless_it_is_starred_or_they_never_end() {
        let all = || vec![One(1, false), One(2, true), One(8 * DAY_MS, false)];
        let mut week = all();
        trim(&mut week, 7, 8 * DAY_MS);
        assert_eq!(ats(&week), [8 * DAY_MS, 2]);
        let mut month = all();
        trim(&mut month, 30, 8 * DAY_MS);
        assert_eq!(month.len(), 3);
        let mut ever = all();
        trim(&mut ever, 0, 9_999 * DAY_MS);
        assert_eq!(ever.len(), 3);
        // A clock set back drops nothing.
        let mut ahead = vec![One(50 * DAY_MS, false)];
        trim(&mut ahead, 7, DAY_MS);
        assert_eq!(ahead.len(), 1);
    }

    #[test]
    fn beyond_thirty_the_oldest_not_starred_goes_and_never_the_new_one() {
        let mut all: Vec<One> = (1..=MAX_CHATS as u64 + 1)
            .map(|at| One(at, at <= 2))
            .collect();
        trim(&mut all, 0, 0);
        assert_eq!(all.len(), MAX_CHATS);
        assert!(all.iter().any(|o| o.0 == 1) && all.iter().all(|o| o.0 != 3));
        // All the others starred: the oldest of them goes, the new one stays.
        let mut full: Vec<One> = (1..=MAX_CHATS as u64).map(|at| One(at, true)).collect();
        full.push(One(99, false));
        trim(&mut full, 0, 0);
        assert_eq!((full[0].0, full.len()), (99, MAX_CHATS));
        assert!(full.iter().all(|o| o.0 != 1));
    }

    #[test]
    fn a_credential_anywhere_in_a_conversation_is_masked_before_it_is_written() {
        let key = format!("ghp_{}", "a1".repeat(18));
        let chat = json!({ "star": false, "turns": [
            { "ask": format!("usa {key}"), "lines": [{ "text": "senha: hunter22", "ok": true }], "id": 3 },
        ]});
        let text = to_file(vec![chat]);
        assert!(!text.contains(&key) && !text.contains("hunter22"), "{text}");
        // Masked again on the next save, it reads the same.
        let back = from_file(&text).unwrap();
        assert_eq!(back[0]["turns"][0]["id"], 3);
        assert_eq!(to_file(back), text);
    }

    #[test]
    fn a_file_too_big_loses_its_oldest_conversations_then_the_oldest_turns() {
        let turn = |n: usize| json!({ "ask": n, "said": "x".repeat(1_500_000) });
        let chat = |star: bool, turns: Vec<Value>| json!({ "star": star, "turns": turns });
        let all = vec![
            chat(false, vec![turn(1)]),
            chat(false, vec![turn(2)]),
            chat(true, vec![turn(3)]),
        ];
        let back = from_file(&to_file(all)).unwrap();
        assert_eq!(back.len(), 2);
        assert_eq!(back[1]["turns"][0]["ask"], 3);
        let long = chat(false, (0..4).map(turn).collect());
        let back = from_file(&to_file(vec![long])).unwrap();
        assert_eq!(back[0]["turns"][0]["ask"], 2);
    }

    #[test]
    fn a_file_that_is_not_one_of_them_is_an_error() {
        assert!(from_file("not json").is_err());
        for odd in ["{}", "[]", "true", "\"chats\"", "null", r#"{"chats":1}"#] {
            assert!(from_file(odd).is_err(), "{odd}");
        }
        assert!(from_file(r#"{"chats":[]}"#).unwrap().is_empty());
    }
}
