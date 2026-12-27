//! What the scripts of a game are to each other: what each is about (its first comment), what it is for (a kind with a
//! sign of its own, told by its name), whom it loads with `require` and who loads it, and which belong together: as the
//! maker's agent said it (design/files.json, written with the tool `design`, part `files`), or else kind by kind.
//! files.rs shows it.

use pxs_deck::facts::Is;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Where the parts stand that the agent named.
pub const PARTS_FILE: &str = "design/files.json";
/// From how many scripts on it helps the maker to have parts.
pub const MANY: usize = 12;

macro_rules! kinds {
    ($($kind:ident $id:literal $name:literal $colour:literal [$($word:literal)*] [$($row:literal),*])*) => {
        /// What a script is for.
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
        pub enum Kind { $($kind,)* #[default] Plain }
        impl Kind {
            pub const ALL: &'static [Kind] = &[$(Kind::$kind,)* Kind::Plain];
            /// The names the agent gives them by.
            pub const IDS: &'static [&'static str] = &[$($id,)* "page"];
            pub fn id(self) -> &'static str { match self { $(Kind::$kind => $id,)* Kind::Plain => "page" } }
            /// What its files are called together.
            pub fn name(self) -> &'static str { match self { $(Kind::$kind => $name,)* Kind::Plain => "Everything else" } }
            pub fn colour(self) -> u32 { match self { $(Kind::$kind => $colour,)* Kind::Plain => 0xb4b8c8 } }
            /// Its sign: '#' in the colour, '+' in a darker one.
            pub fn sign(self) -> &'static [&'static str] { match self { $(Kind::$kind => &[$($row),*],)* Kind::Plain => PAGE } }
            fn words(self) -> &'static [&'static str] { match self { $(Kind::$kind => &[$($word),*],)* Kind::Plain => &[] } }
        }
    };
}

const PAGE: &[&str] = &["######...", "#++++##..", "#++++###.", "#+++++++#", "#+####++#", "#+++++++#", "#+#####+#", "#+++++++#", "#########"];
pub const FOLDER: &[&str] = &["####.....", "#++######", "#########", "#+++++++#", "#+++++++#", "#+++++++#", "#########"];

