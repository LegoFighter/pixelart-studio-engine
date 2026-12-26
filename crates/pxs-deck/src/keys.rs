//! The keys a game is played with, as pixel-art key caps: a cap is 17 by 18, dark while it is up, gold and 3 pixels lower
//! while it is held. The Engine's title page draws them under a game's clip (docs/preview.md), the slide of the controls
//! beside what each of them does (docs/decks.md).

use crate::Tr;
use pxs_runtime::Frame;
use pxs_runtime::font::Font;
use pxs_runtime::gfx::{Rgba, TextStyle, measure};

pub const ARROWS: [&str; 4] = ["up", "left", "down", "right"];
pub const WASD: [&str; 4] = ["w", "a", "s", "d"];

/// The line without what it says of a gamepad ("Space, or gamepad A"; "Q (left trigger)"): its letters are no keys, and
/// there are no caps for its buttons.
fn without_a_gamepad(line: &str) -> String {
    let of_a_pad = |part: &&str| {
        part.split(|c: char| !c.is_alphanumeric()).any(|w| {
            ["gamepad", "controller", "joystick", "joypad", "trigger", "bumper", "shoulder", "schulter"].iter().any(|p| w.starts_with(p)) || matches!(w, "stick" | "pad" | "dpad" | "steuerkreuz" | "lb" | "rb" | "lt" | "rt") || w.strip_prefix("pad").is_some_and(|n| n.parse::<u8>().is_ok())
        })
    };
    line.split([',', ';', '/', '|', '(', ')', '+']).filter(|p| !of_a_pad(p)).collect::<Vec<_>>().join(" ")
}

/// The keys a line of the Controls means (arrow keys, A / D, Leertaste, space or z, left click), by the names
/// a clip has for them.
pub fn meant(line: &str) -> Vec<&'static str> {
    let line = line.to_lowercase();
    // (the Engine's own names, as game.json's "controls" has them)
    match line.trim() {
        "action" => return vec!["space"],
        "back" => return vec!["x"],
        "start" => return vec!["enter"],
        _ => {}
    }
    let line = line.replace('←', " left ").replace('→', " right ").replace('↑', " up ").replace('↓', " down ");
    let line = without_a_gamepad(&line.replace(" or ", " / ").replace(" oder ", " / "));
    let words: Vec<&str> = line.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
    let starts = |s: &str| words.iter().any(|w| w.starts_with(s));
    let mut out: Vec<&'static str> = vec![];
    let sides: [(&'static str, &[&str]); 4] =
        [("left", &["left", "links", "linke"]), ("right", &["right", "rechts", "rechte"]), ("up", &["up", "hoch", "oben", "rauf"]), ("down", &["down", "runter", "unten"])];
    let mouse = starts("mouse") || starts("maus") || starts("click") || starts("klick") || starts("pointer") || starts("drag") || starts("zieh");
    if mouse {
        let right = has(sides[1].1);
        out.push(if right { "mouse:right" } else { "mouse:left" });
        if right && has(sides[0].1) {
            out.push("mouse:left");
        }
    } else {
        let named: Vec<&'static str> = sides.iter().filter(|(_, w)| has(w)).map(|(k, _)| *k).collect();
        if named.is_empty() && (starts("arrow") || starts("pfeil") || starts("cursor")) {
            out.extend(ARROWS);
        }
        out.extend(named);
    }
    if has(&["wasd"]) {
        out.extend(WASD);
    }
    for (key, says) in [
        ("space", &["space", "spacebar", "leertaste", "leer"][..]),
        ("enter", &["enter", "return", "eingabe", "eingabetaste"]),
        ("shift", &["shift", "umschalt", "umschalttaste"]),
        ("ctrl", &["ctrl", "control", "strg"]),
        ("alt", &["alt"]),
        ("tab", &["tab", "tabulator"]),
        ("escape", &["esc", "escape"]),
        ("backspace", &["backspace", "rücktaste"]),
        ("touch:a", &["tap", "touch", "finger", "tippen", "antippen"]),
    ] {
        if has(says) {
            out.push(key);
        }
    }
    const ONE: [&str; 36] = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s", "t", "u", "v", "w", "x", "y", "z", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
    // (a letter by itself is a key; "a" is one only where no sentence stands around it)
    let short = words.len() <= 4;
    out.extend(ONE.iter().filter(|k| words.contains(k) && (short || **k != "a")));
    out.dedup();
    out
}

const FACE: Rgba = Rgba { rgb: 0x31374e, a: 255 };
const EDGE: Rgba = Rgba { rgb: 0x454d6b, a: 255 };
const SKIRT: Rgba = Rgba { rgb: 0x1d2130, a: 255 };
const RIM: Rgba = Rgba { rgb: 0x05060a, a: 255 };
const LEGEND: Rgba = Rgba { rgb: 0xeceef5, a: 255 };
const LIT: Rgba = Rgba { rgb: 0xffd75e, a: 255 };
const LIT_EDGE: Rgba = Rgba { rgb: 0xfff0b8, a: 255 };
const LIT_SKIRT: Rgba = Rgba { rgb: 0xb8862c, a: 255 };
const INK: Rgba = Rgba { rgb: 0x1a1400, a: 255 };

/// A cap's width and height in its own pixels, and how far it goes down.
pub const CAP: (i32, i32) = (17, 18);
pub const DOWN: i32 = 3;

/// The signs that stand on keys whose name is no letter, the same in every language.
fn sign(key: &str) -> Option<&'static [&'static str]> {
    Some(match key {
        "left" => &["   #", "  ##", " ###", "####", " ###", "  ##", "   #"],
        "right" => &["#   ", "##  ", "### ", "####", "### ", "##  ", "#   "],
        "up" => &["   #   ", "  ###  ", " ##### ", "#######"],
        "down" => &["#######", " ##### ", "  ###  ", "   #   "],
        "space" => &["#               #", "#               #", "#################"],
        "enter" => &["      #", "      #", "  #   #", " ######", "  #    "],
        "tab" => &["  #   #", "   #  #", "##### #", "   #  #", "  #   #"],
        "backspace" => &["   ######", "  # #  ##", " #   ## #", "  # #  ##", "   ######"],
        _ => return None,
    })
}

