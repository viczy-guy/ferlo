//! Versioned, opt-in application preferences.
use crate::cleanup::warn::DISK_UNDER;
use crate::github::{is_valid_login, MAX_ACCOUNTS};
use crate::look::is_color;
use crate::notices::is_notice_switch;
use crate::placement::{is_offset, is_position, open_size, side_width, CENTER};
use crate::tasks::{MEETING_LEADS, URGENT_AGAIN};
use serde_json::Value;
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Prefs {
    pub github: bool,
    pub github_hidden: Vec<String>,
    /// GitHub's notices turned off in Settings (#260), each of
    /// [`crate::notices::NOTICE_SWITCHES`] once at most; empty: all on.
    pub github_notices_off: Vec<String>,
    /// Signed update checks (ADR 0004); `None` until the user answers the first-run question.
    pub updates: Option<bool>,
    /// Also the test versions, before everybody gets them (27/12).
    pub test_builds: bool,
    /// The island's mascot, one of [`MASCOTS`]; `None` is the default.
    pub mascot: Option<String>,
    /// The mascot moved to the cube once ([`move_to_cube`], 22/12).
    pub mascot_cube: Option<bool>,
    /// Island notice sounds; `None` means on.
    pub sound: Option<bool>,
    /// The lively mascot (#145); `None` means on.
    pub lively: Option<bool>,
    /// Launch at login (#81). `None` until the first launch turns it on.
    pub launch_at_login: Option<bool>,
    pub island_position: Option<String>,
    /// Where the island was dragged along its edge (#184), 0 to 1; `None`
    /// is the middle.
    pub island_offset: Option<f64>,
    pub island_screen: Option<String>,
    /// The version of the last launch: another one now means an update (#127).
    pub last_version: Option<String>,
    /// The language of every text (#154), one of [`LANGUAGES`]; `None`
    /// follows the system.
    pub language: Option<String>,
    /// Personalization (#194): the main color, the mascot's body and the
    /// bandana, each "#rrggbb"; `None` is the app's own (`look`).
    pub color_main: Option<String>,
    pub color_body: Option<String>,
    pub color_bandana: Option<String>,
    /// What the cube wears (23/12).
    pub dress: crate::look::Dress,
    /// The opening's animation and its sound (#194); `None` means on. Its
    /// mascot swap went in 0.12.0 (#264): an `opening_swap` saved before is
    /// left unread.
    pub opening: Option<bool>,
    pub opening_sound: Option<bool>,
    /// The open island's size dragged by its grip (#221), width and height;
    /// `None` is the size as it comes.
    pub island_size: Option<[f64; 2]>,
    /// The open island's sidebar, as its line dragged it; `None` is as it comes.
    pub island_side: Option<u16>,
    /// The mascot's size on the island (#254), one of [`MASCOT_SIZES`];
    /// `None` is small.
    pub mascot_size: Option<String>,
    /// Notices alike join until you look (#258); `None` means on.
    pub join_notices: Option<bool>,
    /// The notices' sounds (#259): the family, one of [`SOUND_FAMILIES`]
    /// (`None` is today's notes once); the volume, up to [`MAX_VOLUME`]
    /// (`None` is all of it); which notices ring, one of [`SOUND_SCOPES`]
    /// (`None` is all); and the quiet hours (`None` means off).
    pub sound_family: Option<String>,
    pub sound_volume: Option<u8>,
    pub sound_for: Option<String>,
    pub quiet_hours: Option<bool>,
    /// Tasks (#307): how long before a meeting to tell, one of
    /// [`MEETING_LEADS`] (`None` is 10 minutes); every how many minutes an
    /// urgent reminder sounds again, one of [`URGENT_AGAIN`] (`None` is 5);
    /// and whether it sounds in the quiet hours (`None` means yes).
    pub task_lead: Option<u16>,
    pub task_again: Option<u8>,
    pub task_quiet: Option<bool>,
    /// Cleanup's warnings (#312): memory short, disk almost full (`None` is
    /// on) and what an agent left running (`None` is off); under how many GB
    /// free, one of [`DISK_UNDER`]; and when the disk was last told of.
    pub warn_memory: Option<bool>,
    pub warn_disk: Option<bool>,
    pub warn_left: Option<bool>,
    pub warn_disk_under: Option<u8>,
    pub disk_told: Option<u64>,
    /// The music (#314): on the island, and its bars on the closed one (`None`
    /// is on for both); Spotify opened with its window, and closed after ten
    /// minutes paused (`None` is off for both).
    pub music: Option<bool>,
    pub music_bars: Option<bool>,
    pub music_window: Option<bool>,
    pub music_closes: Option<bool>,
    /// The version of Ferlo the Mac last let ask things of Spotify: another
    /// one would be asked about again, and only a click of yours may do that.
    pub music_allowed: Option<String>,
    /// Your app at Spotify's site (#315), and whether you are signed in there:
    /// the key itself is in the Mac's Keychain, never here.
    pub music_client: Option<String>,
    pub music_signed: Option<bool>,
    /// The small island beside the camera: only the mascot and the music's
    /// cover, in wings as wide as the mascot (`None` is on).
    pub island_small: Option<bool>,
    /// The mascot says something by itself now and then (21/12, "Ele fala
    /// sozinho"); `None` is on.
    pub talks: Option<bool>,
    /// Ferlo's model when you talk to it (`crate::talk::TALK_MODELS`; `None` is Haiku).
    pub talk_model: Option<String>,
    /// The ObsidianBot's model (`crate::notes::bot::BOT_MODELS`; `None` is Sonnet).
    pub bot_model: Option<String>,
    /// Days a conversation is kept (23/12), one of [`crate::kept::DAYS`].
    pub chats_days: Option<u16>,
    /// The model a new conversation with Claude Code, and with the Codex,
    /// starts with (21/12): "" is the agent's own; `None`, the last one picked
    /// in the box, as before.
    pub new_claude_model: Option<String>,
    pub new_codex_model: Option<String>,
    /// Notes (20/12): the Obsidian vault picked in Settings, its real path;
    /// and whether a note clicked opens in Obsidian (`None` is here).
    pub notes_vault: Option<String>,
    pub notes_obsidian: Option<bool>,
    /// The ObsidianBot on (`None`); off, it reads nothing.
    pub notes_bot: Option<bool>,
    /// The open island's sidebar as you dragged it (20/12): its sections and
    /// its groups (`g:work`); inside Agents, its guides and its bots. `None`
    /// is the factory's order.
    pub side_order: Option<Vec<String>>,
    pub guide_order: Option<Vec<String>>,
    pub bot_order: Option<Vec<String>>,
    /// Agents in the sidebar folded to its name (`None` is open).
    pub agents_folded: Option<bool>,
    /// Notas (21/12): the notes you starred, in your order, and the
    /// credentials you said you changed (`crate::notes::health`).
    pub note_favs: Option<Vec<String>>,
    pub notes_changed: Option<Vec<crate::notes::health::Changed>>,
    /// The cards and pages you starred in the JiraBot (21/12), in your
    /// order: each one's address, key and title only.
    pub jira_favs: Vec<crate::jira::favs::Fav>,
    /// The repositories you pinned in GitHub (29/12), each on its account.
    pub github_pins: Vec<crate::repos::Pin>,
    /// The news last walked through on the island (22/12, "0.13"): one id per
    /// release line, so a dev build of it does not show them again.
    pub news_seen: Option<String>,
    /// "Sobre você" (23/12, `crate::you`): your name, what you told of
    /// yourself, and whether the first conversation asked for them.
    pub you_name: Option<String>,
    pub you_about: Option<String>,
    pub you_met: Option<bool>,
    /// The JiraBot's model, one of Claude Code's (23/12); `None` is Sonnet.
    pub jira_model: Option<String>,
}