kinds! {
    Start "start" "The start" 0xffffff ["main"]
        ["##.......", "#####....", "#+++####.", "#+++++++#", "#+++####.", "#####....", "#........", "#........", "#........"]
    Settings "settings" "Settings" 0xc8ccd8 ["settings" "config" "options"]
        ["....#....", ".#.###.#.", "..#####..", ".##+++##.", "###+++###", ".##+++##.", "..#####..", ".#.###.#.", "....#...."]
    Rules "rules" "The rules of the game" 0xffc46a ["rules" "game" "quest" "quests" "score" "level" "levels" "fight" "shop" "gear" "goods" "items" "loot" "day" "work" "goal" "chapter" "turns" "route" "routes" "logic" "deeds" "errands"]
        [".#######.", "#########", "##+###+##", "#########", "####+####", "#########", "##+###+##", "#########", ".#######."]
    Person "person" "Characters" 0xffb27d ["player" "hero" "person" "people" "folk" "crew" "cast" "npc" "npcs" "child" "children" "kids" "crowd" "walk" "walker" "figure" "hand" "hands" "courier" "body" "bodies" "wardrobe" "you"]
        ["...###...", "..#+++#..", "..#+++#..", "...###...", ".#######.", "#+#####+#", "#+#####+#", "..##.##..", "..##.##.."]
    Foe "foe" "Foes" 0xff8080 ["foe" "foes" "enemy" "enemies" "boss" "bosses" "monster" "monsters" "minds" "wave" "waves"]
        ["#.......#", "##.....##", "#########", "#########", "##++#++##", "##++#++##", "#########", "#.#.#.#.#"]
    Animal "animal" "Animals" 0xe0a872 ["animal" "animals" "beast" "beasts" "wildlife" "bird" "birds" "cat" "cats" "dog" "dogs" "fish" "horse" "horses"]
        ["..##.##..", "..##.##..", "#..#.#..#", "##.....##", "##.###.##", "..#####..", ".#######.", ".#######.", "..##.##.."]
    Vehicle "vehicle" "Vehicles" 0x7dc8ff ["car" "cars" "van" "bus" "buses" "drive" "steer" "steering" "wheel" "traffic" "vehicle" "vehicles" "ship" "ships" "boat" "boats" "train" "trains" "railway" "tug" "sleigh"]
        ["..#####..", ".#+++#+#.", ".#+++#++#", "#########", "#########", "#########", ".++...++.", ".++...++."]
    World "world" "The world" 0x86e08a ["world" "map" "town" "land" "ground" "room" "rooms" "house" "houses" "place" "places" "street" "streets" "field" "tile" "tiles" "scene" "scenes" "garden" "water" "river" "yard" "props" "things" "walls" "furniture"]
        ["......##.", "..#..####", ".###.####", "######++.", ".+++..+..", "..+...+..", "#########", "+++++++++"]
    Weather "weather" "Light and weather" 0xffe27a ["weather" "sky" "light" "lights" "lamp" "lamps" "glow" "cloud" "clouds" "rain" "snow" "sun" "night" "shade" "beam" "beams" "shadow" "shadows" "calendar" "wind"]
        ["....#....", ".#..#..#.", "...###...", "..#+++#..", "###+++###", "..#+++#..", "...###...", ".#..#..#.", "....#...."]
    Picture "picture" "Pictures" 0xff9ed6 ["art" "sprite" "sprites" "paint" "painter" "picture" "pictures" "pixel" "palette" "colours" "colors" "tones" "ink" "sheet" "photo" "album" "particles" "effects"]
        ["#########", "#.....++#", "#..#..++#", "#.###...#", "#.####.##", "#########", "#########"]
    Sound "sound" "Sounds and music" 0xc0a6ff ["sound" "sounds" "sfx" "music" "audio" "tune" "tunes" "song" "songs" "cue" "cues" "desk" "voices"]
        ["...######", "...######", "...#....#", "...#....#", "...#....#", ".###..###", "####.####", "+##..+##."]
    Screen "screen" "Menus and screens" 0x7debd8 ["hud" "menu" "menus" "ui" "screen" "screens" "title" "page" "pages" "panel" "button" "buttons" "phone" "cards" "board" "pad" "stage"]
        ["#########", "#+++++++#", "#+##++++#", "#+++++++#", "#+####++#", "#+++++++#", "#########", "...###...", ".#######."]
    Words "words" "Words and talk" 0xf0ead6 ["text" "texts" "lang" "words" "story" "talk" "talks" "dialogue" "dialogues" "lines" "letters" "font" "guide" "book" "calls"]
        [".#######.", "#########", "##+++++##", "#########", "##+++####", "#########", ".#######.", "..##.....", ".#......."]
    Save "save" "Saving" 0x9fb8e8 ["save" "saves" "keep" "store" "storage"]
        ["########.", "##+++###.", "##+++####", "##+++####", "#########", "#+++++++#", "#+#####+#", "#+++++++#", "#########"]
    Base "tools" "Tools for the code" 0xa9b0c4 ["lib" "core" "util" "utils" "std" "math" "helper" "helpers" "tools" "common" "pace" "tidy"]
        ["####.####", "####.####", ".........", "##.###.##", "##.###.##", ".........", "####.####", "####.####"]
    Slides "slides" "Slides" 0xff9a9a ["design"]
        ["#########", "#+++++++#", "#++#++++#", "#++###++#", "#++#++++#", "#+++++++#", "#########", "...#.#...", "..#...#.."]
}

impl Kind {
    pub fn called(id: &str) -> Kind {
        Kind::ALL.iter().copied().find(|k| k.id() == id).unwrap_or_default()
    }

