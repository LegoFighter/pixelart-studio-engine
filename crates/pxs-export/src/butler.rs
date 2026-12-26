//! butler, itch.io's own upload program, as Share uses it (the plugin `itch-butler` runs the same one): where it comes
//! from, whose sign-in it has, and the push of a game to its page there.
//!
//! The Engine does not bring it along. One on PATH is used as it is; else it is fetched from itch.io when the maker
//! says so, and lies in the Engine's own folder. It keeps the sign-in where it always does, in the person's own folder:
//! whoever signed it in at a terminal is signed in here too, and the Engine never sees the key.
//!
//! butler is spoken to with `--json`: one object a line, for its progress, the page to sign in at, its result and its
//! errors. What it says is a program's text and becomes a `Trouble`, for which the Engine has its own words.

use crate::plugin::{command, which};
use pxs_api::fetch::{fetch, Lost};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::{Duration, Instant};

/// Where itch.io keeps the official builds.
pub const SOURCE: &str = "https://broth.itch.zone/butler";
/// The page a game gets its place on itch.io with.
pub const NEW_PAGE: &str = "https://itch.io/game/new";
/// What the archive and what is in it may weigh. (In 2026: 11 MB, and 28 unpacked.)
const ARCHIVE: u64 = 64 << 20;
const UNPACKED: u64 = 200 << 20;

/// Why something with butler did not work, as far as the maker can do something about it.
#[derive(Debug, Clone, PartialEq)]
pub enum Trouble {
    /// the maker stopped it
    Stopped,
    /// itch.io cannot be reached
    NoNetwork,
    /// nobody is signed in, or not any more
    SignedOut,
    /// itch.io has no page of this maker's at the address
    NoPage,
    /// there is one, and it is somebody else's
    NotYours,
    /// itch.io still works on what was sent last
    Busy,
    /// there is no butler for this kind of computer
    NoBuild,
    /// something else, in the words of the program or of this computer
    Other(String),
}

/// Where butler is looked for and put, and whose sign-in it uses.
#[derive(Debug, Clone)]
pub struct Place {
    /// the folder the Engine keeps a fetched butler in
    pub own: PathBuf,
    /// the folders a program is found in (PATH)
    pub path: Vec<PathBuf>,
    /// the person's own folder: the sign-in lies in it
    pub home: PathBuf,
    /// where the builds are (`SOURCE`)
    pub source: String,
    /// another server than itch.io to talk to: a stand-in on this computer, for the tests
    pub server: Option<String>,
}

/// One thing butler said, a line of its `--json`.
enum Said {
    Line(Value),
    End,
}

/// The folder of the builds for this computer.
fn platform() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => Some("linux-amd64"),
        ("linux", "aarch64") => Some("linux-arm64"),
        // (a Windows with an ARM chip runs programs for the usual one)
        ("windows", _) => Some("windows-amd64"),
        ("macos", "x86_64") => Some("darwin-amd64"),
        ("macos", "aarch64") => Some("darwin-arm64"),
        _ => None,
    }
}

fn file() -> &'static str {
    if cfg!(windows) { "butler.exe" } else { "butler" }
}

fn disk(e: impl std::fmt::Display) -> Trouble {
    Trouble::Other(e.to_string())
}

impl Place {
    /// The butler there is: the person's own, else the one the Engine fetched. A program of that name that does not
    /// answer as butler does is none. (It is started for that: not for every frame.)
    pub fn find(&self) -> Option<PathBuf> {
        which("butler", &self.path).filter(|p| self.answers(p)).or_else(|| Some(self.own.join(file())).filter(|p| p.is_file()))
    }

    /// The folder of a fetched butler, for a plugin that names one: only where the person has none of their own.
    pub fn bins(&self) -> Vec<PathBuf> {
        if which("butler", &self.path).is_none() && self.own.join(file()).is_file() { vec![self.own.clone()] } else { vec![] }
    }

