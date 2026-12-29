//! The letters Hindi, Marathi and Nepali are written in, for the 5 × 7 font and the one for reading. Ours, drawn for pixels. The letters hang
//! from a line at the height of the capitals' top, 6 pixels of them under it, and what is drawn over and under them needs 4 more
//! above and 3 below.
//!
//! Letters here are not one after another as they are written: a vowel can stand before the letter it is spoken after, over
//! or under it; two letters without a vowel between them grow together, the first losing its upright. So a line goes through
//! `placed` first, which puts signs of our own (from U+FA000 on) in the letters' place. Of the letters that grow together in
//! a shape of their own there are the four everybody uses (`TWO`); others keep the small stroke below that says "no vowel".

use crate::letters::{drawn, Letter};
use std::sync::OnceLock;

/// Our signs: a letter, half a letter, the vowel that stands before one, a mark.
const WHOLE: u32 = 0xfa000;
const HALF: u32 = 0xfa100;
const BEFORE: u32 = 0xfa200;
const MARK: u32 = 0xfa400;
const ENDS: u32 = 0xfa800;

const NO_VOWEL: char = '\u{94d}'; // ्
const DOT: char = '\u{93c}'; // ़
const RA: char = 'र';

/// Whether a character is one of this script.
pub(crate) fn is(c: char) -> bool {
    matches!(c, '\u{900}'..='\u{97f}')
}

fn consonant(c: char) -> bool {
    matches!(c, 'क'..='ह') && c != '\u{929}' && c != '\u{931}' && c != '\u{934}'
}

/// Whether these two stay on one line.
pub(crate) fn together(before: char, c: char) -> bool {
    is(c) && (before == NO_VOWEL || matches!(c, '\u{900}'..='\u{903}' | '\u{93a}'..='\u{93c}' | '\u{93e}'..='\u{94f}' | '।' | '॥'))
}

/// How a sign is drawn: how many columns left of the pen it begins, and how far it moves the pen.
pub(crate) fn letter(c: char) -> Option<(Letter, i32, i32)> {
    static ALL: OnceLock<Vec<(Letter, Letter)>> = OnceLock::new();
    let at = c as u32;
    let (n, whole) = ((at & 0xff) as usize, ALL.get_or_init(all));
    Some(match at {
        WHOLE..HALF => {
            let l = whole.get(n)?.0;
            (l, 0, l.wide + !LETTERS[n].hangs() as i32)
        }
        HALF..BEFORE => {
            let l = whole.get(n)?.1;
            (l, 0, l.wide)
        }
        BEFORE..MARK => {
            // (its bow goes over the letter to its upright)
            let to = n.clamp(3, 15);
            let bow = format!(".{0}. #{1}# {2}{3}", "#".repeat(to - 1), ".".repeat(to - 1), "##", ".".repeat(to - 1));
            let mut l = drawn(-2, &bow);
            l.join(&drawn(1, "# # # # # #"), 0);
            (l, 0, 2)
        }
        MARK..ENDS => {
            let m = MARKS.get(n >> 4)?;
            let l = drawn(m.first, m.rows);
            (l, (at & 0xf) as i32 - 4 + m.foot, 0)
        }
        _ if is(c) => return letter(placed(&[c]).into_iter().find(|p| !is(*p))?),
        _ => return None,
    })
}

struct Sign {
    name: &'static str,
    first: i32,
    rows: &'static str,
    /// the column of its upright, where marks go
    foot: i32,
    /// how many columns are left of it before another letter; 0: it stays whole
    half: i32,
}

impl Sign {
    /// Whether it hangs from the line, which goes on to the next letter then.
    fn hangs(&self) -> bool {
        self.first == 0 && self.half >= 0
    }
}

struct Mark {
    c: char,
    first: i32,
    rows: &'static str,
    /// the column of it that stands over or under the upright
    foot: i32,
}

