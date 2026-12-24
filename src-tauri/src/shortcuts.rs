use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use tauri::{plugin::TauriPlugin, AppHandle, Emitter, Manager, Wry};
use tauri_plugin_global_shortcut::{
    Builder, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState,
};

use crate::{
    loading, log,
    models::Profile,
    storage::{not_found, Storage},
};

/// Der Handler auf dem Haupt-Thread darf diese Sperre nie nehmen: Beim An- und Abmelden
/// wartet ihr Besitzer auf genau diesen Thread.
#[derive(Default)]
pub struct Shortcuts(Mutex<Registry>);

#[derive(Default)]
struct Registry {
    /// Bei Windows angemeldet.
    active: Vec<Shortcut>,
    /// Die Oberfläche nimmt gerade ein Kürzel auf. Angemeldete Kürzel kämen dort sonst
    /// nicht als Tastendruck an, sondern würden ihr Profil laden.
    paused: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ShortcutPressed<'a> {
    profile_id: &'a str,
}

pub fn plugin() -> TauriPlugin<Wry> {
    Builder::new()
        .with_handler(|app, shortcut, event| {
            if event.state != ShortcutState::Pressed {
                return;
            }
            let profiles = app.state::<Storage>().list().unwrap_or_default();
            let Some(profile) = find_owner(&profiles, shortcut) else {
                log::write(
                    app,
                    &format!("{shortcut} gedrückt, aber kein Profil gefunden"),
                );
                return;
            };
            let text = profile.shortcut.as_deref().unwrap_or_default();
            log::write(app, &format!("{text} gedrückt für „{}“", profile.name));
            let _ = app.emit(
                "shortcut-pressed",
                ShortcutPressed {
                    profile_id: &profile.id,
                },
            );
            loading::load_in_background(app, profile.id.clone());
        })
        .build()
}

fn registry(app: &AppHandle) -> MutexGuard<'_, Registry> {
    app.state::<Shortcuts>()
        .inner()
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// Gleicht die angemeldeten Kürzel mit den gespeicherten Profilen ab.
pub fn sync(app: &AppHandle) {
    sync_locked(app, &mut registry(app));
}

fn sync_locked(app: &AppHandle, registry: &mut Registry) {
    let profiles = app.state::<Storage>().list().unwrap_or_default();
    let wanted: Vec<(Shortcut, &str)> = if registry.paused {
        Vec::new()
    } else {
        profiles
            .iter()
            .filter_map(|p| Some((shortcut_of(p)?, p.shortcut.as_deref()?)))
            .collect()
    };

    // Einzeln statt mit `unregister_all`: Das hält im Plugin eine Sperre, auf die der
    // Haupt-Thread wartet, wenn im selben Moment ein Kürzel gedrückt wird.
    registry.active.retain(|shortcut| {
        let keep = wanted.iter().any(|(w, _)| w == shortcut);
        if !keep {
            let _ = app.global_shortcut().unregister(*shortcut);
        }
        keep
    });
    for (shortcut, text) in wanted {
        if !registry.active.contains(&shortcut) {
            let _ = register(app, registry, shortcut, text);
        }
    }
}

fn register(
    app: &AppHandle,
    registry: &mut Registry,
    shortcut: Shortcut,
    text: &str,
) -> Result<(), String> {
    match app.global_shortcut().register(shortcut) {
        Ok(()) => {
            log::write(app, &format!("{text} registriert"));
            registry.active.push(shortcut);
            Ok(())
        }
        Err(e) => {
            log::write(app, &format!("{text} nicht registriert: {e}"));
            Err(format!(
                "{text} wird schon von Windows oder einer anderen App benutzt"
            ))
        }
    }
}

pub fn set_paused(app: &AppHandle, paused: bool) {
    let mut registry = registry(app);
    registry.paused = paused;
    sync_locked(app, &mut registry);
}

/// IDs der Profile, deren Kürzel gerade eine andere App belegt.
pub fn conflicts(app: &AppHandle) -> Result<Vec<String>, String> {
    let profiles = app.state::<Storage>().list()?;
    let active = registry(app).active.clone();
    Ok(profiles
        .into_iter()
        .filter(|profile| {
            profile.shortcut.is_some() && !shortcut_of(profile).is_some_and(|s| active.contains(&s))
        })
        .map(|profile| profile.id)
        .collect())
}

/// Weist ein Kürzel zu oder entfernt es. Gespeichert wird nur, was Windows auch annimmt.
pub fn assign(app: &AppHandle, profile_id: &str, text: Option<String>) -> Result<Profile, String> {
    let mut registry = registry(app);
    let result = try_assign(app, &mut registry, profile_id, text);
    sync_locked(app, &mut registry);
    result
}

fn try_assign(
    app: &AppHandle,
    registry: &mut Registry,
    profile_id: &str,
    text: Option<String>,
) -> Result<Profile, String> {
    let storage = app.state::<Storage>();
    if let Some(text) = &text {
        let shortcut = parse(text)?;
        let profiles = storage.list()?;
        if let Some(owner) = find_owner(&profiles, &shortcut).filter(|p| p.id != profile_id) {
            return Err(format!("{text} gehört schon zum Profil „{}“", owner.name));
        }
        if !registry.active.contains(&shortcut) {
            register(app, registry, shortcut, text)?;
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
