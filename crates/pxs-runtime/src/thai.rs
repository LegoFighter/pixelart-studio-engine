//! Thai, for the 5 × 7 font and the one for reading. Ours, drawn for pixels: the letters are 6 high and stand on the line, ป and
//! its like rise over the capitals. Vowels stand over a letter or under it, and a tone over the vowel, so that a line needs
//! 6 pixels above the capitals' top and 3 below the line: `LINE` from one line to the next.
//!
//! A mark takes no room of its own. Where it stands depends on what is beside it, so a text goes through `placed` first,
//! which puts signs of our own (from U+F0000 on) in the marks' place: one for each place a mark can have.

use crate::letters::{drawn, Letter};
use std::collections::HashMap;
use std::iter::Peekable;
use std::sync::OnceLock;
use Mark::*;

/// From one line to the next where one of them is Thai.
pub(crate) const LINE: i32 = 16;

#[derive(Clone, Copy, PartialEq)]
enum Mark {
    /// over the letter
    Vowel,
    /// over the letter, or over its vowel
    Tone,
    /// under the letter
    Below,
}

const PLACED: u32 = 0xf0000;
/// a tone over a vowel
const HIGH: u32 = 0x1000;
/// over a letter whose stem rises at its right: a little to the left of it
const ASIDE: u32 = 0x2000;
/// ญ and ฐ without what hangs under them, where a vowel stands there
const BARE: u32 = 0x4000;

const AM: char = '\u{e33}'; // ำ is a ring over the letter before it, and า

/// Whether a character is one of Thai.
pub(crate) fn is(c: char) -> bool {
    matches!(c, '\u{e01}'..='\u{e5b}')
}

fn mark(c: char) -> Option<Mark> {
    MARKS.iter().find(|m| m.0 == c).map(|m| m.1)
}

/// Whether these two stay on one line: a letter and its marks, a vowel and the letter it is written before or after.
pub(crate) fn together(before: char, c: char) -> bool {
    mark(c).is_some() || matches!(c, 'ะ' | 'า' | AM | 'ๅ' | 'ๆ' | 'ฯ') || ('เ'..='ไ').contains(&before) && is(c)
}

/// How a character is drawn, and how many columns left of the pen it begins; none if it is not one of these. A mark's `wide`
/// is -1: it does not move the pen.
pub(crate) fn letter(c: char) -> Option<(Letter, i32)> {
    static ALL: OnceLock<HashMap<char, (Letter, i32)>> = OnceLock::new();
    if !is(c) && !matches!(c as u32, PLACED..=0xf7fff) {
        return None;
    }
    ALL.get_or_init(all).get(&c).copied()
}

fn all() -> HashMap<char, (Letter, i32)> {
    let mut all: HashMap<char, (Letter, i32)> = LETTERS.iter().map(|&(c, first, rows)| (c, (drawn(first, rows), 0))).collect();
    let sign = |c: char, how: u32| char::from_u32(PLACED + how + c as u32).unwrap_or(c);
    for c in ['ญ', 'ฐ'] {
        let rows = LETTERS.iter().find(|l| l.0 == c).map_or("", |l| l.2);
        all.insert(sign(c, BARE), (drawn(1, &rows.split(' ').take(6).collect::<Vec<_>>().join(" ")), 0));
    }
    for &(c, kind, first, rows) in MARKS {
        for how in [0, HIGH, ASIDE, HIGH | ASIDE] {
            // (a tone over a vowel stands right on it when it is three rows high, and has a row of air when it has two)
            let first = if how & HIGH != 0 && kind == Tone { -6 } else { first };
            let l = drawn(first, rows);
            let back = l.wide + 1 + if how & ASIDE != 0 { 2 } else { 0 };
            all.insert(sign(c, how), (l, back));
            if how == 0 {
                all.insert(c, (l, back));
            }
        }
    }
    all
}

/// A text's characters, each mark as the sign for its place.
pub(crate) fn placed<I: Iterator<Item = char>>(text: I) -> impl Iterator<Item = char> {
    Placed { text: text.peekable(), next: None, vowel: false, tall: false }
}