    fn of_word(word: &str) -> Option<Kind> {
        let whole = |k: &Kind| k.words().contains(&word);
        // (and a word made of two: hudkit, cloudart, pixelpeople)
        let end = |k: &Kind| k.words().iter().any(|w| w.len() >= 5 && word.ends_with(w));
        let start = |k: &Kind| k.words().iter().any(|w| (w.len() >= 5 || *w == "hud") && word.starts_with(w));
        let all = || Kind::ALL.iter().copied();
        all().find(whole).or_else(|| all().find(end)).or_else(|| all().find(start))
    }

    /// Told by the path. A folder of pictures holds pictures, whatever is on them; in others a file's own name counts
    /// first, and then the folder's, where that says something of what is in it.
    pub fn of(path: &str) -> Kind {
        if path == "game.json" {
            return Kind::Settings;
        }
        let of = |name: &str| name.split(|c: char| !c.is_ascii_alphabetic()).filter(|w| !w.is_empty()).find_map(Kind::of_word);
        let mut steps: Vec<&str> = path.strip_prefix("scripts/").unwrap_or(path).trim_end_matches(".lua").split('/').collect();
        let file = steps.pop().unwrap_or_default();
        const ANYTHING: [&str; 8] = ["scene", "scenes", "street", "streets", "town", "stage", "game", "things"];
        let folder = steps.iter().rev().filter(|s| !ANYTHING.contains(s)).find_map(|s| of(s));
        match folder {
            Some(k @ (Kind::Picture | Kind::Sound | Kind::Slides)) => k,
            f => of(file).or(f).unwrap_or_default(),
        }
    }
}

/// One script, or game.json.
#[derive(Clone, Debug, Default)]
pub struct Script {
    pub path: String,
    pub about: String,
    pub kind: Kind,
    /// whom it loads and who loads it, by their places in the book
    pub uses: Vec<usize>,
    pub used: Vec<usize>,
}

impl Script {
    /// Its name as the lists say it: without the folder and the ending.
    pub fn name(&self) -> &str {
        name(&self.path)
    }
}

pub fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path).trim_end_matches(".lua")
}

/// The folder it lies in, "" for those that lie in none.
pub fn folder(path: &str) -> &str {
    path.strip_prefix("scripts/").unwrap_or(path).rsplit_once('/').map_or("", |(f, _)| f)
}

/// Some that belong together.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub name: String,
    pub icon: Kind,
    pub about: String,
    pub files: Vec<usize>,
}

/// design/files.json.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Said {
    pub parts: Vec<SaidPart>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SaidPart {
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub icon: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub about: String,
    pub files: Vec<String>,
}

pub static SAID_IS: Is = Is::Thing(&[("parts", Is::List(24, &Is::Thing(&[("name", Is::Text(40)), ("icon", Is::One(Kind::IDS)), ("about", Is::Text(160)), ("files", Is::List(200, &Is::Text(200)))], false)))], false);

impl SaidPart {
    /// Whether it names this file: by its path, with or without scripts/ and .lua, or by a path that ends in *.
    fn names(&self, path: &str) -> bool {
        let bare = |p: &str| p.trim_start_matches("./").trim_start_matches("scripts/").trim_end_matches(".lua").to_string();
        let own = bare(path);
        self.files.iter().any(|f| match f.strip_suffix('*') {
            Some(p) => own.starts_with(&bare(p)),
            None => bare(f) == own,
        })
    }
}

impl Said {
    pub fn of(files: &BTreeMap<String, Vec<u8>>) -> Said {
        files.get(PARTS_FILE).and_then(|b| serde_json::from_slice(b).ok()).unwrap_or_default()
    }

    /// The scripts no part names, and the names in the parts that are no script's.
    pub fn left(&self, files: &BTreeMap<String, Vec<u8>>) -> (Vec<String>, Vec<String>) {
        let all: Vec<&String> = files.keys().filter(|p| shown(p) && !p.starts_with("design/")).collect();
        let none = all.iter().filter(|p| !self.parts.iter().any(|s| s.names(p))).map(|p| p.to_string()).collect();
        let lost = self.parts.iter().flat_map(|s| &s.files).filter(|f| !all.iter().any(|p| SaidPart { files: vec![f.to_string()], ..SaidPart::default() }.names(p))).cloned().collect();
        (none, lost)
    }
}

