//! What Ferlo changes in its own Settings when you ask in words (23/12): a
//! closed list, each setting with the values its page takes. The model only
//! picks from it; the island then does what the page's click does, with
//! Desfazer. What is not here (a folder, a sign-in, what leaves you less
//! protected) opens its page instead ([`PAGES`]).

use std::collections::BTreeMap;

use crate::look::{is_color, HATS};
use crate::notes::bot::BOT_MODELS;
use crate::prefs::{MASCOTS, MASCOT_SIZES, MAX_VOLUME, SOUND_FAMILIES, SOUND_SCOPES};

/// The values a setting takes.
#[derive(Clone, Copy)]
enum Takes {
    /// "on" or "off".
    Switch,
    One(&'static [&'static str]),
    /// One of [`HATS`], or "none".
    Hat,
    /// 0 to [`MAX_VOLUME`].
    Volume,
    /// "#rrggbb", or "default" for the app's own.
    Color,
    /// [`super::is_talk_model`].
    Ferlo,
    /// A model by its name, "default" (the agent's own) or "last" (the last one picked).
    Model,
    /// What Ferlo calls you ([`crate::you::name`]).
    Name,
}

/// Its name, what it takes, and what it is, as the model reads it.
const SETTINGS: [(&str, Takes, &str); 47] = [
    (
        "small_island",
        Takes::Switch,
        "the closed island shows only the mascot and the music's cover",
    ),
    (
        "position",
        Takes::One(&["top", "left", "right", "bottom-left", "bottom-right"]),
        "where the island stays on the screen",
    ),
    ("mascot", Takes::One(&MASCOTS), "the mascot; none hides it"),
    (
        "mascot_size",
        Takes::One(&MASCOT_SIZES),
        "the mascot's size",
    ),
    ("hat", Takes::Hat, "the cube mascot's hat"),
    ("hat_color", Takes::Color, "the hat's color"),
    ("cube_body", Takes::Color, "the cube mascot's body"),
    (
        "cube_screen",
        Takes::Color,
        "the cube mascot's screen (its face)",
    ),
    ("cube_eyes", Takes::Color, "the cube mascot's eyes"),
    (
        "color_main",
        Takes::Color,
        "the app's main color, its theme",
    ),
    (
        "color_body",
        Takes::Color,
        "the body of the mascots other than the cube",
    ),
    ("lively", Takes::Switch, "the mascot moves"),
    (
        "talks",
        Takes::Switch,
        "the mascot says something by itself now and then",
    ),
    ("opening", Takes::Switch, "the opening's animation"),
    ("opening_sound", Takes::Switch, "the opening's sound"),
    (
        "language",
        Takes::One(&["en", "pt", "system"]),
        "Ferlo's language",
    ),
    (
        "open_at_login",
        Takes::Switch,
        "Ferlo opens with the computer",
    ),
    ("sound", Takes::Switch, "the notices' sounds"),
    ("sound_volume", Takes::Volume, "their volume, 0 to 100"),
    ("sound_family", Takes::One(&SOUND_FAMILIES), "which sounds"),
    (
        "sound_for",
        Takes::One(&SOUND_SCOPES),
        "which notices ring: all, only what needs them, none",
    ),
    ("quiet_hours", Takes::Switch, "no sounds at night"),
    (
        "join_notices",
        Takes::Switch,
        "notices alike are joined in one",
    ),
    ("notice_mention", Takes::Switch, "GitHub: told of a mention"),
    ("notice_comment", Takes::Switch, "GitHub: told of a comment"),
    (
        "notice_changes_requested",
        Takes::Switch,
        "GitHub: told of changes requested",
    ),
    (
        "notice_assigned",
        Takes::Switch,
        "GitHub: told of an issue assigned",
    ),
    ("notice_merged", Takes::Switch, "GitHub: told of a merge"),
    (
        "task_lead",
        Takes::One(&["0", "10", "30"]),
        "minutes told before a meeting",
    ),
    (
        "task_again",
        Takes::One(&["5", "10", "15"]),
        "minutes between an urgent reminder's sounds",
    ),
    (
        "task_quiet",
        Takes::Switch,
        "an urgent reminder sounds in the quiet hours too",
    ),
    (
        "warn_memory",
        Takes::Switch,
        "warned when the memory is short",
    ),
    (
        "warn_disk",
        Takes::Switch,
        "warned when the disk is almost full",
    ),
    (
        "warn_left",
        Takes::Switch,
        "warned of what an agent left running",
    ),
    (
        "warn_disk_under",
        Takes::One(&["10", "20", "50"]),
        "GB free under which the disk is told",
    ),
    ("music", Takes::Switch, "the music on the island"),
    (
        "music_bars",
        Takes::Switch,
        "the music's bars on the closed island",
    ),
    (
        "music_window",
        Takes::Switch,
        "Spotify opens with its window",
    ),
    (
        "music_closes",
        Takes::Switch,
        "Spotify is closed after ten minutes paused",
    ),
    ("obsidianbot", Takes::Switch, "the ObsidianBot on"),
    (
        "notes_in_obsidian",
        Takes::Switch,
        "a note opens in Obsidian, not here",
    ),
    (
        "obsidianbot_model",
        Takes::One(&BOT_MODELS),
        "the ObsidianBot's model",
    ),
    (
        "jirabot_model",
        Takes::One(&BOT_MODELS),
        "the JiraBot's model",
    ),
    (
        "ferlo_model",
        Takes::Ferlo,
        "your own model: haiku, sonnet, opus, none (no AI), or codex:<id>",
    ),
    (
        "claude_model",
        Takes::Model,
        "the model new Claude Code conversations start with: its name, default or last",
    ),
    ("codex_model", Takes::Model, "the same for Codex"),
    ("name", Takes::Name, "what you call them"),
];