fn all() -> Vec<(Letter, Letter)> {
    let one = |s: &Sign| {
        let cut = |n: i32| s.rows.split(' ').map(|r| &r[..n.clamp(0, r.len() as i32) as usize]).collect::<Vec<_>>().join(" ");
        let line = |rows: String| rows.split_once(' ').map_or(rows.clone(), |(top, rest)| format!("{top}# {}", rest.split(' ').map(|r| format!("{r}.")).collect::<Vec<_>>().join(" ")));
        let whole = if s.hangs() { drawn(0, &line(s.rows.into())) } else { drawn(s.first, s.rows) };
        (whole, if s.half > 0 { drawn(s.first, &cut(s.half)) } else { whole })
    };
    LETTERS.iter().map(one).collect()
}

fn find(name: &str) -> Option<usize> {
    LETTERS.iter().position(|l| l.name == name)
}

/// A text's characters, those of this script as signs in the order they are drawn in.
pub(crate) fn placed(text: &[char]) -> Vec<char> {
    let mut to = Placed { signs: vec![], foot: 2, over: false };
    let mut at = 0;
    while let Some(&c) = text.get(at) {
        if !is(c) {
            to.signs.push(c);
            to.foot = 2;
            to.over = false;
            at += 1;
            continue;
        }
        let end = at + syllable(&text[at..]);
        to.syllable(&text[at..end]);
        at = end;
    }
    to.signs
}

/// How many characters belong together: letters without a vowel between them, and the marks of the last.
fn syllable(text: &[char]) -> usize {
    let mut at = 1;
    if consonant(text[0]) {
        while let Some(&c) = text.get(at) {
            let joins = consonant(c) && text[at - 1] == NO_VOWEL;
            if !joins && c != DOT && c != NO_VOWEL {
                break;
            }
            at += 1;
        }
    }
    while text.get(at).is_some_and(|&c| matches!(c, '\u{900}'..='\u{903}' | '\u{93c}' | '\u{93e}'..='\u{94c}')) {
        at += 1;
    }
    at
}

struct Placed {
    signs: Vec<char>,
    /// how far left of the pen the last upright stands
    foot: i32,
    /// something stands over it
    over: bool,
}

impl Placed {
    fn push(&mut self, sign: u32) {
        self.signs.extend(char::from_u32(sign));
    }

    fn mark(&mut self, c: char, right: i32) {
        if let Some(n) = MARKS.iter().position(|m| m.c == c) {
            self.push(MARK + ((n as u32) << 4) + (self.foot - right + 4).clamp(0, 15) as u32);
        }
    }

    fn whole(&mut self, n: usize) {
        let l = &LETTERS[n];
        self.push(WHOLE + n as u32);
        let wide = l.rows.find(' ').unwrap_or(l.rows.len()) as i32;
        self.foot = wide + 1 - l.foot;
        self.over = false;
    }

    fn named(&mut self, name: &str) {
        if let Some(n) = find(name) {
            self.whole(n);
        }
    }

