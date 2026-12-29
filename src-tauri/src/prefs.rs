//! Private preferences storage.
pub use ferlo_core::prefs::Prefs;
use ferlo_core::prefs::{
    checked_prefs_from_json, is_language, is_mascot, is_mascot_size, is_sound_family,
    is_sound_scope, prefs_to_json, DEFAULT_MASCOT, MAX_VOLUME,
};
use tauri::{AppHandle, Emitter};

/// Island preferences shared by the webviews.
pub const ISLAND_PREFS_EVENT: &str = "ferlo://island-prefs";

#[derive(serde::Serialize, Clone)]
pub struct IslandPrefs {
    pub mascot: String,
    pub position: String,
    /// Where it was dragged along its edge (#184); `None` is the middle.
    pub offset: Option<f64>,
    /// Whether it can be dragged there: the bottom corners stay (#184).
    pub drags: bool,
    pub screen: Option<String>,
    pub sound: bool,
    pub lively: bool,
    /// The language shown, "en" or "pt" (#154).
    pub language: String,
    /// The one picked in Settings; `None` follows the system.
    pub language_choice: Option<String>,
    /// Personalization (#194): the picks, or the app's own.
    pub color_main: String,
    pub color_body: String,
    pub color_bandana: String,
    /// What the cube wears (23/12), and its eyes' color, "black" or "white", when the pick would vanish.
    pub dress: ferlo_core::look::Dress,
    pub dress_eyes: Option<&'static str>,
    /// The body as drawn: black or white when the eyes would vanish in the pick.
    pub body_shown: String,
    /// "black" or "white" when the body drawn is not the pick.
    pub body_fallback: Option<&'static str>,
    pub main_picked: bool,
    /// The app's own colors: the first of each row in Personalization.
    pub own_colors: OwnColors,
    /// The opening's animation and its sound.
    pub opening: bool,
    pub opening_sound: bool,
    /// The open island's size dragged by its grip (#221); `None` is as it comes.
    pub size: Option<[f64; 2]>,
    /// The open island's sidebar, in points.
    pub side: u16,
    /// The mascot's size on the island (#254): "small", "medium" or "large".
    pub mascot_size: String,
    /// Notices alike join until you look (#258).
    pub join_notices: bool,
    /// The notices' sounds (#259): the family ("glass", "wood" or "once"),
    /// the volume (0 to 100), which notices ring ("all", "needs": amber and
    /// red, or "none") and the quiet hours.
    pub sound_family: String,
    pub sound_volume: u8,
    pub sound_for: String,
    pub quiet_hours: bool,
    /// Tasks (#307): minutes before a meeting, minutes between an urgent
    /// reminder's sounds, and whether it sounds in the quiet hours.
    pub task_lead: u16,
    pub task_again: u8,
    pub task_quiet: bool,
    /// Cleanup's warnings (#312), and under how many GB free the disk is told.
    pub warn_memory: bool,
    pub warn_disk: bool,
    pub warn_left: bool,
    pub warn_disk_under: u8,
    /// The music (#314): on the island, its bars on the closed one, Spotify
    /// opened with its window, and closed after ten minutes paused.
    pub music: bool,
    pub music_bars: bool,
    pub music_window: bool,
    pub music_closes: bool,
    /// The small island beside the camera: the mascot and the music's cover.
    pub small: bool,
    /// The mascot says something by itself now and then (21/12), on unless turned off.
    pub talks: bool,
    /// Ferlo's model when you talk to it: haiku, sonnet or none (20/12).
    pub talk_model: String,
    /// The ObsidianBot's model: haiku, sonnet or opus (20/12).
    pub bot_model: String,
    /// The JiraBot's model (23/12).
    pub jira_model: String,
    /// "Sobre você" (23/12): your name and what you told, "" for none, and
    /// whether the first conversation asked for them.
    pub you_name: String,
    pub you_about: String,
    pub you_met: bool,
    /// Days a conversation is kept; 0, for ever (23/12).
    pub chats_days: u16,
    /// The model a new conversation with Claude Code, and with the Codex,
    /// starts with (21/12): "" is the agent's own; `None`, the last one picked.
    pub new_claude_model: Option<String>,
    pub new_codex_model: Option<String>,
    /// Notes (20/12): the vault's folder, and whether a note opens in Obsidian.
    pub notes_vault: Option<String>,
    pub notes_obsidian: bool,
    /// The ObsidianBot on; off, it reads nothing (21/12).
    pub notes_bot: bool,
    /// The sidebar as you dragged it (20/12): its sections, and inside Agents
    /// its guides and bots; empty is the factory's order.
    pub side_order: Vec<String>,
    pub guide_order: Vec<String>,
    pub bot_order: Vec<String>,
    /// Agents in the sidebar folded to its name.
    pub agents_folded: bool,
    /// Notas (21/12): the notes starred, in your order, and the credentials
    /// you said you changed (a note's path and a kind, never a value).
    pub note_favs: Vec<String>,
    pub notes_changed: Vec<ferlo_core::notes::health::Changed>,
    /// The cards and pages starred in the JiraBot (21/12), in your order.
    pub jira_favs: Vec<ferlo_core::jira::favs::Fav>,
    /// The repositories pinned in GitHub (29/12).
    pub github_pins: Vec<ferlo_core::repos::Pin>,
    /// The news walked through on the island (22/12); `None`, never.
    pub news_seen: Option<String>,
}

