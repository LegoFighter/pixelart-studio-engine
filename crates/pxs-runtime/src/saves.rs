//! Where the hosts keep a game's save on disk (the desktop player in the system's data folder, the editor in its own
//! per project): one JSON file, written whole through a temporary file so a crash never leaves half a save, at most
//! once a second while the game runs and at once when it stops or loses the focus.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The desktop player's folder for saves: the system's data folder (`$XDG_DATA_HOME` or `~/.local/share` on Linux,
/// `~/Library/Application Support` on macOS, `%APPDATA%` on Windows), then `pixelart-studio/saves`.
pub fn folder() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).filter(|p| p.is_absolute());
    let base = if cfg!(target_os = "macos") {
        home?.join("Library/Application Support")
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from).filter(|p| p.is_absolute()).or(home)?
    } else {
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| home.map(|h| h.join(".local/share")))?
    };
    Some(base.join("pixelart-studio").join("saves"))
}

/// A name made safe as a file name on every system: its letters and digits (of any script) in lower case, everything
/// else as one dash, at most 64 characters; "game" when nothing is left ("Gem Miner 2!" → "gem-miner-2").
pub fn safe_name(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let out: String = out.trim_end_matches('-').chars().take(64).collect();
    let out = out.trim_end_matches('-');
    if out.is_empty() { "game".into() } else { out.into() }
}

/// The file of an export's data folder that says which game it is (`id`), for the player's saves.
pub const ID_FILE: &str = "save.id";

/// A game's short mark, eight hex digits (FNV-1a, folded): made of what stays the same for the same game, however often
/// it is exported (`named`: its project's number, or that of its save file). It tells games of one title apart and is no
/// secret and no proof; the number itself is not to be read from it.
pub fn id(named: &str) -> String {
    let h = named.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    format!("{:08x}", (h >> 32) as u32 ^ h as u32)
}

/// What stands in an export's `ID_FILE`, where it reads as a mark.
pub fn read_id(data: &[u8]) -> Option<String> {
    let s = std::str::from_utf8(data).ok()?.trim();
    (s.len() == 8 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))).then(|| s.to_string())
}

/// The desktop player's save of a game: `<title>-<mark>.json` in `folder`, so two games of one title have a save each;
/// and what the game starts with. Players of before kept it under the title alone: where the game has no save of its
/// own yet, that one is read, and it is never written over or deleted, since it does not say which game of that title
/// it is of.
pub fn of_game(folder: &Path, title: &str, id: &str) -> (SaveFile, Option<String>) {
    let title = safe_name(title);
    let save = SaveFile::new(folder.join(format!("{title}-{id}.json")));
    let start = save.read().or_else(|| std::fs::read_to_string(folder.join(format!("{title}.json"))).ok());
    (save, start)
}

/// How long a save waits at most before it is written while the game runs.
const EVERY: Duration = Duration::from_secs(1);

/// A game's save on disk: what `Runtime::take_save` gives goes in through `offer`, and out to the file at most once
/// a second; `flush` writes what still waits.
pub struct SaveFile {
    path: PathBuf,
    waiting: Option<String>,
    /// when a write was tried last
    written: Option<Instant>,
    kept: bool,
    /// the last write failed: what waits is tried again
    failed: bool,
}

impl SaveFile {
    pub fn new(path: PathBuf) -> SaveFile {
        let kept = path.is_file();
        SaveFile { path, waiting: None, written: None, kept, failed: false }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// What is kept: on disk or waiting to be written.
    pub fn kept(&self) -> bool {
        self.kept || self.waiting.is_some()
    }

    /// Whether the disk does not take the save just now: a host shows it, so nobody closes the game without knowing.
    pub fn unsaved(&self) -> bool {
        self.failed
    }

    /// The save on disk, if there is one (for `Runtime::load_save`).
    pub fn read(&self) -> Option<String> {
        std::fs::read_to_string(&self.path).ok()
    }

    /// What the game kept this frame (`Runtime::take_save`): written now, or within the second if the last write was
    /// less than a second ago. Call it every frame, also with None, so a save that waits is written in time, and one
    /// the disk did not take is tried again every second. Of tries that fail one after the other only the first says so.
    pub fn offer(&mut self, save: Option<String>) -> Result<(), String> {
        if let Some(s) = save {
            self.waiting = Some(s);
        }
        if self.waiting.is_some() && self.written.is_none_or(|t| t.elapsed() >= EVERY) {
            let known = self.failed;
            return self.flush().or_else(|e| if known { Ok(()) } else { Err(e) }); // (once is enough for the log)
        }
        Ok(())
    }

    /// Writes what waits now (the game stops, the window lost the focus). It waits on until the disk has taken it.
    pub fn flush(&mut self) -> Result<(), String> {
        let Some(s) = &self.waiting else { return Ok(()) };
        self.written = Some(Instant::now());
        let tmp = self.path.with_extension("json.tmp");
        let r = (|| {
            if let Some(dir) = self.path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(&tmp, s.as_bytes())?;
            std::fs::rename(&tmp, &self.path)
        })();
        self.failed = r.is_err();
        match r {
            Ok(()) => {
                self.waiting = None;
                self.kept = true;
                Ok(())
            }
            Err(e) => Err(format!("the save could not be written to {}: {e}", self.path.display())),
        }
    }

    /// Forgets the save: what waits, and the file.
    pub fn clear(&mut self) -> Result<(), String> {
        self.waiting = None;
        self.kept = false;
        self.failed = false;
        match std::fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("the save could not be removed ({}): {e}", self.path.display())),
        }
    }
}
