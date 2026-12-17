//! Colaí: menu bar app. Converts markdown on ⌘V for the apps you choose.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_os = "macos"))]
compile_error!("Colaí is macOS-only for now (see docs/PLAN.md).");

mod commands;
mod dto;
mod i18n;
mod logging;
mod shell;
mod tray;
mod updater;

use tauri::RunEvent;

fn main() {
    let _log_guard = logging::init();
    let app = tauri::Builder::default()
        // First, so a second launch exits before doing anything else.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || shell::open_settings(&handle, None));
        }))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            // Tells a start at login (stay in the menu bar) from one by the user.
            Some(vec![shell::AUTOSTART_ARG]),
        ))
        .setup(|app| shell::setup(app))
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::save_config,
            commands::default_config,
            commands::running_apps,
            commands::focused_app,
            commands::preview,
            commands::timeline,
            commands::pause,
            commands::resume,
            commands::undo_last,
            commands::accessibility,
            commands::request_accessibility,
            commands::open_accessibility_settings,
            commands::open_config_folder,
            commands::finish_onboarding,
            commands::open_logs_folder,
            commands::update_state,
            commands::check_update,
            commands::install_update,
            commands::open_release_page,
        ])
        .build(tauri::generate_context!())
        .expect("failed to start Colaí");

    app.run(|app, event| match event {
        // Closing the settings window must not quit a menu bar app; only "Quit" does
        // (it exits with an explicit code).
        RunEvent::ExitRequested {
            code: None, api, ..
        } => api.prevent_exit(),
        // Opened again from Finder, Spotlight or the Dock while running.
        RunEvent::Reopen { .. } => shell::open_settings(app, None),
        _ => {}
    });
}