#[derive(serde::Serialize, Clone)]
pub struct OwnColors {
    pub main: &'static str,
    pub body: &'static str,
    pub bandana: &'static str,
}

impl From<&Prefs> for IslandPrefs {
    fn from(prefs: &Prefs) -> Self {
        let colors = ferlo_core::look::colors(
            prefs.color_main.as_deref(),
            prefs.color_body.as_deref(),
            prefs.color_bandana.as_deref(),
        );
        let warn = ferlo_core::cleanup::warn::Choices::from(prefs);
        Self {
            mascot: prefs.mascot.as_deref().unwrap_or(DEFAULT_MASCOT).to_owned(),
            position: prefs.island_position.as_deref().unwrap_or("top").to_owned(),
            offset: prefs.island_offset,
            drags: ferlo_core::placement::drags(prefs.island_position.as_deref().unwrap_or("top")),
            screen: prefs.island_screen.clone(),
            sound: prefs.sound.unwrap_or(true),
            lively: prefs.lively.unwrap_or(true),
            language: crate::language::current(prefs).into(),
            language_choice: prefs.language.clone(),
            color_main: colors.main,
            color_body: colors.body,
            color_bandana: colors.bandana,
            dress_eyes: prefs.dress.eyes_fallback(),
            dress: prefs.dress.clone(),
            body_shown: colors.body_shown,
            body_fallback: colors.body_fallback,
            main_picked: colors.main_picked,
            own_colors: OwnColors {
                main: ferlo_core::look::MAIN,
                body: ferlo_core::look::BODY,
                bandana: ferlo_core::look::BANDANA,
            },
            opening: prefs.opening.unwrap_or(true),
            opening_sound: prefs.opening_sound.unwrap_or(true),
            size: prefs.island_size,
            side: prefs
                .island_side
                .unwrap_or(ferlo_core::placement::SIDE_WIDTH),
            mascot_size: prefs.mascot_size.as_deref().unwrap_or("small").to_owned(),
            join_notices: prefs.join_notices.unwrap_or(true),
            sound_family: prefs.sound_family.as_deref().unwrap_or("once").to_owned(),
            sound_volume: prefs.sound_volume.unwrap_or(MAX_VOLUME),
            sound_for: prefs.sound_for.as_deref().unwrap_or("all").to_owned(),
            quiet_hours: prefs.quiet_hours.unwrap_or(false),
            task_lead: prefs.task_lead.unwrap_or(crate::tasks::MEETING_LEAD),
            task_again: prefs.task_again.unwrap_or(5),
            task_quiet: prefs.task_quiet.unwrap_or(true),
            warn_memory: warn.memory,
            warn_disk: warn.disk,
            warn_left: warn.left,
            warn_disk_under: warn.disk_under,
            music: prefs.music.unwrap_or(true),
            music_bars: prefs.music_bars.unwrap_or(true),
            music_window: prefs.music_window.unwrap_or(false),
            music_closes: prefs.music_closes.unwrap_or(false),
            small: prefs.island_small.unwrap_or(true),
            talks: prefs.talks.unwrap_or(true),
            talk_model: prefs
                .talk_model
                .clone()
                .unwrap_or_else(|| ferlo_core::talk::DEFAULT_TALK_MODEL.into()),
            chats_days: prefs.chats_days.unwrap_or(ferlo_core::kept::DEFAULT_DAYS),
            bot_model: prefs
                .bot_model
                .clone()
                .unwrap_or_else(|| ferlo_core::notes::bot::DEFAULT_BOT_MODEL.into()),
            jira_model: prefs
                .jira_model
                .clone()
                .unwrap_or_else(|| crate::jira::MODEL.into()),
            you_name: prefs.you_name.clone().unwrap_or_default(),
            you_about: prefs.you_about.clone().unwrap_or_default(),
            you_met: prefs.you_met.unwrap_or(false),
            new_claude_model: prefs.new_claude_model.clone(),
            new_codex_model: prefs.new_codex_model.clone(),
            notes_vault: prefs.notes_vault.clone(),
            notes_obsidian: prefs.notes_obsidian.unwrap_or(false),
            notes_bot: prefs.notes_bot.unwrap_or(true),
            side_order: prefs.side_order.clone().unwrap_or_default(),
            guide_order: prefs.guide_order.clone().unwrap_or_default(),
            bot_order: prefs.bot_order.clone().unwrap_or_default(),
            agents_folded: prefs.agents_folded.unwrap_or(false),
            note_favs: prefs.note_favs.clone().unwrap_or_default(),
            notes_changed: prefs.notes_changed.clone().unwrap_or_default(),
            jira_favs: prefs.jira_favs.clone(),
            github_pins: prefs.github_pins.clone(),
            news_seen: prefs.news_seen.clone(),
        }
    }
}

