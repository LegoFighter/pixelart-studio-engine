//! What the app is started with: "Open in Game Engine" on pixelart.studio, a link `pixelart-engine://open/<project>`, or a
//! save file (`.pxge`, by a double click or `pixelart-studio-engine <file>`). The app starts with it, or hands it to
//! the app that runs already.

use std::ffi::OsStr;
use std::fs::File;
use std::path::{Path, PathBuf};

const REQUEST: &str = "open-request";
/// How a save file is named in the request left for the app that runs.
const FILE: &[u8] = b"file:";

/// What a start of the app asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wanted {
    /// a project, by its number
    Project(String),
    /// a save file, by its whole path
    File(PathBuf),
}

/// The project a link names. A link comes from any web page: only a project's number is taken from it, nothing else.
pub fn project_of(link: &str) -> Option<String> {
    let id = link.strip_prefix("pixelart-engine://open/")?.trim_end_matches('/');
    (id.len() == 12 && id.bytes().all(|b| b.is_ascii_hexdigit())).then(|| id.to_ascii_lowercase())
}

/// The file an argument names: a path, or a `file://` address as a desktop hands it over (`%u` of the desktop entry).
/// Only what ends in `.pxge` or is a file on this machine; never an option of the program. The path is made whole
/// here, because the app that runs may stand in another folder.
pub fn file_of(arg: &OsStr) -> Option<PathBuf> {
    let text = arg.to_str();
    if text.is_some_and(|t| t.is_empty() || t.starts_with('-')) {
        return None;
    }
    let path = match text.and_then(|t| t.strip_prefix("file://")) {
        // (file:///home/… or file://localhost/home/…: the part after the host, with its %xx read)
        Some(rest) => {
            let rest = rest.strip_prefix("localhost").unwrap_or(rest);
            if !rest.starts_with('/') {
                return None;
            }
            let rest = if cfg!(windows) { rest.trim_start_matches('/') } else { rest };
            PathBuf::from(unpercent(rest)?)
        }
        None if text.is_some_and(|t| t.contains("://")) => return None,
        None => PathBuf::from(arg),
    };
    let named = path.extension().is_some_and(|e| e.eq_ignore_ascii_case(pxs_pxge::EXTENSION));
    if !named && !path.is_file() {
        return None;
    }
    std::path::absolute(&path).ok()
}

/// `%41` as `A`; none when that is no text.
fn unpercent(s: &str) -> Option<String> {
    let (b, mut out, mut i) = (s.as_bytes(), Vec::with_capacity(s.len()), 0);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        match hex {
            Some(v) => {
                out.push(v);
                i += 3;
            }
            None => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

/// What an argument of the program asks for, if anything.
pub fn wanted(arg: &OsStr) -> Option<Wanted> {
    arg.to_str().and_then(project_of).map(Wanted::Project).or_else(|| file_of(arg).map(Wanted::File))
}

/// Says that this app runs, for as long as the file is held. None: another one runs already.
pub fn alone(dir: &Path) -> Option<File> {
    std::fs::create_dir_all(dir).ok()?;
    let f = File::options().create(true).truncate(false).write(true).open(dir.join("running.lock")).ok()?;
    f.try_lock().ok()?;
    let _ = std::fs::remove_file(dir.join(REQUEST));
    Some(f)
}

/// Whether the app runs just now. (The file is held for no longer than it takes to see that nobody else holds it.)
pub fn runs(dir: &Path) -> bool {
    File::open(dir.join("running.lock")).is_ok_and(|f| matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock)))
}

/// Leaves what is wanted for the app that runs: a project's number as it is, a file as `file:` and its path.
pub fn hand_over(dir: &Path, what: &Wanted) -> bool {
    let request = match what {
        Wanted::Project(id) => id.clone().into_bytes(),
        Wanted::File(path) => match path_bytes(path) {
            Some(b) => [FILE, b.as_slice()].concat(),
            None => return false,
        },
    };
    std::fs::write(dir.join(REQUEST), request).is_ok()
}

/// A path as the bytes of a request, and back: any path on Unix, where a path is bytes; elsewhere one that is text.
#[cfg(unix)]
fn path_bytes(path: &Path) -> Option<Vec<u8>> {
    Some(std::os::unix::ffi::OsStrExt::as_bytes(path.as_os_str()).to_vec())
}
#[cfg(unix)]
fn bytes_path(b: &[u8]) -> Option<PathBuf> {
    Some(PathBuf::from(<OsStr as std::os::unix::ffi::OsStrExt>::from_bytes(b)))
}
#[cfg(not(unix))]
fn path_bytes(path: &Path) -> Option<Vec<u8>> {
    path.to_str().map(|s| s.as_bytes().to_vec())
}
#[cfg(not(unix))]
fn bytes_path(b: &[u8]) -> Option<PathBuf> {
    std::str::from_utf8(b).ok().map(PathBuf::from)
}

