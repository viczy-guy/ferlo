//! Ferlo's Tauri app: the windows, the socket server and the commands the
//! UI calls. `main.rs` only runs it, as in Tauri 2's template.

mod analysis;
mod atlantis;
mod attach;
mod autostart;
mod away;
mod chats;
mod cleanup;
mod crash;
mod day;
mod displays;
mod explain;
mod extensions;
mod files;
mod gaze;
mod github;
mod guides;
mod hooks;
mod island;
mod jira;
mod language;
mod merge;
mod notes;
mod people;
mod photos;
mod prefs;
mod project;
mod protection;
mod pull;
mod question;
mod reply;
mod repos;
mod requests;
mod review;
mod rules;
mod runs;
mod server;
mod state;
#[cfg(windows)]
mod store;
mod suggestion;
mod talk;
mod tasks;
mod terminal;
mod transcripts;
mod updates;

#[cfg(target_os = "macos")]
mod macos;
mod music;
mod windows;

use std::sync::Mutex;

use ferlo_core::autostart::OpeningScreen;
use ferlo_core::placement::CENTER;
use tauri::{AppHandle, Emitter, Manager, State};

use question::Question;
use state::{AppState, Snapshot};

use island::*;
use windows::*;

/// Current state for a freshly loaded island.
#[tauri::command]
fn snapshot(state: State<'_, AppState>) -> Snapshot {
    state.snapshot()
}

/// The user decided on a pending approval card.
/// `decision`: "allow" | "deny" | "always" | "ask". `true` once it is
/// answered and, for Always, its rule written down (#256).
#[tauri::command]
fn respond(
    app: AppHandle,
    state: State<'_, AppState>,
    request_id: String,
    decision: String,
) -> bool {
    let Some(holds) = state.resolve(&request_id, &decision) else {
        return false;
    };
    server::emit_state(&app);
    if decision == "always" {
        server::emit_rules(&app);
    }
    holds
}

/// The Always rules currently in force.
#[tauri::command]
fn rules_list(state: State<'_, AppState>) -> Vec<ferlo_core::AlwaysRule> {
    state.rules()
}

/// Forget one Always rule.
#[tauri::command]
fn rule_remove(
    app: AppHandle,
    state: State<'_, AppState>,
    rule: ferlo_core::AlwaysRule,
) -> Result<(), String> {
    let removed = state.remove_rule(&rule);
    server::emit_rules(&app);
    removed.map(|_| ()).map_err(not_saved)
}

/// The rules in memory changed but the file did not.
fn not_saved(error: String) -> String {
    format!("{error}. The removed rules come back when Ferlo restarts.")
}

/// Forget every Always rule.
#[tauri::command]
fn rules_clear(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let cleared = state.clear_rules();
    server::emit_rules(&app);
    cleared.map(|_| ()).map_err(not_saved)
}

/// The user answered a pending question card.
/// `answers`: question text → chosen option label(s).
#[tauri::command]
fn answer(
    app: AppHandle,
    state: State<'_, AppState>,
    request_id: String,
    answers: ferlo_core::Answers,
) {
    if state.answer(&request_id, answers) {
        server::emit_state(&app);
    }
}

/// Whether the link with the agents is down (decision 51).
#[tauri::command]
fn link_state() -> bool {
    server::link_down()
}

/// The island's "Try now" while the link with the agents is down (decision 51).
#[tauri::command]
fn link_try() {
    server::try_now();
}

/// Whether the Claude Code hooks are installed.
#[tauri::command]
fn hooks_status() -> Result<hooks::Status, String> {
    hooks::status()
}

/// The exact change installing the hooks would make. Writes nothing.
#[tauri::command]
fn hooks_preview() -> Result<hooks::Preview, String> {
    hooks::preview()
}

/// Install the hooks the user just reviewed (`token` from `hooks_preview`).
#[tauri::command]
fn hooks_install(app: AppHandle, token: String) -> Result<hooks::Installed, String> {
    let result = hooks::install(&token)?;
    emit_hooks(&app);
    Ok(result)
}

