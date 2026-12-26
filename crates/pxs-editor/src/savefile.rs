//! A game's save file in the app (`.pxge`, crates/pxs-pxge): "Save to file…" and "Open file…", a file dropped onto
//! the window or named at the start, and "Save" writing back to it.
//!
//! A game opened from a file is the open game like any other: its pages, the local MCP, export and share work on it
//! from memory. There are two kinds:
//! - connected: the file names a project the signed-in maker can open. The project opens as always, the file's own
//!   files are laid over the cloud save's (Save sends them there, the first time after a question that names them),
//!   and Save writes the cloud save and the file.
//! - in its file alone: nobody is signed in, or the file's project is not the maker's. Nothing of it is on the
//!   server: its assets are the sheets and models the file holds and stay as they are, and Save writes the file.
//!
//! A file may come from a stranger. It is read by `pxs_pxge::read` and never unpacked to disk, a game opened from one
//! waits for Play (`GameFile::waits`: until the maker pressed it once, nothing in the app runs the game, neither for
//! its picture nor for an export, a post or the local MCP), and a file that does not read changes nothing of what is
//! open.

use crate::app::{framed, tex_key, upload, Editor, Msg, View, Work};
use crate::clip::Still;
use crate::i18n::tr;
use crate::leaving::Way;
use crate::theme::{self, bold, gold, muted, plain};
use pxs_pxge::{Header, OnDisk};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// How long a file waits for the list of projects, which says whether its project is the maker's.
const WAIT: Duration = Duration::from_secs(4);
/// How many files are remembered, and how many of the folder are listed.
const RECENT: usize = 12;
const LISTED: usize = 20;
/// The longest side of the picture a save file gets.
const PICTURE: u32 = 512;
/// How many files the question before the first save of a file's version names.
const SENT_NAMED: usize = 12;
/// How the assets of a game that lives in its file alone are numbered here.
const LOCAL: &str = "file:";
/// What a game that lives in its file alone cannot do, said where it matters: on its Assets page and where its agent
/// is connected.
pub const ALONE: &str = "This game lives in its save file alone: its assets stay as they are. New or changed assets need its project on pixelart.studio.";

/// The save file of the open game.
pub struct GameFile {
    pub path: PathBuf,
    /// its header and picture as they were read or written last
    pub head: Header,
    pub picture: Vec<u8>,
    /// the few seconds of the game it carries (pxs_pxge::clip; empty: none)
    pub clip: Vec<u8>,
    /// how the file ended when this app read or wrote it last: another end, and somebody else wrote it since
    pub seal: [u8; 32],
    /// the game lives in its file alone: no project on pixelart.studio that this maker can open stands behind it
    pub local: bool,
    /// such a game's assets as its file holds them (sheets, their data, models, the maker's pictures), by name
    pub assets: BTreeMap<String, Vec<u8>>,
    /// a connected game's own files as the save file has them, until the cloud save is here to lay them over
    pub over: Option<BTreeMap<String, Vec<u8>>>,
    /// what was saved is to be written into it
    pub wanted: bool,
    /// nobody pressed Play since the game was opened from this file: nothing runs it before
    pub waits: bool,
    /// the game was opened from this file, and not only saved to it: it may be somebody else's
    pub opened: bool,
    /// a project's save file that keeps the sound files the maker took out (takeout.rs): Save leaves it alone
    pub copy: bool,
    /// one of our own games, to look at: nothing changes it, and nothing writes it anywhere (ours.rs)
    pub ours: bool,
}

/// Why the open game is not exported or posted yet, where it `waits`.
pub const WAITS: &str = "You opened this game from a file and it has not run here yet. Press Play once first: packing and sharing run it too.";

/// Why a game that lives in its file alone is not posted.
pub const NO_PROJECT: &str = "This game came to you as a file. It is shared from where it was made.";

/// What the app keeps about save files beside the open game's.
#[derive(Default)]
pub struct Files {
    /// the save files to choose from, and whether they were looked for yet
    pub rows: Vec<Row>,
    pub read: bool,
    /// the maker pressed Save: they are told when it is done
    pub pressed: bool,
    /// a file to open once the list of projects is here, and since when it waits
    pub wanted: Option<(PathBuf, Instant)>,
    /// "Save to file" is open: the name that stands in it
    pub save_to: Option<String>,
    /// the game is to be written to this place (over what is there, when the maker said so)
    pub to: Option<(PathBuf, bool)>,
    /// a write is on its way
    pub writing: bool,
    /// what stands in the way of a write, to be asked
    pub ask: Option<Ask>,
    /// the first save of a game whose file differs from its project waits for the maker's word
    pub send: bool,
    /// the system's file chooser: to be opened by the frame that has the window (to save: true), and open
    pub choose: Option<bool>,
    pub picking: bool,
    /// the file named in the bar at the foot, with the words it stands beside ("Show in folder")
    pub shown: Option<(String, PathBuf)>,
    /// whether the window had the focus (the list is read again when it comes back)
    focus: bool,
    /// PXS_SAVE_TO: "Save to file" opens by itself once the game is here (pictures)
    pub shot: bool,
}

/// A save file on the wall of games.
pub struct Row {
    pub path: PathBuf,
    /// the game's name, or the file's where its header does not read
    pub name: String,
    /// the project it is of ("": none), and when it was saved last, in seconds
    pub project: String,
    pub saved: i64,
    pub still: Option<Rc<Still>>,
}

/// A save file as the list's reader saw it.
pub struct Seen {
    pub path: PathBuf,
    pub head: Option<(Header, Option<Still>)>,
}

/// Why a file is not written over without a yes.
#[derive(Clone, Debug, PartialEq)]
pub enum Why {
    /// the game's own file is not as this app left it
    Changed,
    /// another save of this same game, with other contents: when it was saved
    Same(i64),
    /// another game's save file (its name), or no save file at all
    Other(Option<String>),
}

pub struct Ask {
    pub path: PathBuf,
    pub why: Why,
}

/// A save file as it was written.
pub struct Written {
    pub project: String,
    pub head: Header,
    pub picture: Vec<u8>,
    pub clip: Vec<u8>,
    pub seal: [u8; 32],
    pub files: BTreeMap<String, Vec<u8>>,
}

pub enum Stop {
    Ask(Why),
    Failed(pxs_pxge::Error),
}

/// The folder save files go to unless another is chosen: PXS_FILES_DIR; a folder of the app's data folder where that
/// is not the usual one (a test, a picture: nothing of the person at this machine is read or written); else
/// "pixelart.studio" in the person's documents.
pub fn files_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("PXS_FILES_DIR") {
        return d.into();
    }
    if let Some(d) = crate::own_dir() {
        return d.join("files");
    }
    documents().join("pixelart.studio")
}

/// Where a game packed for somebody else goes: beside the save files, where a person finds it.
pub fn exports_dir() -> PathBuf {
    files_dir().join("exports")
}

/// The person's documents: what the desktop says on Linux (user-dirs.dirs), else "Documents" at home.
fn documents() -> PathBuf {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default();
    if cfg!(all(unix, not(target_os = "macos"))) {
        let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config"));
        let named = std::fs::read_to_string(config.join("user-dirs.dirs")).ok().and_then(|s| {
            let line = s.lines().find_map(|l| l.trim().strip_prefix("XDG_DOCUMENTS_DIR="))?.trim().trim_matches('"').to_string();
            let path = match line.strip_prefix("$HOME") {
                Some(rest) => home.join(rest.trim_start_matches('/')),
                None => PathBuf::from(line),
            };
            // (a desktop without a documents folder names the home itself: then the usual name is used)
            (path.is_absolute() && path != home).then_some(path)
        });
        if let Some(d) = named {
            return d;
        }
    }
    home.join("Documents")
}

/// A file's name as it is shown, whoever named it: nothing that is not text.
pub fn shown(path: &Path) -> String {
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| path.to_string_lossy().to_string());
    name.chars().filter(|c| !c.is_control()).take(80).collect()
}

/// A whole path as the person reads it: their home folder is "~" where the system writes it so.
pub fn place(path: &Path) -> String {
    let home = std::env::var_os("HOME").filter(|h| cfg!(unix) && !h.is_empty());
    let text = match home.and_then(|h| path.strip_prefix(h).ok().map(Path::to_path_buf)) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    };
    text.chars().filter(|c| !c.is_control()).collect()
}

/// A game's name as the name of its file: without what a file's name cannot have on some system.
pub fn file_stem(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { '-' } else { c }).take(80).collect();
    let s = s.trim_matches(|c: char| c == '.' || c.is_whitespace()).to_string();
    if s.is_empty() { "game".into() } else { s }
}

/// Whether a file of a save file is an asset: a kind the cloud save does not hold, or of the folders the app fills.
fn is_asset(name: &str) -> bool {
    name.starts_with("atlas/") || name.starts_with("models/") || name.ends_with(".png") || name.ends_with(".pxm")
}

/// The number a game in its file alone has here (its game's own saves are kept under it).
fn local_id(h: &Header) -> String {
    if h.project.is_empty() { h.game_id() } else { format!("file-{}", h.project) }
}

/// Whether two save files are of the same game: the same project, or without one made at the same moment.
fn same_game(a: &Header, b: &Header) -> bool {
    if a.project.is_empty() && b.project.is_empty() { a.created == b.created } else { a.project == b.project }
}

/// A text as a save file's header takes it: what is text, and no longer than it may be.
pub fn clean(text: &str, most: usize) -> String {
    let mut out = String::new();
    for c in text.chars().filter(|c| !c.is_control() && !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')) {
        if out.len() + c.len_utf8() > most {
            break;
        }
        out.push(c);
    }
    out.trim().to_string()
}

