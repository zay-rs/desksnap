//! Lädt Profile aus Oberfläche, Tray und Tastenkürzel über denselben Weg. Die
//! Oberfläche erfährt über Ereignisse davon, egal wer den Vorgang ausgelöst hat.

use std::sync::{Mutex, TryLockError};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use windows::Win32::Foundation::HWND;

use crate::{
    models::{Profile, RestoreOutcome},
    storage::Storage,
    tray,
    win32::{restore, ThreadScope},
};

/// Verhindert, dass zwei Vorgänge gleichzeitig Fenster verschieben.
#[derive(Default)]
pub struct RestoreLock(Mutex<()>);

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct RestoreFinished<'a> {
    profile_id: &'a str,
    outcomes: Vec<RestoreOutcome>,
    error: Option<String>,
}

pub fn load_in_background(app: &AppHandle, profile_id: String) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        // Ein zweiter Auslöser während des Ladens wird bewusst ignoriert.
        let _ = load(&app, &profile_id);
    });
}

/// Blockiert bis zum Ende. Meldet nur dann selbst einen Fehler, wenn schon ein Profil
/// geladen wird; alles andere steht im Ereignis `restore-finished`.
pub fn load(app: &AppHandle, profile_id: &str) -> Result<(), String> {
    let lock = app.state::<RestoreLock>();
    let _guard = match lock.0.try_lock() {
        Ok(guard) => guard,
        Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
        Err(TryLockError::WouldBlock) => return Err("Es wird bereits ein Profil geladen".into()),
    };
    let _ = app.emit("restore-started", profile_id);
    let focused = focused_window(app);

    let (outcomes, error) = match app.state::<Storage>().get(profile_id) {
        Ok(profile) => {
            let outcomes = {
                let _scope = ThreadScope::enter();
                restore::restore(&profile.windows, profile.minimize_others)
            };
            tray::set_tooltip(app, &summary(&profile, &outcomes));
            (outcomes, None)
        }
        Err(error) => (Vec::new(), Some(error)),
    };
    // Aus der Oberfläche geladen: DeskSnap bleibt vorne, damit die Hinweise zu sehen sind.
    if let Some(hwnd) = focused.and_then(|window| window.hwnd().ok()) {
        let _ = restore::raise(HWND(hwnd.0));
    }
    let _ = app.emit(
        "restore-finished",
        RestoreFinished {
            profile_id,
            outcomes,
            error,
        },
    );
    Ok(())
}

fn focused_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("main")
        .filter(|window| window.is_focused().unwrap_or(false))
}

/// Bei geschlossenem Fenster ist der Tooltip am Tray-Icon die einzige Rückmeldung.
fn summary(profile: &Profile, outcomes: &[RestoreOutcome]) -> String {
    let problems = outcomes.iter().filter(|o| o.message.is_some()).count();
    let state = match problems {
        0 => "geladen".into(),
        1 => "geladen, 1 Hinweis".into(),
        n => format!("geladen, {n} Hinweise"),
    };
    format!("DeskSnap: „{}“ {state}", profile.name)
}