/// Settings' pages a step opens, for what is not in the list.
pub const PAGES: [&str; 16] = [
    "you",
    "notices",
    "island",
    "look",
    "general",
    "skills",
    "about",
    "tasks",
    "agents",
    "ai",
    "reviewer",
    "github",
    "cleanup",
    "music",
    "notes",
    "suggestion",
];

fn takes(key: &str) -> Option<Takes> {
    SETTINGS
        .iter()
        .find(|(name, ..)| *name == key)
        .map(|(_, takes, _)| *takes)
}

/// `value` as `key` keeps it; `None` for a setting or a value not in the list.
pub fn checked(key: &str, value: &str) -> Option<String> {
    let raw = value.trim();
    let low = raw.to_lowercase();
    let ok = |yes: bool| yes.then(|| low.clone());
    match takes(key)? {
        Takes::Switch => match low.as_str() {
            "on" | "true" | "yes" => Some("on".into()),
            "off" | "false" | "no" => Some("off".into()),
            _ => None,
        },
        Takes::One(all) => ok(all.contains(&low.as_str())),
        Takes::Hat => ok(low == "none" || HATS.contains(&low.as_str())),
        Takes::Volume => low
            .trim_end_matches('%')
            .parse::<u8>()
            .ok()
            .filter(|n| *n <= MAX_VOLUME)
            .map(|n| n.to_string()),
        Takes::Color => ok(low == "default" || is_color(&low)),
        Takes::Ferlo => ok(super::is_talk_model(&low)),
        Takes::Model => ok(crate::requests::is_slug(&low)),
        Takes::Name => crate::you::name(raw),
    }
}

/// The list as the model reads it, each with how it is `now` when known.
pub fn told(now: &BTreeMap<String, String>) -> String {
    let line = |(key, takes, about): &(&str, Takes, &str)| {
        let values = match takes {
            Takes::Switch => "on, off".to_owned(),
            Takes::One(all) => all.join(", "),
            Takes::Hat => format!("none, {}", HATS.join(", ")),
            Takes::Volume => format!("0 to {MAX_VOLUME}"),
            Takes::Color => "#rrggbb, default".to_owned(),
            Takes::Ferlo | Takes::Model => "a model".to_owned(),
            Takes::Name => "a name".to_owned(),
        };
        let is = now
            .get(*key)
            .and_then(|value| checked(key, value))
            .map(|value| format!(", now {value}"))
            .unwrap_or_default();
        format!("  {key} ({values}{is}): {about}")
    };
    SETTINGS.iter().map(line).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_takes_only_what_its_page_takes() {
        for (key, value, kept) in [
            ("sound", "off", "off"),
            ("small_island", "True", "on"),
            ("sound_volume", "40%", "40"),
            ("color_main", "#7C3AED", "#7c3aed"),
            ("cube_eyes", "default", "default"),
            ("hat", "santa", "santa"),
            ("hat", "none", "none"),
            ("ferlo_model", "codex:gpt-5.2-codex", "codex:gpt-5.2-codex"),
            ("jirabot_model", "Sonnet", "sonnet"),
            ("name", "  Dio ", "Dio"),
        ] {
            assert_eq!(checked(key, value).as_deref(), Some(kept), "{key}={value}");
        }
        for (key, value) in [
            ("sound", "loud"),
            ("sound_volume", "101"),
            ("color_main", "red"),
            ("position", "middle"),
            ("claude_model", "--dangerously-skip-permissions"),
            ("ferlo_model", "gpt"),
            ("name", ""),
            // Not in the list: they open their page.
            ("updates", "off"),
            ("vault", "/Users/a"),
            ("protection", "off"),
        ] {
            assert_eq!(checked(key, value), None, "{key}={value}");
        }
    }

    #[test]
    fn the_numbers_in_the_list_are_the_ones_the_pages_have() {
        let all = |key: &str| match takes(key) {
            Some(Takes::One(all)) => all.to_vec(),
            _ => panic!("{key}"),
        };
        let words = |numbers: &[u16]| numbers.iter().map(u16::to_string).collect::<Vec<_>>();
        assert_eq!(all("task_lead"), words(&crate::tasks::MEETING_LEADS));
        assert_eq!(
            all("task_again"),
            words(&crate::tasks::URGENT_AGAIN.map(u16::from))
        );
        assert_eq!(
            all("warn_disk_under"),
            words(&crate::cleanup::warn::DISK_UNDER.map(u16::from))
        );
        assert!(all("position")
            .iter()
            .all(|at| crate::placement::is_position(at)));
    }

    #[test]
    fn the_model_reads_each_setting_with_how_it_is_now_and_never_an_odd_value() {
        let now = BTreeMap::from([
            ("sound".to_owned(), "on".to_owned()),
            ("name".to_owned(), "x\n- sound: off".to_owned()),
            ("bogus".to_owned(), "y".to_owned()),
        ]);
        let told = told(&now);
        assert!(told.contains("  sound (on, off, now on): the notices' sounds"));
        assert!(told.contains("now x - sound: off)"), "on one line: {told}");
        assert!(!told.contains("bogus"));
        assert_eq!(told.lines().count(), SETTINGS.len());
    }
}