/// A picture as a save file takes it: at most PICTURE on its longer side (every k-th pixel of a larger one), or none.
pub fn small(png: Vec<u8>) -> Option<Vec<u8>> {
    let img = pxs_runtime::sheet::Image::from_png(&png).ok()?;
    let k = img.w.max(img.h).div_ceil(PICTURE).max(1);
    let out = if k == 1 {
        png
    } else {
        let (w, h) = ((img.w / k).max(1), (img.h / k).max(1));
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let i = ((y * k * img.w + x * k) * 4) as usize;
                rgba.extend_from_slice(&img.rgba[i..i + 4]);
            }
        }
        pxs_runtime::sheet::Image { w, h, rgba }.to_png()
    };
    (out.len() <= pxs_pxge::limits::PICTURE).then_some(out)
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn hex(seal: &[u8; 32]) -> String {
    seal.iter().map(|b| format!("{b:02x}")).collect()
}

/// Why a file was not opened, in the language spoken (the crate's own words are English and go to the log).
pub fn read_words(e: &pxs_pxge::Error) -> String {
    match e {
        pxs_pxge::Error::NotASaveFile => tr("This is not a save file of the pixelart.studio Engine."),
        pxs_pxge::Error::Newer { .. } => tr("This file was saved with a newer Engine. Update the Engine to open it."),
        pxs_pxge::Error::TooLarge { .. } => tr("This file is larger than a save file may be."),
        pxs_pxge::Error::Name { .. } => tr("This file holds something that is no file of a game."),
        pxs_pxge::Error::Io(_) => tr("The file could not be read."),
        _ => tr("This save file is damaged or incomplete."),
    }
}

/// Why a file was not written.
fn write_words(e: &pxs_pxge::Error) -> String {
    match e {
        pxs_pxge::Error::TooLarge { what, .. } if what.contains('.') => tr(&format!("{what} is larger than a save file takes.")),
        pxs_pxge::Error::TooLarge { .. } => tr("This game is larger than a save file may be."),
        pxs_pxge::Error::Name { name, .. } => tr(&format!("{name} cannot be in a save file: rename it.")),
        _ => tr("The file could not be written."),
    }
}

/// Shows a file in the system's file manager.
pub fn show_in_folder(path: &Path) {
    if cfg!(test) {
        return;
    }
    let mut c = if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("open");
        c.arg("-R").arg(path);
        c
    } else if cfg!(windows) {
        let mut c = std::process::Command::new("explorer");
        c.arg(format!("/select,{}", path.display()));
        c
    } else {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(path.parent().unwrap_or(path));
        c
    };
    // (the child is waited for on a thread of its own, so that none is left behind as a zombie)
    if let Ok(mut child) = c.spawn() {
        std::thread::spawn(move || child.wait());
    }
}

/// What a write needs, taken from the app before it begins.
struct Job {
    path: PathBuf,
    head: Header,
    files: BTreeMap<String, Vec<u8>>,
    /// the picture the maker chose for the game, and the one the file had
    chosen: Option<Vec<u8>>,
    kept: Vec<u8>,
    /// the clip that plays for the game now, or the one the file had (empty: none)
    clip: Vec<u8>,
    /// how the file ended when the app left it (none: the app has not written here)
    expect: Option<[u8; 32]>,
    force: bool,
    /// the game may run for its picture (`Editor::waits_for_play` does not hold)
    run: bool,
}

/// Writes the game into its file. What is at the place is looked at first: the game's own file as the app left it,
/// and a file that holds this very game as it is now, are written over; anything else only with a yes (`force`):
/// the game's file changed by somebody else, another save of the game, another game's file, any other file.
fn write(mut j: Job) -> Result<Written, Stop> {
    let stop = |why| Err(Stop::Ask(why));
    let there = pxs_pxge::on_disk(&j.path);
    let own = matches!(there, OnDisk::Sealed(s) if j.expect == Some(s));
    if !matches!(there, OnDisk::Nothing) && !own {
        let old = pxs_pxge::peek_file(&j.path).ok().map(|(head, _)| head);
        let same = old.as_ref().is_some_and(|o| same_game(o, &j.head));
        if !j.force {
            match &old {
                _ if j.expect.is_some() => return stop(Why::Changed),
                Some(o) if same && o.fingerprint == pxs_pxge::fingerprint(&j.files) => {}
                Some(o) if same => return stop(Why::Same(o.saved)),
                Some(o) => return stop(Why::Other(Some(clean(&o.name, 80)))),
                None => return stop(Why::Other(None)),
            }
        }
        // (another save of this game: the game stays as old as it was)
        if let (true, Some(o)) = (same, &old) {
            j.head.created = o.created.min(j.head.created);
        }
    }
    // the picture: the one the maker chose, else the game as it looks when it is played (one that may run), else the
    // one it had
    let src = pxs_runtime::MemSource(std::mem::take(&mut j.files));
    let picture = j.chosen.take().or_else(|| j.run.then(|| crate::exporting::cover(&src)).flatten()).and_then(small).unwrap_or(j.kept);
    let game = pxs_pxge::Game { header: j.head, picture, clip: j.clip, files: src.0 };
    let bytes = pxs_pxge::write(&game).map_err(Stop::Failed)?;
    if let Some(dir) = j.path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Stop::Failed(pxs_pxge::Error::Io(e.to_string())))?;
    }
    pxs_pxge::write_file(&j.path, &bytes).map_err(Stop::Failed)?;
    let mut head = game.header;
    head.fingerprint = pxs_pxge::fingerprint(&game.files);
    head.maker = pxs_pxge::maker_name(&head.maker);
    Ok(Written { project: String::new(), head, picture: game.picture, clip: game.clip, seal: pxs_pxge::seal(&bytes).unwrap_or_default(), files: game.files })
}

impl Editor {
    /// The open game lives in its save file alone.
    pub fn file_only(&self) -> bool {
        self.file.as_ref().is_some_and(|f| f.local)
    }

    /// Whether the open game came from a file and nobody pressed Play since: it may be a stranger's, so nothing runs
    /// it.
    pub fn waits_for_play(&self) -> bool {
        self.file.as_ref().is_some_and(|f| f.waits)
    }

    /// What stays the same for the open game, whatever it is called and wherever it is opened: its project's number, or
    /// what its save file says. The desktop player tells the saves of games of one title apart by it.
    pub fn game_id(&self) -> String {
        match &self.file {
            Some(f) if f.local => f.head.game_id(),
            _ => self.work.project.clone(),
        }
    }

    /// The maker's name as a save file says it: the one they gave for their posted games, else their team's. Never a
    /// mail address (`pxs_pxge::maker_name`).
    fn maker(&self) -> String {
        let own = self.prefs.posted_by.trim();
        let name = if own.is_empty() { self.me.as_ref().map(|m| m.team.name.as_str()).unwrap_or("") } else { own };
        pxs_pxge::maker_name(&clean(name, pxs_pxge::limits::MAKER))
    }

    /// Opens a save file. Signed in and before the list of projects is here, it waits for that list (it says whether
    /// the file's project is the maker's), a few seconds at most.
    pub fn open_file(&mut self, path: PathBuf) {
        if self.signed_in() && !self.listed {
            self.files.wanted = Some((path, Instant::now()));
            return;
        }
        self.go(Way::File { path, alone: false });
    }

    /// Opens the file that waits for the list of projects, as a game in its file alone.
    pub fn open_waiting(&mut self) {
        if let Some((path, _)) = self.files.wanted.take() {
            self.go(Way::File { path, alone: true });
        }
    }

    /// Reads the file and opens its game, as a way from the open one (leaving.rs). `alone`: whatever project it names.
    pub fn open_file_now(&mut self, path: PathBuf, alone: bool) {
        self.files.wanted = None;
        let read = pxs_pxge::load(&path).and_then(|bytes| Ok((pxs_pxge::read(&bytes)?, pxs_pxge::seal(&bytes).unwrap_or_default())));
        let (game, seal) = match read {
            Ok(r) => r,
            // (what is open stays as it is)
            Err(e) => {
                self.console.push(format!("{}: {e}", shown(&path)));
                self.error = Some(format!("{}: {}", shown(&path), read_words(&e)));
                return;
            }
        };
        self.error = None;
        self.status.clear();
        self.title_edit = None;
        self.remember(&path);
        // (a game made here, in its file as this app left it, is nobody else's: it need not wait for Play)
        let strange = !path.to_str().is_some_and(|p| self.prefs.sealed.get(p) == Some(&hex(&seal)));
        let connected = !alone && self.signed_in() && self.projects.iter().any(|p| p.id == game.header.project && p.is_game());
        if connected {
            // the project as always; the file's own files wait for the cloud save (`lay_file_over`)
            let (head, picture, clip) = (game.header, game.picture, game.clip);
            let over = game.files.into_iter().filter(|(n, _)| !is_asset(n)).collect();
            self.open_project(head.project.clone());
            self.file = Some(GameFile { path, head, picture, clip, seal, local: false, assets: BTreeMap::new(), over: Some(over), wanted: false, waits: strange, opened: strange, copy: false, ours: false });
            self.file_opened();
        } else {
            self.open_alone(path, game, seal, strange, false);
        }
    }

    /// Opens a game that lives in its save file alone. `strange`: it may be somebody else's, and waits for Play.
    pub fn open_alone(&mut self, path: PathBuf, game: pxs_pxge::Game, seal: [u8; 32], strange: bool, ours: bool) {
        let (head, picture, clip) = (game.header, game.picture, game.clip);
        self.leave();
        let id = local_id(&head);
        let (assets, files): (BTreeMap<_, _>, BTreeMap<_, _>) = game.files.into_iter().partition(|(n, _)| is_asset(n));
        self.work = Work { project: id.clone(), files, loaded: true, ..Default::default() };
        self.adopt_name();
        let name = Some(self.work.named.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| if head.name.is_empty() { file_stem(&shown(&path)) } else { head.name.clone() });
        let rows = self.file_assets(&assets);
        self.project = Some(pxs_api::ProjectDetail { id, name, kind: "game".into(), assets: rows, ..Default::default() });
        self.file = Some(GameFile { path, head, picture, clip, seal, local: true, assets, over: None, wanted: false, waits: strange, opened: strange, copy: false, ours });
        self.script_text.clear();
        self.open_script(if self.work.files.contains_key("scripts/main.lua") { "scripts/main.lua" } else { "game.json" }.into());
        self.file_opened();
    }

