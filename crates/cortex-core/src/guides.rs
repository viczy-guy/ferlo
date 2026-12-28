//! Agents in the open island's sidebar (20/12): the order you dragged its
//! sections into, and inside Agents its guides and bots; and the guides of
//! your own, each a name, the agent it runs on, a color and instructions.
//! Pure: Rust keeps the orders in the preferences and the guides in a file of
//! Ferlo's, and the island draws them.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Names in one order, at most: the preferences' file is small.
pub const MAX_ORDER: usize = 16;
const MAX_TOKEN: usize = 24;
/// What can be dragged into an order: the sidebar, the guides, the bots.
pub const ORDER_SCOPES: [&str; 3] = ["side", "guides", "bots"];

/// Guides of your own, at most.
pub const MAX_GUIDES: usize = 8;
const MAX_GUIDE_NAME: usize = 32;
/// What the guide's instructions say, at most: they go with its first message.
pub const MAX_GUIDE_INSTRUCTIONS: usize = 300;
/// The face's colors: names the island draws from its tokens, never a color typed in.
pub const GUIDE_COLORS: [&str; 5] = ["cyan", "violet", "emerald", "amber", "pink"];
/// The agents a guide runs on.
pub const GUIDE_BASES: [&str; 2] = ["claude-code", "codex"];
/// `guides.json`, at most.
pub const MAX_GUIDES_BYTES: u64 = 16 << 10;

/// A name the island gave: a section, a group (`g:work`), a guide or a bot.
fn is_token(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_TOKEN
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, ':' | '-' | '_'))
}

/// An order as dragged: names the island gave, each once, within
/// [`MAX_ORDER`]. Empty or broken, the factory's (`None`).
pub fn kept_order(order: &[String]) -> Option<Vec<String>> {
    let fits = !order.is_empty()
        && order.len() <= MAX_ORDER
        && order.iter().all(|name| is_token(name))
        && order
            .iter()
            .enumerate()
            .all(|(i, name)| !order[..i].contains(name));
    fits.then(|| order.to_vec())
}

/// A guide of yours (20/12): Claude Code or the Codex, with a name, a face's
/// color and instructions that go with each conversation it starts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Guide {
    /// `g-` and a few letters or digits, given by the island when it is made.
    pub id: String,
    pub name: String,
    pub base: String,
    pub color: String,
    #[serde(default)]
    pub instructions: String,
    /// The model its conversations start with; "", the one picked in the box (23/12).
    #[serde(default)]
    pub model: String,
    /// It reads and changes nothing: its conversations start in the plan mode (23/12).
    #[serde(default)]
    pub read_only: bool,
}

impl Guide {
    /// As it may be kept: its name on one line and cut, a known agent and
    /// color, its instructions cut; `None` without a valid id or a name.
    pub fn clean(self) -> Option<Guide> {
        let name = one_line(&self.name, MAX_GUIDE_NAME);
        if !is_id(&self.id)
            || name.is_empty()
            || !GUIDE_BASES.contains(&self.base.as_str())
            || !GUIDE_COLORS.contains(&self.color.as_str())
            || !crate::requests::valid_model(&self.model)
        {
            return None;
        }
        let instructions: String = self
            .instructions
            .trim()
            .chars()
            .filter(|c| !c.is_control() || *c == '\n')
            .take(MAX_GUIDE_INSTRUCTIONS)
            .collect();
        Some(Guide {
            name,
            instructions,
            ..self
        })
    }
}

/// "g-…", as the island makes them.
fn is_id(id: &str) -> bool {
    id.strip_prefix("g-").is_some_and(|rest| {
        !rest.is_empty() && id.len() <= MAX_TOKEN && is_token(rest) && !rest.contains(':')
    })
}

/// Words on one line, without control characters, cut at `max` characters.
fn one_line(text: &str, max: usize) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .take(max)
        .collect()
}

/// `guide` in the list: in place of the one with its id, else at its end.
/// `None` when it is not valid, or a new one would pass [`MAX_GUIDES`].
pub fn with_guide(list: &[Guide], guide: Guide) -> Option<Vec<Guide>> {
    let guide = guide.clean()?;
    let mut out = list.to_vec();
    match out.iter().position(|g| g.id == guide.id) {
        Some(at) => out[at] = guide,
        None if out.len() < MAX_GUIDES => out.push(guide),
        None => return None,
    }
    Some(out)
}

