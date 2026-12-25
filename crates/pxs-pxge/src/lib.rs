//! A game's save file (`.pxge`): the whole game of the pixelart.studio Engine in one file, which its maker keeps,
//! copies, sends and opens again in the Engine. The format is FORMAT.md beside this crate; the two change together.
//!
//! A file may come from a stranger. `read` trusts nothing in it: every length is checked against the bytes that are
//! there and against `limits` before anything is unpacked, every name is a file inside the game's folder and of a
//! kind a game has, and what is unpacked must be what the seal and the fingerprint say. A file that does not hold is
//! an `Error` in words, never a panic. Nothing here unpacks a game onto a disk: an opened game is in memory, by name.
//!
//! A save file never holds `.px` source (`check_name` takes no such name), and nothing of the machine or the person
//! at it: no key, no session, no path, no mail address. `write` gets only what it is given, a `Game`.

pub mod clip;
pub mod show;

use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

/// The first bytes of every save file: the name, then a line end of each kind and a stop, as PNG has them, so that a
/// file changed by a transfer as text is known at once.
pub const MAGIC: [u8; 8] = *b"PXGE\r\n\x1a\n";
/// The format this crate writes, and the latest it reads. (Version 1 is the same without a clip.)
pub const VERSION: u32 = 2;
/// The end of a save file's name, without the dot.
pub const EXTENSION: &str = "pxge";
/// What the system calls the kind of file (packaging/linux).
pub const MIME: &str = "application/x-pixelart-studio-game";
/// The bytes of the seal at the end.
pub const SEAL: usize = 32;

/// What a save file may hold at most. The reader refuses what is over; the writer never writes it.
pub mod limits {
    /// the file itself, and all of the game's files together once unpacked
    pub const FILE: u64 = 512 << 20;
    pub const UNPACKED: u64 = 512 << 20;
    /// how many files a game has
    pub const ENTRIES: usize = 4096;
    /// the bytes of a file's name with its folders
    pub const NAME: usize = 200;
    /// the kinds of files a game has, by the end of their names, and the bytes one of each may have: scripts, data
    /// (game.json, sheet data, the game's own), pictures (sheets, the maker's own), compiled models, sounds and music
    pub const KINDS: [(&str, u64); 7] = [(".lua", 512 << 10), (".json", 2 << 20), (".png", 16 << 20), (".pxm", 4 << 20), (".wav", 10 << 20), (".ogg", 25 << 20), (".mp3", 25 << 20)];
    /// a picture among the game's files (`.png`), as its own head says: its width and height, its pixels, and the
    /// pixels of all of them together (a PNG of a few bytes can name a picture of gigabytes: who opens it would have
    /// to make room for that)
    pub const SIDE: u32 = 16_384;
    pub const PIXELS: u64 = 64_000_000;
    pub const ALL_PIXELS: u64 = 256_000_000;
    /// the picture in the header: its bytes as a PNG, and its width and height in pixels
    pub const PICTURE: usize = 1 << 20;
    pub const PICTURE_SIDE: u32 = 1024;
    /// the clip: its bytes; its pictures' width and height, and their pixels; its colours; how many cuts it has, how
    /// long one is and how long all are together, in steps of 1/60 s; how many keys it names, and a name's bytes
    pub const CLIP: usize = 3 << 20;
    pub const CLIP_SIDE: usize = 1024;
    pub const CLIP_PIXELS: usize = 512 << 10;
    pub const CLIP_COLOURS: usize = 4096;
    pub const CLIP_CUTS: usize = 5;
    pub const CLIP_CUT: u32 = 240;
    pub const CLIP_STEPS: u32 = 900;
    pub const CLIP_KEYS: usize = 16;
    pub const CLIP_KEY: usize = 16;
    /// the header's texts, in bytes
    pub const GAME_NAME: usize = 200;
    pub const ENGINE: usize = 40;
    pub const PROJECT: usize = 64;
    pub const MAKER: usize = 120;
    /// the latest time a header may name: the end of the year 9999
    pub const TIME: i64 = 253_402_300_799;
    /// unpacked bytes one packed byte can stand for at most (DEFLATE's best): a file that claims more is lying
    pub const RATIO: u64 = 1032;
}