    /// Whether this program is a butler that runs here: it says its version ("v15.32.0, built on …"), and asks nobody.
    fn answers(&self, prog: &Path) -> bool {
        let Ok(mut c) = self.start(prog, &["-V"], Stdio::null()) else { return false };
        // (a program that waits for something is none either)
        let end = Instant::now() + Duration::from_secs(10);
        let ok = loop {
            match c.try_wait() {
                Ok(Some(s)) => break s.success(),
                Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(5)),
                _ => {
                    let _ = c.kill();
                    let _ = c.wait();
                    return false;
                }
            }
        };
        let mut said = String::new();
        for from in [c.stdout.take().map(|o| Box::new(o) as Box<dyn Read>), c.stderr.take().map(|o| Box::new(o) as Box<dyn Read>)].into_iter().flatten() {
            let _ = from.take(4096).read_to_string(&mut said);
        }
        let version = said.trim_start().strip_prefix('v').is_some_and(|v| v.starts_with(|c: char| c.is_ascii_digit()));
        ok && (version || said.trim_start().starts_with("head"))
    }

    /// Fetches the official build for this computer into the Engine's folder. `on` hears how much is here and how much
    /// it is, and stops it with false. It is put in its place only once it has run here.
    pub fn fetch(&self, on: &mut dyn FnMut(u64, Option<u64>) -> bool) -> Result<PathBuf, Trouble> {
        let platform = platform().ok_or(Trouble::NoBuild)?;
        let new = self.own.with_extension(format!("new-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&new);
        std::fs::create_dir_all(&new).map_err(disk)?;
        let got = (|| {
            let archive = new.join("butler.zip");
            fetch(&format!("{}/{platform}/LATEST/archive/default", self.source), &archive, ARCHIVE, on).map_err(|e| match e {
                Lost::Stopped => Trouble::Stopped,
                Lost::Net(_) => Trouble::NoNetwork,
                Lost::Status(n) => Trouble::Other(format!("itch.io: {n}")),
                Lost::Large => Trouble::Other("butler.zip is larger than expected".into()),
                Lost::Disk(e) => Trouble::Other(e),
            })?;
            let dir = new.join("butler");
            unpack(&archive, &dir).map_err(Trouble::Other)?;
            if !self.answers(&dir.join(file())) {
                return Err(Trouble::Other("butler does not start on this computer".into()));
            }
            let _ = std::fs::remove_dir_all(&self.own);
            std::fs::rename(&dir, &self.own).map_err(disk)?;
            Ok(self.own.join(file()))
        })();
        let _ = std::fs::remove_dir_all(&new);
        got
    }

    /// Where butler keeps the sign-in.
    fn key_file(&self) -> PathBuf {
        let config = if cfg!(target_os = "macos") { "Library/Application Support" } else { ".config" };
        self.home.join(config).join("itch").join("butler_creds")
    }

    /// Whether somebody signed in at itch.io here. Whether it still holds, itch.io says when something is sent.
    pub fn signed_in(&self) -> bool {
        std::fs::metadata(self.key_file()).is_ok_and(|m| m.len() > 0)
    }

    /// Signs in at itch.io: `page` gets the address the person says yes at, in their browser, and this waits for them.
    /// What was signed in before is forgotten first (butler would only look whether it still holds).
    pub fn sign_in(&self, prog: &Path, stop: &AtomicBool, page: &mut dyn FnMut(&str)) -> Result<(), Trouble> {
        if self.key_file().exists() {
            self.talk(prog, &["--assume-yes", "logout"], Stdio::null(), stop, &mut |_| {})?;
        }
        let terminal = Terminal::new().map_err(disk)?;
        let web = self.server.as_deref().unwrap_or("https://itch.io").to_string() + "/";
        self.talk(prog, &["login"], terminal.input().map_err(disk)?, stop, &mut |v| {
            // (it says the address and does not open it itself; only itch.io's own is shown to anybody)
            if let Some(uri) = v["uri"].as_str().filter(|u| v["type"] == "login" && u.starts_with(&web)) {
                page(uri);
            }
        })?;
        if self.signed_in() { Ok(()) } else { Err(Trouble::SignedOut) }
    }

    /// Sends a folder to a channel of the page ("someone/moon-garden"), and hears how far it is, 0 to 1. False: itch.io
    /// has exactly this already, and nothing was sent.
    pub fn push(&self, prog: &Path, dir: &Path, page: &str, channel: &str, version: &str, stop: &AtomicBool, on: &mut dyn FnMut(f32)) -> Result<bool, Trouble> {
        if !self.signed_in() {
            // (without a sign-in butler would begin one)
            return Err(Trouble::SignedOut);
        }
        let (dir, to) = (dir.to_string_lossy().to_string(), format!("{page}:{channel}"));
        let mut args = vec!["push", "--if-changed", &dir, &to];
        // (an option's value in one word with it: a version that begins with a dash stays a value)
        let version = format!("--userversion={}", version.trim());
        if version.len() > "--userversion=".len() {
            args.push(&version);
        }
        let mut same = false;
        self.talk(prog, &args, Stdio::null(), stop, &mut |v| match v["type"].as_str() {
            Some("progress") => on((v["progress"].as_f64().unwrap_or(0.0) as f32).clamp(0.0, 1.0)),
            Some("result") => same = v["value"]["skipped"] == true,
            _ => {}
        })?;
        Ok(!same)
    }

    fn start(&self, prog: &Path, args: &[&str], input: Stdio) -> std::io::Result<Child> {
        let mut c = command(prog);
        c.args(args).env("HOME", &self.home).env("USERPROFILE", &self.home).stdin(input).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut tries = 0;
        loop {
            match c.spawn() {
                // (written a moment ago, it may still count as being written while another thread starts a program)
                Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy && tries < 50 => {
                    tries += 1;
                    std::thread::sleep(Duration::from_millis(20));
                }
                r => return r,
            }
        }
    }

    /// Runs butler to its end and hears every object it says.
    fn talk(&self, prog: &Path, args: &[&str], input: Stdio, stop: &AtomicBool, on: &mut dyn FnMut(&Value)) -> Result<(), Trouble> {
        let server = self.server.as_ref().map(|s| format!("--address={s}"));
        let all: Vec<&str> = ["--json"].into_iter().chain(server.as_deref()).chain(args.iter().copied()).collect();
        let mut c = self.start(prog, &all, input).map_err(disk)?;
        let (tx, rx) = channel();
        let out = c.stdout.take().map(BufReader::new);
        std::thread::spawn(move || {
            for line in out.into_iter().flat_map(|o| o.split(b'\n')).map_while(Result::ok) {
                if let Ok(v) = serde_json::from_slice(&line) {
                    let _ = tx.send(Said::Line(v));
                }
            }
            let _ = tx.send(Said::End);
        });
        // (what a program says beside its objects: read, so that it never waits for a reader, and its end kept)
        let err = c.stderr.take().map(BufReader::new);
        let beside = std::thread::spawn(move || err.into_iter().flat_map(|e| e.split(b'\n')).map_while(Result::ok).filter(|l| !l.is_empty()).last());
        let (mut wrong, mut asked): (Option<String>, Option<Instant>) = (None, None);
        loop {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(Said::Line(v)) => {
                    if v["type"] == "error" {
                        wrong = v["message"].as_str().map(String::from);
                    }
                    if asked.is_none() {
                        on(&v);
                    }
                }
                Ok(Said::End) | Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {}
            }
            if stop.load(Ordering::Relaxed) {
                // (asked to end, it tells itch.io that the rest does not come; one that does not end is ended)
                match asked {
                    None => ask_to_end(&mut c),
                    Some(t) if t.elapsed() > Duration::from_secs(5) => {
                        let _ = c.kill();
                        break;
                    }
                    _ => {}
                }
                asked.get_or_insert_with(Instant::now);
            }
        }
        let end = c.wait().map_err(disk)?;
        if asked.is_some() {
            return Err(Trouble::Stopped);
        }
        if end.success() {
            return Ok(());
        }
        let beside = beside.join().ok().flatten().map(|l| String::from_utf8_lossy(&l).to_string());
        Err(trouble(&wrong.or(beside).unwrap_or_else(|| "butler stopped".into())))
    }
}