/// The mascot on the island 18, 24 or 30 points tall (#254).
pub const MASCOT_SIZES: [&str; 3] = ["small", "medium", "large"];

pub fn is_mascot_size(size: &str) -> bool {
    MASCOT_SIZES.contains(&size)
}

/// Glass, wood, or today's notes once (#259).
pub const SOUND_FAMILIES: [&str; 3] = ["glass", "wood", "once"];

pub fn is_sound_family(family: &str) -> bool {
    SOUND_FAMILIES.contains(&family)
}

/// A sound for every notice, only for amber and red (what needs you), or none (#259).
pub const SOUND_SCOPES: [&str; 3] = ["all", "needs", "none"];

pub fn is_sound_scope(scope: &str) -> bool {
    SOUND_SCOPES.contains(&scope)
}

/// The sounds' volume, in percent: all of it is the volume they always had.
pub const MAX_VOLUME: u8 = 100;

/// The open island's tabs, in the factory order (#255).
pub const ISLAND_TABS: [&str; 4] = ["notices", "agents", "prs", "atlantis"];

/// English and Portuguese, for now (#154).
pub const LANGUAGES: [&str; 2] = ["en", "pt"];

pub fn is_language(code: &str) -> bool {
    LANGUAGES.contains(&code)
}

/// The language for a system locale ("pt-BR", "pt_PT.UTF-8", "en-US"):
/// Portuguese for any Portuguese, English for anything else.
pub fn language_of_locale(locale: &str) -> &'static str {
    let lang = locale
        .trim()
        .split(['-', '_', '.', '@'])
        .next()
        .unwrap_or("");
    if lang.eq_ignore_ascii_case("pt") {
        "pt"
    } else {
        "en"
    }
}

/// Windows' display language, a LANGID: Portuguese is primary language 0x16
/// (0x0416 Brazil, 0x0816 Portugal); `language_of_locale` reads the result.
pub fn locale_of_langid(id: u16) -> &'static str {
    if id & 0x3ff == 0x16 {
        "pt"
    } else {
        "en"
    }
}

/// The language shown: the one picked in Settings, else the system's.
pub fn language(prefs: &Prefs, system_locale: &str) -> &'static str {
    match prefs.language.as_deref() {
        Some("pt") => "pt",
        Some("en") => "en",
        _ => language_of_locale(system_locale),
    }
}

/// The mascot gallery; "none" hides the mascot.
pub const MASCOTS: [&str; 23] = [
    "cube", "sticker", "bandana", "bolt", "ferret", "pixel", "neon", "cursor", "monogram",
    "firefly", "eyes", "lens", "owl", "cat", "ghost", "robot", "mustache", "penguin", "skull",
    "ninja", "bunny", "samurai", "none",
];
/// Ferlo's own mascot (22/12): what preferences without a pick show.
pub const DEFAULT_MASCOT: &str = "cube";
/// Saved on the first launch of a new install (#193), so nobody's mascot
/// changes by itself.
pub const NEW_INSTALL_MASCOT: &str = "cube";

/// The cube became Ferlo's mascot (22/12): preferences that never had
/// another pick move to it, once. The Sticker is what a new install saved by
/// itself (#193), so it moves too: one picked by hand cannot be told apart,
/// and is picked again in Settings. Any other pick stays.
pub fn move_to_cube(prefs: &mut Prefs) {
    if prefs.mascot_cube.is_some() {
        return;
    }
    prefs.mascot_cube = Some(true);
    if matches!(prefs.mascot.as_deref(), None | Some("sticker")) {
        prefs.mascot = Some(DEFAULT_MASCOT.into());
    }
}

pub fn is_mascot(name: &str) -> bool {
    MASCOTS.contains(&name)
}
pub fn is_screen_name(name: &str) -> bool {
    name.len() <= 128 * 4 && name.chars().count() <= 128 && !name.chars().any(char::is_control)
}

/// "0.3.1", "1.0.0-beta.2": what an app version looks like, nothing longer.
pub fn is_version(text: &str) -> bool {
    (1..=32).contains(&text.len())
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
}

/// A folder as the system names it, absolute, with no control characters,
/// and short enough for the preferences file (4 KB in all). Where it leads
/// is the app's to check.
pub fn is_folder_path(path: &str) -> bool {
    (2..=512).contains(&path.len())
        && !path.chars().any(char::is_control)
        && (path.starts_with('/') || path.get(1..3) == Some(":\\"))
}