    fn syllable(&mut self, text: &[char]) {
        // Letters that are written as one character and drawn as two.
        let mut all: Vec<char> = vec![];
        for &c in text {
            match c {
                'आ' => all.extend(['अ', 'ा']),
                'ओ' => all.extend(['अ', 'ा', 'े']),
                'औ' => all.extend(['अ', 'ा', 'ै']),
                'ऑ' => all.extend(['अ', 'ा', 'ॅ']),
                'ॲ' => all.extend(['अ', 'ॅ']),
                'ऐ' => all.extend(['ए', 'े']),
                'ऍ' => all.extend(['ए', 'ॅ']),
                'ो' => all.extend(['ा', 'े']),
                'ौ' => all.extend(['ा', 'ै']),
                'ॉ' => all.extend(['ा', 'ॅ']),
                '\u{958}'..='\u{95f}' => all.extend(["क", "ख", "ग", "ज", "ड", "ढ", "फ", "य"][(c as usize) - 0x958].chars().chain([DOT])),
                '\u{929}' => all.extend(['न', DOT]),
                '\u{931}' => all.extend(['र', DOT]),
                '\u{934}' => all.extend(['ळ', DOT]),
                _ => all.push(c),
            }
        }
        let of = all.iter().rposition(|&c| consonant(c) || c == NO_VOWEL).map_or(0, |last| last + 1);
        let dotted_end = of + (all.get(of) == Some(&DOT)) as usize;
        let (mut letters, marks) = if of > 0 { (&all[..dotted_end], &all[dotted_end..]) } else { (&all[..0], &all[..]) };
        // र before others is a hook over the last upright
        let hook = letters.len() > 2 && letters[0] == RA && letters[1] == NO_VOWEL && consonant(letters[2]);
        if hook {
            letters = &letters[2..];
        }
        let from = self.signs.len();
        let mut way = 0;
        self.letters(letters, marks.contains(&'ु'), marks.contains(&'ू'));
        for c in &self.signs[from..] {
            way += letter(*c).map_or(0, |l| l.2);
        }
        for &c in marks {
            match c {
                'ि' => {
                    // it stands before all of it, its bow over them to the last upright
                    let sign = char::from_u32(BEFORE + (way - self.foot + 2).clamp(3, 15) as u32).unwrap_or(c);
                    self.signs.insert(from, sign);
                    self.over = true;
                }
                'ा' | 'ी' => {
                    self.named("ा");
                    if c == 'ी' {
                        self.mark(c, 0);
                        self.over = true;
                    }
                }
                'ः' => self.named("ः"),
                'ं' | 'ँ' => self.mark(c, if self.over || hook { 2 } else { 0 }),
                'ु' | 'ू' if letters == [RA] => {}
                'े' | 'ै' | 'ॅ' | 'ॆ' => {
                    self.mark(if c == 'ॆ' { 'े' } else { c }, 0);
                    self.over = true;
                }
                'ई' => {
                    self.named("इ");
                    self.mark(RA, 0);
                    self.over = true;
                }
                _ if MARKS.iter().any(|m| m.c == c) => self.mark(c, 0),
                _ => self.named(c.encode_utf8(&mut [0; 4])),
            }
        }
        if hook {
            self.mark(RA, if self.over { 1 } else { 0 });
        }
    }

    /// The letters of one syllable, all but the last without a vowel.
    fn letters(&mut self, text: &[char], short: bool, long: bool) {
        let mut at = 0;
        while let Some(&c) = text.get(at) {
            let dotted = text.get(at + 1) == Some(&DOT);
            let mut next = at + 1 + dotted as usize;
            // two that have a shape of their own
            let two = (!dotted && text.get(next) == Some(&NO_VOWEL)).then(|| text.get(next + 1)).flatten().and_then(|b| TWO.iter().find(|t| t.0 == c && t.1 == *b));
            let name: String = match two {
                Some(t) => t.2.into(),
                None if text == [RA] && short => "रु".into(),
                None if text == [RA] && long => "रू".into(),
                None => c.into(),
            };
            if two.is_some() {
                next += 2;
            }
            let Some(n) = find(&name) else {
                at = next;
                continue;
            };
            let bound = text.get(next) == Some(&NO_VOWEL);
            let ra = bound && text.get(next + 1) == Some(&RA);
            let more = bound && next + 1 < text.len();
            if more && !ra && LETTERS[n].half > 0 {
                self.push(HALF + n as u32);
                self.foot = 2;
            } else {
                self.whole(n);
                if bound && !ra {
                    self.mark(NO_VOWEL, 0);
                }
            }
            if dotted {
                self.mark(DOT, 0);
            }
            if ra {
                self.mark(if LETTERS[n].half > 0 { '/' } else { '^' }, 0);
                next += 2;
            }
            at = next + (text.get(next) == Some(&NO_VOWEL)) as usize;
        }
    }
}

const TWO: [(char, char, &str); 4] = [('क', 'ष', "क्ष"), ('ज', 'ञ', "ज्ञ"), ('त', 'र', "त्र"), ('श', 'र', "श्र")];