/// What a request left here asks for. Whoever can write into the app's own folder is the person at this machine;
/// still only a project's number or a whole path is taken, and the file behind a path is read as any save file is.
fn asked(request: &[u8]) -> Option<Wanted> {
    if let Some(path) = request.strip_prefix(FILE) {
        let path = bytes_path(path).filter(|p| p.is_absolute() && !p.as_os_str().as_encoded_bytes().contains(&0))?;
        return Some(Wanted::File(path));
    }
    project_of(&format!("pixelart-engine://open/{}", std::str::from_utf8(request).ok()?.trim())).map(Wanted::Project)
}

/// Waits until something is left here.
pub fn wait(dir: &Path) -> Wanted {
    let file = dir.join(REQUEST);
    loop {
        if let Ok(s) = std::fs::read(&file) {
            // (written in one go, but seen in between: an empty one is looked at again)
            if !s.is_empty() {
                let _ = std::fs::remove_file(&file);
                if let Some(w) = asked(&s) {
                    return w;
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(400));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_names_a_project_and_nothing_else() {
        assert_eq!(project_of("pixelart-engine://open/86fbecb524e0").as_deref(), Some("86fbecb524e0"));
        assert_eq!(project_of("pixelart-engine://open/86fbecb524e0/").as_deref(), Some("86fbecb524e0"));
        for bad in ["pixelart-engine://open/../../etc", "pixelart-engine://run/86fbecb524e0", "https://pixelart.studio", "pixelart-engine://open/", "--write-icon"] {
            assert_eq!(project_of(bad), None, "{bad}");
            assert_eq!(wanted(OsStr::new(bad)), None, "{bad}");
        }
    }

    #[test]
    fn a_second_app_hands_its_project_over() {
        let dir = std::env::temp_dir().join(format!("pxs-link-{}", std::process::id()));
        let held = alone(&dir).expect("the first");
        assert!(alone(&dir).is_none());
        assert!(hand_over(&dir, &Wanted::Project("86fbecb524e0".into())));
        assert_eq!(wait(&dir), Wanted::Project("86fbecb524e0".into()));
        drop(held);
        assert!(alone(&dir).is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    // A save file is handed over by its whole path, as a path or as the address a desktop gives; what is no file and
    // no project is not taken.
    #[test]
    fn a_second_app_hands_its_file_over() {
        let dir = std::env::temp_dir().join(format!("pxs-link-file-{}", std::process::id()));
        let _held = alone(&dir).expect("the first");
        let file = dir.join("Moon Garden ä.pxge");
        std::fs::write(&file, b"").unwrap();
        assert_eq!(wanted(file.as_os_str()), Some(Wanted::File(file.clone())));
        // (as a desktop's file manager names it)
        let address = format!("file://{}", file.to_str().unwrap().replace(' ', "%20").replace('ä', "%C3%A4"));
        if !cfg!(windows) {
            assert_eq!(wanted(OsStr::new(&address)), Some(Wanted::File(file.clone())), "{address}");
        }
        // a name relative to where the program was started becomes a whole path
        let rel = wanted(OsStr::new("somewhere/game.pxge")).expect("a .pxge");
        assert!(matches!(&rel, Wanted::File(p) if p.is_absolute() && p.ends_with("somewhere/game.pxge")), "{rel:?}");
        assert!(hand_over(&dir, &Wanted::File(file.clone())));
        assert_eq!(wait(&dir), Wanted::File(file.clone()));
        // a file of another name is taken when it is there (the reader says what it is), nothing else is
        let other = dir.join("renamed.bin");
        std::fs::write(&other, b"").unwrap();
        assert_eq!(wanted(other.as_os_str()), Some(Wanted::File(other)));
        for bad in ["", "-", "--version", "--write-icon", "nothing-here", "https://example.org/x.pxge", "file://elsewhere/x.pxge", "pixelart-engine://open/x.pxge"] {
            assert_eq!(wanted(OsStr::new(bad)), None, "{bad}");
        }
        // a request that names no whole path or no project's number is not followed
        for bad in [b"file:relative/x.pxge".as_slice(), b"file:", b"../../etc", b"file", b"\xff\xfe"] {
            assert_eq!(asked(bad), None, "{bad:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