/// The most `prefs.json` may weigh: anything larger is not Ferlo's. Room for
/// every setting at its longest (the test below), escapes in the vault
/// included, the notes starred, the credentials changed and the JiraBot's
/// favorites (21/12).
pub const MAX_PREFS_BYTES: u64 = 64 * 1024;

pub fn prefs_from_json(json: &str) -> Prefs {
    checked_prefs_from_json(json).unwrap_or_default()
}
/// Distinguish invalid storage from a valid opt-out for the I/O boundary.
pub fn checked_prefs_from_json(json: &str) -> Option<Prefs> {
    let v: Value = serde_json::from_str(json).ok()?;
    if v["version"].as_u64() != Some(1) {
        return None;
    }
    let github_hidden = match v.get("github_hidden") {
        None => Vec::new(),
        Some(hidden) => {
            let hidden = hidden.as_array()?;
            if hidden.len() > MAX_ACCOUNTS {
                return None;
            }
            hidden
                .iter()
                .map(|login| {
                    login
                        .as_str()
                        .filter(|s| is_valid_login(s))
                        .map(str::to_owned)
                })
                .collect::<Option<Vec<_>>>()?
        }
    };
    let updates = match v.get("updates") {
        None | Some(Value::Null) => None,
        Some(on) => Some(on.as_bool()?),
    };
    // A look, not a permission: an unknown mascot falls back to the default
    // instead of costing the user every other setting.
    let mascot = v
        .get("mascot")
        .and_then(Value::as_str)
        .filter(|m| is_mascot(m))
        .map(str::to_owned);
    // A look too: a broken color is the app's own again.
    let color = |key: &str| {
        v[key]
            .as_str()
            .filter(|c| is_color(c))
            .map(str::to_ascii_lowercase)
    };
    // A look too: a broken order is the factory's again.
    let order = |key: &str| {
        let names: Vec<String> = v[key]
            .as_array()?
            .iter()
            .map(|n| n.as_str().map(str::to_owned))
            .collect::<Option<_>>()?;
        crate::guides::kept_order(&names)
    };
    // A notice, not a permission: an unknown name is left out.
    let mut github_notices_off: Vec<String> = Vec::new();
    for name in v["github_notices_off"].as_array().into_iter().flatten() {
        if let Some(name) = name.as_str().filter(|n| is_notice_switch(n)) {
            if !github_notices_off.iter().any(|n| n == name) {
                github_notices_off.push(name.to_owned());
            }
        }
    }
    Some(Prefs {
        github: v["github"].as_bool()?,
        github_hidden,
        github_notices_off,
        updates,
        test_builds: v["test_builds"].as_bool().unwrap_or(false),
        mascot,
        mascot_cube: v.get("mascot_cube").and_then(Value::as_bool),
        sound: v.get("sound").and_then(Value::as_bool),
        lively: v.get("lively").and_then(Value::as_bool),
        launch_at_login: v.get("launch_at_login").and_then(Value::as_bool),
        island_position: v["island_position"]
            .as_str()
            .filter(|s| is_position(s))
            .map(str::to_owned),
        // Off the edge, or the middle itself: the middle.
        island_offset: v["island_offset"]
            .as_f64()
            .filter(|o| is_offset(*o) && *o != CENTER),
        island_screen: v["island_screen"]
            .as_str()
            .filter(|s| is_screen_name(s))
            .map(str::to_owned),
        last_version: v["last_version"]
            .as_str()
            .filter(|s| is_version(s))
            .map(str::to_owned),
        language: v["language"]
            .as_str()
            .filter(|s| is_language(s))
            .map(str::to_owned),
        color_main: color("color_main"),
        color_body: color("color_body"),
        color_bandana: color("color_bandana"),
        dress: crate::look::Dress::read(&v["dress"]),
        opening: v.get("opening").and_then(Value::as_bool),
        opening_sound: v.get("opening_sound").and_then(Value::as_bool),
        mascot_size: v["mascot_size"]
            .as_str()
            .filter(|s| is_mascot_size(s))
            .map(str::to_owned),
        join_notices: v.get("join_notices").and_then(Value::as_bool),
        sound_family: v["sound_family"]
            .as_str()
            .filter(|s| is_sound_family(s))
            .map(str::to_owned),
        sound_volume: v["sound_volume"]
            .as_u64()
            .and_then(|n| u8::try_from(n).ok())
            .filter(|&n| n <= MAX_VOLUME),
        sound_for: v["sound_for"]
            .as_str()
            .filter(|s| is_sound_scope(s))
            .map(str::to_owned),
        quiet_hours: v.get("quiet_hours").and_then(Value::as_bool),
        task_lead: MEETING_LEADS
            .into_iter()
            .find(|&n| v["task_lead"].as_u64() == Some(n.into())),
        task_again: URGENT_AGAIN
            .into_iter()
            .find(|&n| v["task_again"].as_u64() == Some(n.into())),
        task_quiet: v.get("task_quiet").and_then(Value::as_bool),
        warn_memory: v.get("warn_memory").and_then(Value::as_bool),
        warn_disk: v.get("warn_disk").and_then(Value::as_bool),
        warn_left: v.get("warn_left").and_then(Value::as_bool),
        warn_disk_under: DISK_UNDER
            .into_iter()
            .find(|&n| v["warn_disk_under"].as_u64() == Some(n.into())),
        disk_told: v["disk_told"].as_u64(),
        music: v.get("music").and_then(Value::as_bool),
        music_bars: v.get("music_bars").and_then(Value::as_bool),
        music_window: v.get("music_window").and_then(Value::as_bool),
        music_closes: v.get("music_closes").and_then(Value::as_bool),
        music_allowed: v["music_allowed"]
            .as_str()
            .filter(|s| s.len() <= 40)
            .map(str::to_owned),
        music_client: v["music_client"]
            .as_str()
            .filter(|id| crate::music::site::is_client_id(id))
            .map(str::to_owned),
        music_signed: v.get("music_signed").and_then(Value::as_bool),
        island_small: v.get("island_small").and_then(Value::as_bool),
        talks: v.get("talks").and_then(Value::as_bool),
        talk_model: v["talk_model"]
            .as_str()
            .filter(|m| crate::talk::is_talk_model(m))
            .map(str::to_owned),
        chats_days: v["chats_days"]
            .as_u64()
            .and_then(|days| u16::try_from(days).ok())
            .filter(|days| crate::kept::DAYS.contains(days)),
        bot_model: v["bot_model"]
            .as_str()
            .filter(|m| crate::notes::bot::BOT_MODELS.contains(m))
            .map(str::to_owned),
        new_claude_model: v["new_claude_model"]
            .as_str()
            .filter(|m| crate::requests::valid_model(m))
            .map(str::to_owned),
        new_codex_model: v["new_codex_model"]
            .as_str()
            .filter(|m| crate::requests::valid_model(m))
            .map(str::to_owned),
        notes_vault: v["notes_vault"]
            .as_str()
            .filter(|s| is_folder_path(s))
            .map(str::to_owned),
        notes_obsidian: v.get("notes_obsidian").and_then(Value::as_bool),
        notes_bot: v.get("notes_bot").and_then(Value::as_bool),
        // A look too: a broken size is the size as it comes.
        island_size: match v["island_size"].as_array().map(Vec::as_slice) {
            Some([w, h]) => w
                .as_f64()
                .zip(h.as_f64())
                .and_then(|(w, h)| open_size(w, h)),
            _ => None,
        },
        island_side: v["island_side"].as_f64().and_then(side_width),
        side_order: order("side_order"),
        guide_order: order("guide_order"),
        bot_order: order("bot_order"),
        agents_folded: v.get("agents_folded").and_then(Value::as_bool),
        note_favs: v["note_favs"].as_array().and_then(|favs| {
            let paths: Vec<String> = favs
                .iter()
                .map(|p| p.as_str().map(str::to_owned))
                .collect::<Option<_>>()?;
            crate::notes::health::kept_favs(&paths)
        }),
        notes_changed: v["notes_changed"].as_array().and_then(|list| {
            let list: Vec<crate::notes::health::Changed> = list
                .iter()
                .map(|one| {
                    Some(crate::notes::health::Changed {
                        path: one["path"].as_str()?.to_owned(),
                        kind: one["kind"].as_str()?.to_owned(),
                    })
                })
                .collect::<Option<_>>()?;
            crate::notes::health::kept_changed(&list)
        }),
        // A broken list costs only the favorites.
        jira_favs: crate::jira::favs::favs_from(&v["jira_favs"]).unwrap_or_default(),
        github_pins: crate::repos::pins_from(&v["github_pins"]),
        news_seen: v["news_seen"]
            .as_str()
            .filter(|s| is_version(s))
            .map(str::to_owned),
        you_name: v["you_name"].as_str().and_then(crate::you::name),
        you_about: v["you_about"]
            .as_str()
            .and_then(|text| crate::you::about(text).ok().flatten()),
        you_met: v.get("you_met").and_then(Value::as_bool),
        jira_model: v["jira_model"]
            .as_str()
            .filter(|m| crate::requests::is_slug(m))
            .map(str::to_owned),
    })
}