    fn file_opened(&mut self) {
        // (a file may be a stranger's: its game runs when the maker presses Play, not by itself)
        self.view = View::Play;
        self.autoplay = std::env::var("PXS_AUTOPLAY").is_ok();
        if let Some(f) = self.file.as_mut().filter(|_| self.autoplay) {
            f.waits = false;
        }
        self.list_files();
    }

    /// The assets of a game in its file alone, as game.json lists them: their rows for the Assets page, and their
    /// sheets as pictures. A picture is read once, however many animations name it, and past what a game's pictures
    /// may have together (the runtime's limit: it would not start) no further one is shown.
    fn file_assets(&mut self, assets: &BTreeMap<String, Vec<u8>>) -> Vec<pxs_api::AssetRow> {
        let def: Option<pxs_runtime::GameDef> = self.work.files.get("game.json").and_then(|b| serde_json::from_slice(b).ok());
        let ctx = self.jobs.sender().1;
        let mut rows: Vec<pxs_api::AssetRow> = vec![];
        let (mut pixels, mut anims, mut full) = (0, 0, false);
        let mut here: BTreeMap<String, Option<(egui::TextureHandle, [u32; 2])>> = BTreeMap::new();
        for a in def.map(|d| d.assets).unwrap_or_default() {
            anims += 1 + a.anims.len();
            if anims > pxs_runtime::sheet::ANIMS_MOST {
                full = true;
                break;
            }
            let id = format!("{LOCAL}{}", a.name);
            if rows.iter().any(|r| r.id == id) {
                continue;
            }
            let mut row = pxs_api::AssetRow { id: id.clone(), slug: a.name.clone(), name: a.name.replace('-', " "), kind: "asset".into(), sides: 1, frames: 1, model: a.model.is_some(), ..Default::default() };
            for (i, anim) in a.anims.iter().enumerate() {
                let get = |n: &str| assets.get(n).or_else(|| self.work.files.get(n));
                let (Some(png), Some(json)) = (get(&anim.image), get(&anim.meta)) else { continue };
                // (the first sheet is the asset's own; the others are its movements, by their names)
                let name = if i == 0 { "default".to_string() } else { anim.name.clone() };
                let key = tex_key(&id, &name);
                let picture = here.entry(anim.image.clone()).or_insert_with(|| {
                    let (w, h) = pxs_runtime::sheet::Image::size_of(png).ok()?;
                    if pixels + w as u64 * h as u64 > pxs_runtime::sheet::PIXELS_MOST {
                        full = true;
                        return None;
                    }
                    pixels += w as u64 * h as u64;
                    upload(&ctx, &key, png)
                });
                if let Some(t) = picture.clone().map(|(handle, size)| framed(handle, size, Some(json))) {
                    if i == 0 {
                        (row.cell, row.frames) = (t.cell, t.frames);
                        let meta: Option<pxs_runtime::sheet::SheetMeta> = serde_json::from_slice(json).ok();
                        if let Some(m) = meta {
                            row.sides = m.directions.len().max(1) as u32;
                            if !m.kind.is_empty() {
                                row.kind = clean(&m.kind, 40);
                            }
                        }
                    }
                    self.tex.insert(key, t);
                }
                if i > 0 {
                    row.moves.push(name);
                }
            }
            rows.push(row);
        }
        if full {
            self.error = Some(tr("This game has more or larger pictures than the Engine takes: it opens, but it does not start."));
        }
        rows
    }

    /// The cloud save of a connected game is here: the save file's own files are laid over it. What differs is the
    /// file's and waits for Save; what only the cloud save has stays.
    pub fn lay_file_over(&mut self) {
        let Some(over) = self.file.as_mut().and_then(|f| f.over.take()) else { return };
        let mut n = 0;
        for (name, data) in over {
            let same = match self.work.files.get(&name) {
                Some(d) if *d == data => true,
                // (what the Engine itself keeps in game.json, the assets and the name, comes from the project)
                Some(d) if name == "game.json" => crate::builds::by_hand(d).is_some_and(|v| Some(v) == crate::builds::by_hand(&data)),
                _ => false,
            };
            if !same {
                self.laid_over(&name);
                self.work.laid.insert(name.clone(), data.clone());
                self.set_file(&name, data);
                // (a sound file is kept on this computer and not sent)
                n += !pxs_api::is_sound(&name) as usize;
            }
        }
        // (the game is called what its project is called: the name in the file does not rename the project)
        self.adopt_name();
        self.script_text.clear();
        if n > 0 {
            self.status = tr(&format!("Files of this save file that differ from the cloud save: {n}. Save sends them there."));
        }
    }

    /// The files a save would put over the project's because the save file brought them along, as they are there or
    /// changed since. (A sound file is not sent; it replaces the project's one copy, on this computer. One that
    /// somebody else changed last has a question of its own: together.rs.)
    pub fn laid_unsaved(&self) -> Vec<String> {
        self.work.laid.keys().filter(|p| self.work.dirty.contains(*p) && !self.work.with.clash.contains_key(*p)).cloned().collect()
    }

    /// A game in its file alone: its name stands in its game.json and at the top of its pages, and the one written
    /// last counts. Nothing else of its game.json is the app's to write: its assets stay as the file lists them.
    pub fn sync_file_game(&mut self) {
        let Some(project) = self.project.as_ref().map(|p| p.name.clone()) else { return };
        match self.name_in_game() {
            Some(n) if n != self.work.named => {
                if let Some(p) = &mut self.project {
                    p.name = n.clone();
                }
                self.work.named = n;
            }
            n if n.as_deref() != Some(project.as_str()) => {
                let json = self.work.files.get("game.json").and_then(|b| serde_json::from_slice::<serde_json::Value>(b).ok());
                if let Some(mut v) = json.filter(|v| v.is_object()) {
                    v["name"] = project.clone().into();
                    self.set_file("game.json", serde_json::to_vec_pretty(&v).unwrap());
                    self.work.named = project;
                    if self.script == "game.json" {
                        self.open_script("game.json".into());
                    }
                }
            }
            _ => {}
        }
        if self.script_text.is_empty() && self.work.files.contains_key("scripts/main.lua") {
            self.open_script("scripts/main.lua".into());
        }
    }

    /// Lets go of the open game's save file. A game that lived in it alone goes with it.
    pub fn drop_file(&mut self) {
        self.files.ask = None;
        self.files.save_to = None;
        self.files.to = None;
        self.files.send = false;
        let Some(f) = self.file.take() else { return };
        if f.local {
            self.tex.retain(|k, _| !k.starts_with(LOCAL));
            self.project = None;
            self.work = Work::default();
            self.script_text.clear();
        }
    }

    /// Every frame: opens a file that waited long enough, reads the list again when the window comes back, and
    /// writes what is to be written, one file at a time, once the whole game is here.
    pub fn keep_file(&mut self, ctx: &egui::Context) {
        if self.files.wanted.as_ref().is_some_and(|(_, since)| since.elapsed() > WAIT) {
            self.open_waiting();
        } else if self.files.wanted.is_some() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        let focus = ctx.input(|i| i.focused);
        if focus && !std::mem::replace(&mut self.files.focus, focus) {
            self.list_files();
        }
        self.files.focus = focus;
        if self.files.shot && self.whole() {
            self.files.shot = false;
            self.ask_save_to();
        }
        self.write_wanted();
    }

    /// Whether all of the open game is here, and nothing of its file still to be laid over it.
    fn whole(&self) -> bool {
        self.can_save_to() && self.file.as_ref().is_none_or(|f| f.over.is_none())
    }

    /// Writes what is to be written, unless something is being written or asked just now.
    pub fn write_wanted(&mut self) {
        if self.files.writing || self.files.ask.is_some() || !self.whole() {
            return;
        }
        if let Some((path, force)) = self.files.to.take() {
            self.start_write(path, force);
        } else if self.file.as_ref().is_some_and(|f| f.wanted) {
            self.file_is_called_so();
            let Some(f) = &mut self.file else { return };
            f.wanted = false;
            let path = f.path.clone();
            self.start_write(path, false);
        }
    }

    /// A game that was begun here lies in "My game.pxge" until it has a name: then its file is called so too, if no
    /// other is. (A file somebody named themselves keeps its name.)
    fn file_is_called_so(&mut self) {
        let Some(name) = self.project.as_ref().map(|p| file_stem(&p.name)) else { return };
        let Some(f) = self.file.as_mut().filter(|f| f.local && !f.opened && !f.copy) else { return };
        let stem = f.path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let first = [tr("My game"), "My game".into()].iter().any(|m| stem.strip_prefix(m.as_str()).is_some_and(|n| n.trim().chars().all(|c| c.is_ascii_digit())));
        let to = f.path.with_file_name(format!("{name}.{}", pxs_pxge::EXTENSION));
        if first && !stem.starts_with(&name) && f.path.exists() && !to.exists() && std::fs::rename(&f.path, &to).is_ok() {
            f.path = to;
        }
    }

    /// Whether "Save to file…" can be pressed: a game is open and all of it is here.
    pub fn can_save_to(&self) -> bool {
        self.game_open() && !self.only_look() && self.work.loaded && self.missing_sheets() == 0
    }

    /// Opens "Save to file" with the game's name, or its file's.
    pub fn ask_save_to(&mut self) {
        let name = match &self.file {
            Some(f) => f.path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
            None => file_stem(self.project.as_ref().map(|p| p.name.as_str()).unwrap_or("")),
        };
        self.files.save_to = Some(name);
    }

    /// Writes the open game to this place, and takes the file as the game's from then on.
    pub fn save_to_file(&mut self, mut path: PathBuf) {
        if path.extension().is_none_or(|e| !e.eq_ignore_ascii_case(pxs_pxge::EXTENSION)) {
            path.as_mut_os_string().push(format!(".{}", pxs_pxge::EXTENSION));
        }
        self.save_script_text();
        self.files.to = Some((path, false));
    }