/// What the page lists.
pub fn shown(path: &str) -> bool {
    path.ends_with(".lua") || path == "game.json"
}

/// All of them, read once and again when one is another.
#[derive(Default)]
pub struct Book {
    pub scripts: Vec<Script>,
    pub parts: Vec<Part>,
    /// the parts are the agent's
    pub said: bool,
    /// counts the readings
    pub turn: u64,
    read: BTreeMap<String, Read>,
}

/// What stands in one file, and which bytes that was read from.
struct Read {
    from: (usize, usize),
    needs: Vec<Need>,
    about: String,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Clone)]
enum Need {
    One(String),
    /// `require("rooms." .. name)`: any of them
    Any(String),
}

impl Book {
    /// Reads what changed. (A file that changes gets new bytes at another place: where they lie and how many there are
    /// says whether they are the same, without reading them each time the page is drawn.)
    pub fn read(&mut self, files: &BTreeMap<String, Vec<u8>>) {
        let from = |b: &Vec<u8>| (b.as_ptr() as usize, b.len());
        let wanted = || files.iter().filter(|(p, _)| shown(p) || p.as_str() == PARTS_FILE);
        if self.turn > 0 && wanted().count() == self.read.len() && wanted().all(|(p, b)| self.read.get(p).is_some_and(|r| r.from == from(b))) {
            return;
        }
        self.turn += 1;
        self.read.retain(|p, _| files.contains_key(p));
        for (p, b) in wanted() {
            if self.read.get(p).is_none_or(|r| r.from != from(b)) {
                let (needs, about) = if p.ends_with(".lua") { (needs(b), about(b)) } else { (vec![], String::new()) };
                self.read.insert(p.clone(), Read { from: from(b), needs, about });
            }
        }
        let paths: Vec<&String> = files.keys().filter(|p| shown(p)).collect();
        let place: BTreeMap<&str, usize> = paths.iter().enumerate().map(|(n, p)| (p.as_str(), n)).collect();
        let mut scripts: Vec<Script> = paths.iter().map(|p| Script { path: p.to_string(), about: self.read[p.as_str()].about.clone(), kind: Kind::of(p), ..Script::default() }).collect();
        for (n, p) in paths.iter().enumerate() {
            let mut uses: BTreeSet<usize> = BTreeSet::new();
            if p.as_str() == "game.json" {
                let entry = serde_json::from_slice::<serde_json::Value>(&files[p.as_str()]).ok().and_then(|v| Some(v.get("entry")?.as_str()?.to_string())).unwrap_or_else(|| "main.lua".into());
                uses.extend(place.get(format!("scripts/{entry}").as_str()));
            }
            for need in &self.read[p.as_str()].needs {
                match need {
                    Need::One(m) => uses.extend(place.get(format!("scripts/{m}.lua").as_str())),
                    Need::Any(m) => uses.extend(place.iter().filter(|(p, _)| p.strip_prefix("scripts/").is_some_and(|p| p.starts_with(m.as_str()))).map(|(_, n)| n)),
                }
            }
            uses.remove(&n);
            for &u in &uses {
                scripts[u].used.push(n);
            }
            scripts[n].uses = uses.into_iter().collect();
        }
        let said = Said::of(files);
        self.said = !said.parts.is_empty();
        self.parts = if self.said { said_parts(&said, &scripts) } else { by_kind(&scripts) };
        self.scripts = scripts;
    }

    pub fn place(&self, path: &str) -> Option<usize> {
        self.scripts.binary_search_by(|s| s.path.as_str().cmp(path)).ok()
    }

    #[cfg(test)]
    pub fn get(&self, path: &str) -> Option<&Script> {
        Some(&self.scripts[self.place(path)?])
    }
}