/// What butler's words mean. (They are itch.io's answers: "itch.io API error (400): /wharf/builds: invalid target (bad
/// user)", and Go's words for a network that is not there.)
fn trouble(words: &str) -> Trouble {
    let low = words.to_lowercase();
    let has = |any: &[&str]| any.iter().any(|w| low.contains(w));
    if has(&["invalid key", "(401)", "unauthorized", "no credentials", "invalid api key"]) {
        Trouble::SignedOut
    } else if has(&["bad user", "bad game", "invalid target", "invalid game", "(404)"]) {
        Trouble::NoPage
    } else if has(&["(403)", "forbidden", "permission to", "not allowed", "don't have access"]) {
        Trouble::NotYours
    } else if has(&["still processing"]) {
        Trouble::Busy
    } else if has(&["dial tcp", "no such host", "network is unreachable", "connection refused", "connection reset", "i/o timeout", "tls handshake", "deadline exceeded", "unexpected eof", "server error: http 5"]) {
        Trouble::NoNetwork
    } else {
        let line = words.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or(words);
        Trouble::Other(line.chars().take(300).collect())
    }
}

/// Unpacks butler's archive: a few plain files, side by side. Anything else in it, and the whole of it is refused.
fn unpack(archive: &Path, into: &Path) -> Result<(), String> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(archive).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(into).map_err(|e| e.to_string())?;
    let mut left = UNPACKED;
    if z.len() > 12 {
        return Err("butler.zip holds more files than expected".into());
    }
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        let name = f.name().to_string();
        let plain = !name.starts_with(['.', '-']) && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
        if !plain || name.is_empty() || !f.is_file() {
            return Err(format!("butler.zip holds something unexpected: {name}"));
        }
        let to = into.join(&name);
        let mut out = std::fs::File::create_new(&to).map_err(|e| e.to_string())?;
        let n = std::io::copy(&mut (&mut f).take(left + 1), &mut out).map_err(|e| e.to_string())?;
        left = left.checked_sub(n).ok_or("butler.zip holds more than expected")?;
        #[cfg(unix)]
        if name == file() {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&to, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
        }
    }
    if into.join(file()).is_file() { Ok(()) } else { Err("butler.zip holds no butler".into()) }
}