/// The bytes at the start that hold the header and its picture at most (`peek`).
pub const HEAD_MOST: usize = MAGIC.len() + 4 + 4 * 2 + limits::ENGINE + limits::GAME_NAME + limits::PROJECT + limits::MAKER + 8 + 8 + 32 + 4 + limits::PICTURE;

/// Why a save file was not read or written, in words for the person (`Display`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// it does not begin as a save file does
    NotASaveFile,
    /// an Engine that knows a later format saved it
    Newer { version: u32 },
    /// cut off, changed on its way, or not put together as the format says; `what` names the place
    Damaged { what: &'static str },
    /// over a limit: what is, and the most it may be
    TooLarge { what: String, most: String },
    /// a name that is no file of a game: outside the game's folder, or of a kind a game does not have
    Name { name: String, why: &'static str },
    /// writing: something of the header does not hold
    Header { what: &'static str },
    /// the system would not read or write the file
    Io(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotASaveFile => write!(f, "This is not a save file of the pixelart.studio Engine (.{EXTENSION})."),
            Error::Newer { .. } => write!(f, "This file was saved with a newer Engine. Update the Engine to open it."),
            Error::Damaged { what } => write!(f, "This save file is damaged or incomplete ({what})."),
            Error::TooLarge { what, most } => write!(f, "{what} is more than a save file takes (at most {most})."),
            Error::Name { name, why } => write!(f, "“{name}” cannot be in a save file: {why}."),
            Error::Header { what } => write!(f, "{what}"),
            Error::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for Error {}

const CUT: Error = Error::Damaged { what: "it ends too early" };

/// What stands at the head of a save file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Header {
    /// the version of the Engine that saved it ("0.1.0-alpha")
    pub engine: String,
    /// the game's name
    pub name: String,
    /// the number of the game's project on pixelart.studio; empty for a game without one
    pub project: String,
    /// the maker's name as the Engine showed it; empty for none, and never a mail address (`maker_name`)
    pub maker: String,
    /// when the game's file was first made and when it was saved last, in seconds since 1970-01-01 UTC
    pub created: i64,
    pub saved: i64,
    /// SHA-256 over the game's files (`fingerprint`): two saves of the same game have the same one
    pub fingerprint: [u8; 32],
}

impl Header {
    /// What stays the same for this game through all its saves: its project's number, or where it has none the moment
    /// its file was first made.
    pub fn game_id(&self) -> String {
        if self.project.is_empty() { format!("file-{}", self.created) } else { self.project.clone() }
    }
}

/// A game as a save file holds it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Game {
    pub header: Header,
    /// a small picture of the game, a PNG; empty for none
    pub picture: Vec<u8>,
    /// a few seconds of the game as it is played (`clip::Clip`); empty for none
    pub clip: Vec<u8>,
    /// the game's files by their names inside the game's folder: game.json, scripts/…, sounds/…, atlas/…, models/…
    pub files: BTreeMap<String, Vec<u8>>,
}

/// The fingerprint of a game's files: SHA-256 over each file in the order of the names (byte by byte), as the length
/// of its name (u16 LE), its name, its length (u32 LE) and its bytes. It does not change with the time of a save.
pub fn fingerprint(files: &BTreeMap<String, Vec<u8>>) -> [u8; 32] {
    let mut h = Sha256::new();
    for (name, data) in files {
        h.update((name.len() as u16).to_le_bytes());
        h.update(name.as_bytes());
        h.update((data.len() as u32).to_le_bytes());
        h.update(data);
    }
    h.finalize().into()
}

/// A hash as it is shown: lower case hex.
pub fn hex(h: &[u8; 32]) -> String {
    h.iter().map(|b| format!("{b:02x}")).collect()
}

/// A name as words may show it, whoever wrote it: plain characters only, and not too many.
fn shown(raw: &[u8]) -> String {
    let mut s: String = raw.iter().take(80).map(|b| if b.is_ascii_graphic() || *b == b' ' { *b as char } else { '?' }).collect();
    if raw.len() > 80 {
        s.push('…');
    }
    s
}

fn size(n: u64) -> String {
    if n >= 1 << 20 { format!("{} MB", n >> 20) } else { format!("{} KB", n >> 10) }
}

/// Names the systems keep for devices: a file called so cannot be made on every one of them.
const DEVICES: [&str; 22] = ["con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9"];

/// Whether a name may be a file of a game in a save file, and the bytes a file of its kind may have. The rule of the
/// cloud save (lower case letters, digits and `_ - . /`, no part beginning with a dot, never `.px`, never under
/// `game/`), and stricter: a kind a game has, no part ending in a dot, no device's name. So a name is always a path
/// that stays inside the game's folder on every system: no `..`, no root, no drive letter, no backslash.
pub fn check_name(name: &str) -> Result<u64, Error> {
    let no = |why: &'static str| Err(Error::Name { name: shown(name.as_bytes()), why });
    if name.is_empty() || name.len() > limits::NAME {
        return no("a name has 1 to 200 bytes");
    }
    if !name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-./".contains(&b)) {
        return no("a name is lower case letters, digits and _ - . /");
    }
    for part in name.split('/') {
        if part.is_empty() || part.starts_with('.') || part.ends_with('.') {
            return no("it is not a path inside the game's folder");
        }
        if DEVICES.contains(&part.split('.').next().unwrap_or("")) {
            return no("a system keeps this name for a device");
        }
    }
    if name.ends_with(".px") {
        return no("px source is never in a save file");
    }
    if name.starts_with("game/") || name.contains("/game/") {
        return no("game/ is the engine's own folder");
    }
    match limits::KINDS.iter().find(|(end, _)| name.ends_with(end)) {
        Some((_, most)) => Ok(*most),
        None => no("it is not a kind of file a game has"),
    }
}

/// No file of a game may be a folder of another ("a.lua" beside "a.lua/b.lua"): on a disk only one of them can be.
fn check_folders<'a>(names: impl Iterator<Item = &'a str> + Clone) -> Result<(), Error> {
    let all: BTreeSet<&str> = names.clone().collect();
    for name in names {
        for (i, _) in name.match_indices('/') {
            if all.contains(&name[..i]) {
                return Err(Error::Name { name: shown(name.as_bytes()), why: "a file and a folder have the same name" });
            }
        }
    }
    Ok(())
}

