use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use serde::{Deserialize, Serialize};

use crate::models::Profile;

const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct ProfileFile {
    version: u32,
    profiles: Vec<Profile>,
}

/// Profile in einer JSON-Datei. Das Mutex serialisiert Lese-/Schreibzyklen.
pub struct Storage {
    path: PathBuf,
    lock: Mutex<()>,
}

impl Storage {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            lock: Mutex::new(()),
        }
    }

    /// `%APPDATA%/DeskSnap/profiles.json`
    pub fn in_app_data() -> Result<Self, String> {
        let base = std::env::var_os("APPDATA").ok_or("%APPDATA% ist nicht gesetzt")?;
        Ok(Self::new(
            PathBuf::from(base).join("DeskSnap").join("profiles.json"),
        ))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn list(&self) -> Result<Vec<Profile>, String> {
        let _guard = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        self.read()
    }

    pub fn get(&self, id: &str) -> Result<Profile, String> {
        self.list()?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(not_found)
    }

    /// Lädt, ändert und speichert. Bei einem Fehler bleibt die Datei unverändert.
    pub fn update<T>(
        &self,
        change: impl FnOnce(&mut Vec<Profile>) -> Result<T, String>,
    ) -> Result<T, String> {
        let _guard = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        let mut profiles = self.read()?;
        let result = change(&mut profiles)?;
        self.write(profiles)?;
        Ok(result)
    }

    fn read(&self) -> Result<Vec<Profile>, String> {
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(format!("Profile konnten nicht gelesen werden: {e}")),
        };
        // Eine defekte Datei ist ein Fehler, damit sie nie still überschrieben wird.
        let file: ProfileFile = serde_json::from_slice(&bytes)
            .map_err(|e| format!("{} ist beschädigt: {e}", self.path.display()))?;
        if file.version != VERSION {
            return Err(format!(
                "Unbekannte Version {} in {}",
                file.version,
                self.path.display()
            ));
        }
        Ok(file.profiles)
    }

    /// Schreibt über eine temporäre Datei, damit ein Absturz keine halbe Datei hinterlässt.
    fn write(&self, profiles: Vec<Profile>) -> Result<(), String> {
        let save = || -> io::Result<()> {
            if let Some(dir) = self.path.parent() {
                fs::create_dir_all(dir)?;
            }
            let json = serde_json::to_vec_pretty(&ProfileFile {
                version: VERSION,
                profiles,
            })?;
            let tmp = self.path.with_extension("json.tmp");
            fs::write(&tmp, json)?;
            fs::rename(&tmp, &self.path)
        };
        save().map_err(|e| format!("Profile konnten nicht gespeichert werden: {e}"))
    }
}

pub fn not_found() -> String {
    "Das Profil existiert nicht mehr".into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_storage(name: &str) -> Storage {
        let dir = std::env::temp_dir().join(format!("desksnap-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Storage::new(dir.join("profiles.json"))
    }

    fn profile(id: &str) -> Profile {
        Profile {
            id: id.into(),
            name: "Büro".into(),
            created_at: 1,
            shortcut: None,
            minimize_others: false,
            monitors: vec![],
            windows: vec![],
        }
    }

    fn add(storage: &Storage, id: &str) -> Result<(), String> {
        storage.update(|profiles| {
            profiles.push(profile(id));
            Ok(())
        })
    }

    #[test]
    fn roundtrip_and_failed_update_keeps_file() {
        let storage = temp_storage("roundtrip");
        assert_eq!(storage.list().unwrap(), vec![]);
        add(&storage, "a").unwrap();
        add(&storage, "b").unwrap();
        let failed: Result<(), _> = storage.update(|p| {
            p.clear();
            Err("abgebrochen".into())
        });
        assert!(failed.is_err());
        assert_eq!(storage.list().unwrap(), vec![profile("a"), profile("b")]);
        fs::remove_dir_all(storage.path.parent().unwrap()).unwrap();
    }

    #[test]
    fn profiles_from_older_versions_still_load() {
        let old = r#"{"version":1,"profiles":[
            {"id":"a","name":"Büro","createdAt":1,"monitors":[],"windows":[]}]}"#;
        let storage = temp_storage("old");
        fs::create_dir_all(storage.path.parent().unwrap()).unwrap();
        fs::write(&storage.path, old).unwrap();
        assert_eq!(storage.get("a").unwrap(), profile("a"));
        fs::remove_dir_all(storage.path.parent().unwrap()).unwrap();
    }

    #[test]
    fn corrupt_file_is_not_overwritten() {
        let storage = temp_storage("corrupt");
        fs::create_dir_all(storage.path.parent().unwrap()).unwrap();
        fs::write(&storage.path, "{kaputt").unwrap();
        assert!(add(&storage, "a").is_err());
        assert_eq!(fs::read_to_string(&storage.path).unwrap(), "{kaputt");
        fs::remove_dir_all(storage.path.parent().unwrap()).unwrap();
    }
}