/// The guides in Ferlo's file: each valid one once, within [`MAX_GUIDES`];
/// none from a file that does not read as one. `None` for one another
/// version of Ferlo wrote: it is kept as it is.
pub fn guides_from_json(text: &str) -> Option<Vec<Guide>> {
    let Ok(v) = serde_json::from_str::<Value>(text) else {
        return Some(Vec::new());
    };
    match v.get("version") {
        None => return Some(Vec::new()),
        Some(version) if version.as_u64() == Some(1) => {}
        Some(_) => return None,
    }
    let mut out: Vec<Guide> = Vec::new();
    for item in v["guides"].as_array().into_iter().flatten() {
        let Some(guide) = serde_json::from_value::<Guide>(item.clone())
            .ok()
            .and_then(Guide::clean)
        else {
            continue;
        };
        if out.len() < MAX_GUIDES && !out.iter().any(|g| g.id == guide.id) {
            out.push(guide);
        }
    }
    Some(out)
}

/// The guide a message is to: it opens with its mark, "(g-abc · Name) …", as
/// the island writes it.
pub fn mark_of(prompt: &str) -> Option<&str> {
    let (id, _) = prompt.strip_prefix('(')?.split_once(" · ")?;
    is_id(id).then_some(id)
}

/// What the guide `prompt` opens with says of how it runs (23/12): whether it
/// only reads, and its own model, when it is one of `agent`'s (its base may
/// have changed since). `list`, `None` when it could not be read: what the
/// guide may do is not known, so it only reads. `read`: it only read when
/// the conversation's last message went; deleted since, it still does.
pub fn own_way(
    prompt: &str,
    agent: &str,
    list: Option<&[Guide]>,
    read: bool,
) -> (bool, Option<String>) {
    let Some(id) = mark_of(prompt) else {
        return (false, None);
    };
    let Some(list) = list else {
        return (true, None);
    };
    list.iter()
        .find(|guide| guide.id == id)
        .map_or((read, None), |guide| {
            (
                guide.read_only,
                Some(guide.model.clone()).filter(|m| !m.is_empty() && guide.base == agent),
            )
        })
}