/// Whether a character may stand in a header's text: none that steers a terminal or turns the text around.
fn plain(c: char) -> bool {
    !c.is_control() && !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
}

/// A maker's name as a save file keeps it: trimmed, and empty when it could be a mail address or does not fit.
pub fn maker_name(name: &str) -> String {
    let name = name.trim();
    if name.contains('@') || name.len() > limits::MAKER || !name.chars().all(plain) { String::new() } else { name.to_string() }
}

/// What does not hold in a header, if anything.
fn check_header(h: &Header) -> Result<(), &'static str> {
    if h.name.len() > limits::GAME_NAME || !h.name.chars().all(plain) {
        return Err("The game's name is longer than 200 bytes or holds characters that are not text.");
    }
    if h.engine.len() > limits::ENGINE || !h.engine.bytes().all(|b| b.is_ascii_graphic()) {
        return Err("The Engine's version does not read as one.");
    }
    if h.project.len() > limits::PROJECT || !h.project.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        return Err("The project's number does not read as one.");
    }
    if h.maker.len() > limits::MAKER || !h.maker.chars().all(plain) {
        return Err("The maker's name is longer than 120 bytes or holds characters that are not text.");
    }
    if !(0..=limits::TIME).contains(&h.created) || !(0..=limits::TIME).contains(&h.saved) {
        return Err("The times are not between 1970 and 9999.");
    }
    Ok(())
}

/// The width and height a PNG names in its head (its signature and IHDR; nothing of it is unpacked). None: no PNG.
pub fn png_size(p: &[u8]) -> Option<(u32, u32)> {
    if p.len() < 33 || &p[..8] != b"\x89PNG\r\n\x1a\n" || &p[12..16] != b"IHDR" {
        return None;
    }
    let side = |at: usize| u32::from_be_bytes([p[at], p[at + 1], p[at + 2], p[at + 3]]);
    Some((side(16), side(20))).filter(|(w, h)| *w > 0 && *h > 0)
}