pub fn prefs_to_json(prefs: &Prefs) -> String {
    let mut v = serde_json::json!({"version":1,"github":prefs.github,"github_hidden":prefs.github_hidden,"github_notices_off":prefs.github_notices_off,"updates":prefs.updates,"test_builds":prefs.test_builds,"mascot":prefs.mascot,"sound":prefs.sound,"lively":prefs.lively,"launch_at_login":prefs.launch_at_login,"island_position":prefs.island_position,"island_offset":prefs.island_offset,"island_screen":prefs.island_screen,"last_version":prefs.last_version,"language":prefs.language,"color_main":prefs.color_main,"color_body":prefs.color_body,"color_bandana":prefs.color_bandana,"opening":prefs.opening,"opening_sound":prefs.opening_sound,"island_size":prefs.island_size,"island_side":prefs.island_side,"mascot_size":prefs.mascot_size,"join_notices":prefs.join_notices,"sound_family":prefs.sound_family,"sound_volume":prefs.sound_volume,"sound_for":prefs.sound_for,"quiet_hours":prefs.quiet_hours,"task_lead":prefs.task_lead,"task_again":prefs.task_again,"task_quiet":prefs.task_quiet,"warn_memory":prefs.warn_memory,"warn_disk":prefs.warn_disk,"warn_left":prefs.warn_left,"warn_disk_under":prefs.warn_disk_under,"disk_told":prefs.disk_told,"music":prefs.music,"music_bars":prefs.music_bars,"music_window":prefs.music_window,"music_closes":prefs.music_closes,"music_allowed":prefs.music_allowed,"music_client":prefs.music_client,"music_signed":prefs.music_signed,"island_small":prefs.island_small,"talks":prefs.talks,"talk_model":prefs.talk_model,"bot_model":prefs.bot_model,"chats_days":prefs.chats_days,"notes_vault":prefs.notes_vault,"notes_obsidian":prefs.notes_obsidian});
    // Apart: one more key in the object above passes the macro's recursion limit.
    v["side_order"] = serde_json::json!(prefs.side_order);
    v["guide_order"] = serde_json::json!(prefs.guide_order);
    v["bot_order"] = serde_json::json!(prefs.bot_order);
    v["agents_folded"] = serde_json::json!(prefs.agents_folded);
    v["notes_bot"] = serde_json::json!(prefs.notes_bot);
    v["new_claude_model"] = serde_json::json!(prefs.new_claude_model);
    v["new_codex_model"] = serde_json::json!(prefs.new_codex_model);
    v["note_favs"] = serde_json::json!(prefs.note_favs);
    v["notes_changed"] = serde_json::json!(prefs.notes_changed);
    v["jira_favs"] = serde_json::json!(prefs.jira_favs);
    v["github_pins"] = serde_json::json!(prefs.github_pins);
    v["mascot_cube"] = serde_json::json!(prefs.mascot_cube);
    v["dress"] = serde_json::json!(prefs.dress);
    v["news_seen"] = serde_json::json!(prefs.news_seen);
    v["you_name"] = serde_json::json!(prefs.you_name);
    v["you_about"] = serde_json::json!(prefs.you_about);
    v["you_met"] = serde_json::json!(prefs.you_met);
    v["jira_model"] = serde_json::json!(prefs.jira_model);
    v.to_string()
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tasks_choices_round_trip_and_unknown_ones_are_the_factorys() {
        let p = Prefs {
            task_lead: Some(0),
            task_again: Some(15),
            task_quiet: Some(false),
            ..Prefs::default()
        };
        assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        let odd = prefs_from_json(r#"{"version":1,"task_lead":7,"task_again":-5,"task_quiet":1}"#);
        assert_eq!(odd, Prefs::default());
    }

    #[test]
    fn what_you_told_of_yourself_round_trips_and_a_credential_there_is_left_out() {
        let p = Prefs {
            you_name: Some("Ana".into()),
            you_about: Some("Cuido do Atlantis.\nResposta curta.".into()),
            you_met: Some(true),
            jira_model: Some("sonnet".into()),
            ..Prefs::default()
        };
        assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        let odd = r#"{"version":1,"github":true,"you_name":7,"you_about":"senha: hunter2hunter2","jira_model":"--yolo"}"#;
        assert_eq!(
            prefs_from_json(odd),
            Prefs {
                github: true,
                ..Prefs::default()
            }
        );
    }

    #[test]
    fn the_talk_model_round_trips_and_an_unknown_one_is_haiku() {
        let p = Prefs {
            talk_model: Some("none".into()),
            bot_model: Some("opus".into()),
            chats_days: Some(0),
            ..Prefs::default()
        };
        assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        assert_eq!(
            prefs_from_json(r#"{"version":1,"talk_model":"gpt"}"#).talk_model,
            None
        );
        // Opus and a Codex model (23/12); a Codex one that is no model's id is not kept.
        for model in ["opus", "codex:gpt-5.2-codex"] {
            let p = Prefs {
                talk_model: Some(model.into()),
                ..Prefs::default()
            };
            assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        }
        assert_eq!(
            prefs_from_json(r#"{"version":1,"talk_model":"codex:--yolo"}"#).talk_model,
            None
        );
        assert_eq!(
            prefs_from_json(r#"{"version":1,"bot_model":"none"}"#).bot_model,
            None
        );
    }

    #[test]
    fn the_models_new_conversations_start_with_round_trip_and_a_flag_is_none() {
        let p = Prefs {
            new_claude_model: Some("opus".into()),
            new_codex_model: Some(String::new()),
            ..Prefs::default()
        };
        assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        let odd = prefs_from_json(
            r#"{"version":1,"new_claude_model":"--dangerously-skip-permissions","new_codex_model":7}"#,
        );
        assert_eq!((odd.new_claude_model, odd.new_codex_model), (None, None));
    }

    #[test]
    fn the_sidebars_orders_round_trip_and_a_broken_one_is_the_factorys() {
        let p = Prefs {
            side_order: Some(vec!["agents".into(), "notices".into(), "g:work".into()]),
            guide_order: Some(vec!["codex".into(), "claude-code".into()]),
            bot_order: Some(vec!["jira".into()]),
            agents_folded: Some(true),
            ..Prefs::default()
        };
        assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        let odd = r#"{"version":1,"github":true,"side_order":["a","a"],"guide_order":"x","bot_order":[1],"agents_folded":"yes"}"#;
        let read = prefs_from_json(odd);
        assert!(read.github, "a broken order cost the other settings");
        assert_eq!(
            read,
            Prefs {
                github: true,
                ..Prefs::default()
            }
        );
    }

    /// Paths of quotes (escaped, so twice as long) until no more fit.
    fn longest_favs() -> Vec<String> {
        let mut favs = Vec::new();
        for i in 0.. {
            let mut more = favs.clone();
            more.push(format!("{}{i}.md", "\"".repeat(1000)));
            match crate::notes::health::kept_favs(&more) {
                Some(kept) => favs = kept,
                None => return favs,
            }
        }
        favs
    }

    fn longest_changed() -> Vec<crate::notes::health::Changed> {
        let mut list = Vec::new();
        for i in 0..64 {
            let path = format!("{}{i}.md", "\"".repeat(1000));
            list = crate::notes::health::mark_changed(&list, &path, "url_password", true).unwrap();
        }
        list
    }

    #[test]
    fn the_notes_starred_and_the_credentials_changed_round_trip_and_broken_ones_go() {
        let p = Prefs {
            note_favs: Some(vec!["Infra/Runbook.md".into(), "Alertas.md".into()]),
            notes_changed: crate::notes::health::mark_changed(&[], "Acessos.md", "aws", true),
            ..Prefs::default()
        };
        assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        assert!(!prefs_to_json(&p).contains("AKIA"), "a kind, never a value");
        let odd = r#"{"version":1,"github":true,"note_favs":["../x.md"],"notes_changed":[{"path":"a.md","kind":"senha"}]}"#;
        assert_eq!(
            prefs_from_json(odd),
            Prefs {
                github: true,
                ..Prefs::default()
            }
        );
    }

    #[test]
    fn the_jira_favorites_round_trip_and_a_broken_list_costs_only_them() {
        let fav = crate::jira::favs::Fav {
            url: "https://acme.atlassian.net/browse/PROJ-4".into(),
            key: "PROJ-4".into(),
            title: "Acesso ao banco".into(),
            page: false,
        };
        let p = Prefs {
            jira_favs: vec![fav],
            ..Prefs::default()
        };
        assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        let odd =
            prefs_from_json(r#"{"version":1,"github":true,"jira_favs":[{"url":"http://x.y/z"}]}"#);
        assert!(odd.github && odd.jira_favs.is_empty());
    }

    #[test]
    fn the_pinned_repositories_round_trip_and_a_broken_list_costs_only_them() {
        let p = Prefs {
            github_pins: vec![crate::repos::Pin {
                login: "voce".into(),
                repo: "loja/site".into(),
            }],
            ..Prefs::default()
        };
        assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        let odd = prefs_from_json(r#"{"version":1,"github":true,"github_pins":7}"#);
        assert!(odd.github && odd.github_pins.is_empty());
    }

    #[test]
    fn who_never_picked_moves_to_the_cube_once_and_another_pick_stays() {
        for before in [None, Some("sticker")] {
            let mut p = Prefs {
                mascot: before.map(str::to_owned),
                ..Prefs::default()
            };
            move_to_cube(&mut p);
            assert_eq!(p.mascot.as_deref(), Some("cube"));
            assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
            // Moved once: the Sticker picked afterwards stays.
            p.mascot = Some("sticker".into());
            move_to_cube(&mut p);
            assert_eq!(p.mascot.as_deref(), Some("sticker"));
        }
        let mut picked = Prefs {
            mascot: Some("owl".into()),
            ..Prefs::default()
        };
        move_to_cube(&mut picked);
        assert_eq!(picked.mascot.as_deref(), Some("owl"));
        assert_eq!(picked.mascot_cube, Some(true));
    }

    #[test]
    fn the_notes_vault_round_trips_and_an_odd_one_is_none() {
        let p = Prefs {
            notes_vault: Some("/Users/a/Cofre".into()),
            notes_obsidian: Some(true),
            notes_bot: Some(false),
            ..Prefs::default()
        };
        assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        assert!(is_folder_path("C:\\Users\\a\\Cofre"));
        for odd in [r#""Cofre""#, r#""/a\nb""#, "3", r#""/""#] {
            let json = format!(r#"{{"version":1,"notes_vault":{odd}}}"#);
            assert_eq!(prefs_from_json(&json).notes_vault, None, "{odd}");
        }
    }

    #[test]
    fn the_small_island_round_trips_and_an_odd_one_is_the_factorys() {
        let p = Prefs {
            island_small: Some(false),
            ..Prefs::default()
        };
        assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        assert_eq!(
            prefs_from_json(r#"{"version":1,"island_small":"no"}"#),
            Prefs::default()
        );
    }

    #[test]
    fn the_warnings_choices_round_trip_and_unknown_ones_are_the_factorys() {
        let p = Prefs {
            warn_memory: Some(false),
            warn_disk: Some(true),
            warn_left: Some(true),
            warn_disk_under: Some(50),
            disk_told: Some(1_800_000_000_000),
            ..Prefs::default()
        };
        assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        let odd = r#"{"version":1,"warn_memory":1,"warn_disk_under":7,"disk_told":"x"}"#;
        assert_eq!(prefs_from_json(odd), Prefs::default());
    }

    #[test]
    fn a_dragged_island_offset_round_trips_and_a_broken_one_is_the_middle() {
        let p = Prefs {
            island_offset: Some(0.25),
            ..Prefs::default()
        };
        assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        for stored in ["1.5", "-0.1", "0.5", "\"left\"", "null"] {
            let json = format!(r#"{{"version":1,"github":true,"island_offset":{stored}}}"#);
            let p = prefs_from_json(&json);
            assert!(p.github, "{stored} cost the other settings");
            assert_eq!(p.island_offset, None, "{stored}");
        }
    }

    #[test]
    fn a_dragged_island_size_round_trips_and_a_broken_one_is_as_it_comes() {
        let p = Prefs {
            island_size: Some([720.0, 640.0]),
            ..Prefs::default()
        };
        assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        for stored in ["[720]", "[\"a\", 3]", "[460, 440]", "{}", "null"] {
            let json = format!(r#"{{"version":1,"github":true,"island_size":{stored}}}"#);
            let p = prefs_from_json(&json);
            assert!(p.github, "{stored} cost the other settings");
            assert_eq!(p.island_size, None, "{stored}");
        }
    }

    #[test]
    fn the_language_round_trips_and_follows_the_system_until_picked() {
        for language in [None, Some("en".to_owned()), Some("pt".to_owned())] {
            let p = Prefs {
                language,
                ..Prefs::default()
            };
            assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        }
        // An unknown one keeps the other preferences, and follows the system.
        let odd = prefs_from_json(r#"{"version":1,"github":true,"language":"fr"}"#);
        assert!(odd.github && odd.language.is_none());
        for (locale, expected) in [
            ("pt-BR", "pt"),
            ("pt_PT.UTF-8", "pt"),
            ("PT", "pt"),
            ("en-US", "en"),
            ("fr-FR", "en"),
            ("", "en"),
            ("ptx", "en"),
        ] {
            assert_eq!(language_of_locale(locale), expected, "{locale}");
        }
        for (id, expected) in [
            (0x0416, "pt"),
            (0x0816, "pt"),
            (0x0409, "en"),
            (0x0c0a, "en"),
            (0, "en"),
        ] {
            assert_eq!(locale_of_langid(id), expected, "{id:#06x}");
        }
        let picked = Prefs {
            language: Some("en".into()),
            ..Prefs::default()
        };
        assert_eq!(language(&picked, "pt-BR"), "en");
        assert_eq!(language(&Prefs::default(), "pt-BR"), "pt");
    }
    #[test]
    fn preferences_round_trip_and_ignore_unknown_keys() {
        let p = Prefs {
            github: true,
            ..Prefs::default()
        };
        assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        assert_eq!(
            prefs_from_json(r#"{"version":1,"github":true,"other":42}"#),
            p
        );
    }
    #[test]
    fn hidden_accounts_round_trip_and_invalid_lists_are_rejected() {
        let p = Prefs {
            github: true,
            github_hidden: vec!["alice".into(), "Bob-2".into()],
            ..Prefs::default()
        };
        assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        for hidden in [
            serde_json::json!(null),
            serde_json::json!("alice"),
            serde_json::json!([1]),
            serde_json::json!(["-x"]),
            serde_json::json!(vec!["alice"; MAX_ACCOUNTS + 1]),
        ] {
            let json = serde_json::json!({"version":1,"github":true,"github_hidden":hidden});
            assert_eq!(prefs_from_json(&json.to_string()), Prefs::default());
        }
    }

    #[test]
    fn the_update_answer_round_trips_and_absent_means_not_asked() {
        for updates in [None, Some(false), Some(true)] {
            let p = Prefs {
                updates,
                ..Prefs::default()
            };
            assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        }
        assert_eq!(
            prefs_from_json(r#"{"version":1,"github":false}"#).updates,
            None
        );
    }

    #[test]
    fn test_versions_round_trip_and_anything_else_is_the_main_ones() {
        let p = Prefs {
            updates: Some(true),
            test_builds: true,
            ..Prefs::default()
        };
        assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        for json in [
            r#"{"version":1,"github":false,"updates":true}"#,
            r#"{"version":1,"github":false,"updates":true,"test_builds":"yes"}"#,
        ] {
            let prefs = prefs_from_json(json);
            assert_eq!((prefs.updates, prefs.test_builds), (Some(true), false));
        }
    }

    #[test]
    fn the_mascot_round_trips_and_an_unknown_one_keeps_the_rest() {
        let p = Prefs {
            github: true,
            mascot: Some("owl".into()),
            ..Prefs::default()
        };
        assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        let unknown = prefs_from_json(r#"{"version":1,"github":true,"mascot":"dragon"}"#);
        assert!(unknown.github);
        assert_eq!(unknown.mascot, None);
        assert!(MASCOTS.contains(&DEFAULT_MASCOT));
        assert!(MASCOTS.contains(&NEW_INSTALL_MASCOT));
        for name in MASCOTS {
            let json = format!(r#"{{"version":1,"github":false,"mascot":"{name}"}}"#);
            assert_eq!(prefs_from_json(&json).mascot.as_deref(), Some(name));
        }
    }

    #[test]
    fn the_look_round_trips_and_a_broken_color_keeps_the_rest() {
        let p = Prefs {
            github: true,
            color_main: Some("#f9a8d4".into()),
            color_body: Some("#1e293b".into()),
            color_bandana: Some("#fde047".into()),
            opening: Some(false),
            opening_sound: Some(false),
            dress: crate::look::Dress {
                hat: Some("crown".into()),
                eyes: Some("#5eead4".into()),
                ..Default::default()
            },
            ..Prefs::default()
        };
        assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        // The mascot swap of an older version: read past, and gone once saved again.
        let old =
            prefs_from_json(r#"{"version":1,"github":true,"opening":false,"opening_swap":false}"#);
        assert!(old.github);
        assert_eq!(old.opening, Some(false));
        assert!(!prefs_to_json(&old).contains("opening_swap"));
        let json = r##"{"version":1,"github":true,"color_main":"red","color_body":"#FFF000","color_bandana":7,"opening":"no"}"##;
        let broken = prefs_from_json(json);
        assert!(broken.github);
        assert_eq!(broken.color_main, None);
        // Saved as the color input gives it: lowercase.
        assert_eq!(broken.color_body.as_deref(), Some("#fff000"));
        assert_eq!(broken.color_bandana, None);
        assert_eq!(broken.opening, None);
        // The file stays under what `load` reads, with everything set.
        let full = Prefs {
            github_hidden: (0..crate::github::MAX_ACCOUNTS)
                .map(|i| format!("{}{i}", "a".repeat(37)))
                .collect(),
            mascot: Some("monogram".into()),
            island_position: Some("bottom-right".into()),
            island_screen: Some("é".repeat(128)),
            last_version: Some("10.10.10-beta.10".into()),
            language: Some("pt".into()),
            github_notices_off: crate::notices::NOTICE_SWITCHES.map(String::from).to_vec(),
            island_size: Some([1234.5, 678.25]),
            mascot_size: Some("large".into()),
            join_notices: Some(false),
            sound_family: Some("glass".into()),
            sound_volume: Some(100),
            sound_for: Some("needs".into()),
            quiet_hours: Some(true),
            side_order: Some(
                (0..crate::guides::MAX_ORDER)
                    .map(|i| format!("{i:0>24}"))
                    .collect(),
            ),
            guide_order: Some(
                (0..crate::guides::MAX_ORDER)
                    .map(|i| format!("{i:0>24}"))
                    .collect(),
            ),
            bot_order: Some(
                (0..crate::guides::MAX_ORDER)
                    .map(|i| format!("{i:0>24}"))
                    .collect(),
            ),
            agents_folded: Some(true),
            notes_bot: Some(false),
            new_claude_model: Some("m".repeat(40)),
            new_codex_model: Some("m".repeat(40)),
            notes_vault: Some(format!("/{}", "\\".repeat(511))),
            note_favs: Some(longest_favs()),
            notes_changed: Some(longest_changed()),
            github_pins: (0..crate::repos::MAX_PINS)
                .map(|i| crate::repos::Pin {
                    login: "a".repeat(39),
                    repo: format!("{}/{i:0>100}", "a".repeat(39)),
                })
                .collect(),
            jira_favs: (0..crate::jira::favs::MAX_FAVS)
                .map(|i| crate::jira::favs::Fav {
                    url: format!("https://acme.atlassian.net/wiki/{i:0>268}"),
                    key: "\"".repeat(64),
                    title: "𝄞".repeat(120),
                    page: true,
                })
                .collect(),
            news_seen: Some("1".repeat(32)),
            you_name: Some("\"".repeat(40)),
            you_about: Some("\"".repeat(crate::you::MAX_ABOUT)),
            ..p
        };
        assert!((prefs_to_json(&full).len() as u64) < MAX_PREFS_BYTES);
    }

    #[test]
    fn the_mascot_talks_alone_until_turned_off_and_round_trips() {
        assert_eq!(prefs_from_json(r#"{"version":1}"#).talks, None);
        let p = Prefs {
            talks: Some(false),
            ..Prefs::default()
        };
        assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
    }

    #[test]
    fn a_working_look_and_a_box_layout_saved_before_are_left_unread() {
        // Both choices went on 24/12: who works always shows, the box is always its row.
        let old = r#"{"version":1,"github":true,"working":"quiet","box_layout":"fan"}"#;
        let p = prefs_from_json(old);
        assert_eq!(p, prefs_from_json(r#"{"version":1,"github":true}"#));
        let saved = prefs_to_json(&p);
        assert!(!saved.contains("working") && !saved.contains("box_layout"));
    }

    #[test]
    fn the_mascot_size_round_trips_and_an_unknown_one_is_small() {
        for size in MASCOT_SIZES {
            let p = Prefs {
                github: true,
                mascot_size: Some(size.into()),
                ..Prefs::default()
            };
            assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        }
        let unknown = prefs_from_json(r#"{"version":1,"github":true,"mascot_size":"huge"}"#);
        assert_eq!(unknown.mascot_size, None);
        assert!(!is_mascot_size("Small"));
    }

    #[test]
    fn joining_notices_off_round_trips_and_a_broken_value_is_on() {
        let p = Prefs {
            github: true,
            join_notices: Some(false),
            ..Prefs::default()
        };
        assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        let broken = prefs_from_json(r#"{"version":1,"github":true,"join_notices":"no"}"#);
        assert_eq!(broken.join_notices, None);
    }

    #[test]
    fn the_sound_picks_round_trip_and_broken_ones_are_the_factory_ones() {
        for family in SOUND_FAMILIES {
            for scope in SOUND_SCOPES {
                let p = Prefs {
                    github: true,
                    sound_family: Some(family.into()),
                    sound_volume: Some(35),
                    sound_for: Some(scope.into()),
                    quiet_hours: Some(true),
                    ..Prefs::default()
                };
                assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
            }
        }
        let silent = prefs_from_json(r#"{"version":1,"github":true,"sound_volume":0}"#);
        assert_eq!(silent.sound_volume, Some(0));
        let broken = prefs_from_json(
            r#"{"version":1,"github":true,"sound_family":"brass","sound_for":"some","quiet_hours":"yes"}"#,
        );
        // A broken pick is the factory one; the rest is kept.
        assert!(broken.github);
        assert_eq!(broken.sound_family, None);
        assert_eq!(broken.sound_for, None);
        assert_eq!(broken.quiet_hours, None);
        for volume in ["101", "256", "-1", "50.5", r#""80""#] {
            let json = format!(r#"{{"version":1,"github":true,"sound_volume":{volume}}}"#);
            let p = prefs_from_json(&json);
            assert!(p.github, "{volume}");
            assert_eq!(p.sound_volume, None, "{volume}");
        }
        assert!(!is_sound_family("Glass"));
        assert!(!is_sound_scope("All"));
    }

    #[test]
    fn github_notices_turned_off_round_trip_and_unknown_ones_are_left_out() {
        let p = Prefs {
            github: true,
            github_notices_off: vec!["merged".into(), "mention".into()],
            ..Prefs::default()
        };
        assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        let odd = prefs_from_json(
            r#"{"version":1,"github":true,"github_notices_off":["merged","review",7,"merged","Comment","assigned"]}"#,
        );
        assert!(odd.github);
        assert_eq!(odd.github_notices_off, ["merged", "assigned"]);
        let broken = prefs_from_json(r#"{"version":1,"github":true,"github_notices_off":"all"}"#);
        assert!(broken.github && broken.github_notices_off.is_empty());
        assert_eq!(crate::notices::NOTICE_SWITCHES.len(), 5);
    }

    #[test]
    fn launch_at_login_round_trips_and_absent_means_never_applied() {
        for launch_at_login in [None, Some(false), Some(true)] {
            let p = Prefs {
                launch_at_login,
                ..Prefs::default()
            };
            assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        }
        let old = prefs_from_json(r#"{"version":1,"github":true}"#);
        assert!(old.github);
        assert_eq!(old.launch_at_login, None);
    }

    #[test]
    fn sound_round_trips_and_invalid_values_keep_the_other_preferences() {
        for sound in [None, Some(false), Some(true)] {
            let p = Prefs {
                github: true,
                sound,
                lively: sound.map(|on| !on),
                ..Prefs::default()
            };
            assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        }
        for json in [
            r#"{"version":1,"github":true}"#,
            r#"{"version":1,"github":true,"sound":"false"}"#,
            r#"{"version":1,"github":true,"lively":1}"#,
        ] {
            assert_eq!(
                checked_prefs_from_json(json),
                Some(Prefs {
                    github: true,
                    ..Prefs::default()
                })
            );
        }
    }

    #[test]
    fn island_placement_round_trips_and_invalid_fields_keep_other_preferences() {
        let prefs = Prefs {
            github: true,
            island_position: Some("bottom-right".into()),
            island_screen: Some("é".repeat(128)),
            ..Prefs::default()
        };
        assert_eq!(prefs_from_json(&prefs_to_json(&prefs)), prefs);
        for (position, screen) in [
            (serde_json::json!("center"), serde_json::json!("Display\n")),
            (serde_json::json!(false), serde_json::json!("é".repeat(129))),
            (serde_json::json!([]), serde_json::json!(42)),
        ] {
            let json = serde_json::json!({
                "version": 1, "github": true, "island_position": position, "island_screen": screen,
            });
            assert_eq!(
                prefs_from_json(&json.to_string()),
                Prefs {
                    github: true,
                    ..Prefs::default()
                }
            );
        }
    }

    #[test]
    fn the_last_version_round_trips_and_an_invalid_one_keeps_the_rest() {
        let p = Prefs {
            github: true,
            last_version: Some("0.3.1".into()),
            ..Prefs::default()
        };
        assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        for bad in [
            serde_json::json!(""),
            serde_json::json!("0.3.1\n"),
            serde_json::json!("1".repeat(33)),
            serde_json::json!(31),
        ] {
            let json = serde_json::json!({"version": 1, "github": true, "last_version": bad});
            let prefs = prefs_from_json(&json.to_string());
            assert!(prefs.github);
            assert_eq!(prefs.last_version, None);
        }
        assert!(is_version("1.0.0-beta.2+build.7"));
    }

    #[test]
    fn the_news_seen_round_trips_and_an_odd_one_shows_them_again() {
        assert_eq!(prefs_from_json(r#"{"version":1}"#).news_seen, None);
        let p = Prefs {
            news_seen: Some("0.13".into()),
            ..Prefs::default()
        };
        assert_eq!(prefs_from_json(&prefs_to_json(&p)), p);
        let odd = prefs_from_json(r#"{"version":1,"github":true,"news_seen":"0.13 <b>"}"#);
        assert!(odd.github);
        assert_eq!(odd.news_seen, None);
    }

    #[test]
    fn invalid_preferences_default_to_off() {
        for s in [
            "invalid",
            "{}",
            r#"{"version":2,"github":true}"#,
            r#"{"version":1,"github":"true"}"#,
            r#"{"version":1,"github":false,"updates":"yes"}"#,
        ] {
            assert_eq!(prefs_from_json(s), Prefs::default());
        }
    }
}