pub fn guides_to_json(list: &[Guide]) -> String {
    serde_json::json!({ "version": 1, "guides": list }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guide(id: &str) -> Guide {
        Guide {
            id: id.into(),
            name: "DevOps Acme".into(),
            base: "claude-code".into(),
            color: "violet".into(),
            instructions: "Terragrunt e AWS; produção só leitura".into(),
            model: "opus".into(),
            read_only: true,
        }
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn an_order_of_plain_names_each_once_is_kept() {
        let order = names(&["tasks", "notices", "g:work", "agents", "g-abc12"]);
        assert_eq!(kept_order(&order), Some(order.clone()));
    }

    #[test]
    fn an_empty_repeated_or_odd_order_is_the_factorys() {
        assert_eq!(kept_order(&[]), None);
        assert_eq!(kept_order(&names(&["tasks", "tasks"])), None);
        assert_eq!(kept_order(&names(&["Tasks"])), None);
        assert_eq!(kept_order(&names(&["../x"])), None);
        assert_eq!(kept_order(&names(&[&"a".repeat(MAX_TOKEN + 1)])), None);
        let long: Vec<String> = (0..=MAX_ORDER).map(|i| format!("s{i}")).collect();
        assert_eq!(kept_order(&long), None);
    }

    #[test]
    fn a_guide_is_kept_with_its_name_on_one_line_and_its_instructions_cut() {
        let mut odd = guide("g-1");
        odd.name = "  DevOps\n  Acme\u{7}  ".into();
        odd.instructions = format!("  {}\u{1b}  ", "x".repeat(MAX_GUIDE_INSTRUCTIONS + 9));
        let kept = odd.clean().unwrap();
        assert_eq!(kept.name, "DevOps Acme");
        assert_eq!(kept.instructions.chars().count(), MAX_GUIDE_INSTRUCTIONS);
        assert!(kept.instructions.chars().all(|c| c == 'x'));
    }

    #[test]
    fn a_guide_without_a_name_an_id_a_known_agent_or_color_is_refused() {
        let blank = Guide {
            name: " \n ".into(),
            ..guide("g-1")
        };
        assert_eq!(blank.clean(), None);
        for id in ["", "g-", "x-1", "g-A1", "g-a:b", "g-../x"] {
            assert_eq!(guide(id).clean(), None, "{id}");
        }
        let gemini = Guide {
            base: "gemini".into(),
            ..guide("g-1")
        };
        assert_eq!(gemini.clean(), None);
        let red = Guide {
            color: "#ff0000".into(),
            ..guide("g-1")
        };
        assert_eq!(red.clean(), None);
        let flag = Guide {
            model: "--yolo".into(),
            ..guide("g-1")
        };
        assert_eq!(flag.clean(), None);
    }

    #[test]
    fn a_saved_guide_takes_its_own_place_and_a_new_one_goes_last_until_full() {
        let list = with_guide(&[], guide("g-1")).unwrap();
        let list = with_guide(&list, guide("g-2")).unwrap();
        let renamed = Guide {
            name: "Infra".into(),
            ..guide("g-1")
        };
        let list = with_guide(&list, renamed).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "Infra");
        let full: Vec<Guide> = (0..MAX_GUIDES).map(|i| guide(&format!("g-{i}"))).collect();
        assert_eq!(with_guide(&full, guide("g-new")), None);
        assert!(with_guide(&full, guide("g-0")).is_some());
    }

    #[test]
    fn a_guide_runs_its_own_way_by_the_mark_its_conversation_opens_with() {
        let list = [
            Guide {
                read_only: true,
                model: "opus".into(),
                ..guide("g-1")
            },
            Guide {
                read_only: false,
                model: String::new(),
                ..guide("g-2")
            },
        ];
        let way = |prompt: &str| own_way(prompt, "claude-code", Some(&list), false);
        assert_eq!(
            own_way("(g-1 · Revisor) lê", "codex", Some(&list), false),
            (true, None)
        );
        assert_eq!(way("(g-1 · Revisor) lê isso"), (true, Some("opus".into())));
        assert_eq!(way("(g-2 · Revisor) lê isso"), (false, None));
        assert_eq!(way("lê isso (g-1 · Revisor)"), (false, None));
        assert_eq!(way("(g-9 · Outro) gone"), (false, None));
        let read = |prompt: &str| own_way(prompt, "claude-code", Some(&list), true);
        assert_eq!(read("(g-9 · Outro) gone"), (true, None));
        assert_eq!(read("(g-2 · Revisor) may write"), (false, None));
        assert_eq!(read("no guide at all"), (false, None));
        assert_eq!(
            own_way("(g-2 · Revisor) file unread", "codex", None, false),
            (true, None)
        );
        assert_eq!(
            own_way("no guide at all", "codex", None, false),
            (false, None)
        );
    }

    #[test]
    fn the_guides_file_round_trips_and_drops_what_is_not_valid() {
        let list = vec![guide("g-1"), guide("g-2")];
        assert_eq!(guides_from_json(&guides_to_json(&list)), Some(list));
        let odd = r#"{"version":1,"guides":[{"id":"g-1","name":"A","base":"claude-code","color":"cyan"},{"id":"g-1","name":"B","base":"codex","color":"pink"},{"id":"bad"},7]}"#;
        let read = guides_from_json(odd).unwrap();
        assert_eq!(read.len(), 1);
        assert_eq!(read[0].name, "A");
        assert_eq!(read[0].instructions, "");
        assert_eq!(guides_from_json("not json"), Some(Vec::new()));
        assert_eq!(guides_from_json("[]"), Some(Vec::new()));
    }

    #[test]
    fn a_guides_file_another_version_wrote_is_not_read_as_empty() {
        assert_eq!(guides_from_json(r#"{"version":2,"guides":[]}"#), None);
        assert_eq!(guides_from_json(r#"{"version":"1","guides":[]}"#), None);
    }
}