/// Whether the picture is none, or a PNG that says of itself that it is small.
fn check_picture(p: &[u8]) -> bool {
    p.is_empty() || p.len() <= limits::PICTURE && png_size(p).is_some_and(|(w, h)| w <= limits::PICTURE_SIDE && h <= limits::PICTURE_SIDE)
}

/// A picture among the game's files: a PNG within the limits. `all` counts the pixels of the pictures so far.
fn check_png(name: &str, data: &[u8], all: &mut u64) -> Result<(), Error> {
    let Some((w, h)) = png_size(data) else { return Err(Error::Name { name: shown(name.as_bytes()), why: "it is not a PNG picture" }) };
    let pixels = w as u64 * h as u64;
    *all += pixels;
    if w > limits::SIDE || h > limits::SIDE || pixels > limits::PIXELS {
        return Err(Error::TooLarge { what: name.to_string(), most: format!("{} by {} pixels, {} million in all", limits::SIDE, limits::SIDE, limits::PIXELS / 1_000_000) });
    }
    if *all > limits::ALL_PIXELS {
        return Err(Error::TooLarge { what: "The game's pictures".into(), most: format!("{} million pixels", limits::ALL_PIXELS / 1_000_000) });
    }
    Ok(())
}

/// The kinds whose bytes are packed already: they are stored as they are.
fn packed_already(name: &str) -> bool {
    [".png", ".ogg", ".mp3"].iter().any(|e| name.ends_with(e))
}

/// The game as the bytes of a save file. The same game with the same times gives the same bytes. The header's
/// fingerprint is worked out here, whatever the one given says; a maker's name that could be a mail address is left
/// out. Refused, with nothing written anywhere: a name `check_name` does not take, a `.png` that is no PNG, a game
/// without game.json, anything over a limit.
pub fn write(game: &Game) -> Result<Vec<u8>, Error> {
    let mut head = game.header.clone();
    head.maker = maker_name(&head.maker);
    head.fingerprint = fingerprint(&game.files);
    check_header(&head).map_err(|what| Error::Header { what })?;
    if !check_picture(&game.picture) {
        return Err(Error::Header { what: "The picture is not a PNG of at most 1024 by 1024 pixels and 1 MB." });
    }
    if !game.clip.is_empty() {
        clip::Clip::read(game.clip.as_slice())?;
    }
    if !game.files.contains_key("game.json") {
        return Err(Error::Header { what: "A game has a game.json." });
    }
    if game.files.len() > limits::ENTRIES {
        return Err(Error::TooLarge { what: format!("{} files", game.files.len()), most: format!("{} files", limits::ENTRIES) });
    }
    let (mut total, mut pixels) = (0u64, 0u64);
    for (name, data) in &game.files {
        let most = check_name(name)?;
        if data.len() as u64 > most {
            return Err(Error::TooLarge { what: name.clone(), most: size(most) });
        }
        if name.ends_with(".png") {
            check_png(name, data, &mut pixels)?;
        }
        total += data.len() as u64;
    }
    if total > limits::UNPACKED {
        return Err(Error::TooLarge { what: "The game".into(), most: size(limits::UNPACKED) });
    }
    check_folders(game.files.keys().map(String::as_str))?;

    let mut out = Vec::with_capacity(1024 + game.picture.len() + game.clip.len() + total as usize / 2);
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    for text in [&head.engine, &head.name, &head.project, &head.maker] {
        out.extend_from_slice(&(text.len() as u16).to_le_bytes());
        out.extend_from_slice(text.as_bytes());
    }
    out.extend_from_slice(&head.created.to_le_bytes());
    out.extend_from_slice(&head.saved.to_le_bytes());
    out.extend_from_slice(&head.fingerprint);
    out.extend_from_slice(&(game.picture.len() as u32).to_le_bytes());
    out.extend_from_slice(&game.picture);
    out.extend_from_slice(&(game.clip.len() as u32).to_le_bytes());
    out.extend_from_slice(&game.clip);
    // the directory, then the files' bytes in its order
    let packed: Vec<Option<Vec<u8>>> = game
        .files
        .iter()
        .map(|(name, data)| if packed_already(name) { None } else { Some(miniz_oxide::deflate::compress_to_vec(data, 6)).filter(|z| z.len() < data.len()) })
        .collect();
    out.extend_from_slice(&(game.files.len() as u32).to_le_bytes());
    for ((name, data), z) in game.files.iter().zip(&packed) {
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.push(z.is_some() as u8);
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(z.as_ref().map_or(data.len(), Vec::len) as u32).to_le_bytes());
    }
    for (data, z) in game.files.values().zip(&packed) {
        out.extend_from_slice(z.as_ref().unwrap_or(data));
    }
    let seal: [u8; 32] = Sha256::digest(&out).into();
    out.extend_from_slice(&seal);
    if out.len() as u64 > limits::FILE {
        return Err(Error::TooLarge { what: "The save file".into(), most: size(limits::FILE) });
    }
    Ok(out)
}

