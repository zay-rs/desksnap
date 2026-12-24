use serde::{Deserialize, Serialize};

/// Rechteck in physischen Pixeln des virtuellen Desktops (kann negativ liegen).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub is_primary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowEntry {
    /// Eindeutig innerhalb eines Profils.
    pub id: u32,
    pub title: String,
    pub exe_path: String,
    pub process_name: String,
    /// App-ID (AUMID) von Store-Apps: Deren Exe-Pfad ändert sich mit jedem
    /// Update und ist oft nicht direkt startbar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_id: Option<String>,
    /// Sichtbare Position; bei minimierten Fenstern die Position nach dem Wiederherstellen.
    pub rect: Rect,
    /// Sichtbarer Bereich ohne die unsichtbaren Ränder von Windows 11, nur zur Anzeige.
    /// Fehlt bei minimierten Fenstern und in Profilen aus älteren Versionen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible_rect: Option<Rect>,
    /// Position im nicht maximierten Zustand.
    pub restore_rect: Rect,
    /// Zusammen mit `is_minimized`: Das Fenster kehrt maximiert zurück.
    pub is_maximized: bool,
    pub is_minimized: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub name: String,
    /// Unix-Zeit in Millisekunden.
    pub created_at: u64,
    /// Globales Tastenkürzel, z. B. `Ctrl+Alt+1`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<String>,
    /// Beim Laden alle Fenster minimieren, die nicht zum Profil gehören.
    #[serde(default)]
    pub minimize_others: bool,
    pub monitors: Vec<MonitorInfo>,
    /// Von vorne nach hinten (Z-Reihenfolge).
    pub windows: Vec<WindowEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RestoreStatus {
    /// Bereits offenes Fenster positioniert.
    Moved,
    /// App gestartet und Fenster positioniert.
    Launched,
    /// Es ist kein passendes Fenster vorhanden oder erschienen.
    Missing,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreOutcome {
    pub window_id: u32,
    pub title: String,
    pub process_name: String,
    pub status: RestoreStatus,
    pub message: Option<String>,
}