/// What stands on a key whose name is a word.
fn legend(key: &str, tr: Tr) -> String {
    match key {
        "escape" => "esc".to_uppercase(),
        "ctrl" => tr("Ctrl").to_uppercase(),
        "delete" => "del".to_uppercase(),
        k => k.to_uppercase(),
    }
}

/// One key: its name as a clip has it, and the word that stands on it.
#[derive(Clone, Debug, PartialEq)]
pub struct Cap {
    pub key: String,
    word: String,
}

impl Cap {
    pub fn of(key: &str, tr: Tr) -> Cap {
        Cap { key: key.into(), word: if sign(key).is_some() || key.contains(':') { String::new() } else { legend(key, tr) } }
    }

    /// How wide it is drawn.
    pub fn width(&self) -> i32 {
        match self.key.as_str() {
            "space" => 51,
            k if k.starts_with("mouse:") => 17,
            k if k.starts_with("touch:") => 15,
            _ => (measure(&self.word, Font::Big, 1).0 + 8).max(CAP.0),
        }
    }

    /// Drawn at a place, up or down.
    pub fn draw(&self, f: &mut Frame, x: i32, y: i32, down: bool) {
        match self.key.as_str() {
            k if k.starts_with("mouse:") => mouse(f, k, x, y, down),
            k if k.starts_with("touch:") => finger(f, x, y, down),
            k => cap(f, sign(k), &self.word, x, y, self.width(), down),
        }
    }
}

/// A cap `w` wide with nothing on it, for a key whose name somebody else lays over it.
pub fn blank(f: &mut Frame, x: i32, y: i32, w: i32, down: bool) {
    cap(f, None, "", x, y, w, down);
}

fn cap(f: &mut Frame, sign: Option<&[&str]>, word: &str, x: i32, y: i32, w: i32, down: bool) {
    let h = CAP.1;
    let (face, edge, skirt, ink) = if down { (LIT, LIT_EDGE, LIT_SKIRT, INK) } else { (FACE, EDGE, SKIRT, LEGEND) };
    let dy = if down { DOWN } else { 0 };
    let mut p = f.pen();
    // the rim, with its corners cut; the side one sees while the key is up; the face
    p.rect(x + 1, y + dy, w - 2, h - dy, RIM);
    p.rect(x, y + dy + 1, w, h - dy - 2, RIM);
    p.rect(x + 1, y + dy + 1, w - 2, h - dy - 2, skirt);
    p.rect(x + 1, y + dy + 1, w - 2, h - DOWN - 3, face);
    p.rect(x + 2, y + dy + 1, w - 4, 1, edge);
    let (mx, my) = (x + w / 2, y + dy + 1 + (h - DOWN - 3) / 2);
    match sign {
        Some(rows) => {
            let (sw, sh) = (rows.iter().map(|r| r.len()).max().unwrap_or(0) as i32, rows.len() as i32);
            for (j, row) in rows.iter().enumerate() {
                for (i, c) in row.bytes().enumerate() {
                    if c == b'#' {
                        p.px(mx - sw / 2 + i as i32, my - sh / 2 + j as i32, ink, 1.0);
                    }
                }
            }
        }
        None => {
            let (tw, th) = measure(word, Font::Big, 1);
            p.text(mx - tw / 2, my - th / 2, word, ink, &TextStyle { font: Font::Big, size: 1, ..Default::default() });
        }
    }
}