#[tauri::command]
pub fn island_prefs() -> IslandPrefs {
    IslandPrefs::from(&load())
}

/// The grip let go (#221): the open island's size, kept within its bounds;
/// `None` (a double click on the grip) is the size as it comes again.
#[tauri::command]
pub fn island_set_size(app: AppHandle, size: Option<[f64; 2]>) -> Result<(), String> {
    let size = size.and_then(|[width, height]| ferlo_core::placement::open_size(width, height));
    let prefs = update(|p| p.island_size = size)?;
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

/// The sidebar's line let go: its width, kept within its bounds.
#[tauri::command]
pub fn island_set_side(app: AppHandle, width: f64) -> Result<(), String> {
    let prefs = update(|p| p.island_side = ferlo_core::placement::side_width(width))?;
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

/// A line of the sidebar let go where you dragged it (20/12): `scope` is
/// `side`, `guides` or `bots`; an empty order is the factory's again. With
/// `notes`, Notas' favorites (21/12): notes' paths, in your order. Or a
/// favorite of the JiraBot (`jira`, 21/12): the favorites by their addresses.
#[tauri::command]
pub fn island_set_order(app: AppHandle, scope: String, order: Vec<String>) -> Result<(), String> {
    if scope == "jira" {
        let mut fits = true;
        let prefs = update(
            |p| match ferlo_core::jira::favs::reorder(&p.jira_favs, &order) {
                Some(favs) => p.jira_favs = favs,
                None => fits = false,
            },
        )?;
        if !fits {
            return Err("Unknown order.".into());
        }
        emit(&app, IslandPrefs::from(&prefs));
        return Ok(());
    }
    if scope == "notes" {
        let kept = ferlo_core::notes::health::kept_favs(&order);
        if kept.is_none() && !order.is_empty() {
            return Err("Unknown order.".into());
        }
        let prefs = update(|p| p.note_favs = kept)?;
        emit(&app, IslandPrefs::from(&prefs));
        return Ok(());
    }
    if !ferlo_core::guides::ORDER_SCOPES.contains(&scope.as_str()) {
        return Err("Unknown order.".into());
    }
    let kept = ferlo_core::guides::kept_order(&order);
    if kept.is_none() && !order.is_empty() {
        return Err("Unknown order.".into());
    }
    let prefs = update(|p| match scope.as_str() {
        "side" => p.side_order = kept,
        "guides" => p.guide_order = kept,
        _ => p.bot_order = kept,
    })?;
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

/// Agents in the sidebar folded to its name, or open (20/12).
#[tauri::command]
pub fn island_set_agents_folded(app: AppHandle, folded: bool) -> Result<(), String> {
    let prefs = update(|p| p.agents_folded = folded.then_some(true))?;
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

#[tauri::command]
pub fn island_set_mascot(app: AppHandle, mascot: String) -> Result<(), String> {
    if !is_mascot(&mascot) {
        return Err("Unknown mascot.".into());
    }
    let prefs = update(|p| p.mascot = Some(mascot))?;
    crate::gaze::set_lively(&prefs);
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

/// Every window hears the preferences. What Rust draws follows the language
/// too: on System, it may have changed since the last time (#154).
pub fn emit(app: &AppHandle, shown: IslandPrefs) {
    #[cfg(target_os = "macos")]
    crate::macos::set_menu_bar_language(app, &shown.language);
    let _ = app.emit(ISLAND_PREFS_EVENT, shown);
}
/// English, Portuguese, or `None` to follow the system (#154): every window
/// hears it at once.
#[tauri::command]
pub fn language_set(app: AppHandle, language: Option<String>) -> Result<(), String> {
    if language.as_deref().is_some_and(|code| !is_language(code)) {
        return Err("Unknown language.".into());
    }
    let prefs = update(|p| p.language = language)?;
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

#[tauri::command]
pub fn island_set_sound(app: AppHandle, enabled: bool) -> Result<(), String> {
    let prefs = update(|p| p.sound = Some(enabled))?;
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

/// Notices alike join until you look (#258), or each speaks on its own.
#[tauri::command]
pub fn island_set_join_notices(app: AppHandle, enabled: bool) -> Result<(), String> {
    let prefs = update(|p| p.join_notices = Some(enabled))?;
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

/// Settings → Notices & sounds (#259): the family every notice sounds in.
#[tauri::command]
pub fn island_set_sound_family(app: AppHandle, family: String) -> Result<(), String> {
    if !is_sound_family(&family) {
        return Err("Unknown sound family.".into());
    }
    let prefs = update(|p| p.sound_family = Some(family))?;
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

/// The volume of every sound, in percent (#259).
#[tauri::command]
pub fn island_set_sound_volume(app: AppHandle, volume: u8) -> Result<(), String> {
    if volume > MAX_VOLUME {
        return Err("The volume goes from 0 to 100.".into());
    }
    let prefs = update(|p| p.sound_volume = Some(volume))?;
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

/// Which notices ring (#259): all, only amber and red, or none.
#[tauri::command]
pub fn island_set_sound_for(app: AppHandle, scope: String) -> Result<(), String> {
    if !is_sound_scope(&scope) {
        return Err("Unknown choice.".into());
    }
    let prefs = update(|p| p.sound_for = Some(scope))?;
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

/// From 19:00 to 9:00 the notices come without a sound (#259).
#[tauri::command]
pub fn island_set_quiet_hours(app: AppHandle, enabled: bool) -> Result<(), String> {
    let prefs = update(|p| p.quiet_hours = Some(enabled))?;
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

/// Settings → Tasks and agenda (#307).
#[tauri::command]
pub fn tasks_set_lead(app: AppHandle, minutes: u16) -> Result<(), String> {
    if !ferlo_core::tasks::MEETING_LEADS.contains(&minutes) {
        return Err("Unknown choice.".into());
    }
    let prefs = update(|p| p.task_lead = Some(minutes))?;
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

#[tauri::command]
pub fn tasks_set_again(app: AppHandle, minutes: u8) -> Result<(), String> {
    if !ferlo_core::tasks::URGENT_AGAIN.contains(&minutes) {
        return Err("Unknown choice.".into());
    }
    let prefs = update(|p| p.task_again = Some(minutes))?;
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

#[tauri::command]
pub fn tasks_set_quiet(app: AppHandle, enabled: bool) -> Result<(), String> {
    let prefs = update(|p| p.task_quiet = Some(enabled))?;
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}
/// Personalization (#194): one of the three colors, or `None` for the app's own.
#[tauri::command]
pub fn look_set_color(app: AppHandle, which: String, color: Option<String>) -> Result<(), String> {
    if color
        .as_deref()
        .is_some_and(|c| !ferlo_core::look::is_color(c))
    {
        return Err("Not a color.".into());
    }
    // The mascot at rest is drawn in it, on the island's black.
    if which == "main"
        && color
            .as_deref()
            .is_some_and(|c| !ferlo_core::look::shows_on_island(c))
    {
        return Err("Too dark to show on the island.".into());
    }
    let color = color.map(|c| c.to_ascii_lowercase());
    let prefs = match which.as_str() {
        "main" => update(|p| p.color_main = color),
        "body" => update(|p| p.color_body = color),
        "bandana" => update(|p| p.color_bandana = color),
        _ => return Err("Unknown color.".into()),
    }?;
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

/// What the cube wears (23/12): only the pieces given change, `None` for its own.
#[tauri::command]
pub fn look_dress(
    app: AppHandle,
    pieces: std::collections::BTreeMap<String, Option<String>>,
) -> Result<(), String> {
    let mut known = true;
    let prefs = update(|p| {
        let mut dress = p.dress.clone();
        known = pieces
            .iter()
            .all(|(piece, value)| dress.wear(piece, value.as_deref()));
        if known {
            p.dress = dress;
        }
    })?;
    if !known {
        return Err("Unknown color.".into());
    }
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

/// Personalization (#194): the opening's animation and its sound.
#[tauri::command]
pub fn look_set_opening(app: AppHandle, which: String, enabled: bool) -> Result<(), String> {
    let prefs = match which.as_str() {
        "animation" => update(|p| p.opening = Some(enabled)),
        "sound" => update(|p| p.opening_sound = Some(enabled)),
        _ => return Err("Unknown switch.".into()),
    }?;
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

/// Settings → Island (#254): the mascot's size on the island, one of `MASCOT_SIZES`.
#[tauri::command]
pub fn island_set_mascot_size(app: AppHandle, size: String) -> Result<(), String> {
    if !is_mascot_size(&size) {
        return Err("Unknown size.".into());
    }
    let prefs = update(|p| p.mascot_size = Some(size))?;
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

#[tauri::command]
pub fn island_set_lively(app: AppHandle, enabled: bool) -> Result<(), String> {
    let prefs = update(|p| p.lively = Some(enabled))?;
    crate::gaze::set_lively(&prefs);
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

/// Settings → Island: the small island beside the camera, or the one with every sign.
#[tauri::command]
pub fn island_set_small(app: AppHandle, enabled: bool) -> Result<(), String> {
    let prefs = update(|p| p.island_small = Some(enabled))?;
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

/// Settings → Intelligence, or Ferlo's page (23/12): Ferlo's model when you talk to it (20/12).
#[tauri::command]
pub fn ai_set_talk_model(app: AppHandle, model: String) -> Result<(), String> {
    if !ferlo_core::talk::is_talk_model(&model) {
        return Err("unknown model".into());
    }
    let prefs = update(|p| p.talk_model = Some(model))?;
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

/// Settings → Intelligence: the ObsidianBot's model (20/12).
#[tauri::command]
pub fn ai_set_bot_model(app: AppHandle, model: String) -> Result<(), String> {
    if !ferlo_core::notes::bot::BOT_MODELS.contains(&model.as_str()) {
        return Err("unknown model".into());
    }
    let prefs = update(|p| p.bot_model = Some(model))?;
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

/// The JiraBot's model, picked in its own menu, in Settings or by asking (23/12).
#[tauri::command]
pub fn ai_set_jira_model(app: AppHandle, model: String) -> Result<(), String> {
    if model.is_empty() || !ferlo_core::requests::valid_model(&model) {
        return Err("unknown model".into());
    }
    let prefs = update(|p| p.jira_model = Some(model))?;
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

/// "Sobre você" (23/12), from its page or the first conversation, which is
/// then over; `None` leaves that part as it is, "" takes it out. Something
/// shaped like a credential is refused, never kept (`ferlo_core::you::SECRET`).
#[tauri::command]
pub fn you_set(app: AppHandle, name: Option<String>, about: Option<String>) -> Result<(), String> {
    use ferlo_core::you;
    let name = name.map(|text| {
        let kept = you::name(&text);
        if kept.is_none() && !text.trim().is_empty() {
            return Err(you::SECRET);
        }
        Ok(kept)
    });
    let name = name.transpose()?;
    let about = about.map(|text| you::about(&text)).transpose()?;
    let prefs = update(|p| {
        p.you_met = Some(true);
        if let Some(name) = name {
            p.you_name = name;
        }
        if let Some(about) = about {
            p.you_about = about;
        }
    })?;
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

/// Settings → Intelligence: the model a new conversation with an agent
/// starts with (21/12); `None` goes back to the last one picked in the box.
#[tauri::command]
pub fn ai_set_guide_model(
    app: AppHandle,
    agent: String,
    model: Option<String>,
) -> Result<(), String> {
    if model
        .as_deref()
        .is_some_and(|m| !ferlo_core::requests::valid_model(m))
    {
        return Err("unknown model".into());
    }
    let prefs = match agent.as_str() {
        "claude-code" => update(|p| p.new_claude_model = model)?,
        "codex" => update(|p| p.new_codex_model = model)?,
        _ => return Err("unknown agent".into()),
    };
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

/// Settings → Island: the mascot says something by itself now and then (21/12).
#[tauri::command]
pub fn island_set_talks(app: AppHandle, enabled: bool) -> Result<(), String> {
    let prefs = update(|p| p.talks = Some(enabled))?;
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

/// The island's tour of what is new ended, skipped or closed (22/12): not shown again for `id`.
#[tauri::command]
pub fn island_set_news_seen(app: AppHandle, id: String) -> Result<(), String> {
    if !ferlo_core::prefs::is_version(&id) {
        return Err("invalid news id".into());
    }
    let prefs = update(|p| p.news_seen = Some(id))?;
    emit(&app, IslandPrefs::from(&prefs));
    Ok(())
}

pub fn load() -> Prefs {
    let read = || -> Result<Option<String>, String> {
        let path = crate::hooks::data_dir()?.join("prefs.json");
        crate::files::read_bounded(&path, ferlo_core::prefs::MAX_PREFS_BYTES)
            .map_err(|e| e.to_string())
    };
    match read() {
        Ok(Some(text)) => checked_prefs_from_json(&text).unwrap_or_else(|| {
            eprintln!("ferlo: invalid preferences; using defaults");
            Prefs::default()
        }),
        // Absent on first launch; too large means not ours. Both mean defaults.
        Ok(None) => Prefs::default(),
        Err(e) => {
            eprintln!("ferlo: cannot load preferences: {e}");
            Prefs::default()
        }
    }
}
/// The saved preferences, the defaults when there is no file yet, and
/// `None` when the file cannot be read or is not valid.
pub fn load_valid() -> Option<Prefs> {
    load_valid_at(&crate::hooks::data_dir().ok()?.join("prefs.json"))
}

fn load_valid_at(path: &std::path::Path) -> Option<Prefs> {
    match crate::files::read_bounded(path, ferlo_core::prefs::MAX_PREFS_BYTES) {
        Ok(Some(text)) => checked_prefs_from_json(&text),
        // Too large reads as nothing too: only a missing file is the defaults.
        Ok(None) if !path.exists() => Some(Prefs::default()),
        Ok(None) | Err(_) => None,
    }
}

/// Read, change and save under one lock, so the GitHub and update settings
/// never overwrite each other's fields.
pub fn update(change: impl FnOnce(&mut Prefs)) -> Result<Prefs, String> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    update_at(&crate::hooks::data_dir()?.join("prefs.json"), change)
}

/// A file that is not ours to read (damaged, too large, a newer version's)
/// is set aside as `prefs.json.bad`, never written over, and the change goes
/// on from the defaults. One that cannot be read now (a disk error, its
/// permissions) refuses the change: nothing is saved over it.
fn update_at(path: &std::path::Path, change: impl FnOnce(&mut Prefs)) -> Result<Prefs, String> {
    let read = match crate::files::read_bounded(path, ferlo_core::prefs::MAX_PREFS_BYTES) {
        Ok(Some(text)) => checked_prefs_from_json(&text),
        Ok(None) if !path.exists() => Some(Prefs::default()),
        Ok(None) => None,
        Err(e) if e.kind() == std::io::ErrorKind::InvalidData => None,
        Err(e) => {
            eprintln!("ferlo: cannot read preferences: {e}");
            return Err("Preferences could not be read; nothing saved.".into());
        }
    };
    let mut prefs = match read {
        Some(prefs) => prefs,
        None => {
            // Named by the time: an earlier one set aside stays.
            let at = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos());
            let aside = path.with_extension(format!("json.bad-{at}"));
            std::fs::rename(path, &aside).map_err(|e| {
                eprintln!("ferlo: cannot set the preferences aside: {e}");
                "Preferences could not be read; nothing saved.".to_string()
            })?;
            eprintln!("ferlo: unreadable preferences kept in {}", aside.display());
            Prefs::default()
        }
    };
    change(&mut prefs);
    crate::files::write_private(path, prefs_to_json(&prefs).as_bytes())
        .map_err(|e| format!("cannot save preferences: {e}"))?;
    Ok(prefs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(label: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("ferlo-prefs-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("prefs.json")
    }

    #[test]
    fn a_change_keeps_the_other_settings_and_a_first_one_makes_the_file() {
        let p = path("keep");
        update_at(&p, |prefs| prefs.sound = Some(false)).unwrap();
        let prefs = update_at(&p, |prefs| prefs.lively = Some(false)).unwrap();
        assert_eq!((prefs.sound, prefs.lively), (Some(false), Some(false)));
        std::fs::remove_dir_all(p.parent().unwrap()).unwrap();
    }

    #[test]
    fn only_a_missing_file_is_valid_defaults_never_one_too_large_or_broken() {
        let p = path("valid");
        assert!(load_valid_at(&p).is_some());
        update_at(&p, |prefs| prefs.sound = Some(false)).unwrap();
        assert_eq!(load_valid_at(&p).and_then(|prefs| prefs.sound), Some(false));
        let size = usize::try_from(ferlo_core::prefs::MAX_PREFS_BYTES).unwrap() + 1;
        std::fs::write(&p, vec![b' '; size]).unwrap();
        assert!(load_valid_at(&p).is_none());
        std::fs::write(&p, b"{\"version\": 99}").unwrap();
        assert!(load_valid_at(&p).is_none());
        std::fs::remove_dir_all(p.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_file_that_is_not_ours_to_read_is_set_aside_never_written_over() {
        let p = path("aside");
        std::fs::write(&p, b"{\"version\": 99}").unwrap();
        let prefs = update_at(&p, |prefs| prefs.sound = Some(false)).unwrap();
        assert_eq!(prefs.sound, Some(false));
        // Too large, or not text: the same, each kept beside the others.
        std::fs::write(&p, vec![b' '; 5000]).unwrap();
        assert!(update_at(&p, |_| {}).is_ok());
        std::fs::write(&p, [255]).unwrap();
        assert!(update_at(&p, |_| {}).is_ok());
        let mut aside: Vec<Vec<u8>> = std::fs::read_dir(p.parent().unwrap())
            .unwrap()
            .flatten()
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("prefs.json.bad-")
            })
            .map(|e| std::fs::read(e.path()).unwrap())
            .collect();
        aside.sort_by_key(Vec::len);
        assert_eq!(
            aside,
            [vec![255], b"{\"version\": 99}".to_vec(), vec![b' '; 5000]]
        );
        std::fs::remove_dir_all(p.parent().unwrap()).unwrap();
    }
}