struct Placed<I: Iterator<Item = char>> {
    text: Peekable<I>,
    next: Option<char>,
    /// the letter before has a vowel over it
    vowel: bool,
    /// its stem rises at the right
    tall: bool,
}

impl<I: Iterator<Item = char>> Iterator for Placed<I> {
    type Item = char;

    fn next(&mut self) -> Option<char> {
        if let Some(c) = self.next.take() {
            return Some(c);
        }
        let c = self.text.next()?;
        if !is(c) {
            (self.vowel, self.tall) = (false, false);
            return Some(c);
        }
        let aside = if self.tall { ASIDE } else { 0 };
        let sign = |c: char, how: u32| char::from_u32(PLACED + how + c as u32);
        if c == AM {
            (self.next, self.vowel, self.tall) = (Some('า'), false, false);
            return sign('\u{e4d}', aside);
        }
        match mark(c) {
            Some(Vowel) => {
                self.vowel = true;
                sign(c, aside)
            }
            Some(Tone) => sign(c, aside | if self.vowel || self.text.peek() == Some(&AM) { HIGH } else { 0 }),
            Some(Below) => sign(c, 0),
            None => {
                (self.vowel, self.tall) = (false, "ปฝฟฬ".contains(c));
                let under = self.text.peek().is_some_and(|&n| mark(n) == Some(Below));
                if under && "ญฐ".contains(c) { sign(c, BARE) } else { Some(c) }
            }
        }
    }
}