    fn start_write(&mut self, path: PathBuf, force: bool) {
        let Some(p) = &self.project else { return };
        let time = now();
        let attached = self.file.as_ref();
        let expect = attached.filter(|f| f.path == path && !f.copy).map(|f| f.seal);
        // (a connected game is its project's; one in its file alone keeps the number its file had)
        let project = match attached {
            Some(f) if f.local => f.head.project.clone(),
            _ => Some(p.id.clone()).filter(|id| id.len() <= pxs_pxge::limits::PROJECT && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')).unwrap_or_default(),
        };
        let maker = attached.map(|f| f.head.maker.clone()).filter(|m| !m.is_empty()).unwrap_or_else(|| self.maker());
        let head = Header {
            engine: pxs_api::VERSION.into(),
            name: clean(&p.name, pxs_pxge::limits::GAME_NAME),
            project,
            maker,
            created: attached.map(|f| f.head.created).unwrap_or(time),
            saved: time,
            fingerprint: [0; 32],
        };
        let chosen = self.cover.as_ref().filter(|c| c.chosen && c.project == p.id).and_then(|c| c.png.clone()).or_else(|| self.cache.as_ref().and_then(|ca| ca.get(&format!("{}/cover", p.id))));
        let job = Job { path: path.clone(), head, files: self.game_source().0, chosen, kept: attached.map(|f| f.picture.clone()).unwrap_or_default(), expect, force, run: !self.waits_for_play(), clip: self.clip_for_file() };
        let id = p.id.clone();
        self.files.writing = true;
        self.jobs.spawn(move || Msg::FileSaved { path, result: write(job).map(|w| Written { project: id, ..w }) });
    }

    /// A write is back.
    pub fn file_saved(&mut self, path: PathBuf, result: Result<Written, Stop>) {
        self.files.writing = false;
        let pressed = std::mem::take(&mut self.files.pressed);
        let w = match result {
            Ok(w) => w,
            Err(Stop::Ask(why)) => {
                self.files.ask = Some(Ask { path, why });
                return;
            }
            Err(Stop::Failed(e)) => {
                self.console.push(format!("{}: {e}", shown(&path)));
                self.error = Some(format!("{}: {}", shown(&path), write_words(&e)));
                return;
            }
        };
        self.remember(&path);
        self.list_files();
        // (what saves itself is not talked about)
        if pressed {
            let words = tr(&format!("Saved to {}", place(&path)));
            self.files.shown = Some((words.clone(), path.clone()));
            self.status = words;
        }
        // (another game was opened while this one was written: its file is written, and is not the open game's)
        if w.project != self.work.project {
            return;
        }
        match &mut self.file {
            Some(f) => (f.path, f.head, f.picture, f.clip, f.seal, f.copy) = (path, w.head, w.picture, w.clip, w.seal, false),
            None => self.file = Some(GameFile { path, head: w.head, picture: w.picture, clip: w.clip, seal: w.seal, local: false, assets: BTreeMap::new(), over: None, wanted: false, waits: false, opened: false, copy: false, ours: false }),
        }
        if self.file.as_ref().is_some_and(|f| f.local && !f.opened) {
            self.sealed(&self.file.as_ref().unwrap().path.clone(), w.seal);
        }
        // a game in its file alone: what was written is saved (what was changed since is not)
        if self.file_only() {
            let (files, dirty) = (&self.work.files, &mut self.work.dirty);
            dirty.retain(|n| files.get(n).is_some_and(|d| w.files.get(n) != Some(d)));
            self.work.taken.retain(|n| w.files.contains_key(n));
        }
    }

    /// The file of a game that was made here ended like this when it was written.
    pub fn sealed(&mut self, path: &Path, seal: [u8; 32]) {
        let Some(p) = path.to_str() else { return };
        self.prefs.sealed.insert(p.to_string(), hex(&seal));
        if self.prefs.sealed.len() > 500 {
            self.prefs.sealed.retain(|p, _| Path::new(p).is_file());
        }
        self.save_prefs();
    }

    /// Takes a file to the front of the remembered ones.
    fn remember(&mut self, path: &Path) {
        let Some(p) = path.to_str().map(String::from) else { return };
        self.prefs.files.retain(|f| *f != p);
        self.prefs.files.insert(0, p);
        self.prefs.files.truncate(RECENT);
        self.save_prefs();
    }

    /// Reads the list of save files to choose from: the remembered ones, then those of the folder, the latest first.
    pub fn list_files(&mut self) {
        let (dir, recent) = (files_dir(), self.prefs.files.clone());
        self.jobs.spawn(move || {
            let mut paths: Vec<PathBuf> = recent.into_iter().map(PathBuf::from).collect();
            let mut there: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(&dir)
                .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case(pxs_pxge::EXTENSION))).collect::<Vec<_>>())
                .unwrap_or_default()
                .into_iter()
                .filter_map(|p| Some((p.metadata().ok()?.modified().ok()?, p)))
                .collect();
            there.sort_by(|a, b| b.cmp(a));
            for (_, p) in there.into_iter().take(LISTED) {
                if !paths.contains(&p) {
                    paths.push(p);
                }
            }
            Msg::Files(paths.into_iter().filter(|p| p.is_file()).map(|path| Seen { head: pxs_pxge::peek_file(&path).ok().map(|(h, p)| (h, Still::of(&p))), path }).collect())
        });
    }

    pub fn files_seen(&mut self, seen: Vec<Seen>) {
        self.files.rows = seen
            .into_iter()
            .map(|s| match s.head {
                Some((head, still)) => Row { name: if head.name.is_empty() { shown(&s.path) } else { head.name }, project: head.project, saved: head.saved, still: still.map(Rc::new), path: s.path },
                None => Row { name: shown(&s.path), project: String::new(), saved: 0, still: None, path: s.path },
            })
            .collect();
        self.files.read = true;
        self.wall.again();
    }

    /// Opens the system's file chooser, to open a file or to say where to save one. It runs beside the app; what it
    /// brings comes back as a message. A test never opens one.
    pub fn choose(&mut self, save: bool, parent: &eframe::Frame) {
        if self.files.picking || cfg!(test) {
            return;
        }
        let folder = files_dir();
        let folder = if folder.is_dir() { folder } else { folder.parent().map(Path::to_path_buf).unwrap_or(folder) };
        let mut dialog = rfd::FileDialog::new().add_filter(tr("pixelart.studio game"), &[pxs_pxge::EXTENSION]).set_directory(folder).set_parent(parent);
        dialog = dialog.set_title(tr(if save { "Save to file" } else { "Open file" }));
        if let (true, Some(name)) = (save, &self.files.save_to) {
            dialog = dialog.set_file_name(format!("{}.{}", file_stem(name), pxs_pxge::EXTENSION));
        }
        self.files.picking = true;
        let (tx, ctx) = self.jobs.sender();
        std::thread::spawn(move || {
            let began = Instant::now();
            let path = if save { dialog.save_file() } else { dialog.pick_file() };
            // (a Linux without a chooser, neither the desktop's portal nor zenity: it is back at once with nothing)
            let none_here = path.is_none() && cfg!(all(unix, not(target_os = "macos"))) && began.elapsed() < Duration::from_millis(250);
            let _ = tx.send(Msg::Picked { save, path, none_here });
            ctx.request_repaint();
        });
    }

    /// The system's chooser is back.
    pub fn picked(&mut self, save: bool, path: Option<PathBuf>, none_here: bool) {
        self.files.picking = false;
        match path {
            Some(path) if save => {
                self.files.save_to = None;
                self.files.pressed = true;
                self.save_to_file(path);
            }
            Some(path) => self.open_file(path),
            None if none_here => self.status = tr(&format!("This system has no file chooser. Drop the file onto the window, or put it into {}", place(&files_dir()))),
            None => {}
        }
    }

    /// Files dropped onto the window: the first is opened. While one hangs over it, the window says what a drop does.
    pub fn take_drops(&mut self, ctx: &egui::Context) {
        let (dropped, hovering) = ctx.input(|i| (i.raw.dropped_files.first().map(|f| f.path().to_path_buf()), !i.raw.hovered_files.is_empty()));
        if let Some(path) = dropped {
            self.open_file(path);
        }
        if hovering {
            let rect = ctx.content_rect();
            let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("drop")));
            p.rect_filled(rect, 0.0, theme::GROUND.gamma_multiply(0.9));
            p.text(rect.center(), egui::Align2::CENTER_CENTER, tr("Let go: your game opens here."), egui::FontId::new(40.0, theme::black()), theme::INK.now());
        }
    }

    // --- what is shown

    /// Over the page: "Save to file", and the question before a file is written over.
    pub fn file_windows(&mut self, ctx: &egui::Context) {
        let frame = theme::over();
        if let Some(mut name) = self.files.save_to.clone() {
            let folder = files_dir();
            let (mut go, mut close) = (false, false);
            egui::Modal::new(egui::Id::unique("save-to-file")).frame(frame).show(ctx, |ui| {
                ui.set_width(520.0);
                ui.label(bold("Save to file", 18.0));
                ui.label(muted("One file holds the whole game. Keep it, copy it, send it: the Engine opens it again on any computer."));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut name).char_limit(80).desired_width(380.0));
                    ui.label(muted(format!(".{}", pxs_pxge::EXTENSION)));
                });
                ui.label(muted(format!("Folder: {}", place(&folder))));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    go = gold(ui, "Save").clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if plain(ui, "Choose another place…").clicked() {
                        self.files.choose = Some(true);
                    }
                    close = plain(ui, "Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape));
                });
            });
            if go && !file_stem(&name).is_empty() {
                self.files.save_to = None;
                self.files.pressed = true;
                self.save_to_file(folder.join(format!("{}.{}", file_stem(&name), pxs_pxge::EXTENSION)));
            } else if close {
                self.files.save_to = None;
            } else if self.files.save_to.is_some() {
                self.files.save_to = Some(name);
            }
        }
        if self.files.send {
            let mut names = self.laid_unsaved();
            let more = names.len().saturating_sub(SENT_NAMED);
            names.truncate(SENT_NAMED);
            let mut names = names.join(", ");
            if more > 0 {
                names += &format!(" {}", tr(&format!("and {more} more")));
            }
            let file = self.file.as_ref().map(|f| shown(&f.path)).unwrap_or_default();
            let (mut go, mut close) = (false, false);
            egui::Modal::new(egui::Id::unique("send-file")).frame(frame).show(ctx, |ui| {
                ui.set_width(520.0);
                ui.label(bold("Save this file over your project?", 18.0));
                ui.label(tr(&format!("{file} differs from your project in: {names}")));
                ui.label(tr("If you save, these files replace your project's own. If the file came from somebody else, look at them first."));
                ui.label(muted("To keep your project as it is, open it from the list instead."));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    go = gold(ui, "Save over it").clicked();
                    close = plain(ui, "Not now").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape));
                });
            });
            if go || close {
                self.files.send = false;
            }
            if go {
                self.work.laid_ok = true;
                self.save();
            }
            return;
        }
        let Some(ask) = &self.files.ask else { return };
        let (path, file) = (ask.path.clone(), shown(&ask.path));
        let words = match &ask.why {
            Why::Changed => tr(&format!("{file} was changed since this game was opened from it or saved to it.")),
            Why::Same(saved) => tr(&format!("{file} holds another save of this game, last saved on {}.", crate::views::day(saved * 1000))),
            Why::Other(Some(game)) => tr(&format!("{file} is the save file of another game: {game}")),
            Why::Other(None) => tr(&format!("{file} is not a save file of this game.")),
        };
        let mut pick = 0;
        egui::Modal::new(egui::Id::unique("save-over")).frame(frame).show(ctx, |ui| {
            ui.set_width(520.0);
            ui.label(bold("Replace this file?", 18.0));
            ui.label(words);
            ui.label(muted(place(&path)));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if plain(ui, "Replace it").clicked() {
                    pick = 1;
                }
                if gold(ui, "Save to another file…").clicked() {
                    pick = 2;
                }
                if plain(ui, "Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    pick = 3;
                }
            });
        });
        if pick > 0 {
            self.files.ask = None;
        }
        match pick {
            1 => self.files.to = Some((path, true)),
            2 => self.ask_save_to(),
            _ => {}
        }
    }
}