/// Bytes read one after the other, never past their end.
struct Cur<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Cur<'a> {
    fn left(&self) -> usize {
        self.b.len() - self.at
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        if n > self.left() {
            return Err(CUT);
        }
        let s = &self.b[self.at..self.at + n];
        self.at += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, Error> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, Error> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Result<u32, Error> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn i64(&mut self) -> Result<i64, Error> {
        Ok(i64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    /// A text of the header: its length, then at most `most` bytes of UTF-8.
    fn text(&mut self, most: usize) -> Result<String, Error> {
        let n = self.u16()? as usize;
        if n > most {
            return Err(Error::Damaged { what: "a text of the header is too long" });
        }
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| Error::Damaged { what: "a text of the header is not text" })
    }
}

/// Whether the bytes begin as a save file does; bytes that end inside the magic are a file cut off.
fn begins(bytes: &[u8]) -> Result<(), Error> {
    if bytes.len() < MAGIC.len() {
        return Err(if MAGIC.starts_with(bytes) { CUT } else { Error::NotASaveFile });
    }
    if bytes[..MAGIC.len()] != MAGIC { Err(Error::NotASaveFile) } else { Ok(()) }
}

/// The version, the header and the picture, from a cursor behind the magic.
fn head(c: &mut Cur) -> Result<(u32, Header, Vec<u8>), Error> {
    let version = c.u32()?;
    if version == 0 {
        return Err(Error::Damaged { what: "no version" });
    }
    if version > VERSION {
        return Err(Error::Newer { version });
    }
    let mut h = Header { engine: c.text(limits::ENGINE)?, name: c.text(limits::GAME_NAME)?, project: c.text(limits::PROJECT)?, maker: c.text(limits::MAKER)?, ..Default::default() };
    h.created = c.i64()?;
    h.saved = c.i64()?;
    h.fingerprint = c.take(32)?.try_into().unwrap();
    if check_header(&h).is_err() {
        return Err(Error::Damaged { what: "the header" });
    }
    // (whatever a file says: a name that could be a mail address is not handed on)
    h.maker = maker_name(&h.maker);
    let n = c.u32()? as usize;
    if n > limits::PICTURE {
        return Err(Error::TooLarge { what: "The picture".into(), most: size(limits::PICTURE as u64) });
    }
    let picture = c.take(n)?.to_vec();
    if !check_picture(&picture) {
        return Err(Error::Damaged { what: "the picture" });
    }
    Ok((version, h, picture))
}

/// The header and the picture of a save file, from its first bytes (`HEAD_MOST` of them are always enough): for a
/// list of files, or a picture in a file browser. The seal is not checked, so this says nothing about the rest.
pub fn peek(start: &[u8]) -> Result<(Header, Vec<u8>), Error> {
    begins(start)?;
    head(&mut Cur { b: start, at: MAGIC.len() }).map(|(_, h, picture)| (h, picture))
}

/// The seal a save file ends with: SHA-256 over every byte before it. None for bytes too short to have one.
pub fn seal(bytes: &[u8]) -> Option<[u8; 32]> {
    bytes.len().checked_sub(SEAL).map(|at| bytes[at..].try_into().unwrap())
}

struct Entry<'a> {
    name: &'a str,
    packed: bool,
    size: usize,
    stored: usize,
}