// Each with the row its picture begins in: 0 is the capitals' top, 6 the last one over the line.
const LETTERS: &[(char, i32, &str)] = &[
    ('ก', 1, ".###. #...# .#..# #...# #...# #...#"),
    ('ข', 1, "##..# ##..# ..#.# .#..# .#..# .####"),
    ('ฃ', 1, "#.#.# ###.# ..#.# .#..# .#..# .####"),
    ('ค', 1, ".###. #...# #...# ###.# ##..# #...#"),
    ('ฅ', 1, "##.## #.#.# #...# ###.# ##..# #...#"),
    ('ฆ', 1, "##...# ###..# ..#..# .#...# ##...# ######"),
    ('ง', 1, "..## ..## ...# #..# .#.# ..##"),
    ('จ', 1, ".###. #...# ....# .##.# .##.# ..##."),
    ('ฉ', 1, ".###.. #...#. ....#. ##..#. ##..## .###.#"),
    ('ช', 1, "##...# ##.##. .#..#. #...#. #...#. #####."),
    ('ซ', 1, "#.#..# ###.#. ..#.#. #...#. #...#. #####."),
    ('ฌ', 1, ".##..#. #..#.#. .#.#.#. #..#.#. ##.#.## ##.###."),
    ('ญ', 1, ".###..# #...#.# .#..#.# ##..#.# ##..#.# #...### ....... .##.#.. .#.##.."),
    ('ฎ', 1, ".###. #...# .#..# #...# ##..# ##..# ....# .##.# ##.##"),
    ('ฏ', 1, ".###. #...# .#..# #...# ##..# ##..# ....# #.#.# #####"),
    ('ฐ', 1, ".#### #.... .###. ....# ##..# .###. ..... ##.#. .##.#"),
    ('ฑ', 1, "##.#.# ###.## .#...# .#...# .#...# .#...#"),
    ('ฒ', 1, ".##.##. #..#..# #.....# #.##..# ###...# #.....#"),
    ('ณ', 1, ".###.#. #...##. .#..##. #...##. ##..### ##..#.#"),
    ('ด', 1, ".###. #...# #...# #.#.# ###.# #...#"),
    ('ต', 1, "##.## #.#.# #...# #.#.# ###.# #...#"),
    ('ถ', 1, ".###. #...# .#..# #...# ##..# ##..#"),
    ('ท', 1, "##.##. ###..# .#...# .#...# .#...# .#...#"),
    ('ธ', 1, ".#### #.... ####. ....# #...# #####"),
    ('น', 1, "##..#. ##..#. .#..#. .#..#. .#.### .##.##"),
    ('บ', 1, "##...# ##...# .#...# .#...# .#...# .#####"),
    ('ป', -2, ".....# .....# .....# ##...# ##...# .#...# .#...# .#...# .#####"),
    ('ผ', 1, "##..# ##..# #...# #.#.# ##.## #...#"),
    ('ฝ', -2, "....# ....# ....# ##..# ##..# #...# #.#.# ##.## #...#"),
    ('พ', 1, "##...# ##.#.# .#.#.# .#.#.# .##.## .#...#"),
    ('ฟ', -2, ".....# .....# .....# ##...# ##.#.# .#.#.# .#.#.# .##.## .#...#"),
    ('ภ', 1, "..###. .#...# ..#..# .#...# ##...# ##...#"),
    ('ม', 1, "##...# ##...# .#...# .#...# ###..# ##.###"),
    ('ย', 1, "##..# ##..# #...# .##.# #...# #####"),
    ('ร', 1, ".### #... .##. ...# ..## ..##"),
    ('ฤ', 1, ".###. #...# .#..# #...# ##..# ##..# ....# ....#"),
    ('ล', 1, ".###. #...# ....# .##.# #..## #...#"),
    ('ฦ', 1, "..###. .#...# ..#..# .#...# ##...# ##...# .....# .....#"),
    ('ว', 1, ".###. #...# ....# ....# ...## ...##"),
    ('ศ', 1, ".###.# #...#. #...#. ###.#. ##..#. #...#."),
    ('ษ', 1, "##...#. ##...#. .#..### .#.#.#. .#...#. .#####."),
    ('ส', 1, ".###.# #...#. ....#. .##.#. #..##. #...#."),
    ('ห', 1, "##..## ##..## .#.#.. .##.#. .#..#. .#..#."),
    ('ฬ', -1, ".....## .....#. ##...#. ##.#.#. .#.#.#. .#.#.#. .##.##. .#...#."),
    ('อ', 1, ".###. #...# ##..# ##..# #...# .###."),
    ('ฮ', 1, ".###.# #..##. ##..#. ##..#. #...#. .###.."),
    ('ะ', 2, "#..# ###. .... #..# ###."),
    ('า', 1, ".##. #..# ...# ...# ...# ...#"),
    ('ๅ', 1, ".##. #..# ...# ...# ...# ...# ...# ...#"),
    ('เ', 1, "#. #. #. #. ## ##"),
    ('แ', 1, "#..#. #..#. #..#. #..#. ##.## ##.##"),
    ('โ', -2, ".### #... .#.. .#.. .#.. .#.. .#.. .##. .##."),
    ('ใ', -2, ".##. #.#. ..#. ..#. ..#. ..#. ..#. ..## ..##"),
    ('ไ', -2, "#.#. #.#. .##. ..#. ..#. ..#. ..#. ..## ..##"),
    ('ๆ', 1, ".###. #...# ##..# ....# ....# ....# ....#"),
    ('ฯ', 1, "#..# #..# .### ...# ...# ...#"),
    ('฿', 0, "..#.. ####. #.#.# ####. #.#.# ####. ..#.."),
    ('๐', 1, ".###. #...# #...# #...# #...# .###."),
    ('๑', 1, ".###. #...# #.#.# #.### #.... .###."),
    ('๒', 1, "#..##. #.#..# #....# #.#..# ###..# .####."),
    ('๓', 1, ".#.#. #.#.# #...# ##..# ##..# #...#"),
    ('๔', 1, ".#### #.... #.##. #.#.# #...# .###."),
    ('๕', 1, ".##.# #..#. #.##. #.#.# #...# .###."),
    ('๖', 1, "##... ..#.. .###. #...# #...# .###."),
    ('๗', 1, "###..# #.#..# #.#..# ..#..# ..#..# ...##."),
    ('๘', 1, "....# .###. #.... #.##. #...# .###."),
    ('๙', 1, "###..# #.#.#. #.##.. ..#..# ..#..# ...##."),
];

