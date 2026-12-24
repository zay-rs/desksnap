//! Kurzes Protokoll in `%APPDATA%/DeskSnap/desksnap.log`: Kürzel und geladene Profile.

use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
};

use tauri::{AppHandle, Manager};
use windows::Win32::System::SystemInformation::GetLocalTime;

const MAX_SIZE: u64 = 64 * 1024;

pub struct Log(PathBuf);

impl Log {
    /// Beginnt eine neue Datei, sobald die alte zu groß ist.
    pub fn open(path: PathBuf) -> Self {
        if fs::metadata(&path).is_ok_and(|meta| meta.len() > MAX_SIZE) {
            let _ = fs::remove_file(&path);
        }
        Self(path)
    }
}

/// Ein Fehler beim Schreiben darf die App nicht stören und wird ignoriert.
pub fn write(app: &AppHandle, message: &str) {
    let path = &app.state::<Log>().0;
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let t = unsafe { GetLocalTime() };
    let line = format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} {message}\n",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    );
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(line.as_bytes());
    }
}