/// Kind by kind; those whose names say nothing by the folder they lie in.
fn by_kind(scripts: &[Script]) -> Vec<Part> {
    let part = |icon, name: &str, of: &dyn Fn(&Script) -> bool| Part { name: name.into(), icon, about: String::new(), files: (0..scripts.len()).filter(|&n| of(&scripts[n])).collect() };
    let mut out: Vec<Part> = Kind::ALL.iter().filter(|k| **k != Kind::Plain).map(|&k| part(k, "", &|s| s.kind == k)).collect();
    let plain = |s: &Script| s.kind == Kind::Plain;
    let folders: BTreeSet<&str> = scripts.iter().filter(|s| plain(s)).map(|s| folder(&s.path)).collect();
    let folders: Vec<&str> = folders.into_iter().filter(|f| !f.is_empty() && scripts.iter().filter(|s| plain(s) && folder(&s.path) == *f).count() > 1).collect();
    let at = out.len().saturating_sub(1); // (before the slides)
    out.splice(at..at, folders.iter().map(|f| part(Kind::Plain, f, &|s| plain(s) && folder(&s.path) == *f)));
    let at = out.len().saturating_sub(1);
    out.insert(at, part(Kind::Plain, "", &|s| plain(s) && !folders.contains(&folder(&s.path))));
    out.retain(|p| !p.files.is_empty());
    out
}

fn said_parts(said: &Said, scripts: &[Script]) -> Vec<Part> {
    let mut left: BTreeSet<usize> = (0..scripts.len()).collect();
    let mut out: Vec<Part> = vec![];
    for s in &said.parts {
        let files: Vec<usize> = left.iter().copied().filter(|&n| s.names(&scripts[n].path)).collect();
        for n in &files {
            left.remove(n);
        }
        if !files.is_empty() {
            let icon = if s.icon.is_empty() { scripts[files[0]].kind } else { Kind::called(&s.icon) };
            out.push(Part { name: s.name.clone(), icon, about: s.about.clone(), files });
        }
    }
    let (slides, rest): (Vec<usize>, Vec<usize>) = left.into_iter().partition(|&n| scripts[n].kind == Kind::Slides);
    for (icon, files) in [(Kind::Plain, rest), (Kind::Slides, slides)] {
        if !files.is_empty() {
            out.push(Part { icon, files, ..Part::default() });
        }
    }
    out
}

/// The first sentence of the comment a script begins with.
fn about(text: &[u8]) -> String {
    let mut said = String::new();
    for line in String::from_utf8_lossy(&text[..text.len().min(2000)]).lines() {
        let Some(line) = line.trim().strip_prefix("--") else { break };
        let line = line.trim_start_matches('-').trim();
        if line.starts_with("[[") || line.is_empty() && !said.is_empty() {
            break;
        }
        said.push_str(if said.is_empty() { "" } else { " " });
        said.push_str(line);
        if let Some(at) = said.find(". ") {
            said.truncate(at + 1);
            break;
        }
    }
    if said.chars().count() > 220 {
        said = said.chars().take(219).collect::<String>().trim_end().to_string() + "…";
    }
    said
}