const fn sign(name: &'static str, rows: &'static str, foot: i32, half: i32) -> Sign {
    Sign { name, first: 0, rows, foot, half }
}

/// One that does not hang from the line.
const fn free(name: &'static str, first: i32, rows: &'static str) -> Sign {
    Sign { name, first, rows, foot: 0, half: -1 }
}

const LETTERS: &[Sign] = &[
    sign("अ", ".##..## #..#..# ...#..# .###### ...#..# #..#..# .##...#", 6, 0),
    sign("इ", "##### ..#.. .###. #.... .###. ....# .###. .#... ..##.", 2, 0),
    sign("उ", "##### ...#. ..#.. ...#. ....# #...# .###.", 2, 0),
    sign("ऊ", "####### ...#... ..#..## ...##.# ....#.# #...#.. .###...", 3, 0),
    sign("ऋ", "######## .##.#... #..##... ..#.#.## .#..#.#. #...#.#. ....#..#", 4, 0),
    sign("ए", "##### #..#. #..#. #..#. .##.. ..#.. ...##", 3, 0),
    sign("क", "####### ...#... .#####. #..#..# #..#..# .###.#. ...#...", 3, 5),
    sign("ख", "######## ...#...# ...#.### ..#.#..# .#..#..# .#...### ..##...#", 7, 7),
    sign("ग", "##### .#..# .#..# .#..# ##..# #...# ....#", 4, 3),
    sign("घ", "###### #....# #....# .###.# #....# #...## .###.#", 5, 5),
    sign("ङ", "####### ..#.... .###... #.....# .###... ....#.. .###...", 2, 0),
    sign("च", "###### .....# .....# ###### .#...# .#..## ..##.#", 5, 5),
    sign("छ", "####### ..#.... .#..##. .####.# #..#..# #..#.#. .##.#..", 3, 0),
    sign("ज", "###### .....# .....# ..#### #..#.# #..#.# .##..#", 5, 5),
    sign("झ", "######## ..#....# .###...# #...#### .###...# ...#...# .##....#", 7, 7),
    sign("ञ", "####### ......# #.....# .###### ...#..# ...#..# .##...#", 6, 6),
    sign("ट", "##### ..#.. .#... #.... #.... #...# .###.", 2, 0),
    sign("ठ", "##### ..#.. .###. #...# #...# #...# .###.", 2, 0),
    sign("ड", "##### ..#.. .###. #.... .###. ....# .###.", 2, 0),
    sign("ढ", "###### ..#... .#.... #..##. #.#..# #..##. .##..#", 3, 0),
    sign("ण", "###### #..#.# #..#.# #..#.# #..#.# .##..# .....#", 5, 5),
    sign("त", "##### ....# ..### .#..# #...# #...# .#..#", 4, 4),
    sign("थ", ".##.## #.#..# .#...# ..#..# #....# #...## .###.#", 5, 5),
    sign("द", "##### ...#. .##.. #.... #.##. .###. ....#", 3, 0),
    sign("ध", ".##.## #....# .##..# #....# #....# #...## .###.#", 5, 5),
    sign("न", "##### ....# ....# ##### ##..# ....# ....#", 4, 4),
    sign("प", "##### #...# #...# .#..# ..### ....# ....#", 4, 4),
    sign("फ", "####### #..#... #..###. #..#..# .###..# ...#.#. ...#...", 3, 5),
    sign("ब", "##### ....# .#### ##..# #.#.# .#### ....#", 4, 4),
    sign("भ", "##..## #.#..# ..#..# ..#..# .##### ##...# .....#", 5, 5),
    sign("म", "###### .#...# .#...# .#...# .##### ##...# .....#", 5, 5),
    sign("य", "##### .#..# ..#.# .#..# #...# #..## .##.#", 4, 4),
    sign("र", "#### ...# ...# ..#. .#.. ..#. ...#", 2, 0),
    sign("ल", "####### ......# .##.#.# #..#.## #..#..# #.....# .##...#", 6, 6),
    sign("ळ", "####### ...#... .##.##. #..#..# #..#..# .##.##. .......", 3, 0),
    sign("व", "##### ....# .#### #...# #...# .#### ....#", 4, 4),
    sign("श", ".##..## #..#..# ...#..# .##...# ..#...# ...#..# ....#.#", 6, 6),
    sign("ष", "##### #...# ##..# #.#.# .#### ....# ....#", 4, 4),
    sign("स", "###### ..#..# ..#..# .##### .#...# ..#..# ...#.#", 5, 5),
    sign("ह", "##### ..#.. .#### #.... .###. #..#. ..#..", 2, 0),
    sign("क्ष", ".##..## #..#..# .##...# #.##### #..#..# .##...# ...#..#", 6, 6),
    sign("ज्ञ", "####### ......# #.....# #.##### .#.#..# ..#...# ...#..#", 6, 6),
    sign("त्र", "##### ....# ##### ...## ..#.# .#..# #...#", 4, 4),
    sign("श्र", ".##..## #..#..# ..#...# .###### ...#..# ..#...# .#....#", 6, 6),
    sign("रु", "###### ...#.. ...### ..#..# .#..#. ..#... ...#..", 2, 0),
    sign("रू", "####### ...#... ...#.## ..###.. .#...#. ..#...# ...#...", 2, 0),
    sign("ा", "# # # # # # #", 0, 0),
    free("ः", 2, "# . . #"),
    free("ऽ", 1, ".## #.. .#. ..# ##."),
    free("।", 0, "# # # # # # #"),
    free("॥", 0, "#.# #.# #.# #.# #.# #.# #.#"),
    free("ॐ", -3, "...#..#.. ....##... ......... .##...... ...#.##.. ..##.#..# ...###..# ...#...#. #..#..... .##......"),
    free("०", 1, ".##. #..# #..# #..# #..# .##."),
    free("१", 1, ".##. #..# .### ..#. ..#. ...#"),
    free("२", 1, ".##. ...# ..#. .#.. ..#. ...#"),
    free("३", 1, ".##. ...# .##. ...# .##. ...#"),
    free("४", 1, "#...# .#.#. ..#.. .#.#. #...# .###."),
    free("५", 1, "#..# #..# .### ..#. ..#. ...#"),
    free("६", 1, ".### #... .##. #... #.## .##."),
    free("७", 1, "#.... #.##. #.#.# #...# #...# .###."),
    free("८", 1, "...# ..#. .#.. #... #... .###"),
    free("९", 1, ".##. #.#. ##.. .#.# ..#. ...#"),
    free("॰", 1, ".#. #.# .#."),
];