/// A terminal for butler's input: it begins a sign-in only where a person could type, and a program with a window has no
/// terminal. Nobody types into this one.
#[cfg(unix)]
struct Terminal(rustix::fd::OwnedFd);

#[cfg(unix)]
impl Terminal {
    fn new() -> std::io::Result<Terminal> {
        use rustix::pty::{grantpt, openpt, unlockpt, OpenptFlags};
        let t = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY)?;
        rustix::io::fcntl_setfd(&t, rustix::io::FdFlags::CLOEXEC)?;
        grantpt(&t)?;
        unlockpt(&t)?;
        Ok(Terminal(t))
    }

    /// The end butler reads from. (NOCTTY: it must never become the terminal of the Engine itself, which would be ended
    /// with it.)
    fn input(&self) -> std::io::Result<Stdio> {
        use rustix::fs::{open, Mode, OFlags};
        let name = rustix::pty::ptsname(&self.0, Vec::new())?;
        Ok(open(name.as_c_str(), OFlags::RDWR | OFlags::NOCTTY | OFlags::CLOEXEC, Mode::empty())?.into())
    }
}

/// (On Windows butler takes every input for one.)
#[cfg(not(unix))]
struct Terminal;

#[cfg(not(unix))]
impl Terminal {
    fn new() -> std::io::Result<Terminal> {
        Ok(Terminal)
    }

    fn input(&self) -> std::io::Result<Stdio> {
        Ok(Stdio::null())
    }
}

#[cfg(unix)]
fn ask_to_end(c: &mut Child) {
    let _ = rustix::process::kill_process(rustix::process::Pid::from_child(c), rustix::process::Signal::TERM);
}

#[cfg(not(unix))]
fn ask_to_end(c: &mut Child) {
    let _ = c.kill();
}

/// What is wrong with the address of a page on itch.io.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wrong {
    /// one of itch.io's own pages, such as the one where a game is edited
    Itchs,
    /// the maker's name is there and the game's is not
    NoGame,
    /// no address of a page there
    Other,
}

/// The page an address names, as "someone/moon-garden": taken as the browser shows it, as butler writes it, and with
/// what people copy along.
pub fn page(text: &str) -> Result<String, Wrong> {
    let low = text.trim().trim_matches(['<', '>', '"', '\'']).to_ascii_lowercase();
    let low = low.strip_prefix("https://").or_else(|| low.strip_prefix("http://")).unwrap_or(&low);
    let low = low.split(['?', '#']).next().unwrap_or("");
    let mut parts = low.split('/').filter(|p| !p.is_empty());
    let first = parts.next().ok_or(Wrong::Other)?;
    let whose = match first.strip_suffix(".itch.io") {
        Some("www") => return Err(Wrong::Itchs),
        Some(name) => name,
        None if first == "itch.io" => return Err(Wrong::Itchs),
        None => first,
    };
    // (butler's own form names a channel after the game)
    let game = parts.next().map(|g| g.split(':').next().unwrap_or(g));
    let name = |s: &str| !s.is_empty() && !s.starts_with('-') && s.len() <= 100 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    match game {
        _ if !name(whose) => Err(Wrong::Other),
        None if whose != first => Err(Wrong::NoGame),
        // (a page has pages of its own below it, "/devlog"; the short form has two parts and no more)
        Some(g) if name(g) && (whose != first || parts.next().is_none()) => Ok(format!("{whose}/{g}")),
        _ => Err(Wrong::Other),
    }
}

/// The address of a page as a browser takes it.
pub fn address(page: &str) -> String {
    let (whose, game) = page.split_once('/').unwrap_or((page, ""));
    format!("https://{whose}.itch.io/{game}")
}