/// A mouse, the pressed button lit.
fn mouse(f: &mut Frame, key: &str, x: i32, y: i32, down: bool) {
    let mut p = f.pen();
    p.rect(x + 3, y, 11, 18, RIM);
    p.rect(x + 2, y + 1, 13, 16, RIM);
    p.rect(x + 1, y + 3, 15, 12, RIM);
    p.rect(x + 3, y + 1, 11, 16, FACE);
    p.rect(x + 2, y + 3, 13, 12, FACE);
    p.rect(x + 2, y + 8, 13, 1, RIM);
    p.rect(x + 8, y + 1, 1, 7, RIM);
    if down {
        let (from, wide) = match key {
            "mouse:right" => (x + 9, 5),
            "mouse:middle" => (x + 7, 3),
            _ => (x + 3, 5),
        };
        p.rect(from, y + 1, wide, 7, LIT);
        if key == "mouse:left" {
            p.rect(x + 2, y + 3, 1, 5, LIT);
        } else if key == "mouse:right" {
            p.rect(x + 14, y + 3, 1, 5, LIT);
        }
    } else {
        p.rect(x + 4, y + 1, 3, 1, EDGE);
        p.rect(x + 10, y + 1, 3, 1, EDGE);
    }
}

/// A finger that comes down on the glass, with a ring where it lands.
fn finger(f: &mut Frame, x: i32, y: i32, down: bool) {
    const HAND: [&str; 13] = ["    ##       ", "   #..#      ", "   #..#      ", "   #..#      ", "   #..###    ", "   #..#..##  ", " ###..#..#.# ", "#..#.......# ", "#.#........# ", " #.........# ", "  #........# ", "   #......#  ", "   ########  "];
    let mut p = f.pen();
    if down {
        p.ring(x + 4, y + 4, 5.5, LIT, 1.0, 0.0, 0.0);
    }
    for (j, row) in HAND.iter().enumerate() {
        for (i, c) in row.bytes().enumerate() {
            let c = match c {
                b'#' => RIM,
                b'.' if down => LIT,
                b'.' => LEGEND,
                _ => continue,
            };
            p.px(x + 1 + i as i32, y + if down { 4 } else { 1 } + j as i32, c, 1.0);
        }
    }
}

/// Where the keys of a group stand, in their own pixels: the arrows as they lie on a keyboard, one key by itself.
pub fn places(caps: &[Cap]) -> (Vec<(i32, i32)>, i32, i32) {
    let names: Vec<&str> = caps.iter().map(|c| c.key.as_str()).collect();
    let (w, h) = (CAP.0 + 1, CAP.1 + 1);
    let four = if names.iter().all(|n| ARROWS.contains(n)) { ARROWS } else { WASD };
    if names.len() < 2 || !names.iter().all(|n| four.contains(n)) {
        let mut x = 0;
        let mut at = vec![];
        for c in caps {
            at.push((x, 0));
            x += c.width() + 1;
        }
        return (at, x - 1, CAP.1);
    }
    let side = names.contains(&four[1]) || names.contains(&four[3]);
    let up = names.contains(&four[0]);
    // (up stands above down; without a side key they stand one above the other, without up all stand in one row)
    let first = if names.contains(&four[1]) || !side { 1 } else { 2 };
    let first = if !side { 2 } else { first };
    let place = |n: &str| {
        let i = four.iter().position(|k| *k == n).unwrap_or(0) as i32;
        let (col, row) = if i == 0 { (2, 0) } else { (i, up as i32) };
        ((col - first) * w, row * h)
    };
    let at: Vec<(i32, i32)> = names.iter().map(|n| place(n)).collect();
    let (wide, high) = (at.iter().map(|p| p.0).max().unwrap_or(0) + CAP.0, at.iter().map(|p| p.1).max().unwrap_or(0) + CAP.1);
    (at, wide, high)
}

/// (what is no key in the picture of the caps: a colour none of them has)
pub const CLEAR: u32 = 0xff00ff;


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_of_the_controls_means_keys() {
        for (line, keys) in [
            ("Arrow keys", &ARROWS[..]),
            ("Pfeiltasten links und rechts", &["left", "right"]),
            ("← →", &["left", "right"]),
            ("Space or Z", &["space", "z"]),
            ("Leertaste", &["space"]),
            ("WASD", &WASD),
            ("A / D", &["a", "d"]),
            ("Right click", &["mouse:right"]),
            ("Mouse", &["mouse:left"]),
            ("mouse:left", &["mouse:left"]),
            ("Space, or gamepad A", &["space"]),
            ("Arrow keys or left stick", &ARROWS),
            ("Q (left trigger)", &["q"]),
            ("left trigger", &[]),
            ("action", &["space"]),
            ("key:q", &["q"]),
            ("pad1:a", &[]),
            ("Space / Z", &["space", "z"]),
            ("", &[]),
        ] {
            assert_eq!(meant(line), keys, "{line}");
        }
    }
}
