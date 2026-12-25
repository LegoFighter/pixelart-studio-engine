//! The local cache, encrypted: sheets and the game's own files for offline play. ChaCha20-Poly1305 under a random
//! key that lives in the OS keychain; file names are hashes of what they hold, so the folder tells nothing either.
//! It protects against another account on the machine or a copied disk, not against the person signed in (who sees
//! these pictures anyway). It never holds .px: the app never receives any.

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

pub struct Cache {
    dir: PathBuf,
    cipher: ChaCha20Poly1305,
}

/// A new random key for a cache.
pub fn new_key() -> [u8; 32] {
    let mut k = [0u8; 32];
    getrandom::fill(&mut k).expect("random numbers");
    k
}

const MAGIC: &[u8; 4] = b"PXC1";

impl Cache {
    pub fn open(dir: PathBuf, key: &[u8; 32]) -> std::io::Result<Cache> {
        std::fs::create_dir_all(&dir)?;
        Ok(Cache { dir, cipher: ChaCha20Poly1305::new(Key::from_slice(key)) })
    }

    fn file(&self, name: &str) -> PathBuf {
        let h: String = Sha256::digest(name.as_bytes()).iter().take(16).map(|b| format!("{b:02x}")).collect();
        self.dir.join(h)
    }

    pub fn put(&self, name: &str, data: &[u8]) -> std::io::Result<()> {
        let mut nonce = [0u8; 12];
        getrandom::fill(&mut nonce).expect("random numbers");
        // (the name is bound to the data, so a file cannot be swapped for another's)
        let sealed = self
            .cipher
            .encrypt(Nonce::from_slice(&nonce), chacha20poly1305::aead::Payload { msg: data, aad: name.as_bytes() })
            .map_err(|_| std::io::Error::other("encrypt"))?;
        let mut out = Vec::with_capacity(4 + 12 + sealed.len());
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&sealed);
        let path = self.file(name);
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, out)?;
        std::fs::rename(tmp, path)
    }

    /// None when it is not there or cannot be opened with this key.
    pub fn get(&self, name: &str) -> Option<Vec<u8>> {
        let raw = std::fs::read(self.file(name)).ok()?;
        if raw.len() < 16 || &raw[..4] != MAGIC {
            return None;
        }
        self.cipher
            .decrypt(Nonce::from_slice(&raw[4..16]), chacha20poly1305::aead::Payload { msg: &raw[16..], aad: name.as_bytes() })
            .ok()
    }

    pub fn remove(&self, name: &str) {
        let _ = std::fs::remove_file(self.file(name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_put_comes_back_and_is_not_readable_on_disk() {
        let dir = std::env::temp_dir().join(format!("pxs-cache-{}", std::process::id()));
        let c = Cache::open(dir.clone(), &new_key()).unwrap();
        c.put("project/a/sheet.png", b"hello pixels").unwrap();
        assert_eq!(c.get("project/a/sheet.png").unwrap(), b"hello pixels");
        for f in std::fs::read_dir(&dir).unwrap() {
            let bytes = std::fs::read(f.unwrap().path()).unwrap();
            assert!(!bytes.windows(5).any(|w| w == b"hello"));
        }
        let other = Cache::open(dir.clone(), &new_key()).unwrap();
        assert!(other.get("project/a/sheet.png").is_none(), "another key opens nothing");
        assert!(c.get("project/b/sheet.png").is_none());
        std::fs::remove_dir_all(dir).ok();
    }
}