const MARKS: &[Mark] = &[
    Mark { c: 'ी', first: -2, rows: ".###. #...#", foot: 4 },
    Mark { c: 'ु', first: 7, rows: ".##. ...# ###.", foot: 1 },
    Mark { c: 'ू', first: 7, rows: ".##. #... .###", foot: 2 },
    Mark { c: 'ृ', first: 7, rows: ".# #. .#", foot: 1 },
    Mark { c: 'े', first: -3, rows: "#.. .#. ..#", foot: 2 },
    Mark { c: 'ै', first: -3, rows: "#.#.. .#.#. ..#.#", foot: 4 },
    Mark { c: 'ॅ', first: -3, rows: "#..# .##.", foot: 2 },
    Mark { c: 'ँ', first: -4, rows: "..#.. #...# .###.", foot: 2 },
    Mark { c: 'ं', first: -2, rows: "#", foot: 0 },
    Mark { c: DOT, first: 8, rows: "#", foot: 1 },
    Mark { c: NO_VOWEL, first: 7, rows: "#. .#", foot: 0 },
    // र before others, and after them
    Mark { c: RA, first: -3, rows: ".## #.. .#.", foot: 1 },
    Mark { c: '/', first: 5, rows: "..# .#. #..", foot: 3 },
    Mark { c: '^', first: 7, rows: ".#. #.#", foot: 1 },
];