/// What a script loads: every `require` with a name, outside of comments and strings.
fn needs(b: &[u8]) -> Vec<Need> {
    let mut out = BTreeSet::new();
    let mut i = 0;
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    // (the end of a long bracket that opens at i: [[ … ]] or [==[ … ]==])
    let long = |i: usize| -> Option<usize> {
        let n = b.get(i + 1..)?.iter().take_while(|c| **c == b'=').count();
        if b.get(i) != Some(&b'[') || b.get(i + 1 + n) != Some(&b'[') {
            return None;
        }
        let close: Vec<u8> = [b"]".as_slice(), &vec![b'='; n], b"]"].concat();
        let from = i + 2 + n;
        Some(b[from..].windows(close.len()).position(|w| w == close).map_or(b.len(), |p| from + p + close.len()))
    };
    let string = |i: usize| -> (usize, usize) {
        let mut j = i + 1;
        while j < b.len() && b[j] != b[i] && b[j] != b'\n' {
            j += if b[j] == b'\\' { 2 } else { 1 };
        }
        (j.min(b.len()), (j + 1).min(b.len()))
    };
    while i < b.len() {
        match b[i] {
            b'-' if b.get(i + 1) == Some(&b'-') => {
                i = long(i + 2).unwrap_or_else(|| b[i..].iter().position(|c| *c == b'\n').map_or(b.len(), |p| i + p));
            }
            b'[' => i = long(i).unwrap_or(i + 1),
            b'"' | b'\'' => i = string(i).1,
            c if word(c) => {
                let end = i + b[i..].iter().take_while(|c| word(**c)).count();
                let whole = &b[i..end] == b"require" && (i == 0 || b[i - 1] != b'.' && b[i - 1] != b':');
                i = end;
                if !whole {
                    continue;
                }
                let skip = |mut i: usize| {
                    while b.get(i).is_some_and(u8::is_ascii_whitespace) {
                        i += 1;
                    }
                    i
                };
                let mut j = skip(i);
                if b.get(j) == Some(&b'(') {
                    j = skip(j + 1);
                }
                if let Some(b'"' | b'\'') = b.get(j) {
                    let (end, after) = string(j);
                    let name = String::from_utf8_lossy(&b[j + 1..end]).trim().trim_end_matches(".lua").replace('.', "/");
                    let on = skip(after);
                    if b.get(on..on + 2) == Some(b"..") {
                        if name.ends_with('/') {
                            out.insert(Need::Any(name));
                        }
                    } else if !name.is_empty() {
                        out.insert(Need::One(name));
                    }
                    i = after;
                }
            }
            _ => i += 1,
        }
    }
    out.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn game(files: &[(&str, &str)]) -> BTreeMap<String, Vec<u8>> {
        files.iter().map(|(p, t)| (p.to_string(), t.as_bytes().to_vec())).collect()
    }

    #[test]
    fn a_name_tells_what_a_script_is_for() {
        for (path, kind) in [
            ("game.json", Kind::Settings), ("scripts/main.lua", Kind::Start), ("scripts/player.lua", Kind::Person), ("scripts/enemies.lua", Kind::Foe),
            ("scripts/street/steer.lua", Kind::Vehicle), ("scripts/street/hud.lua", Kind::Screen), ("scripts/scene/hudkit.lua", Kind::Screen),
            ("scripts/art/house_bakery.lua", Kind::Picture), ("scripts/house/cat.lua", Kind::Animal), ("scripts/scene/pixelpeople.lua", Kind::Person),
            ("scripts/sound/desk.lua", Kind::Sound), ("scripts/town/streets.lua", Kind::World), ("scripts/scene/clouds.lua", Kind::Weather),
            ("scripts/play/texts.lua", Kind::Words), ("scripts/play/save.lua", Kind::Save), ("scripts/lib/std.lua", Kind::Base), ("scripts/lib/qx.lua", Kind::Base), ("scripts/street/qx.lua", Kind::Plain), ("scripts/enemies/qx.lua", Kind::Foe),
            ("design/loop.lua", Kind::Slides), ("scripts/qx.lua", Kind::Plain), ("scripts/party.lua", Kind::Plain),
        ] {
            assert_eq!(Kind::of(path), kind, "{path}");
        }
    }

    #[test]
    fn every_sign_is_a_small_picture() {
        for k in Kind::ALL {
            let s = k.sign();
            assert!((5..=9).contains(&s.len()) && s.iter().all(|r| r.len() == 9 && r.bytes().all(|b| b"#+.".contains(&b))), "{k:?}");
            assert_eq!(Kind::called(k.id()), *k);
        }
        assert_eq!(Kind::ALL.len(), Kind::IDS.len());
    }

    #[test]
    fn what_a_script_loads_is_read_from_its_code() {
        let code = r#"-- require("no.comment")
            --[[ require("nor.this") ]]
            local a = require "one"
            local b, c = require('two.three'), require( "four/five" ).x
            local s = 'require("no.string")' .. [[ require("no.long") ]]
            local d = require("rooms." .. name) local e = my.require("no") local f = require(name)"#;
        assert_eq!(needs(code.as_bytes()), [Need::One("four/five".into()), Need::One("one".into()), Need::One("two/three".into()), Need::Any("rooms/".into())]);
        assert_eq!(needs(b"require(\""), []);
        assert_eq!(needs(b"--[["), []);
    }

    #[test]
    fn a_script_says_what_it_is_about() {
        assert_eq!(about(b"-- The van: how it\n-- drives. And more.\nlocal x"), "The van: how it drives.");
        assert_eq!(about(b"--- Foes\n\nlocal x -- no"), "Foes");
        assert_eq!(about(b"local x = 1 -- one"), "");
    }

    #[test]
    fn the_book_knows_who_loads_whom_and_reads_only_what_changed() {
        let mut f = game(&[("game.json", "{}"), ("scripts/main.lua", "require('foes') require('rooms.' .. n)"), ("scripts/foes.lua", "-- Foes.\nrequire('lib.std')"), ("scripts/lib/std.lua", ""), ("scripts/rooms/a.lua", ""), ("scripts/rooms/b.lua", ""), ("data/x.json", "{}")]);
        let mut b = Book::default();
        b.read(&f);
        let names = |b: &Book, l: &[usize]| l.iter().map(|&n| b.scripts[n].name().to_string()).collect::<Vec<_>>().join(" ");
        let main = b.get("scripts/main.lua").unwrap();
        assert_eq!((names(&b, &main.uses), names(&b, &main.used)), ("foes a b".into(), "game.json".into()));
        assert_eq!(names(&b, &b.get("scripts/lib/std.lua").unwrap().used), "foes");
        assert_eq!(b.get("scripts/foes.lua").unwrap().about, "Foes.");
        assert!(b.get("data/x.json").is_none() && !b.said);
        b.read(&f);
        assert_eq!(b.turn, 1);
        f.insert("scripts/lib/std.lua".into(), b"require('foes')".to_vec());
        b.read(&f);
        assert_eq!((b.turn, names(&b, &b.get("scripts/foes.lua").unwrap().used)), (2, "std main".into()));
        f.remove("scripts/rooms/a.lua");
        b.read(&f);
        assert_eq!(names(&b, &b.get("scripts/main.lua").unwrap().uses), "foes b");
    }

    #[test]
    fn parts_are_the_agents_or_told_by_kind() {
        let mut f = game(&[("game.json", "{}"), ("scripts/main.lua", ""), ("scripts/van.lua", ""), ("scripts/street/steer.lua", ""), ("scripts/hud.lua", ""), ("design/loop.lua", "")]);
        let mut b = Book::default();
        let say = |b: &Book| b.parts.iter().map(|p| format!("{}/{}: {}", p.name, p.icon.id(), p.files.iter().map(|&n| b.scripts[n].name()).collect::<Vec<_>>().join(" "))).collect::<Vec<_>>();
        b.read(&f);
        assert_eq!(say(&b), ["/start: main", "/settings: game.json", "/vehicle: steer van", "/screen: hud", "/slides: loop"]);
        f.extend(game(&[("scripts/street/qa.lua", ""), ("scripts/street/qb.lua", ""), ("scripts/qc.lua", "")]));
        b.read(&f);
        assert_eq!(say(&b)[4..], ["street/page: qa qb", "/page: qc", "/slides: loop"]);
        f.retain(|p, _| !p.contains("/q") && !p.contains("street/q"));
        f.insert(PARTS_FILE.into(), br#"{"parts":[{"name":"Driving","icon":"vehicle","files":["scripts/street/*","van"]},{"name":"Gone","files":["nobody"]},{"name":"Beginning","files":["scripts/main.lua","street/steer"]}]}"#.to_vec());
        b.read(&f);
        assert!(b.said);
        assert_eq!(say(&b), ["Driving/vehicle: steer van", "Beginning/start: main", "/page: game.json hud", "/slides: loop"]);
        assert_eq!(Said::of(&f).left(&f), (vec!["game.json".to_string(), "scripts/hud.lua".into()], vec!["nobody".to_string()]));
    }
}
