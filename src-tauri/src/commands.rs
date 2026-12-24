use std::{
    sync::{Mutex, TryLockError},
    time::{SystemTime, UNIX_EPOCH},
};

use tauri::{AppHandle, Manager, State};

use crate::{
    models::{Profile, RestoreOutcome},
    storage::Storage,
    win32::{capture, monitors, restore, ThreadScope},
};

const MAX_NAME_LENGTH: usize = 80;

/// Verhindert, dass zwei Restores gleichzeitig Fenster verschieben.
#[derive(Default)]
pub struct RestoreLock(Mutex<()>);

#[tauri::command(async)]
pub fn list_profiles(storage: State<Storage>) -> Result<Vec<Profile>, String> {
    storage.list()
}

#[tauri::command(async)]
pub fn save_profile(storage: State<Storage>, name: String) -> Result<Profile, String> {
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
        monitors,
        windows: windows.into_iter().map(|window| window.entry).collect(),
    };
    storage.update(|profiles| {
        if profiles
            .iter()
            .any(|p| p.name.to_lowercase() == name.to_lowercase())
        {
            return Err(format!("Es gibt bereits ein Profil namens „{name}“"));
        }
        profiles.push(profile.clone());
        Ok(profile)
    })
}

#[tauri::command(async)]
pub fn delete_profile(storage: State<Storage>, profile_id: String) -> Result<(), String> {
    storage.update(|profiles| {
        let index = profiles
            .iter()
            .position(|p| p.id == profile_id)
            .ok_or_else(not_found)?;
        profiles.remove(index);
        Ok(())
    })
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

#[tauri::command]
pub async fn restore_profile(
    app: AppHandle,
    profile_id: String,
    minimize_others: bool,
) -> Result<Vec<RestoreOutcome>, String> {
    // Wartet bis zu mehrere Sekunden auf Apps, daher ein Thread für blockierende Arbeit.
    tauri::async_runtime::spawn_blocking(move || {
        let lock = app.state::<RestoreLock>();
        let _guard = match lock.0.try_lock() {
            Ok(guard) => guard,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => {
                return Err("Es wird bereits ein Profil geladen".into())
            }
        };
        let profiles = app.state::<Storage>().list()?;
        let profile = profiles
            .into_iter()
            .find(|p| p.id == profile_id)
            .ok_or_else(not_found)?;
        let _scope = ThreadScope::enter();
        Ok(restore::restore(&profile.windows, minimize_others))
    })
    .await
    .map_err(|e| format!("Wiederherstellen abgebrochen: {e}"))?
}

fn not_found() -> String {
    "Das Profil existiert nicht mehr".into()
}
