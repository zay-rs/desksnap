#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod models;
mod storage;
mod win32;

use tauri::Manager;

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            app.manage(storage::Storage::in_app_data()?);
            app.manage(commands::RestoreLock::default());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_profiles,
            commands::save_profile,
            commands::delete_profile,
            commands::remove_window,
            commands::restore_profile,
        ])
        .run(tauri::generate_context!())
        .expect("DeskSnap konnte nicht gestartet werden");
}