/// The game in the bytes of a save file, or why they are none. See the crate's words: nothing in them is trusted.
pub fn read(bytes: &[u8]) -> Result<Game, Error> {
    if bytes.len() as u64 > limits::FILE {
        return Err(Error::TooLarge { what: "The save file".into(), most: size(limits::FILE) });
    }
    begins(bytes)?;
    // (the seal first, also for a version this reader does not know: a damaged file is never taken for a newer one)
    let Some(end) = bytes.len().checked_sub(SEAL).filter(|end| *end >= MAGIC.len() + 4) else { return Err(CUT) };
    if Sha256::digest(&bytes[..end]).as_slice() != &bytes[end..] {
        return Err(Error::Damaged { what: "its seal does not match its bytes" });
    }
    let mut c = Cur { b: &bytes[..end], at: MAGIC.len() };
    let (version, header, picture) = head(&mut c)?;
    // (its own head is read here, and what it claims checked; its pictures are made one at a time, when it is played)
    let clip = if version >= 2 {
        let n = c.u32()? as usize;
        if n > limits::CLIP {
            return Err(Error::TooLarge { what: "The clip".into(), most: size(limits::CLIP as u64) });
        }
        c.take(n)?.to_vec()
    } else {
        vec![]
    };
    if !clip.is_empty() {
        clip::Clip::read(clip.as_slice())?;
    }

    // the directory: everything it claims is checked before a byte is unpacked
    let n = c.u32()? as usize;
    if n > limits::ENTRIES {
        return Err(Error::TooLarge { what: format!("{n} files"), most: format!("{} files", limits::ENTRIES) });
    }
    let mut dir: Vec<Entry> = Vec::with_capacity(n);
    let (mut total, mut stored) = (0u64, 0u64);
    for _ in 0..n {
        let len = c.u16()? as usize;
        let raw = c.take(len)?;
        let Ok(name) = std::str::from_utf8(raw) else { return Err(Error::Name { name: shown(raw), why: "a name is lower case letters, digits and _ - . /" }) };
        let most = check_name(name)?;
        if dir.last().is_some_and(|l| l.name >= name) {
            return Err(Error::Damaged { what: "the files are not in the order of their names, or one is there twice" });
        }
        let (method, size_, stored_) = (c.u8()?, c.u32()? as u64, c.u32()? as u64);
        if method > 1 {
            return Err(Error::Damaged { what: "a file is packed in a way this format does not have" });
        }
        if size_ > most {
            return Err(Error::TooLarge { what: name.to_string(), most: size(most) });
        }
        total += size_;
        if total > limits::UNPACKED {
            return Err(Error::TooLarge { what: "The game".into(), most: size(limits::UNPACKED) });
        }
        if (method == 0 && stored_ != size_) || (method == 1 && size_ > stored_.saturating_mul(limits::RATIO)) {
            return Err(Error::Damaged { what: "a file cannot be as large as it says" });
        }
        stored += stored_;
        dir.push(Entry { name, packed: method == 1, size: size_ as usize, stored: stored_ as usize });
    }
    check_folders(dir.iter().map(|e| e.name))?;
    if stored != c.left() as u64 {
        return Err(if stored > c.left() as u64 { CUT } else { Error::Damaged { what: "bytes that belong to no file" } });
    }

    let mut files = BTreeMap::new();
    let mut pixels = 0u64;
    for e in &dir {
        let raw = c.take(e.stored)?;
        let data = if e.packed {
            // (never more than the file said it holds, which was checked against its kind's limit)
            miniz_oxide::inflate::decompress_to_vec_with_limit(raw, e.size).map_err(|_| Error::Damaged { what: "a file does not unpack to what it says" })?
        } else {
            raw.to_vec()
        };
        if data.len() != e.size {
            return Err(Error::Damaged { what: "a file does not unpack to what it says" });
        }
        if e.name.ends_with(".png") {
            check_png(e.name, &data, &mut pixels)?;
        }
        files.insert(e.name.to_string(), data);
    }
    if !files.contains_key("game.json") {
        return Err(Error::Damaged { what: "it holds no game.json" });
    }
    if fingerprint(&files) != header.fingerprint {
        return Err(Error::Damaged { what: "its fingerprint does not match its files" });
    }
    Ok(Game { header, picture, clip, files })
}

