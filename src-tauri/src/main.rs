//! Mergewatch. The engine polls GitHub and sends notifications from this process, so
//! it keeps running in the tray after the window closes, without a web view.

// Release builds have no console window on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod diff;
mod engine;
mod feed;
mod flaky;
mod github;
mod merged;
mod model;
mod notify;
mod quiet;
mod settings;
mod shortcut;
mod status;
mod store;
mod time;
mod tray;
mod usage;
mod window;

use engine::Engine;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{Manager, RunEvent};

fn main() {
    let builder = tauri::Builder::default()
        // A second launch shows the running app's window instead of starting another copy.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| window::show_window(app)))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--hidden"])))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        // The quick switcher's shortcut works from any app.
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        if let Some(engine) = app.try_state::<Arc<Engine>>() {
                            engine.open_switcher();
                        }
                    }
                })
                .build(),
        );
    #[cfg(not(windows))]
    let builder = builder.plugin(tauri_plugin_notification::init());

    let app = builder
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::save_settings,
            commands::test_connection,
            commands::poll_now,
            commands::open_pr,
            commands::mark_read,
            commands::snooze,
            commands::clear_activity,
            commands::re_request_review,
            commands::set_draft,
            commands::save_layout,
            commands::github_graphql,
            commands::github_rest,
            commands::analytics_cache_load,
            commands::analytics_cache_save,
            commands::export_csv,
            commands::install_rainmeter_skin,
            commands::rainmeter_status,
            commands::open_rainmeter_site,
            commands::mute_repo,
            commands::save_views,
            commands::check_details,
            commands::standup,
            commands::update_branch,
            commands::retarget,
            commands::resolve_thread,
            commands::rerun_failed,
            commands::hide_window,
        ])
        .setup(|app| {
            notify::register_app_id();
            // MW_USER_DATA uses a separate data folder, for testing.
            let dir = match std::env::var("MW_USER_DATA") {
                Ok(d) if !d.is_empty() => PathBuf::from(d),
                _ => app.path().app_data_dir()?,
            };
            let engine = Engine::new(app.handle().clone(), dir);
            app.manage(engine.clone());
            let s = engine.lock().settings.clone();
            if let Err(e) = shortcut::apply(app.handle(), &s) {
                eprintln!("Quick switcher shortcut: {e}");
            }
            // Keeps the Rainmeter skin pointed at this copy of the app, for example after it
            // moves. Skipped for a test data folder, which must not repoint the real skin.
            let test_data = std::env::var_os("MW_USER_DATA").is_some_and(|d| !d.is_empty());
            if s.features.rainmeter && !test_data {
                if let (Some(skins), Ok(exe)) = (feed::skins_dir(app.path().document_dir().ok()), std::env::current_exe()) {
                    if let Err(e) = feed::sync_include(&skins, &feed::status_path(&engine.dir), &exe) {
                        eprintln!("Could not update the Rainmeter skin's settings: {e}");
                    }
                }
            }
            tray::create(app.handle())?;
            // Started at sign-in with --hidden: stay in the tray without creating a window.
            if !std::env::args().any(|a| a == "--hidden") {
                window::show_window(app.handle());
            }
            let test_notification = std::env::var("MW_TEST_NOTIFICATION").is_ok_and(|v| v == "1");
            tauri::async_runtime::spawn(async move {
                let poller = engine.clone();
                tauri::async_runtime::spawn(poller.run());
                if test_notification {
                    tokio::time::sleep(std::time::Duration::from_secs(8)).await;
                    engine.send_test_notification();
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Mergewatch could not start");

    app.run(|app, event| {
        // Closing the last window keeps the app in the tray, unless that setting is off.
        if let RunEvent::ExitRequested { api, code: None, .. } = event {
            let keep = app.try_state::<Arc<Engine>>().is_some_and(|e| e.lock().settings.close_to_tray);
            if keep {
                api.prevent_exit();
            }
        }
    });
}
