use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{plugin::TauriPlugin, AppHandle, Manager, Wry};
use tauri_plugin_global_shortcut::{
    Builder, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState,
};

use crate::{
    loading,
    models::Profile,
    storage::{not_found, Storage},
};

/// Gesetzt, während die Oberfläche ein Kürzel aufnimmt. Registrierte Kürzel kämen
/// dort sonst nicht als Tastendruck an, sondern würden ihr Profil laden.
#[derive(Default)]
pub struct ShortcutsPaused(AtomicBool);

pub fn plugin() -> TauriPlugin<Wry> {
    Builder::new()
        .with_handler(|app, shortcut, event| {
            if event.state != ShortcutState::Pressed {
                return;
            }
            let profiles = app.state::<Storage>().list().unwrap_or_default();
            if let Some(profile) = find_owner(&profiles, shortcut) {
                loading::load_in_background(app, profile.id.clone());
            }
        })
        .build()
}

/// Gleicht die registrierten Kürzel mit den gespeicherten Profilen ab.
pub fn sync(app: &AppHandle) {
    let shortcuts = app.global_shortcut();
    let _ = shortcuts.unregister_all();
    if app.state::<ShortcutsPaused>().0.load(Ordering::SeqCst) {
        return;
    }
    for profile in app.state::<Storage>().list().unwrap_or_default() {
        if let Some(shortcut) = shortcut_of(&profile) {
            // Belegte Kürzel meldet `conflicts`.
            let _ = shortcuts.register(shortcut);
        }
    }
}

pub fn set_paused(app: &AppHandle, paused: bool) {
    app.state::<ShortcutsPaused>()
        .0
        .store(paused, Ordering::SeqCst);
    sync(app);
}

/// IDs der Profile, deren Kürzel gerade eine andere App belegt.
pub fn conflicts(app: &AppHandle) -> Result<Vec<String>, String> {
    let profiles = app.state::<Storage>().list()?;
    Ok(profiles
        .into_iter()
        .filter(|profile| {
            profile.shortcut.is_some()
                && !shortcut_of(profile).is_some_and(|s| app.global_shortcut().is_registered(s))
        })
        .map(|profile| profile.id)
        .collect())
}

/// Weist ein Kürzel zu oder entfernt es. Gespeichert wird nur, was Windows auch annimmt.
pub fn assign(app: &AppHandle, profile_id: &str, text: Option<String>) -> Result<Profile, String> {
    let result = try_assign(app, profile_id, text);
    sync(app);
    result
}

fn try_assign(app: &AppHandle, profile_id: &str, text: Option<String>) -> Result<Profile, String> {
    let storage = app.state::<Storage>();
    if let Some(text) = &text {
        let shortcut = parse(text)?;
        let profiles = storage.list()?;
        if let Some(owner) = find_owner(&profiles, &shortcut).filter(|p| p.id != profile_id) {
            return Err(format!("{text} gehört schon zum Profil „{}“", owner.name));
        }
        let shortcuts = app.global_shortcut();
        if !shortcuts.is_registered(shortcut) && shortcuts.register(shortcut).is_err() {
            return Err(format!(
                "{text} wird schon von Windows oder einer anderen App benutzt"
            ));
        }
    }
    storage.update(|profiles| {
        let profile = profiles
            .iter_mut()
            .find(|p| p.id == profile_id)
            .ok_or_else(not_found)?;
        profile.shortcut = text;
        Ok(profile.clone())
    })
}

/// Zwei Zusatztasten sind Pflicht, damit kein übliches Kürzel wie Strg+C systemweit verschwindet.
fn parse(text: &str) -> Result<Shortcut, String> {
    let shortcut: Shortcut = text
        .parse()
        .map_err(|_| format!("{text} ist kein gültiges Tastenkürzel"))?;
    let modifiers = [Modifiers::CONTROL, Modifiers::ALT, Modifiers::SHIFT]
        .into_iter()
        .filter(|m| shortcut.mods.contains(*m))
        .count();
    if modifiers < 2 {
        return Err("Bitte mindestens zwei der Tasten Ctrl, Alt und Shift verwenden".into());
    }
    Ok(shortcut)
}

fn shortcut_of(profile: &Profile) -> Option<Shortcut> {
    parse(profile.shortcut.as_deref()?).ok()
}

fn find_owner<'a>(profiles: &'a [Profile], shortcut: &Shortcut) -> Option<&'a Profile> {
    profiles
        .iter()
        .find(|profile| shortcut_of(profile).as_ref() == Some(shortcut))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_combinations_with_two_modifiers() {
        for text in [
            "Ctrl+Alt+1",
            "Ctrl+Shift+F12",
            "Alt+Shift+Q",
            "Ctrl+Alt+Shift+Numpad1",
        ] {
            assert!(parse(text).is_ok(), "{text}");
        }
        for text in ["Ctrl+C", "Alt+F4", "F5", "Ctrl+Alt", "Ctrl+Alt+Quatsch", ""] {
            assert!(parse(text).is_err(), "{text}");
        }
    }
}
