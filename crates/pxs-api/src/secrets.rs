//! Secrets of the app (the team key, the cache key, the own AI's key) in the OS keychain: Keychain on macOS,
//! Credential Manager on Windows, Secret Service on Linux. A file store exists for tests and for machines without a
//! keychain; it says so in the settings.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

pub const SERVICE: &str = "pixelart.studio Engine";

pub trait Secrets: Send + Sync {
    fn get(&self, name: &str) -> Option<String>;
    fn set(&self, name: &str, value: &str) -> Result<(), String>;
    fn delete(&self, name: &str);
    fn kind(&self) -> &'static str;
}

#[cfg(feature = "keychain")]
pub struct Keychain;

#[cfg(feature = "keychain")]
impl Secrets for Keychain {
    fn get(&self, name: &str) -> Option<String> {
        keyring::Entry::new(SERVICE, name).ok()?.get_password().ok()
    }
    fn set(&self, name: &str, value: &str) -> Result<(), String> {
        keyring::Entry::new(SERVICE, name).and_then(|e| e.set_password(value)).map_err(|e| e.to_string())
    }
    fn delete(&self, name: &str) {
        if let Ok(e) = keyring::Entry::new(SERVICE, name) {
            let _ = e.delete_credential();
        }
    }
    fn kind(&self) -> &'static str {
        "the system keychain"
    }
}

/// A JSON file readable only by the user, in a folder only they can enter (0600 and 0700). It never exists in another
/// state: the new one is made beside it with those rights, then takes its place.
pub struct FileSecrets {
    path: PathBuf,
    lock: Mutex<()>,
}

impl FileSecrets {
    pub fn new(path: PathBuf) -> FileSecrets {
        FileSecrets { path, lock: Mutex::new(()) }
    }
    fn read(&self) -> BTreeMap<String, String> {
        std::fs::read(&self.path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    fn write(&self, m: &BTreeMap<String, String>) -> std::io::Result<()> {
        use std::io::Write;
        if let Some(d) = self.path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(d)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700))?;
            }
        }
        let new = self.path.with_extension(format!("new-{}", std::process::id()));
        // (left from a start that ended here; whatever it is, it is not written into)
        let _ = std::fs::remove_file(&new);
        let mut how = std::fs::OpenOptions::new();
        how.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            how.mode(0o600);
        }
        let done = how.open(&new).and_then(|mut f| {
            f.write_all(&serde_json::to_vec(m).unwrap())?;
            f.sync_all()?;
            std::fs::rename(&new, &self.path)
        });
        if done.is_err() {
            let _ = std::fs::remove_file(&new);
        }
        done
    }
}

impl Secrets for FileSecrets {
    fn get(&self, name: &str) -> Option<String> {
        let _g = self.lock.lock().unwrap();
        self.read().get(name).cloned()
    }
    fn set(&self, name: &str, value: &str) -> Result<(), String> {
        let _g = self.lock.lock().unwrap();
        let mut m = self.read();
        m.insert(name.into(), value.into());
        self.write(&m).map_err(|e| e.to_string())
    }
    fn delete(&self, name: &str) {
        let _g = self.lock.lock().unwrap();
        let mut m = self.read();
        if m.remove(name).is_some() {
            let _ = self.write(&m);
        }
    }
    fn kind(&self) -> &'static str {
        "a private file (no keychain on this machine)"
    }
}

/// The keychain if it works on this machine, else the file.
pub fn best(fallback: PathBuf) -> Box<dyn Secrets> {
    #[cfg(feature = "keychain")]
    {
        let probe = "probe";
        if Keychain.set(probe, "1").is_ok() && Keychain.get(probe).as_deref() == Some("1") {
            Keychain.delete(probe);
            return Box::new(Keychain);
        }
    }
    Box::new(FileSecrets::new(fallback))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    // The file is the user's alone from its first byte on: a new one is made with its rights and takes the old one's
    // place, so also one that was open to others is no more after the next write, and nothing is left beside it.
    #[test]
    fn the_key_file_is_the_users_alone_from_its_first_byte() {
        let home = std::env::temp_dir().join(format!("pxs-secrets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let dir = home.join("data");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("secrets.json");
        // (as an earlier app or another program left them)
        std::fs::write(&path, r#"{"old":"1"}"#).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        // (whoever has the old file open reads nothing of the new one: it is another file)
        let mut open = std::fs::File::open(&path).unwrap();
        let was = open.metadata().unwrap().ino();
        let s = FileSecrets::new(path.clone());
        s.set("key", "pxs_new").unwrap();
        assert_eq!((mode(&path), mode(&dir)), (0o600, 0o700));
        assert_ne!(std::fs::metadata(&path).unwrap().ino(), was, "written into the file that others could open");
        let mut seen = String::new();
        std::io::Read::read_to_string(&mut open, &mut seen).unwrap();
        assert!(!seen.contains("pxs_new"));
        assert_eq!((s.get("key").as_deref(), s.get("old").as_deref()), (Some("pxs_new"), Some("1")));
        s.delete("key");
        assert_eq!((s.get("key"), mode(&path)), (None, 0o600));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "something was left beside the file");
        std::fs::remove_dir_all(&home).unwrap();
    }
}