const MARKS: &[(char, Mark, i32, &str)] = &[
    ('\u{e31}', Vowel, -2, "##..# ####."), // mai han akat
    ('\u{e34}', Vowel, -2, ".###. #####"), // sara i
    ('\u{e35}', Vowel, -3, "....# .##.# #####"), // sara ii
    ('\u{e36}', Vowel, -3, "...## .#### #####"), // sara ue
    ('\u{e37}', Vowel, -3, "..#.# .##.# #####"), // sara uee
    ('\u{e47}', Vowel, -3, ".##.# #..#. #.##."), // mai taikhu
    ('\u{e4d}', Vowel, -3, ".##. #..# .##."), // nikhahit
    ('\u{e48}', Tone, -2, ".# .#"), // mai ek
    ('\u{e49}', Tone, -2, "##.# .##."), // mai tho
    ('\u{e4a}', Tone, -2, "#.#.# ##.#."), // mai tri
    ('\u{e4b}', Tone, -3, ".#. ### .#."), // mai chattawa
    ('\u{e4c}', Tone, -3, "..# ##. ##."), // thanthakhat
    ('\u{e38}', Below, 8, ".## ..#"), // sara u
    ('\u{e39}', Below, 8, "#.# ###"), // sara uu
    ('\u{e3a}', Below, 8, ".#"), // phinthu
];

#[cfg(test)]
mod tests {
    use super::*;

    /// A text's lit pixels as rows from the first tone (-6) to the last vowel (9), with a column of air before it.
    fn picture(text: &str) -> Vec<String> {
        let (mut dots, mut pen) = (vec![], 1);
        for c in placed(text.chars()) {
            let (l, back) = letter(c).unwrap_or_else(|| panic!("{c:?} is missing"));
            l.dots(|x, y| dots.push((pen + x - back, y)));
            pen += if back > 0 { 0 } else { l.wide + 1 };
        }
        let mut rows = vec![vec!['.'; pen as usize - 1]; 16];
        dots.iter().for_each(|&(x, y)| rows[(y + 6) as usize][x as usize] = '#');
        rows.into_iter().map(String::from_iter).collect()
    }

    #[test]
    fn every_letter_is_there_and_no_two_look_the_same() {
        let mut seen: HashMap<Vec<String>, char> = HashMap::new();
        for c in ('ก'..='ฮ').chain('ะ'..='า').chain('เ'..='ๆ').chain('๐'..='๙').chain(['ฯ', '฿']) {
            if c == '\u{e31}' {
                continue;
            }
            let p = picture(&c.to_string());
            assert!((3..=8).contains(&p[0].len()), "{c}");
            if let Some(twin) = seen.insert(p, c) {
                panic!("{twin} and {c} look the same");
            }
        }
        assert!(('\u{e34}'..='\u{e3a}').chain('\u{e47}'..='\u{e4d}').all(|c| mark(c).is_some()));
        assert!(letter('漢').is_none() && letter('A').is_none());
    }

    #[test]
    fn marks_have_their_place() {
        let blank = |n: usize| ".".repeat(n);
        // a tone stands low without a vowel, high over one, and high before ำ, whose ring lies under it
        assert_eq!(picture("ก่")[2..8], [&blank(6), &blank(6), ".....#", ".....#", &blank(6), "..###."]);
        assert_eq!(picture("กี่")[..8], [".....#", ".....#", &blank(6), ".....#", "..##.#", ".#####", &blank(6), "..###."]);
        assert_eq!(picture("ก้ำ")[..6], ["..##.#.....", "...##......", &blank(11), "...##......", "..#..#.....", "...##......"]);
        // over ป it keeps clear of the stem
        assert_eq!(picture("ปี")[3..7], ["....#..", ".##.#.#", "#####.#", "......#"]);
        // a vowel under ญ takes the place of what hangs there
        assert_eq!(picture("ญู")[13..], [&blank(8), ".....#.#", ".....###"]);
        assert!(together('ก', 'า') && together('เ', 'ก') && together('ก', '\u{e48}') && !together('ก', 'ก') && !together('า', 'เ'));
    }
}
