#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod loading;
mod log;
mod models;
mod shortcuts;
mod storage;
mod tray;
mod win32;

use tauri::{Manager, WindowEvent};

/// Startet unsichtbar im Tray. Wird vom Autostart übergeben.
const MINIMIZED_ARG: &str = "--minimized";

fn main() {
    tauri::Builder::default()
        // Muss als erstes Plugin registriert sein. Ein zweiter Start holt das Fenster hervor.
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if !args.iter().any(|arg| arg == MINIMIZED_ARG) {
                tray::show_window(app);
            }
        }))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .arg(MINIMIZED_ARG)
                .build(),
        )
        .plugin(shortcuts::plugin())
        .setup(|app| {
            let storage = storage::Storage::in_app_data()?;
            app.manage(log::Log::open(
                storage.path().with_file_name("desksnap.log"),
            ));
            app.manage(storage);
            app.manage(loading::RestoreLock::default());
            app.manage(shortcuts::Shortcuts::default());
            tray::create(app.handle())?;
            shortcuts::sync(app.handle());
            if !std::env::args().any(|arg| arg == MINIMIZED_ARG) {
                tray::show_window(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Schließen versteckt nur. Beendet wird über das Tray-Menü.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_profiles,
            commands::save_profile,
            commands::delete_profile,
            commands::remove_window,
            commands::set_minimize_others,
            commands::restore_profile,
            commands::set_shortcut,
            commands::pause_shortcuts,
            commands::shortcut_conflicts,
            commands::get_autostart,
            commands::set_autostart,
        ])
        .run(tauri::generate_context!())
        .expect("DeskSnap konnte nicht gestartet werden");
}