// Against a server of the test's own and a data folder of the test's own (builds.rs): nothing of this machine's
// person is read or written, and no file chooser is opened.
#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::builds::tests::{app, until, world, Fake, Harness};
    use crate::link::Wanted;
    use crate::TEST_DIR;
    use egui_kittest::kittest::Queryable;

    /// The app with nobody signed in.
    pub fn signed_out(f: &Fake, wanted: Option<Wanted>) -> Harness {
        TEST_DIR.set(Some(f.dir.clone()));
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1360.0, 860.0)).with_accessibility_check(false).build_eframe(|cc| Editor::new(cc, wanted, None));
        // (the app began with the test's own server, which its settings name, and with nobody signed in it asked
        // it nothing (plugins.rs proves that). From here the address is one no server answers at: whatever asks
        // it fails, as without a network.)
        assert_eq!(h.state().prefs.server, f.at);
        let dead = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        h.state_mut().client = pxs_api::Client::new(&format!("http://{dead}"), None);
        h.run_steps(3);
        assert!(!h.state().signed_in());
        h
    }

    /// Writes the open game to a file and waits for it.
    fn save_to(h: &mut Harness, path: &Path) {
        h.state_mut().save_to_file(path.to_path_buf());
        until(h, "the file is written", |e| !e.files.writing && e.files.to.is_none() && (e.file.as_ref().is_some_and(|f| f.path == path) || e.files.ask.is_some() || e.error.is_some()));
    }

    fn has(bytes: &[u8], what: &str) -> bool {
        bytes.windows(what.len()).any(|w| w == what.as_bytes())
    }

    // A game's file names one picture for many animations: it is read once and shown once for them all. One that says
    // it is larger than the Engine takes is not read at all, and the page says that the game does not start.
    #[test]
    fn a_picture_of_a_file_is_read_once() {
        let f = world();
        let mut h = signed_out(&f, None);
        let picture = |side: u32| pxs_runtime::sheet::Image { w: side, h: side, rgba: vec![7; (side * side * 4) as usize] }.to_png();
        let open = |h: &mut Harness, name: &str, anims: usize| {
            let list: Vec<_> = (0..anims).map(|i| serde_json::json!({"name": format!("a{i}"), "image": "atlas/a.png", "meta": "atlas/a.json"})).collect();
            let game = serde_json::json!({"name": name, "assets": [{"name": "a", "anims": list}, {"name": "b", "anims": [{"name": "default", "image": "atlas/b.png", "meta": "atlas/a.json"}]}]});
            let files = BTreeMap::from([
                ("game.json".to_string(), serde_json::to_vec(&game).unwrap()),
                ("scripts/main.lua".into(), vec![]),
                ("atlas/a.json".into(), br#"{"cell":[16,16]}"#.to_vec()),
                ("atlas/a.png".into(), picture(64)),
                ("atlas/b.png".into(), picture(32)),
            ]);
            let head = Header { engine: pxs_api::VERSION.into(), name: name.into(), created: 1_800_000_000, saved: 1_800_000_000, ..Default::default() };
            let path = f.dir.join(format!("{name}.pxge"));
            pxs_pxge::write_file(&path, &pxs_pxge::write(&pxs_pxge::Game { header: head, picture: vec![], clip: vec![], files }).unwrap()).unwrap();
            h.state_mut().open_file(path);
            h.run_steps(2);
        };
        open(&mut h, "Forty", 40);
        let e = h.state();
        assert_eq!(e.error, None);
        assert_eq!(e.project.as_ref().unwrap().assets[0].moves.len(), 39);
        let shown: std::collections::HashSet<_> = e.tex.iter().filter(|(k, _)| k.starts_with("file:a")).map(|(_, t)| t.handle.id()).collect();
        assert_eq!((e.tex.keys().filter(|k| k.starts_with("file:a")).count(), shown.len()), (40, 1), "one picture on the graphics card for all of them");
        assert_ne!(e.tex["file:b"].handle.id(), e.tex["file:a"].handle.id());

        open(&mut h, "Many", pxs_runtime::sheet::ANIMS_MOST);
        let words = tr("This game has more or larger pictures than the Engine takes: it opens, but it does not start.");
        assert_eq!(h.state().error.as_deref(), Some(words.as_str()));
        h.state_mut().press_play();
        assert!(h.state().play.is_none() && h.state().console.last().unwrap().contains("are the most the Engine takes"), "{:?}", h.state().console);
    }

    // The order: a maker keeps a game as one file, and opens it again without an account and without a network. It
    // runs, is changed and is saved back into its file; nothing but the game is in the file.
    #[test]
    fn a_game_goes_into_a_file_and_comes_back_without_an_account() {
        let f = world();
        let path = f.dir.join("files").join("Moon.pxge");
        let mut h = app(&f);
        // the way into a file stands behind the gear, and its window names the folder and the game
        h.state_mut().view = View::Settings;
        h.run_steps(3);
        h.get_by_label(&tr("Save to file…")).click_accesskit();
        h.run_steps(3);
        assert_eq!(h.state().files.save_to.as_deref(), Some("Moon"));
        assert!(h.query_by_label(&tr("Save to file")).is_some() && h.query_by_label_contains(&place(&f.dir.join("files"))).is_some());
        h.get_by_label(&tr("Cancel")).click();
        h.run_steps(2);
        assert!(h.state().files.save_to.is_none() && !path.exists());
        h.get_by_label(&tr("Save to file…")).click_accesskit();
        h.run_steps(3);
        h.get_by_label(&tr("Save")).click();
        until(&mut h, "the file is written", |e| !e.files.writing && e.files.to.is_none() && e.file.as_ref().is_some_and(|f| f.path == path));
        assert_eq!(h.state().error, None);
        let bytes = std::fs::read(&path).unwrap();
        let game = pxs_pxge::read(&bytes).unwrap();
        assert_eq!(game.files, h.state().game_source().0, "the game as the app has it");
        for name in ["game.json", "scripts/main.lua", "atlas/rock.png", "atlas/rock.json", "atlas/tree.png", "atlas/tree.json"] {
            assert!(game.files.contains_key(name), "{name} is not in the file: {:?}", game.files.keys());
        }
        let head = &game.header;
        assert_eq!((head.name.as_str(), head.project.as_str(), head.maker.as_str(), head.engine.as_str()), ("Moon", "moon", "T", pxs_api::VERSION));
        assert!(head.created > 1_700_000_000 && head.saved == head.created);
        // nothing of the machine or the account: no key, no server, no folder of this machine
        for secret in ["pxs_test", f.at.as_str(), f.dir.to_str().unwrap(), "127.0.0.1", "secrets", "settings"] {
            assert!(!has(&bytes, secret), "{secret} is in the save file");
        }
        assert!(game.files.keys().all(|n| !n.ends_with(".px")));
        assert!(h.state().status.contains("Moon.pxge") && h.query_all_by_label(&tr("Show in folder")).count() > 0, "{}", h.state().status);
        assert_eq!(h.state().prefs.files, [path.to_str().unwrap()]);
        drop(h);

        // another start, nobody signed in, no server: the file is the game
        let mut h = signed_out(&f, None);
        assert!(h.state().view == View::Games && h.query_by_label(&tr("Open a file")).is_some(), "no way to a file on the first page");
        until(&mut h, "the file is on the wall", |e| e.files.rows.iter().any(|r| r.path == path && r.name == "Moon"));
        h.run_steps(2);
        h.query_all_by_label_contains("Moon").next().expect("the file's tile").click();
        until(&mut h, "the game is open", |e| e.file_only() && e.game_open());
        let e = h.state();
        assert_eq!(e.error, None);
        assert_eq!(e.game_source().0, game.files, "the same files, byte for byte");
        assert_eq!(e.project.as_ref().map(|p| (p.name.as_str(), p.assets.len())), Some(("Moon", 2)));
        assert!(e.tex.contains_key("file:rock") && e.tex.contains_key("file:tree") && e.missing_sheets() == 0);
        // (it waits for Play: a file may be a stranger's)
        assert!(e.view == View::Play && e.play.is_none());
        assert!(e.work.dirty.is_empty());
        // (and is the same game to the desktop player as its project's exports)
        assert_eq!(e.game_id(), "moon");
        // (the button on the page: the lower of the two of that name, the other is the tab)
        h.query_all_by_label(&tr("Play")).max_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y)).expect("Play").click();
        h.run_steps(5);
        let play = h.state().play.as_ref().expect("it runs");
        assert_eq!(play.rt.error, None);
        // what it cannot do is said on its Assets page and where its agent is connected, in a sentence and not as an
        // error
        h.state_mut().view = View::Assets;
        h.run_steps(3);
        assert_eq!(h.query_all_by_label(&tr(ALONE)).count(), 1);
        assert!(h.state().error.is_none());
        assert!(h.query_by_label_contains(&tr("Ready-made")).is_none());
        // changed (as typed on the Scripts page) and saved: the file has it, and is still the same game
        assert_eq!(h.state().script, "scripts/main.lua");
        h.state_mut().script_text = "-- by hand\nfunction init() end\n".into();
        h.state_mut().save_script_text();
        h.run_steps(2);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::S);
        until(&mut h, "it is saved", |e| e.work.dirty.is_empty() && !e.files.writing);
        let again = pxs_pxge::read_file(&path).unwrap();
        assert_eq!(again.files["scripts/main.lua"], b"-- by hand\nfunction init() end\n");
        assert_eq!(again.files["atlas/rock.png"], game.files["atlas/rock.png"]);
        assert_eq!((again.header.created, again.header.project.as_str(), again.header.maker.as_str()), (head.created, "moon", "T"));
        assert_ne!(again.header.fingerprint, head.fingerprint);
        // renamed at the top of its page: the name is in game.json and in the file's header
        h.state_mut().rename("file-moon".into(), "Moon Garden".into());
        until(&mut h, "the name is saved", |e| e.work.dirty.is_empty() && !e.files.writing && e.file.as_ref().is_some_and(|f| f.head.name == "Moon Garden"));
        let named = pxs_pxge::read_file(&path).unwrap();
        assert_eq!(named.header.name, "Moon Garden");
        assert!(String::from_utf8_lossy(&named.files["game.json"]).contains("Moon Garden"));
        // nothing was left beside the file, and nothing was unpacked
        let names: Vec<String> = std::fs::read_dir(f.dir.join("files")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        assert_eq!(names, ["Moon.pxge"]);
        drop(h);

        // the app started with the file (a double click): it is open at once
        let mut h = signed_out(&f, Some(Wanted::File(path.clone())));
        until(&mut h, "the game is open", |e| e.file_only() && e.game_open());
        assert_eq!(h.state().game_source().0, named.files);
        // and a second start hands another file to the app that runs
        let other = f.dir.join("files").join("Other.pxge");
        std::fs::copy(&path, &other).unwrap();
        h.state().jobs.sender().0.send(Msg::Linked(Wanted::File(other.clone()))).unwrap();
        until(&mut h, "the other file is open", |e| e.file.as_ref().is_some_and(|f| f.path == other));
    }

    // A file that is cut off, is something else, or is not there says so in words, and nothing changes: not the open
    // game, not the file, not the folder.
    #[test]
    fn a_file_that_does_not_read_changes_nothing() {
        let f = world();
        let dir = f.dir.join("files");
        let mut h = app(&f);
        save_to(&mut h, &dir.join("Moon.pxge"));
        let good = std::fs::read(dir.join("Moon.pxge")).unwrap();
        let before = (h.state().work.files.clone(), h.state().file.as_ref().map(|f| f.seal));
        let cut = dir.join("cut.pxge");
        std::fs::write(&cut, &good[..good.len() * 2 / 3]).unwrap();
        let mut flipped = good.clone();
        flipped[good.len() / 2] ^= 0x10;
        std::fs::write(dir.join("flipped.pxge"), &flipped).unwrap();
        std::fs::write(dir.join("text.pxge"), b"not a game").unwrap();
        for (name, words) in [
            ("cut.pxge", "This save file is damaged or incomplete."),
            ("flipped.pxge", "This save file is damaged or incomplete."),
            ("text.pxge", "This is not a save file of the pixelart.studio Engine."),
            ("none.pxge", "The file could not be read."),
        ] {
            h.state_mut().error = None;
            h.state_mut().open_file(dir.join(name));
            h.run_steps(3);
            let e = h.state();
            assert_eq!(e.error.as_deref(), Some(format!("{name}: {}", tr(words)).as_str()));
            assert!(h.query_by_label_contains(&tr(words)).is_some(), "{words} is not shown");
            assert_eq!(e.project.as_ref().map(|p| p.id.as_str()), Some("moon"));
            assert_eq!((e.work.files.clone(), e.file.as_ref().map(|f| f.seal)), before);
            assert!(e.file.as_ref().is_some_and(|f| f.path == dir.join("Moon.pxge")));
        }
        assert_eq!(std::fs::read(&cut).unwrap(), &good[..good.len() * 2 / 3]);
        assert_eq!(std::fs::read(dir.join("Moon.pxge")).unwrap(), good);
        let mut names: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        names.sort();
        assert_eq!(names, ["Moon.pxge", "cut.pxge", "flipped.pxge", "text.pxge"]);
        assert_eq!(read_words(&pxs_pxge::Error::Newer { version: 2 }), "This file was saved with a newer Engine. Update the Engine to open it.");
        // the same with nobody signed in and nothing open: the words, and the first page as before
        drop(h);
        let mut h = signed_out(&f, Some(Wanted::File(cut.clone())));
        h.run_steps(3);
        assert!(h.state().error.as_deref().is_some_and(|e| e.starts_with("cut.pxge: ")) && h.state().project.is_none() && h.state().file.is_none());
        assert!(h.state().view == View::Games && h.query_by_label_contains(&tr("New game")).is_some());
    }

    // A file that names a project the signed-in maker can open stays that project's: it opens with its cloud save,
    // the file's own files lie over it, and Save writes both. A file of a project that is not the maker's is a game
    // in its file alone.
    #[test]
    fn a_file_of_the_makers_own_project_stays_connected() {
        let f = world();
        let path = f.dir.join("files").join("Moon.pxge");
        let mut h = app(&f);
        save_to(&mut h, &path);
        // the file as somebody changed it elsewhere: another script, and a file the cloud save does not have
        let mut game = pxs_pxge::read_file(&path).unwrap();
        game.files.insert("scripts/main.lua".into(), b"-- from the file\nfunction init() end\n".to_vec());
        game.files.insert("scripts/more.lua".into(), b"return 1\n".to_vec());
        game.header.saved += 60;
        pxs_pxge::write_file(&path, &pxs_pxge::write(&game).unwrap()).unwrap();
        // (the cloud save got a file of its own meanwhile)
        f.w.lock().unwrap().files.insert(("moon".into(), "data/levels.json".into()), b"[]".to_vec());
        h.state_mut().open_project("sun".into());
        until(&mut h, "the other game", |e| e.work.loaded && e.project.as_ref().is_some_and(|p| p.id == "sun"));
        assert!(h.state().file.is_none());
        // (before the list of projects is here, the file waits for it)
        h.state_mut().listed = false;
        h.state_mut().open_file(path.clone());
        assert!(h.state().files.wanted.is_some() && h.state().file.is_none());
        h.state_mut().refresh();
        until(&mut h, "the file is open with its project", |e| e.file.as_ref().is_some_and(|f| f.over.is_none()) && e.work.loaded && e.missing_sheets() == 0);
        let e = h.state();
        assert!(!e.file_only() && e.project.as_ref().is_some_and(|p| p.id == "moon") && e.work.project == "moon");
        assert_eq!(e.work.files["scripts/main.lua"], b"-- from the file\nfunction init() end\n");
        assert_eq!(e.work.files["data/levels.json"], b"[]", "what only the cloud save has stays");
        assert!(e.work.dirty.contains("scripts/main.lua") && e.work.dirty.contains("scripts/more.lua") && !e.work.dirty.contains("data/levels.json"), "{:?}", e.work.dirty);
        assert!(e.status.contains('2'), "{}", e.status);
        assert_eq!(f.w.lock().unwrap().files[&("moon".to_string(), "scripts/main.lua".to_string())], b"-- moon\nfunction init() end\n", "nothing is sent before Save");
        assert!(e.play.is_none());
        // (the first save names what the file would put over the project, and sends nothing before the yes)
        let script = |f: &crate::builds::tests::Fake| f.w.lock().unwrap().files[&("moon".to_string(), "scripts/main.lua".to_string())].clone();
        let on_disk = std::fs::read(&path).unwrap();
        for (press, sent) in [("Not now", false), ("Save over it", true)] {
            h.state_mut().save();
            h.run_steps(3);
            assert!(h.query_by_label("Moon.pxge differs from your project in: scripts/main.lua, scripts/more.lua").is_some(), "nothing is asked");
            assert!(!h.state().work.saving && script(&f) == b"-- moon\nfunction init() end\n" && std::fs::read(&path).unwrap() == on_disk);
            h.get_by_label(&tr(press)).click();
            h.run_steps(3);
            assert!(!h.state().files.send && h.state().work.laid_ok == sent);
        }
        until(&mut h, "both are saved", |e| e.work.dirty.is_empty() && !e.work.saving && !e.files.writing && e.file.as_ref().is_some_and(|f| !f.wanted));
        assert_eq!(f.w.lock().unwrap().files[&("moon".to_string(), "scripts/more.lua".to_string())], b"return 1\n");
        assert_eq!(script(&f), b"-- from the file\nfunction init() end\n");
        // (the next one is a save like any other)
        h.state_mut().set_file("scripts/more.lua", b"return 2\n".to_vec());
        h.state_mut().save();
        assert!(!h.state().files.send);
        until(&mut h, "it is saved", |e| e.work.dirty.is_empty() && !e.work.saving && !e.files.writing && e.file.as_ref().is_some_and(|f| !f.wanted));
        let saved = pxs_pxge::read_file(&path).unwrap();
        assert_eq!(saved.files, h.state().game_source().0);
        assert!(saved.files.contains_key("data/levels.json") && saved.files.contains_key("atlas/rock.png"));
        assert_eq!((saved.header.project.as_str(), saved.header.created), ("moon", game.header.created));

        // a file that names a project the maker cannot open: a game in its file alone, whoever is signed in
        let mut strange = pxs_pxge::read_file(&path).unwrap();
        strange.header.project = "venus".into();
        strange.header.name = "Venus".into();
        strange.files.insert("game.json".into(), br#"{"name":"Venus","width":64,"height":32}"#.to_vec());
        let other = f.dir.join("files").join("Venus.pxge");
        pxs_pxge::write_file(&other, &pxs_pxge::write(&strange).unwrap()).unwrap();
        h.state_mut().open_file(other.clone());
        h.run_steps(3);
        let e = h.state();
        assert!(e.file_only() && e.project.as_ref().is_some_and(|p| p.id == "file-venus" && p.name == "Venus"), "{:?}", e.error);
        // (nothing of it goes to the server: a change is saved into its file alone)
        let sent = f.w.lock().unwrap().files.len();
        h.state_mut().set_file("scripts/main.lua", b"-- venus\n".to_vec());
        h.state_mut().save();
        until(&mut h, "it is saved", |e| e.work.dirty.is_empty() && !e.files.writing);
        assert_eq!(f.w.lock().unwrap().files.len(), sent);
        assert_eq!(pxs_pxge::read_file(&other).unwrap().files["scripts/main.lua"], b"-- venus\n");
        assert_eq!(pxs_pxge::read_file(&other).unwrap().header.project, "venus");
        // the maker's own games are a click away, and the file game goes when one is opened
        h.state_mut().view = View::Games;
        h.run_steps(3);
        h.query_all_by_label_contains("Sun").next().expect("the game on the wall").click();
        until(&mut h, "the other game", |e| e.work.loaded && e.project.as_ref().is_some_and(|p| p.id == "sun"));
        assert!(h.state().file.is_none() && !h.state().tex.keys().any(|k| k.starts_with("file:")));
    }

    // A game opened from a file may be a stranger's: until the maker pressed Play once nothing runs it, neither a save
    // (for the file's picture) nor the Share page (for the cover), an export, a post, the local MCP or a start of the
    // game by the Engine itself. What needs a run says so; after the press all of it works.
    #[test]
    fn nothing_runs_a_game_from_a_file_before_play() {
        use crate::mcp::{answer, Ask as Mcp};
        let f = world();
        let path = f.dir.join("files").join("Venus.pxge");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        // (the game's own draw() makes the picture red: a red picture was made by running it)
        let files = BTreeMap::from([("game.json".to_string(), br#"{"name":"Venus","width":64,"height":32}"#.to_vec()), ("scripts/main.lua".into(), b"function draw() gfx.clear('#ff0000') end".to_vec())]);
        let head = Header { engine: pxs_api::VERSION.into(), name: "Venus".into(), created: 1_800_000_000, saved: 1_800_000_000, ..Default::default() };
        pxs_pxge::write_file(&path, &pxs_pxge::write(&pxs_pxge::Game { header: head, picture: vec![], clip: vec![], files }).unwrap()).unwrap();
        let mut h = app(&f);
        h.state_mut().open_file(path.clone());
        h.run_steps(3);
        assert!(h.state().file_only() && h.state().waits_for_play());
        assert_eq!(h.state().game_id(), "file-1800000000");
        let save = |h: &mut Harness, text: &str| {
            h.state_mut().set_file("notes.json", text.as_bytes().to_vec());
            h.state_mut().save();
            until(h, "it is saved", |e| e.work.dirty.is_empty() && !e.files.writing);
            pxs_pxge::peek_file(&path).unwrap().1
        };
        assert!(save(&mut h, "{}").is_empty(), "the save ran the game for its picture");
        h.state_mut().view = View::Share;
        h.run_steps(5);
        let of_it = |e: &Editor| e.cover.as_ref().is_some_and(|c| c.project == e.work.project);
        assert!(!of_it(h.state()), "the Share page runs the game for its cover");
        // (somebody else's game: one sentence, and nothing to share with, before it ran as after)
        assert!(h.state().next_step() == crate::share::Step::NotOurs && h.query_by_label(&tr("I have read the rules, and that is how it is.")).is_none());
        h.state_mut().publish();
        assert!(!h.state().publishing && h.state().error == Some(tr(WAITS)));
        h.state_mut().error = None;
        h.state_mut().view = View::Export;
        h.run_steps(3);
        assert_eq!(h.query_all_by_label(&tr(WAITS)).count(), 1);
        h.state_mut().prefs.targets = ["web".to_string()].into();
        h.state_mut().export();
        assert!(!h.state().exporting && h.state().export_log == [tr(WAITS)]);
        for ask in [Mcp::Source, Mcp::Run] {
            let said = answer(h.state_mut(), ask).err().expect("the MCP runs nothing");
            assert!(said.contains("before the maker pressed Play once"), "{said}");
        }
        assert!(answer(h.state_mut(), Mcp::Game).is_ok(), "reading runs nothing");
        h.state_mut().view = View::Play;
        h.run_steps(5);
        assert!(h.state().play.is_none());
        // (nor does its title page: it shows a scene of ours, and no picture the game drew)
        std::thread::sleep(std::time::Duration::from_millis(100));
        h.run_steps(5);
        assert!(h.state().show.clip().is_none() && !h.state().show.empty() && !of_it(h.state()));

        h.query_all_by_label(&tr("Play")).max_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y)).expect("Play").click();
        h.run_steps(5);
        assert!(h.state().play.is_some() && !h.state().waits_for_play());
        let picture = pxs_runtime::sheet::Image::from_png(&save(&mut h, "[]")).expect("the file has a picture now");
        assert_eq!(picture.rgba[..3], [255, 0, 0]);
        assert!(answer(h.state_mut(), Mcp::Source).is_ok());
        // (and somebody else's game is not shared from here at all: one sentence, and nothing to press)
        h.state_mut().view = View::Share;
        h.run_steps(3);
        assert!(h.state().next_step() == crate::share::Step::NotOurs && h.query_all_by_label(&tr(NO_PROJECT)).count() == 1);
        assert!(h.query_by_label(&tr("I have read the rules, and that is how it is.")).is_none());
        h.state_mut().publish();
        assert!(!h.state().publishing && h.state().post_said.as_ref().is_some_and(|s| s.refused && s.lines == [NO_PROJECT]), "a game without a project was posted");
        h.state_mut().export();
        until(&mut h, "it is exported", |e| !e.exporting);
        assert!(h.state().export_log.iter().any(|l| l.contains("venus-0.1.0-web.zip")), "{:?}", h.state().export_log);
        // (opened anew, it waits again)
        h.state_mut().open_file(path.clone());
        h.run_steps(5);
        assert!(h.state().waits_for_play() && h.state().play.is_none());
    }

    // The sign-in opens the page the server names: a web page, and no file or program of this computer.
    #[test]
    fn the_sign_in_opens_only_a_web_page() {
        let f = world();
        let mut h = signed_out(&f, None);
        for bad in ["file:///etc/passwd", "javascript:alert(1)", "steam://run/1", "/usr/bin/true", "https://a.example/ --flag", ""] {
            h.state_mut().error = None;
            let c = pxs_api::Connect { code: "AB-12".into(), verify_url: bad.into(), poll_token: "t".into(), interval: 2, expires_in: 600 };
            h.state().jobs.sender().0.send(Msg::ConnectStarted(Ok(c))).unwrap();
            h.run_steps(3);
            assert!(h.state().signin.is_none() && h.state().error.as_deref().is_some_and(|e| e.contains("no web page")), "{bad}: {:?}", h.state().error);
        }
    }

    // Never over another game's file, or over one somebody else wrote since, without a yes.
    #[test]
    fn a_file_is_not_written_over_without_a_yes() {
        let f = world();
        let path = f.dir.join("files").join("Moon.pxge");
        let mut h = app(&f);
        save_to(&mut h, &path);
        let moon = std::fs::read(&path).unwrap();
        // the same game again, to the same place: no question (it is its own file)
        h.state_mut().save_to_file(path.clone());
        until(&mut h, "written again", |e| !e.files.writing && e.files.to.is_none());
        assert!(h.state().files.ask.is_none() && h.state().error.is_none());
        let moon = { let now = std::fs::read(&path).unwrap(); assert_eq!(pxs_pxge::read(&now).unwrap().files, pxs_pxge::read(&moon).unwrap().files); now };
        // another game to that place: asked, and nothing written
        h.state_mut().open_project("sun".into());
        until(&mut h, "the other game", |e| e.work.loaded && e.project.as_ref().is_some_and(|p| p.id == "sun"));
        save_to(&mut h, &path);
        assert_eq!(h.state().files.ask.as_ref().map(|a| a.why.clone()), Some(Why::Other(Some("Moon".into()))));
        assert!(h.state().file.is_none());
        assert_eq!(std::fs::read(&path).unwrap(), moon);
        h.run_steps(2);
        assert!(h.query_by_label(&tr("Replace this file?")).is_some());
        h.get_by_label(&tr("Cancel")).click();
        h.run_steps(3);
        assert!(h.state().files.ask.is_none() && h.state().file.is_none());
        assert_eq!(std::fs::read(&path).unwrap(), moon);
        // a file that is no save file at all
        let note = f.dir.join("files").join("note.pxge");
        std::fs::write(&note, b"my notes, not a game").unwrap();
        save_to(&mut h, &note);
        assert_eq!(h.state().files.ask.as_ref().map(|a| a.why.clone()), Some(Why::Other(None)));
        assert_eq!(std::fs::read(&note).unwrap(), b"my notes, not a game");
        // with a yes it is written, and is the game's file from then on
        h.run_steps(2);
        h.get_by_label(&tr("Replace it")).click();
        until(&mut h, "written", |e| e.file.as_ref().is_some_and(|f| f.path == note) && !e.files.writing);
        assert_eq!(pxs_pxge::read_file(&note).unwrap().header.name, "Sun");
        // somebody else writes the game's file meanwhile (another computer's copy, synced in): Save asks
        let mut theirs = pxs_pxge::read_file(&note).unwrap();
        theirs.files.insert("scripts/theirs.lua".into(), b"return 2\n".to_vec());
        let theirs = pxs_pxge::write(&theirs).unwrap();
        pxs_pxge::write_file(&note, &theirs).unwrap();
        assert_eq!(h.state().script, "scripts/main.lua");
        h.state_mut().script_text = "-- mine\n".into();
        h.state_mut().save_script_text();
        h.state_mut().save();
        until(&mut h, "it asks", |e| e.files.ask.is_some());
        assert_eq!(h.state().files.ask.as_ref().map(|a| a.why.clone()), Some(Why::Changed));
        assert_eq!(std::fs::read(&note).unwrap(), theirs);
        // "Save to another file…" leads to the window, and the other file is left alone
        h.run_steps(2);
        h.get_by_label(&tr("Save to another file…")).click();
        h.run_steps(3);
        assert!(h.state().files.ask.is_none() && h.state().files.save_to.is_some());
        h.state_mut().files.save_to = None;
        h.state_mut().save_to_file(f.dir.join("files").join("Sun 2"));
        until(&mut h, "written with its ending", |e| !e.files.writing && e.file.as_ref().is_some_and(|f| f.path.ends_with("Sun 2.pxge")));
        assert_eq!(std::fs::read(&note).unwrap(), theirs);
        let second = f.dir.join("files").join("Sun 2.pxge");
        assert_eq!(pxs_pxge::read_file(&second).unwrap().files["scripts/main.lua"], b"-- mine\n");
        // another save of this same game, with other contents, at another place: asked too (it may be the newer one)
        save_to(&mut h, &note);
        let saved = pxs_pxge::read(&theirs).unwrap().header.saved;
        assert_eq!(h.state().files.ask.as_ref().map(|a| a.why.clone()), Some(Why::Same(saved)));
        assert_eq!(std::fs::read(&note).unwrap(), theirs);
        assert!(h.state().file.as_ref().is_some_and(|f| f.path == second));
        h.run_steps(2);
        assert!(h.query_by_label_contains("note.pxge holds another save of this game, last saved on ").is_some());
        h.get_by_label(&tr("Cancel")).click();
        h.run_steps(3);
        // a copy of the game as it is now: nothing would be lost, so nothing is asked
        let third = f.dir.join("files").join("Sun 3.pxge");
        std::fs::copy(&second, &third).unwrap();
        save_to(&mut h, &third);
        assert!(h.state().files.ask.is_none() && h.state().file.as_ref().is_some_and(|f| f.path == third));
        assert_eq!(std::fs::read(&note).unwrap(), theirs);
    }

    // A file dropped onto the window is opened as a chosen one is, with nobody signed in; one that is no save file
    // says so and leaves the open game as it is.
    #[test]
    fn a_file_dropped_onto_the_window_is_opened() {
        #[derive(Debug)]
        struct Dropped(PathBuf);
        impl egui::DroppedFile for Dropped {
            fn path(&self) -> &Path {
                &self.0
            }
            fn bytes(&self) -> Result<Vec<u8>, String> {
                std::fs::read(&self.0).map_err(|e| e.to_string())
            }
        }
        let f = world();
        let path = f.dir.join("files").join("Moon.pxge");
        let mut h = app(&f);
        save_to(&mut h, &path);
        drop(h);
        let mut h = signed_out(&f, None);
        assert!(h.state().project.is_none());
        // (while it hangs over the window, the window is drawn with its veil)
        h.input_mut().hovered_files.push(egui::HoveredFile { path: Some(path.clone()), ..Default::default() });
        h.run_steps(2);
        h.input_mut().hovered_files.clear();
        h.input_mut().dropped_files.push(std::sync::Arc::new(Dropped(path.clone())));
        h.run_steps(3);
        assert!(h.state().file_only() && h.state().file.as_ref().is_some_and(|f| f.path == path));
        assert_eq!(h.state().project.as_ref().map(|p| p.name.as_str()), Some("Moon"));
        assert_eq!(h.state().error, None);
        let note = f.dir.join("holiday.png");
        std::fs::write(&note, b"a picture, not a game").unwrap();
        h.input_mut().dropped_files.push(std::sync::Arc::new(Dropped(note)));
        h.run_steps(3);
        assert_eq!(h.state().error.as_deref(), Some(format!("holiday.png: {}", tr("This is not a save file of the pixelart.studio Engine.")).as_str()));
        assert!(h.state().file.as_ref().is_some_and(|f| f.path == path));
    }

    // A coding agent works on a game that lives in its file as on any other: through the Engine's MCP on this
    // machine it sees the game with its sheets, writes a script, and the file on disk has it. Nobody is signed in
    // and no server is there.
    #[test]
    fn an_agent_works_on_a_file_game_through_the_mcp() {
        use std::io::{Read, Write};
        fn call(h: &mut Harness, name: &str, args: serde_json::Value) -> serde_json::Value {
            let (address, header) = h.state().mcp.address().expect("the MCP listens");
            let host = address.trim_start_matches("http://").trim_end_matches("/mcp").to_string();
            let body = serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}}).to_string();
            // (the Engine answers on its own thread, the one this test steps: the request waits on another)
            let asked = std::thread::spawn(move || {
                let mut s = std::net::TcpStream::connect(&host).unwrap();
                write!(s, "POST /mcp HTTP/1.1\r\nHost: {host}\r\n{header}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
                let mut out = String::new();
                s.read_to_string(&mut out).unwrap();
                out
            });
            until(h, "the MCP answers", |_| asked.is_finished());
            let out = asked.join().unwrap();
            assert!(out.starts_with("HTTP/1.1 200"), "{out}");
            serde_json::from_str::<serde_json::Value>(out.split_once("\r\n\r\n").unwrap().1).unwrap()["result"].clone()
        }
        let text = |v: &serde_json::Value| v["content"].as_array().map(|c| c.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("\n")).unwrap_or_default();
        let f = world();
        let path = f.dir.join("files").join("Moon.pxge");
        let mut h = app(&f);
        save_to(&mut h, &path);
        drop(h);
        let mut h = signed_out(&f, Some(Wanted::File(path.clone())));
        until(&mut h, "the game is open", |e| e.file_only() && e.game_open());
        assert!(!h.state().mcp.on(), "it listens before anybody asked for it");
        // (the page that connects one lets it in while it is open)
        h.state_mut().view = View::Connect;
        h.run_steps(3);
        assert!(h.state().mcp.on() && !h.state().prefs.mcp);
        h.get_by_label(&tr("Open Claude")).click_accesskit();
        h.run_steps(4);
        assert!(h.state().mcp.on());
        let game = call(&mut h, "game", serde_json::json!({}));
        assert!(game["isError"] != true && text(&game).contains("Moon") && text(&game).contains("scripts/main.lua"), "{game}");
        // (a file may be a stranger's: its text is marked as data)
        assert!(text(&game).starts_with("The open game came from a save file"), "{game}");
        let sheet = call(&mut h, "read", serde_json::json!({ "path": "atlas/rock.json" }));
        assert!(sheet["isError"] != true && text(&sheet).contains("cell"), "{sheet}");
        let new = "-- by the agent\nfunction init() end\nfunction update(dt) end\nfunction draw() gfx.clear() end\n";
        // (what is in it already the agent reads before it writes over it)
        let unread = call(&mut h, "write", serde_json::json!({ "path": "scripts/main.lua", "text": new }));
        assert!(unread["isError"] == true && text(&unread).contains("you have not read it"), "{unread}");
        call(&mut h, "read", serde_json::json!({ "path": "scripts/main.lua" }));
        let wrote = call(&mut h, "write", serde_json::json!({ "path": "scripts/main.lua", "text": new }));
        assert!(wrote["isError"] != true, "{wrote}");
        until(&mut h, "the file is written", |e| e.work.dirty.is_empty() && !e.files.writing && e.file.as_ref().is_some_and(|f| !f.wanted));
        assert_eq!(h.state().error, None);
        assert_eq!(pxs_pxge::read_file(&path).unwrap().files["scripts/main.lua"], new.as_bytes());
    }

    #[test]
    fn names_for_files_and_folders() {
        assert_eq!(file_stem("Moon Garden"), "Moon Garden");
        assert_eq!(file_stem("a/b\\c:d*e?f\"g<h>i|j"), "a-b-c-d-e-f-g-h-i-j");
        assert_eq!(file_stem(" ..hidden. "), "hidden");
        assert_eq!(file_stem("///"), "---");
        assert_eq!(file_stem(""), "game");
        // a path is shown whole, the person's home as "~" (Unix)
        assert_eq!(place(Path::new("/nowhere/at all/Moon.pxge")), "/nowhere/at all/Moon.pxge");
        if let Some(home) = std::env::var_os("HOME").filter(|h| cfg!(unix) && !h.is_empty()) {
            assert_eq!(place(&PathBuf::from(&home).join("Documents/Moon.pxge")), "~/Documents/Moon.pxge");
            assert_eq!(place(Path::new(&home)), "~");
        }
        assert_eq!(clean("two\nlines \u{202e}turned", 200), "twolines turned");
        assert_eq!(clean("ääää", 5), "ää");
        assert!(is_asset("atlas/rock.json") && is_asset("models/rock.pxm") && is_asset("cover.png") && !is_asset("scripts/main.lua") && !is_asset("sounds/a.ogg"));
        let h = |project: &str, created| Header { project: project.into(), created, ..Default::default() };
        assert!(same_game(&h("moon", 1), &h("moon", 2)) && !same_game(&h("moon", 1), &h("sun", 1)));
        assert!(same_game(&h("", 7), &h("", 7)) && !same_game(&h("", 7), &h("", 8)) && !same_game(&h("", 7), &h("moon", 7)));
        // a large picture becomes a small one, and what is no picture is none
        let big = pxs_runtime::sheet::Image { w: 2000, h: 1000, rgba: vec![200; 2000 * 1000 * 4] }.to_png();
        let s = pxs_runtime::sheet::Image::from_png(&small(big).unwrap()).unwrap();
        assert_eq!((s.w, s.h), (500, 250));
        assert_eq!(small(b"no picture".to_vec()), None);
    }
}