/// The exact change removing the hooks would make. Writes nothing.
#[tauri::command]
fn hooks_uninstall_preview() -> Result<hooks::Preview, String> {
    hooks::preview_uninstall()
}

/// Remove the hooks the user just reviewed (`token` from
/// `hooks_uninstall_preview`), once the system asked too (#311): none on a no.
#[tauri::command]
async fn hooks_uninstall(
    app: AppHandle,
    token: String,
) -> Result<Option<hooks::Installed>, String> {
    if !question::ask(&app, Question::Unhook).await {
        return Ok(None);
    }
    let result = hooks::uninstall(&token)?;
    emit_hooks(&app);
    Ok(Some(result))
}

fn emit_hooks(app: &AppHandle) {
    if let Ok(status) = hooks::status() {
        let _ = app.emit(hooks::HOOKS_EVENT, &status);
    }
}

/// Settings' Quit, once the system asked (#311). The menu bar's quits at once.
#[tauri::command]
async fn quit(app: AppHandle) {
    if question::ask(&app, Question::Quit).await {
        app.exit(0);
    }
}

pub fn run() {
    let context = tauri::generate_context!();
    // The app's version, which a local build sets over the crate's.
    crash::watch(context.package_info().version.to_string());
    if server::already_served() {
        eprintln!("ferlo: another copy is already running; this one quits");
        return;
    }
    // After that check: a folder is not renamed under a running copy.
    #[cfg(target_os = "macos")]
    macos::take_the_new_name();
    // After it too, and before anything is read: the other copy saves no more.
    #[cfg(windows)]
    if !store::bring_settings() {
        return;
    }

    let builder = tauri::Builder::default();

    #[cfg(target_os = "macos")]
    let builder = builder.plugin(tauri_nspanel::init());

    let mut prefs = prefs::load();
    // A new install starts with the cube (#193, 22/12), saved below with its
    // version; who never picked another moves to it once, saved below too,
    // whatever the version: the island reads the file again.
    let new_install = prefs.mascot.is_none()
        && ferlo_core::autostart::is_first_launch(
            prefs.last_version.as_deref(),
            prefs.launch_at_login,
        );
    if new_install {
        prefs.mascot = Some(ferlo_core::prefs::NEW_INSTALL_MASCOT.into());
    }
    let cube_owed = prefs.mascot_cube.is_none();
    ferlo_core::prefs::move_to_cube(&mut prefs);
    let island = prefs::IslandPrefs::from(&prefs);
    gaze::set_lively(&prefs);
    let (last_version, launch_at_login) = (prefs.last_version.clone(), prefs.launch_at_login);
    let opening = prefs.opening.unwrap_or(true);
    builder
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::with_rules(rules::load()))
        .manage(requests::RequestsState::load())
        .manage(explain::ExplainState::default())
        .manage(jira::JiraState::load())
        .manage(notes::NotesState::default())
        .manage(notes::BotState::load())
        .manage(music::MusicState::default())
        .manage(music::site::SiteState::default())
        .manage(cleanup::CleanupState::default())
        .manage(analysis::AnalysisState::load())
        .manage(terminal::TerminalState::default())
        .manage(transcripts::TranscriptsState::default())
        .manage(pull::PullState::default())
        .manage(updates::UpdateState::new(prefs.updates, prefs.test_builds))
        .manage(github::GithubState::new(prefs, people::load()))
        .manage(Mutex::new(IslandPlacement {
            position: island.position,
            screen: island.screen,
            width: ISLAND_WIDTH,
            height: ISLAND_START_HEIGHT,
            cutout: None,
            offset: island.offset.unwrap_or(CENTER),
            drag_from: None,
            page: None,
        }))
        .invoke_handler(tauri::generate_handler![
            updates::updates_status,
            updates::updates_set_enabled,
            updates::updates_set_testing,
            updates::updates_start,
            updates::updates_wait,
            updates::updates_install,
            updates::updates_failure,
            github::github_status,
            github::github_set_enabled,
            github::github_refresh,
            github::github_set_notice,
            github::github_set_account_shown,
            github::github_sign_in,
            github::github_install,
            github::github_cancel_task,
            github::open_url,
            photos::github_photos,
            people::github_tell,
            people::github_tell_new,
            people::github_find_people,
            people::github_robot_comments,
            snapshot,
            island::island_fit,
            island::island_pin,
            island::island_cutout,
            prefs::island_prefs,
            crash::crash_last,
            crash::crash_seen,
            autostart::autostart_status,
            autostart::autostart_set,
            prefs::island_set_mascot,
            prefs::island_set_size,
            prefs::island_set_side,
            island::island_screens,
            island::island_set_position,
            island::island_center,
            island::island_drag,
            island::island_set_screen,
            prefs::island_set_sound,
            prefs::island_set_join_notices,
            prefs::island_set_sound_family,
            prefs::island_set_sound_volume,
            prefs::island_set_sound_for,
            prefs::island_set_quiet_hours,
            prefs::island_set_lively,
            prefs::island_set_talks,
            prefs::island_set_news_seen,
            prefs::ai_set_talk_model,
            prefs::ai_set_bot_model,
            chats::chats_set_days,
            chats::chats_clear,
            attach::attach_add,
            attach::attach_pick,
            attach::attach_image,
            attach::attach_remove,
            prefs::ai_set_guide_model,
            prefs::island_set_small,
            prefs::look_set_color,
            prefs::look_dress,
            prefs::ai_set_jira_model,
            prefs::you_set,
            prefs::look_set_opening,
            prefs::island_set_mascot_size,
            extensions::agents_extensions,
            transcripts::conversations_all,
            transcripts::conversation_history,
            transcripts::conversation_link,
            project::project_look,
            project::project_tree,
            project::project_file,
            project::project_text,
            project::project_save,
            project::project_open,
            pull::pull_draft,
            pull::pull_words,
            pull::pull_people,
            pull::pull_start,
            pull::pull_again,
            pull::pull_fine,
            pull::pull_stop,
            pull::pull_open,
            pull::pull_jobs,
            transcripts::conversation_folder,
            transcripts::tidy::conversations_hide,
            transcripts::tidy::conversations_trash,
            day::day_load,
            day::day_save,
            tasks::tasks_view,
            tasks::tasks_change,
            tasks::tasks_show_file,
            prefs::tasks_set_lead,
            prefs::tasks_set_again,
            prefs::tasks_set_quiet,
            prefs::language_set,
            gaze::island_gaze_origin,
            gaze::island_pointer,
            windows::splash_done,
            windows::splash_waits,
            windows::splash_news,
            windows::news_open,
            windows::opening_shown,
            away::away_now,
            windows::open_settings,
            windows::island_show,
            suggestion::suggestion_about,
            suggestion::suggestion_send,
            suggestion::suggestion_browser,
            suggestion::suggestion_open,
            review::github_pull,
            review::github_comment,
            merge::github_merge,
            merge::github_standing,
            runs::github_live,
            runs::github_plan,
            runs::github_code,
            runs::github_code_lasts,
            runs::github_runs,
            runs::github_run,
            runs::github_job,
            runs::github_rerun,
            repos::github_repos,
            repos::github_repo_nows,
            repos::github_repo_pulls,
            repos::github_about,
            repos::github_files,
            repos::github_pin,
            review::github_review,
            review::github_reviewers,
            review::github_ask_review,
            review::github_unask_review,
            atlantis::github_atlantis,
            reply::github_reply,
            reply::github_reply_undo,
            quit,
            rules_list,
            rule_remove,
            rules_clear,
            respond,
            answer,
            hooks_status,
            link_state,
            link_try,
            hooks_preview,
            hooks_install,
            hooks_uninstall_preview,
            hooks_uninstall,
            requests::requests_view,
            requests::requests_writing,
            requests::requests_start,
            requests::requests_trust,
            requests::requests_stop,
            requests::requests_pick_folder,
            requests::requests_set_reviewer,
            requests::requests_reviewer_on,
            requests::requests_dismiss_review,
            requests::compose::requests_files,
            requests::compose::requests_review_now,
            transcripts::conversation_open_in,
            prefs::island_set_order,
            prefs::island_set_agents_folded,
            guides::guides_list,
            guides::guides_save,
            guides::guides_remove,
            explain::explain_plan,
            talk::talk_read,
            talk::talk_answer,
            talk::talk_chats,
            talk::talk_chat,
            talk::talk_chat_save,
            talk::talk_chat_delete,
            talk::talk_chat_star,
            cleanup::cleanup_view,
            cleanup::cleanup_look,
            cleanup::cleanup_clean,
            cleanup::cleanup_stop,
            cleanup::cleanup_quit,
            cleanup::cleanup_end_old,
            cleanup::cleanup_show,
            cleanup::cleanup_downloads,
            cleanup::watch::cleanup_warned,
            cleanup::watch::cleanup_warn,
            cleanup::watch::cleanup_warn_under,
            cleanup::folders::cleanup_folders,
            cleanup::folders::cleanup_folder_pick,
            cleanup::folders::cleanup_folder_drop,
            jira::jira_view,
            jira::jira_ask,
            jira::jira_answer,
            jira::jira_stop,
            jira::jira_clear,
            jira::jira_past,
            jira::jira_reopen,
            jira::jira_star,
            jira::jira_delete,
            jira::jira_undelete,
            jira::jira_open,
            jira::jira_doc_open,
            jira::jira_doc_change,
            jira::jira_doc_send,
            jira::jira_alerts,
            jira::jira_alert_done,
            jira::jira_fav,
            jira::jira_warm,
            protection::protection_notes,
            protection::protection_save,
            protection::protection_recommend,
            protection::protection_blocked,
            protection::protection_release,
            protection::protection_pick,
            music::music_view,
            music::music_look,
            music::music_do,
            music::music_covers,
            music::music_app,
            music::music_set,
            music::site::music_site,
            music::site::music_enter,
            music::site::music_leave,
            music::site::music_list,
            analysis::analysis_view,
            analysis::analysis_again,
            analysis::analysis_turn,
            terminal::terminal_open,
            terminal::terminal_write,
            terminal::terminal_drawn,
            terminal::terminal_resize,
            terminal::terminal_close,
            terminal::terminal_reset,
            island::island_keys,
            notes::notes_view,
            notes::notes_read,
            notes::notes_image,
            notes::notes_render,
            notes::notes_enter,
            notes::notes_save,
            notes::notes_check,
            notes::notes_search,
            notes::notes_quick,
            notes::notes_open,
            notes::health::notes_trash_empty,
            notes::health::notes_secret_changed,
            notes::bot::obsbot_view,
            notes::bot::obsbot_ask,
            notes::bot::obsbot_clear,
            notes::bot::obsbot_star,
            notes::bot::obsbot_undelete,
            notes::bot::obsbot_organize,
            notes::bot::obsbot_allow,
            notes::bot::obsbot_accept,
            notes::bot::obsbot_undo,
            notes::notes_pick_vault,
            notes::notes_forget_vault,
            notes::notes_set_obsidian,
            notes::notes_set_bot,
            notes::notes_hidden,
            notes::notes_hide_folder,
            notes::notes_show_folder
        ])
        .setup(move |app| {
            let handle = app.handle().clone();

            #[cfg(target_os = "macos")]
            if let Err(err) = macos::make_island_panel(&handle) {
                eprintln!("ferlo: panel setup failed, plain window fallback: {err}");
            }
            #[cfg(target_os = "macos")]
            macos::island_at_screen_rate(&handle);
            #[cfg(target_os = "macos")]
            if let Err(err) = macos::add_menu_bar_item(&handle, &island.language) {
                eprintln!("ferlo: menu-bar item failed: {err}");
            }

            displays::watch(&handle);
            place_island(&handle);
            // A window moved onto a screen of another scale is rescaled by the
            // system after the move: place it again with the new scale.
            if let Some(island) = handle.get_webview_window("island") {
                let replace = handle.clone();
                island.on_window_event(move |event| {
                    if matches!(event, tauri::WindowEvent::ScaleFactorChanged { .. }) {
                        place_island(&replace);
                    }
                });
            }

            // The conversations past their days leave the files too, not only memory.
            jira::emit(&handle);
            notes::bot::emit(&handle);
            // Their files too: once those are written, and twice a day.
            std::thread::spawn(|| loop {
                std::thread::sleep(std::time::Duration::from_secs(60));
                attach::tidy();
                std::thread::sleep(std::time::Duration::from_secs(12 * 60 * 60));
            });

            autostart::on_launch();
            let version = handle.package_info().version.to_string();
            // Never over a file that could not be read: it would lose every
            // setting, and every launch would look like a new install.
            let prefs_valid = prefs::load_valid().is_some();
            let mut first_launch = prefs_valid
                && ferlo_core::autostart::is_first_launch(last_version.as_deref(), launch_at_login);
            if (last_version.as_deref() != Some(version.as_str()) || cube_owed) && prefs_valid {
                let saved = version.clone();
                if let Err(err) = prefs::update(|p| {
                    p.last_version = Some(saved);
                    if new_install && p.mascot.is_none() {
                        p.mascot = Some(ferlo_core::prefs::NEW_INSTALL_MASCOT.into());
                    }
                    ferlo_core::prefs::move_to_cube(p);
                }) {
                    eprintln!("ferlo: {err}");
                    // Unsaved, every launch would be the first one.
                    first_launch = false;
                }
            }
            let screen = ferlo_core::autostart::opening_screen(
                autostart::started_at_login(),
                recovered_recently(),
                ferlo_core::autostart::was_updated(
                    last_version.as_deref(),
                    launch_at_login,
                    &version,
                ),
                opening,
            );
            use std::sync::atomic::Ordering::Release;
            FIRST_LAUNCH.store(first_launch, Release);
            OPENING.store(screen != OpeningScreen::Nothing, Release);
            let opened = match screen {
                // A new install sees only "Time to work!" (#264): to it, everything is new.
                OpeningScreen::Welcome => open_splash(&handle, first_launch.then_some("new")),
                OpeningScreen::Updated => open_splash(
                    &handle,
                    Some(&ferlo_core::autostart::updated_query(
                        last_version.as_deref(),
                    )),
                ),
                OpeningScreen::Nothing => Ok(()),
            };
            if let Err(err) = opened {
                eprintln!("ferlo: opening screen failed: {err}");
                reveal_island(&handle);
            }
            // A GPU process that hangs while the system is busy (just after an
            // update or a login) leaves the island empty for good (#115).
            #[cfg(target_os = "macos")]
            check_island(handle.clone(), std::time::Duration::from_secs(30));

            // Keep the relay at a stable path so installed hooks survive updates.
            if let Err(err) = hooks::ensure_hook_binary() {
                eprintln!("ferlo: relay not installed to its stable path: {err}");
            }

            // The hook endpoint, served again when it stops (decision 51).
            tauri::async_runtime::spawn(server::keep_serving(handle.clone()));

            // The CLIs found off the main thread, so the box opens at once.
            requests::warm(&handle);
            // Dev aid: a request asked at launch, for checks without a click.
            #[cfg(debug_assertions)]
            requests::dev_ask(&handle);

            tauri::async_runtime::spawn(github::poller(handle.clone()));
            tauri::async_runtime::spawn(updates::checker(handle.clone()));
            gaze::spawn(handle.clone());
            away::spawn(handle.clone());
            cleanup::watch::spawn(handle.clone());
            music::spawn(&handle);

            // The janitor (sleeps whenever the board is empty).
            tauri::async_runtime::spawn(server::janitor(handle));

            Ok(())
        })
        .build(context)
        .expect("error while building Ferlo")
        .run(|app, event| {
            // Requests asked from the island, and the terminal, end with
            // Ferlo (ADR 0006).
            if let tauri::RunEvent::Exit = event {
                requests::stop_all(app);
                terminal::stop_all(app);
            }
            // Opening Ferlo while it runs: the island on its Settings.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = event {
                call_settings(app, None);
            }
        });
}
