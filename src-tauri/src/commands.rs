use std::time::{SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, State};
use tauri_plugin_autostart::ManagerExt;

use crate::{
    loading,
    models::Profile,
    shortcuts,
    storage::{not_found, Storage},
    tray,
    win32::{capture, monitors, ThreadScope},
};

const MAX_NAME_LENGTH: usize = 80;

#[tauri::command(async)]
pub fn list_profiles(storage: State<Storage>) -> Result<Vec<Profile>, String> {
    storage.list()
}

#[tauri::command(async)]
pub fn save_profile(
    app: AppHandle,
    storage: State<Storage>,
    name: String,
) -> Result<Profile, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Bitte einen Profilnamen eingeben".into());
    }
    if name.chars().count() > MAX_NAME_LENGTH {
        return Err(format!(
            "Der Name darf höchstens {MAX_NAME_LENGTH} Zeichen lang sein"
        ));
    }

    let (monitors, windows) = {
        let _scope = ThreadScope::enter();
        (monitors::list(), capture::user_windows())
    };
    if windows.is_empty() {
        return Err("Es sind keine Fenster geöffnet, die gespeichert werden können".into());
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let profile = Profile {
        id: format!("{:x}", now.as_nanos()),
        name: name.to_owned(),
        created_at: now.as_millis() as u64,
        shortcut: None,
        minimize_others: false,
        monitors,
        windows: windows.into_iter().map(|window| window.entry).collect(),
    };
    let saved = storage.update(|profiles| {
        if profiles
            .iter()
            .any(|p| p.name.to_lowercase() == name.to_lowercase())
        {
            return Err(format!("Es gibt bereits ein Profil namens „{name}“"));
        }
        profiles.push(profile.clone());
        Ok(profile)
    })?;
    tray::refresh(&app);
    Ok(saved)
}

#[tauri::command(async)]
pub fn delete_profile(
    app: AppHandle,
    storage: State<Storage>,
    profile_id: String,
) -> Result<(), String> {
    storage.update(|profiles| {
        let index = profiles
            .iter()
            .position(|p| p.id == profile_id)
            .ok_or_else(not_found)?;
        profiles.remove(index);
        Ok(())
    })?;
    shortcuts::sync(&app);
    tray::refresh(&app);
    Ok(())
}

/// Entfernt ein Fenster aus dem Profil und gibt das geänderte Profil zurück.
#[tauri::command(async)]
pub fn remove_window(
    storage: State<Storage>,
    profile_id: String,
    window_id: u32,
) -> Result<Profile, String> {
    storage.update(|profiles| {
        let profile = profiles
            .iter_mut()
            .find(|p| p.id == profile_id)
            .ok_or_else(not_found)?;
        profile.windows.retain(|window| window.id != window_id);
        Ok(profile.clone())
    })
}

#[tauri::command(async)]
pub fn set_minimize_others(
    storage: State<Storage>,
    profile_id: String,
    value: bool,
) -> Result<Profile, String> {
    storage.update(|profiles| {
        let profile = profiles
            .iter_mut()
            .find(|p| p.id == profile_id)
            .ok_or_else(not_found)?;
        profile.minimize_others = value;
        Ok(profile.clone())
    })
}

/// Das Ergebnis kommt über das Ereignis `restore-finished`.
#[tauri::command]
pub async fn restore_profile(app: AppHandle, profile_id: String) -> Result<(), String> {
    // Wartet bis zu mehrere Sekunden auf Apps, daher ein Thread für blockierende Arbeit.
    tauri::async_runtime::spawn_blocking(move || loading::load(&app, &profile_id))
        .await
        .map_err(|e| format!("Wiederherstellen abgebrochen: {e}"))?
}

/// `shortcut: None` entfernt das Kürzel.
#[tauri::command(async)]
pub fn set_shortcut(
    app: AppHandle,
    profile_id: String,
    shortcut: Option<String>,
) -> Result<Profile, String> {
    let profile = shortcuts::assign(&app, &profile_id, shortcut)?;
    tray::refresh(&app);
    Ok(profile)
}

#[tauri::command(async)]
pub fn pause_shortcuts(app: AppHandle, paused: bool) {
    shortcuts::set_paused(&app, paused);
}

#[tauri::command(async)]
pub fn shortcut_conflicts(app: AppHandle) -> Result<Vec<String>, String> {
    shortcuts::conflicts(&app)
}

#[tauri::command(async)]
pub fn get_autostart(app: AppHandle) -> Result<bool, String> {
    app.autolaunch()
        .is_enabled()
        .map_err(|e| format!("Autostart nicht lesbar: {e}"))
}

#[tauri::command(async)]
pub fn set_autostart(app: AppHandle, enabled: bool) -> Result<(), String> {
    // Eine Entwicklungs-Exe bliebe ohne laufenden Vite-Server leer.
    if enabled && tauri::is_dev() {
        return Err("Autostart gibt es nur in der gebauten App, nicht mit „tauri dev“".into());
    }
    let autostart = app.autolaunch();
    if enabled {
        autostart.enable()
    } else {
        autostart.disable()
    }
    .map_err(|e| format!("Autostart konnte nicht geändert werden: {e}"))
}
