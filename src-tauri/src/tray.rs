use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

use crate::{loading, models::Profile, storage::Storage};

const TRAY_ID: &str = "main";
const OPEN: &str = "open";
const QUIT: &str = "quit";
/// Präfix vor der Profil-ID.
const PROFILE: &str = "profile:";

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let icon = app
        .default_window_icon()
        .cloned()
        .expect("App-Icon fehlt in tauri.conf.json");
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip("DeskSnap")
        .menu(&build_menu(app)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            OPEN => show_window(app),
            QUIT => app.exit(0),
            id => {
                if let Some(profile_id) = id.strip_prefix(PROFILE) {
                    loading::load_in_background(app, profile_id.to_owned());
                }
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } = event
            {
                show_window(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// Nach jeder Änderung an den Profilen aufrufen.
pub fn refresh(app: &AppHandle) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    if let Err(e) = build_menu(app).and_then(|menu| tray.set_menu(Some(menu))) {
        eprintln!("Tray-Menü konnte nicht aktualisiert werden: {e}");
    }
}

pub fn set_tooltip(app: &AppHandle, text: &str) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(text));
    }
}

pub fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::new(app)?;
    menu.append(&MenuItem::with_id(
        app,
        OPEN,
        "DeskSnap öffnen",
        true,
        None::<&str>,
    )?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    let profiles = app.state::<Storage>().list().unwrap_or_default();
    if profiles.is_empty() {
        menu.append(&MenuItem::new(
            app,
            "Keine Profile gespeichert",
            false,
            None::<&str>,
        )?)?;
    }
    for profile in &profiles {
        menu.append(&profile_item(app, profile)?)?;
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(
        app,
        QUIT,
        "Beenden",
        true,
        None::<&str>,
    )?)?;
    Ok(menu)
}

fn profile_item(app: &AppHandle, profile: &Profile) -> tauri::Result<MenuItem<tauri::Wry>> {
    // „&“ würde sonst den folgenden Buchstaben unterstreichen.
    let name = profile.name.replace('&', "&&");
    let id = format!("{PROFILE}{}", profile.id);
    MenuItem::with_id(app, id, name, true, profile.shortcut.as_deref())
}