fn io(path: &Path, e: std::io::Error) -> Error {
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    Error::Io(format!("{name}: {e}"))
}

/// The bytes of a save file on the disk. Its size is looked at first: a file over the limit, a folder or a device is
/// not read at all.
pub fn load(path: &Path) -> Result<Vec<u8>, Error> {
    let meta = std::fs::metadata(path).map_err(|e| io(path, e))?;
    if !meta.is_file() {
        return Err(Error::NotASaveFile);
    }
    if meta.len() > limits::FILE {
        return Err(Error::TooLarge { what: "The save file".into(), most: size(limits::FILE) });
    }
    let mut out = Vec::with_capacity(meta.len() as usize);
    // (a file that grows while it is read is still read to the limit at most)
    std::fs::File::open(path).map_err(|e| io(path, e))?.take(limits::FILE + 1).read_to_end(&mut out).map_err(|e| io(path, e))?;
    Ok(out)
}

/// A save file on the disk as a game (`load`, then `read`).
pub fn read_file(path: &Path) -> Result<Game, Error> {
    read(&load(path)?)
}

/// The header and the picture of a save file on the disk, reading only its start (`peek`).
pub fn peek_file(path: &Path) -> Result<(Header, Vec<u8>), Error> {
    if !std::fs::metadata(path).map_err(|e| io(path, e))?.is_file() {
        return Err(Error::NotASaveFile);
    }
    let mut start = Vec::new();
    std::fs::File::open(path).map_err(|e| io(path, e))?.take(HEAD_MOST as u64).read_to_end(&mut start).map_err(|e| io(path, e))?;
    peek(&start)
}

/// What stands at a path where a save file is to be written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnDisk {
    /// no file, or an empty one
    Nothing,
    /// a file that ends with these 32 bytes: the seal, if it is a save file
    Sealed([u8; 32]),
    /// something else: a folder, a file too short to be a save file, or one that cannot be read
    Other,
}

/// Looks at what is at `path` now, reading its last bytes only: to tell whether it is still the file this program
/// read or wrote last, before it is written over.
pub fn on_disk(path: &Path) -> OnDisk {
    let meta = match std::fs::metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return OnDisk::Nothing,
        Err(_) => return OnDisk::Other,
        Ok(m) => m,
    };
    if !meta.is_file() {
        return OnDisk::Other;
    }
    if meta.len() == 0 {
        return OnDisk::Nothing;
    }
    if meta.len() < SEAL as u64 {
        return OnDisk::Other;
    }
    let mut seal = [0u8; SEAL];
    let read = (|| {
        let mut f = std::fs::File::open(path)?;
        f.seek(SeekFrom::End(-(SEAL as i64)))?;
        f.read_exact(&mut seal)
    })();
    if read.is_err() { OnDisk::Other } else { OnDisk::Sealed(seal) }
}

/// Writes a save file so that there is never half a one: the bytes go into a new file beside it, reach the disk, and
/// only then take the name. When that fails the file that was there is untouched and nothing is left beside it.
pub fn write_file(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let Some(name) = path.file_name() else { return Err(Error::Io(format!("{}: not the name of a file", path.display()))) };
    let dir = path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let beside = dir.join(format!(".{}.{}-{n}.tmp", name.to_string_lossy(), std::process::id()));
    let done = (|| {
        let mut f = std::fs::File::options().write(true).create_new(true).open(&beside)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&beside, path)
    })();
    if let Err(e) = done {
        let _ = std::fs::remove_file(&beside);
        return Err(io(path, e));
    }
    // (the folder's entry reaches the disk as well, where the system lets a folder be synced)
    #[cfg(unix)]
    if let Ok(d) = std::fs::File::open(dir) {
        let _ = d.sync_all();
    }
    Ok(())
}
