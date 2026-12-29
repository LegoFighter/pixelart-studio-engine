//! The runtime's pixel fonts: glyph for glyph those of pixel-core, the small engine of our earlier browser games
//! (ARCHITECTURE.md). FONT5X7 (advance 6) is what `gfx.text` draws; FONT3X5 (advance 4) is the tiny one,
//! `font = "tiny"`, and what the runtime's own lines (the error overlay) use. Lower case is drawn as upper case in both.
//! The third, `font = "book"`, is ours, with small letters, and lies in letters.rs.
//!
//! pixel-core's games speak English; the makers here do not all. So the letters of the other languages that write in
//! Latin letters are here too (`MARKS`, `MORE`): in the 5 × 7 font with their marks, in the tiny one Ä, Ö and Ü with
//! theirs and the others without. And those of Russian and Ukrainian (`CYRILLIC`), where a Latin letter has the same
//! shape that one (`ALIKE`). Every glyph stays in its cell, so a text is as wide and as high as before. Hiragana and
//! katakana (kana.rs), Chinese and Korean (han.rs) and Thai (thai.rs) are wider than a cell and take the room they need, in
//! the 5 × 7 font and the one for reading. A character neither font knows is drawn as its space (`shows` says which).

use crate::letters::{self, Letter};
use crate::{han, kana, thai};
use std::collections::HashMap;
use std::sync::OnceLock;

/// One of the fonts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Font {
    /// pixel-core's FONT5X7: 5 × 7 glyphs, advance 6
    #[default]
    Big,
    /// pixel-core's FONT3X5: 3 × 5 glyphs, advance 4
    Tiny,
    /// the one for reading: small letters and capitals, each as wide as it is
    Book,
}

impl Font {
    /// How far this character moves the pen: in the two fonts of pixel-core all the same, but for the letters
    /// of Asia (`asian`). A mark of Thai does not move it at all.
    pub fn advance(self, c: char) -> i32 {
        match self {
            Font::Tiny => 4,
            _ => match asian(c) {
                Some((_, 1..)) => 0,
                Some((l, _)) => l.wide + 1,
                None if self == Font::Big => 6,
                None => book(c).wide + 1,
            },
        }
    }

    /// How tall a glyph is; in the font for reading from the top of the capitals to the bottom of a g.
    pub fn height(self) -> i32 {
        match self {
            Font::Big => 7,
            Font::Tiny => 5,
            Font::Book => 9,
        }
    }

    /// How far a newline moves down (pixel-core draws one line at a time; two pixels between 5 × 7 lines, one
    /// between tiny ones as before).
    pub fn line(self) -> i32 {
        match self {
            Font::Big => 9,
            Font::Tiny => 6,
            Font::Book => 11,
        }
    }

    fn cols(self) -> i32 {
        if self == Font::Tiny { 3 } else { 5 }
    }

    /// The glyph's rows in a font of pixel-core, the top first; bit `cols - 1` is the left column. A letter whose mark
    /// the font lacks is drawn without it, any other character it lacks is its space.
    fn rows(self, c: char) -> [u8; 7] {
        let g = glyphs();
        let table = if self == Font::Big { &g.big } else { &g.tiny };
        table.get(&c).or_else(|| table.get(&bare(c)?)).copied().unwrap_or([0; 7])
    }
}

/// The letters of Japanese, Chinese, Korean and Thai, which the 5 × 7 font and the one for reading share, and how many columns
/// left of the pen each begins (only a mark over or under the letter before it does).
fn asian(c: char) -> Option<(Letter, i32)> {
    if c < '\u{e00}' {
        return None; // (most of what is written)
    }
    kana::letter(c).copied().or_else(|| han::letter(c)).map(|l| (l, 0)).or_else(|| thai::letter(c))
}

/// How the font for reading draws a character: a letter whose mark it lacks without it, any other it lacks as a space.
fn book(c: char) -> &'static Letter {
    let near = || {
        let plain = bare(c.to_uppercase().next()?)?;
        letters::letter(if c.is_lowercase() { letters::small(plain) } else { plain })
    };
    letters::letter(c).or_else(near).unwrap_or(&letters::SPACE)
}

// pixel-core's tables as they stand in surface.ts (taken from it by a script, not by hand).
const FONT5X7: &[(char, [&str; 7])] = &[
    ('0', [".###.", "#..##", "#.#.#", "#.#.#", "##..#", "#...#", ".###."]),
    ('1', ["..#..", ".##..", "..#..", "..#..", "..#..", "..#..", ".###."]),
    ('2', [".###.", "#...#", "....#", "..##.", ".#...", "#....", "#####"]),
    ('3', ["####.", "....#", "....#", ".###.", "....#", "....#", "####."]),
    ('4', ["#...#", "#...#", "#...#", "#####", "....#", "....#", "....#"]),
    ('5', ["#####", "#....", "####.", "....#", "....#", "#...#", ".###."]),
    ('6', [".###.", "#....", "####.", "#...#", "#...#", "#...#", ".###."]),
    ('7', ["#####", "....#", "...#.", "..#..", ".#...", ".#...", ".#..."]),
    ('8', [".###.", "#...#", "#...#", ".###.", "#...#", "#...#", ".###."]),
    ('9', [".###.", "#...#", "#...#", ".####", "....#", "....#", ".###."]),
    ('A', [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"]),
    ('B', ["####.", "#...#", "#...#", "####.", "#...#", "#...#", "####."]),
    ('C', [".####", "#....", "#....", "#....", "#....", "#....", ".####"]),
    ('D', ["####.", "#...#", "#...#", "#...#", "#...#", "#...#", "####."]),
    ('E', ["#####", "#....", "#....", "####.", "#....", "#....", "#####"]),
    ('F', ["#####", "#....", "#....", "####.", "#....", "#....", "#...."]),
    ('G', [".####", "#....", "#....", "#..##", "#...#", "#...#", ".####"]),
    ('H', ["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"]),
    ('I', [".###.", "..#..", "..#..", "..#..", "..#..", "..#..", ".###."]),
    ('J', ["..###", "...#.", "...#.", "...#.", "#..#.", "#..#.", ".##.."]),
    ('K', ["#...#", "#..#.", "#.#..", "##...", "#.#..", "#..#.", "#...#"]),
    ('L', ["#....", "#....", "#....", "#....", "#....", "#....", "#####"]),
    ('M', ["#...#", "##.##", "#.#.#", "#...#", "#...#", "#...#", "#...#"]),
    ('N', ["#...#", "##..#", "#.#.#", "#..##", "#...#", "#...#", "#...#"]),
    ('O', [".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."]),
    ('P', ["####.", "#...#", "#...#", "####.", "#....", "#....", "#...."]),
    ('Q', [".###.", "#...#", "#...#", "#...#", "#.#.#", "#..#.", ".##.#"]),
    ('R', ["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"]),
    ('S', [".####", "#....", "#....", ".###.", "....#", "....#", "####."]),
    ('T', ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."]),
    ('U', ["#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."]),
    ('V', ["#...#", "#...#", "#...#", "#...#", "#...#", ".#.#.", "..#.."]),
    ('W', ["#...#", "#...#", "#...#", "#...#", "#.#.#", "##.##", "#...#"]),
    ('X', ["#...#", "#...#", ".#.#.", "..#..", ".#.#.", "#...#", "#...#"]),
    ('Y', ["#...#", "#...#", ".#.#.", "..#..", "..#..", "..#..", "..#.."]),
    ('Z', ["#####", "....#", "...#.", "..#..", ".#...", "#....", "#####"]),
    (':', [".....", "..#..", "..#..", ".....", "..#..", "..#..", "....."]),
    ('.', [".....", ".....", ".....", ".....", ".....", "..#..", "..#.."]),
    (',', [".....", ".....", ".....", ".....", ".....", "..#..", ".#..."]),
    ('!', ["..#..", "..#..", "..#..", "..#..", "..#..", ".....", "..#.."]),
    ('?', [".###.", "#...#", "....#", "..##.", "..#..", ".....", "..#.."]),
    ('+', [".....", "..#..", "..#..", "#####", "..#..", "..#..", "....."]),
    ('-', [".....", ".....", ".....", "#####", ".....", ".....", "....."]),
    ('/', ["....#", "...#.", "...#.", "..#..", ".#...", ".#...", "#...."]),
    ('%', ["##..#", "##.#.", "..#..", "..#..", ".#.##", "#..##", "....."]),
    ('(', ["...#.", "..#..", ".#...", ".#...", ".#...", "..#..", "...#."]),
    (')', [".#...", "..#..", "...#.", "...#.", "...#.", "..#..", ".#..."]),
    ('[', [".###.", ".#...", ".#...", ".#...", ".#...", ".#...", ".###."]),
    (']', [".###.", "...#.", "...#.", "...#.", "...#.", "...#.", ".###."]),
    ('\'', ["..#..", "..#..", ".....", ".....", ".....", ".....", "....."]),
    ('"', [".#.#.", ".#.#.", ".....", ".....", ".....", ".....", "....."]),
    ('=', [".....", ".....", "#####", ".....", "#####", ".....", "....."]),
    ('·', [".....", ".....", ".....", "..#..", ".....", ".....", "....."]),
    ('★', ["..#..", "..#..", "#####", ".###.", ".#.#.", "#...#", "....."]),
    ('♥', [".....", ".#.#.", "#####", "#####", ".###.", "..#..", "....."]),
    ('♦', ["..#..", ".###.", "#####", ".###.", "..#..", ".....", "....."]),
    ('→', [".....", "..#..", "...#.", "#####", "...#.", "..#..", "....."]),
    ('←', [".....", "..#..", ".#...", "#####", ".#...", "..#..", "....."]),
    ('↑', ["..#..", ".###.", "#.#.#", "..#..", "..#..", "..#..", "....."]),
    ('↓', ["..#..", "..#..", "..#..", "#.#.#", ".###.", "..#..", "....."]),
    (' ', [".....", ".....", ".....", ".....", ".....", ".....", "....."]),
];

// (pixel-core's FONT3X5 "X" is the small multiplication cross of "X3"; it has no letter X of its own)
const FONT3X5: &[(char, &str)] = &[
    ('0', "111101101101111"), ('1', "010110010010111"), ('2', "111001111100111"),
    ('3', "111001111001111"), ('4', "101101111001001"), ('5', "111100111001111"),
    ('6', "111100111101111"), ('7', "111001010010010"), ('8', "111101111101111"),
    ('9', "111101111001111"), ('+', "000010111010000"), ('-', "000000111000000"),
    ('X', "000101010101000"), ('/', "001001010100100"), (':', "000010000010000"),
    ('.', "000000000000010"), ('%', "101001010100101"), ('!', "010010010000010"),
    (' ', "000000000000000"), ('A', "010101111101101"), ('B', "110101110101110"),
    ('C', "111100100100111"), ('D', "110101101101110"), ('E', "111100110100111"),
    ('F', "111100110100100"), ('G', "111100101101111"), ('H', "101101111101101"),
    ('I', "111010010010111"), ('J', "001001001101111"), ('K', "101101110101101"),
    ('L', "100100100100111"), ('M', "101111101101101"), ('N', "111101101101101"),
    ('O', "111101101101111"), ('P', "111101111100100"), ('Q', "111101101111001"),
    ('R', "110101110101101"), ('S', "111100111001111"), ('T', "111010010010010"),
    ('U', "101101101101111"), ('V', "101101101101010"), ('W', "101101101111101"),
    ('Y', "101101010010010"), ('Z', "111001010100111"),
];

// The characters pixel-core's FONT3X5 lacks, kept from the runtime's own 3 × 5 font of before, so tiny text that
// showed them still does (an error line's quotes and brackets).
const TINY_MORE: &[(char, &str)] = &[
    (',', "000000000010100"), ('?', "110001010000010"), ('(', "001010010010001"),
    (')', "100010010010100"), ('\'', "010010000000000"), ('"', "101101000000000"),
    ('=', "000111000111000"), ('_', "000000000000111"), ('<', "001010100010001"),
    ('>', "100010001010100"), ('#', "101111101111101"), ('*', "101010101000000"),
];

// What pixel-core's FONT5X7 lacks and a game's text may have. Ours, not pixel-core's.
const MORE: &[(char, [&str; 7])] = &[
    ('&', [".##..", "#..#.", "#.#..", ".#...", "#.#.#", "#..#.", ".##.#"]),
    ('#', [".#.#.", ".#.#.", "#####", ".#.#.", "#####", ".#.#.", ".#.#."]),
    ('$', ["..#..", ".####", "#.#..", ".###.", "..#.#", "####.", "..#.."]),
    ('€', ["..###", ".#...", "####.", ".#...", "####.", ".#...", "..###"]),
    ('@', [".###.", "#...#", "#.###", "#.#.#", "#.###", "#....", ".###."]),
    ('*', [".....", "#.#.#", ".###.", "#####", ".###.", "#.#.#", "....."]),
    ('_', [".....", ".....", ".....", ".....", ".....", ".....", "#####"]),
    ('<', ["...#.", "..#..", ".#...", "#....", ".#...", "..#..", "...#."]),
    ('>', [".#...", "..#..", "...#.", "....#", "...#.", "..#..", ".#..."]),
    ('|', ["..#..", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."]),
    (';', [".....", "..#..", "..#..", ".....", "..#..", "..#..", ".#..."]),
    ('°', [".##..", "#..#.", "#..#.", ".##..", ".....", ".....", "....."]),
    ('×', [".....", "#...#", ".#.#.", "..#..", ".#.#.", "#...#", "....."]),
    ('…', [".....", ".....", ".....", ".....", ".....", ".....", "#.#.#"]),
    ('¡', ["..#..", ".....", "..#..", "..#..", "..#..", "..#..", "..#.."]),
    ('¿', ["..#..", ".....", "..#..", ".##..", "#....", "#...#", ".###."]),
    ('«', [".....", "..#.#", ".#.#.", "#.#..", ".#.#.", "..#.#", "....."]),
    ('»', [".....", "#.#..", ".#.#.", "..#.#", ".#.#.", "#.#..", "....."]),
    ('„', [".....", ".....", ".....", ".....", ".....", ".#.#.", "#.#.."]),
    ('Æ', [".####", "#.#..", "#.#..", "####.", "#.#..", "#.#..", "#.###"]),
    ('Œ', [".####", "#.#..", "#.#..", "#.##.", "#.#..", "#.#..", ".####"]),
    ('Ø', [".####", "#..##", "#.#.#", "#.#.#", "#.#.#", "##..#", "####."]),
    ('Ł', [".#...", ".#...", ".##..", "##...", ".#...", ".#...", ".####"]),
    ('Đ', [".###.", ".#..#", ".#..#", "###.#", ".#..#", ".#..#", ".###."]),
    ('Þ', ["#....", "####.", "#...#", "#...#", "####.", "#....", "#...."]),
];

// The letters that carry a mark in the 5 × 7 font, in the five rows the mark leaves them.
const LOW: &[(char, [&str; 5])] = &[
    ('A', [".###.", "#...#", "#####", "#...#", "#...#"]),
    ('C', [".####", "#....", "#....", "#....", ".####"]),
    ('D', ["####.", "#...#", "#...#", "#...#", "####."]),
    ('E', ["#####", "#....", "####.", "#....", "#####"]),
    ('G', [".####", "#....", "#..##", "#...#", ".####"]),
    ('I', [".###.", "..#..", "..#..", "..#..", ".###."]),
    ('L', ["#....", "#....", "#....", "#....", "#####"]),
    ('N', ["#...#", "##..#", "#.#.#", "#..##", "#...#"]),
    ('O', [".###.", "#...#", "#...#", "#...#", ".###."]),
    ('R', ["####.", "#...#", "####.", "#..#.", "#...#"]),
    ('S', [".####", "#....", ".###.", "....#", "####."]),
    ('T', ["#####", "..#..", "..#..", "..#..", "..#.."]),
    ('U', ["#...#", "#...#", "#...#", "#...#", ".###."]),
    ('Y', ["#...#", ".#.#.", "..#..", "..#..", "..#.."]),
    ('Z', ["#####", "...#.", "..#..", ".#...", "#####"]),
];

// The marks: the letters that have one, the same letters without it in the same order, the mark's two rows, and
// whether it hangs below the letter.
const MARKS: &[(&str, &str, [&str; 2], bool)] = &[
    ("ÄËÏÖÜŸ", "AEIOUY", [".#.#.", "....."], false),
    ("ÁÉÍÓÚÝĆŃŚŹŔĹ", "AEIOUYCNSZRL", ["...#.", "..#.."], false),
    ("ÀÈÌÒÙ", "AEIOU", [".#...", "..#.."], false),
    ("ÂÊÎÔÛ", "AEIOU", ["..#..", ".#.#."], false),
    ("ČĎĚŇŘŠŤŽĽ", "CDENRSTZL", [".#.#.", "..#.."], false),
    ("ÃÕÑĨŨ", "AONIU", [".##.#", "#..#."], false),
    ("ÅŮ", "AU", [".###.", ".#.#."], false),
    ("ĂĞ", "AG", ["#...#", ".###."], false),
    ("ŻİĖĠĊ", "ZIEGC", ["..#..", "....."], false),
    ("ŐŰ", "OU", ["..#.#", ".#.#."], false),
    ("ĀĒĪŌŪ", "AEIOU", [".###.", "....."], false),
    ("ÇŞŢȘȚ", "CSTST", ["..#..", ".#..."], true),
    ("ĄĘĮŲ", "AEIU", ["...#.", "...##"], true),
];

// The tiny font has room for one mark, two dots; and a few signs more.
const TINY_MARKED: &[(char, &str)] = &[
    ('Ä', "101010101111101"), ('Ö', "101000111101111"), ('Ü', "101000101101111"), ('&', "010101010101011"),
    ('…', "000000000000101"), ('°', "010101010000000"), (';', "000010000010100"), ('|', "010010010010010"),
];

// The letters of Russian and Ukrainian that look like none of the Latin ones.
const CYRILLIC: &[(char, [&str; 7])] = &[
    ('Б', ["#####", "#....", "#....", "####.", "#...#", "#...#", "####."]),
    ('Г', ["#####", "#....", "#....", "#....", "#....", "#....", "#...."]),
    ('Ґ', ["....#", "#####", "#....", "#....", "#....", "#....", "#...."]),
    ('Д', [".###.", ".#.#.", ".#.#.", ".#.#.", ".#.#.", "#####", "#...#"]),
    ('Є', ["..###", ".#...", "#....", "####.", "#....", ".#...", "..###"]),
    ('Ж', ["#.#.#", "#.#.#", ".###.", "..#..", ".###.", "#.#.#", "#.#.#"]),
    ('З', [".###.", "#...#", "....#", "..##.", "....#", "#...#", ".###."]),
    ('И', ["#...#", "#...#", "#..##", "#.#.#", "##..#", "#...#", "#...#"]),
    ('Й', [".#.#.", "..#..", "#...#", "#..##", "#.#.#", "##..#", "#...#"]),
    ('Л', [".####", ".#..#", ".#..#", ".#..#", ".#..#", ".#..#", "#...#"]),
    ('П', ["#####", "#...#", "#...#", "#...#", "#...#", "#...#", "#...#"]),
    ('У', ["#...#", "#...#", ".#.#.", "..#..", "..#..", ".#...", "#...."]),
    ('Ф', ["..#..", ".###.", "#.#.#", "#.#.#", "#.#.#", ".###.", "..#.."]),
    ('Ц', ["#..#.", "#..#.", "#..#.", "#..#.", "#..#.", "#####", "....#"]),
    ('Ч', ["#...#", "#...#", "#...#", ".####", "....#", "....#", "....#"]),
    ('Ш', ["#.#.#", "#.#.#", "#.#.#", "#.#.#", "#.#.#", "#.#.#", "#####"]),
    ('Щ', ["#.#.#", "#.#.#", "#.#.#", "#.#.#", "#.#.#", "#####", "....#"]),
    ('Ъ', ["##...", ".#...", ".#...", ".###.", ".#..#", ".#..#", ".###."]),
    ('Ы', ["#...#", "#...#", "#...#", "##..#", "#.#.#", "#.#.#", "##..#"]),
    ('Ь', ["#....", "#....", "#....", "####.", "#...#", "#...#", "####."]),
    ('Э', ["###..", "...#.", "....#", ".####", "....#", "...#.", "###.."]),
    ('Ю', ["#..#.", "#.#.#", "#.#.#", "###.#", "#.#.#", "#.#.#", "#..#."]),
    ('Я', [".####", "#...#", "#...#", ".####", "..#.#", ".#..#", "#...#"]),
];

// The same in 3 × 5. (Х stands here too, since pixel-core's X is a multiplication cross.)
const TINY_CYRILLIC: &[(char, &str)] = &[
    ('Б', "111100110101110"), ('Г', "111100100100100"), ('Ґ', "001111100100100"), ('Д', "011011011111101"),
    ('Ё', "101000111110111"), ('Є', "011100110100011"), ('Ж', "101010111010101"), ('З', "110001010001110"),
    ('И', "101101111111101"), ('Й', "010000101111101"), ('Ї', "101000010010010"), ('Л', "011101101101101"),
    ('П', "111101101101101"), ('У', "101101011001110"), ('Ф', "010111101111010"), ('Х', "101101010101101"),
    ('Ц', "101101101111001"), ('Ч', "101101011001001"), ('Ш', "101101111111111"), ('Щ', "101101111111011"),
    ('Ъ', "110010011011011"), ('Ы', "101101111101111"), ('Ь', "100100110101110"), ('Э', "110001111001110"),
    ('Ю', "100101111101100"), ('Я', "011101011101101"),
];

/// Cyrillic letters that are drawn as Latin ones, and those in the same order.
pub(crate) const ALIKE: (&str, &str) = ("АВЕЁІЇКМНОРСТХ", "ABEËIÏKMHOPCTX");

/// What a character is drawn as where a font has no glyph of its own for it: a letter without its mark, a typeset
/// quotation mark or dash as the plain one.
fn bare(c: char) -> Option<char> {
    if let Some(l) = MARKS.iter().find_map(|(with, without, ..)| Some(without.chars().nth(with.chars().position(|m| m == c)?)?)) {
        return Some(l);
    }
    Some(match c {
        // (letters, digits and signs as wide as a Japanese one)
        '\u{ff01}'..='\u{ff5d}' => char::from_u32(c as u32 - 0xfee0)?,
        '〈' | '《' => '<',
        '〉' | '》' => '>',
        '【' | '〔' => '[',
        '】' | '〕' => ']',
        '“' | '”' | '„' | '‟' => '"',
        '‘' | '’' | '‛' | '`' | '´' | 'ʼ' => '\'',
        '‚' => ',',
        '–' | '—' | '‑' | '−' => '-',
        '×' => 'X',
        '¿' => '?',
        '¡' => '!',
        '«' => '<',
        '»' => '>',
        '€' => 'E',
        '$' => 'S',
        'Æ' => 'A',
        'Œ' => 'O',
        'Þ' => 'P',
        '\u{a0}' | '\u{202f}' => ' ',
        '№' => '#',
        'Ł' | 'Ļ' | 'Ŀ' => 'L',
        'Đ' | 'Ð' => 'D',
        'Ø' | 'Ơ' => 'O',
        'Ư' => 'U',
        'Ģ' | 'Ĝ' => 'G',
        'Ķ' => 'K',
        'Ņ' => 'N',
        // Vietnamese stacks two marks on a letter: no room for either
        '\u{1ea0}'..='\u{1eb7}' => 'A',
        '\u{1eb8}'..='\u{1ec7}' => 'E',
        '\u{1ec8}'..='\u{1ecb}' => 'I',
        '\u{1ecc}'..='\u{1ee3}' => 'O',
        '\u{1ee4}'..='\u{1ef1}' => 'U',
        '\u{1ef2}'..='\u{1ef9}' => 'Y',
        _ => return None,
    })
}

struct Glyphs {
    big: HashMap<char, [u8; 7]>,
    tiny: HashMap<char, [u8; 7]>,
}

fn glyphs() -> &'static Glyphs {
    static G: OnceLock<Glyphs> = OnceLock::new();
    G.get_or_init(|| {
        let bits = |row: &str| row.bytes().fold(0, |acc, b| acc << 1 | (b == b'#') as u8);
        let mut big = HashMap::new();
        for (c, rows) in MORE.iter().chain(FONT5X7) {
            big.insert(*c, rows.map(bits));
        }
        for (with, without, mark, below) in MARKS {
            for (c, letter) in with.chars().zip(without.chars()) {
                let low = LOW.iter().find(|(l, _)| *l == letter).expect("a letter with a mark stands in LOW").1;
                let rows = if *below { low.iter().chain(mark) } else { mark.iter().chain(&low) };
                let mut g = [0u8; 7];
                rows.zip(&mut g).for_each(|(row, to)| *to = bits(row));
                big.insert(c, g);
            }
        }
        let mut tiny = HashMap::new();
        for (c, rows) in CYRILLIC {
            big.insert(*c, rows.map(bits));
        }
        for (c, bits) in TINY_CYRILLIC.iter().chain(TINY_MARKED).chain(TINY_MORE).chain(FONT3X5) {
            let mut g = [0u8; 7];
            for (i, b) in bits.bytes().enumerate() {
                g[i / 3] |= ((b == b'1') as u8) << (2 - i % 3);
            }
            tiny.insert(*c, g);
        }
        for (c, latin) in ALIKE.0.chars().zip(ALIKE.1.chars()) {
            for all in [&mut big, &mut tiny] {
                if let (false, Some(&g)) = (all.contains_key(&c), all.get(&latin)) {
                    all.insert(c, g);
                }
            }
        }
        Glyphs { big, tiny }
    })
}

/// The characters of one line as a font draws them: upper case (pixel-core's `toUpperCase`), one glyph each.
pub fn chars_of(line: &str) -> impl Iterator<Item = char> + '_ {
    drawn(line).flat_map(char::to_uppercase)
}

/// A line's characters without those that nobody sees, each mark of Thai in its place.
fn drawn(line: &str) -> impl Iterator<Item = char> + '_ {
    thai::placed(line.chars().filter(|&c| c != '\r' && c != BREAK))
}

/// Unicode's space of no width: a line may break there.
const BREAK: char = '\u{200b}';

/// The same for any font: the one for reading has small letters of its own.
pub fn letters_of(font: Font, line: &str) -> impl Iterator<Item = char> + '_ {
    let (book, most) = if font == Font::Book { (true, 1) } else { (false, 3) };
    drawn(line).flat_map(move |c| c.to_uppercase().take(most).map(move |up| if book { c } else { up }))
}

/// How far one line moves the pen at size 1, the pixel after its last letter with it.
fn pen_way(font: Font, line: &str) -> i64 {
    letters_of(font, line).map(|c| font.advance(c) as i64).sum()
}

/// How far a newline moves down in this text: Thai, with its marks over and under the letters, needs more than a line has.
pub fn step(font: Font, text: &str) -> i32 {
    if font != Font::Tiny && text.chars().any(thai::is) { thai::LINE } else { font.line() }
}

/// The width of one line at size 1: pixel-core's `length * advance - 1`, 0 for an empty line.
pub fn line_width(font: Font, line: &str) -> i32 {
    (pen_way(font, line) - 1).clamp(0, i32::MAX as i64) as i32
}

/// A text in lines of at most this width at size 1: words stay whole, and one that is wider than a line is broken. A
/// newline begins a new line as well; several spaces are one. Chinese breaks at any character, Japanese before a kanji, Thai where a space of no
/// width stands; no line begins with a full stop or another sign that belongs to what is before it. Each line goes to
/// `done` as soon as it is full.
pub fn wrap<E>(font: Font, text: &str, width: i32, mut done: impl FnMut(&str) -> Result<(), E>) -> Result<(), E> {
    let most = width.max(0) as i64 + 1;
    let space = font.advance(' ') as i64;
    for part in text.split('\n') {
        let (mut line, mut at) = (String::new(), 0);
        // (a space of Japanese is one like the others)
        for word in part.split([' ', '\t', '\r', '\u{3000}']).filter(|w| !w.is_empty()) {
            let mut gap = if line.is_empty() { 0 } else { space };
            for piece in pieces(word) {
                let way = pen_way(font, piece);
                if !line.is_empty() && at + gap + way > most {
                    done(&line)?;
                    line.clear();
                    (at, gap) = (0, 0);
                }
                if gap > 0 {
                    line.push(' ');
                }
                if way <= most {
                    line.push_str(piece);
                    at += gap + way;
                    gap = 0;
                    continue;
                }
                for c in piece.chars() {
                    line.push(c);
                    at = pen_way(font, &line);
                    if at > most && line.chars().nth(1).is_some() {
                        let cut = last_cut(&line);
                        done(&line[..cut])?;
                        line.drain(..cut);
                        at = pen_way(font, &line);
                    }
                }
                gap = 0;
            }
        }
        done(&line)?;
    }
    Ok(())
}

/// A word in the pieces that stay whole on a line.
fn pieces(word: &str) -> impl Iterator<Item = &str> {
    let mut rest = word;
    std::iter::from_fn(move || {
        let cut = rest.char_indices().zip(rest.chars().skip(1)).find(|&((_, a), b)| a == BREAK || (han::is(b) || han::is(a) && !kana::is(b)) && !together(a, b));
        let (piece, more) = rest.split_at(cut.map_or(rest.len(), |((at, a), _)| at + a.len_utf8()));
        rest = more;
        Some(piece).filter(|p| !p.is_empty())
    })
}

/// Whether no line ends between these two.
fn together(a: char, b: char) -> bool {
    kana::hangs(b) || "「『（［｛〈《【〔".contains(a) || thai::together(a, b)
}

/// Where a line that has become one character too wide ends: before that one, or earlier if they belong together.
fn last_cut(line: &str) -> usize {
    let two = line.char_indices().skip(1).zip(line.chars());
    let last = line.char_indices().next_back().map_or(0, |(at, _)| at);
    two.filter(|&((_, b), a)| !together(a, b)).last().map_or(last, |((at, _), _)| at)
}

/// Whether a text in this font shows this character: with its own glyph, or with the plain letter or sign it stands on
/// where the font has no room for its mark. What it does not show is a gap in the text, as wide as a space (another alphabet, an
/// emoji); a space and the ends of lines are none.
pub fn shows(font: Font, c: char) -> bool {
    c.is_whitespace() || c == BREAK
        || letters_of(font, c.encode_utf8(&mut [0; 4])).all(|c| {
            let mut some = false;
            glyph_dots(font, c, |_, _| some = true);
            some
        })
}

/// Whether pixel-core's own font has a character: the others are ours, and it left them empty.
pub(crate) fn of_pixel_core(font: Font, c: char) -> bool {
    match font {
        Font::Tiny => FONT3X5.iter().any(|(g, _)| *g == c),
        _ => FONT5X7.iter().any(|(g, _)| *g == c),
    }
}

/// Calls `dot(dx, dy)` for every lit pixel of one character's glyph, (0, 0) its top left. (In the font for reading the
/// marks of a capital lie over that, and a g hangs down to row 8.)
pub fn glyph_dots(font: Font, c: char, mut dot: impl FnMut(i32, i32)) {
    if let Some((l, back)) = asian(c).filter(|_| font != Font::Tiny) {
        return l.dots(|x, y| dot(x - back, y));
    }
    if font == Font::Book {
        return book(c).dots(dot);
    }
    let (cols, rows) = (font.cols(), font.rows(c));
    for (y, bits) in rows.iter().take(font.height() as usize).enumerate() {
        for x in 0..cols {
            if bits & (1 << (cols - 1 - x)) != 0 {
                dot(x, y as i32);
            }
        }
    }
}

/// How far one character of the tiny font moves the pen, and how tall its line is (the hosts' own lines).
pub const ADVANCE: i32 = 4;
pub const LINE: i32 = 6;

/// Calls `dot` for every lit pixel of `text` in the tiny font placed at (x, y).
pub fn each_dot(text: &str, x: i32, y: i32, mut dot: impl FnMut(i32, i32)) {
    for (row, line) in text.split('\n').enumerate() {
        for (i, c) in chars_of(line).enumerate() {
            let px = x + i as i32 * ADVANCE;
            glyph_dots(Font::Tiny, c, |dx, dy| dot(px + dx, y + row as i32 * LINE + dy));
        }
    }
}

/// The width in pixels of the widest line of `text` in the tiny font.
pub fn width(text: &str) -> i32 {
    text.split('\n').map(|l| line_width(Font::Tiny, l)).max().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One character as text draws it (upper case first).
    fn picture(font: Font, c: char) -> Vec<String> {
        let mut rows = vec![vec!['.'; font.cols() as usize]; font.height() as usize];
        let c = chars_of(&c.to_string()).next().unwrap();
        glyph_dots(font, c, |x, y| rows[y as usize][x as usize] = '#');
        rows.into_iter().map(|r| r.into_iter().collect()).collect()
    }

    #[test]
    fn glyphs_are_pixel_cores() {
        assert_eq!(picture(Font::Big, 'G'), [".####", "#....", "#....", "#..##", "#...#", "#...#", ".####"]);
        // lower case is upper case; what the font lacks is its space
        assert_eq!(picture(Font::Big, 'q'), [".###.", "#...#", "#...#", "#...#", "#.#.#", "#..#.", ".##.#"]);
        assert_eq!(picture(Font::Big, 'ع'), vec!["....."; 7]);
        assert_eq!(picture(Font::Tiny, 'A'), [".#.", "#.#", "###", "#.#", "#.#"]);
        assert_eq!(picture(Font::Tiny, 'x'), ["...", "#.#", ".#.", "#.#", "..."], "pixel-core's small cross");
        assert_eq!(picture(Font::Tiny, '?'), ["##.", "..#", ".#.", "...", ".#."], "kept from the runtime's own font");
        assert_eq!(picture(Font::Tiny, 'ع'), vec!["..."; 5]);
    }

    /// Nothing of pixel-core's own is drawn differently for the letters we added.
    #[test]
    fn our_glyphs_replace_none_of_pixel_cores() {
        for (c, _) in MORE {
            assert!(!FONT5X7.iter().any(|(p, _)| p == c), "{c}");
        }
        for c in MARKS.iter().flat_map(|m| m.0.chars()) {
            assert!(!FONT5X7.iter().any(|(p, _)| *p == c), "{c}");
        }
        for (c, _) in TINY_MARKED.iter().chain(TINY_CYRILLIC) {
            assert!(!FONT3X5.iter().chain(TINY_MORE).any(|(p, _)| p == c), "{c}");
        }
    }

    #[test]
    fn a_letter_keeps_its_mark() {
        assert_eq!(picture(Font::Big, 'ö'), [".#.#.", ".....", ".###.", "#...#", "#...#", "#...#", ".###."]);
        assert_eq!(picture(Font::Big, 'Ç'), [".####", "#....", "#....", "#....", ".####", "..#..", ".#..."]);
        assert_eq!(picture(Font::Tiny, 'ü'), ["#.#", "...", "#.#", "#.#", "###"]);
        // what has no room for its mark is the letter without it, never a gap
        assert_eq!(picture(Font::Tiny, 'é'), picture(Font::Tiny, 'E'));
        assert_eq!(picture(Font::Big, 'ế'), picture(Font::Big, 'E'));
        assert_eq!(picture(Font::Big, '’'), picture(Font::Big, '\''));
        assert_eq!(picture(Font::Big, '–'), picture(Font::Big, '-'));
    }

    /// Every letter the languages of the Engine write in Latin letters shows in every font.
    #[test]
    fn no_latin_letter_is_a_gap() {
        for c in "äöüßàâæçéèêëîïôœùûÿñáíóúãõąćęłńśźżčďěňřšťůýžåøğıışțăơưđấềịợủỹ¿¡«»„“”’…–€$&#@".chars() {
            for font in [Font::Big, Font::Tiny] {
                if font == Font::Tiny && c == '@' {
                    continue; // three columns are too few
                }
                for up in chars_of(&c.to_string()) {
                    assert!(font.rows(up).iter().any(|r| *r != 0), "{c} is a gap in {font:?}");
                }
            }
            // (the font for reading has every one of them with its mark, small and large)
            for l in [c, c.to_uppercase().next().unwrap()] {
                assert!(letters::letter(l).is_some(), "{l} is not in the font for reading");
            }
        }
        // it has what the 5 × 7 font has, and what it lacks is the letter without its mark or a space
        for (c, _) in FONT5X7.iter().chain(MORE) {
            assert!(*c == ' ' || letters::letter(*c).is_some(), "{c}");
        }
        assert_eq!(book('ŀ'), book('l'));
        assert_eq!(book('−'), book('-'));
        assert_eq!(book('ع'), &letters::SPACE);
    }

    /// Russian and Ukrainian: every font has every letter of both, and within an alphabet no two look alike.
    #[test]
    fn russian_and_ukrainian_can_be_read() {
        for alphabet in ["АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ", "АБВГҐДЕЄЖЗИІЇЙКЛМНОПРСТУФХЦЧШЩЬЮЯ"] {
            for font in [Font::Big, Font::Tiny, Font::Book] {
                let small = alphabet.to_lowercase();
                for letters in if font == Font::Book { vec![alphabet, &small] } else { vec![alphabet] } {
                    let mut seen: HashMap<Vec<(i32, i32)>, char> = HashMap::new();
                    for c in letters.chars() {
                        assert!(shows(font, c), "{c} is a gap in {font:?}");
                        let mut dots = vec![];
                        glyph_dots(font, c, |x, y| dots.push((x, y)));
                        if let Some(twin) = seen.insert(dots, c) {
                            panic!("{twin} and {c} look the same in {font:?}");
                        }
                    }
                }
            }
        }
        // the small letters are the capitals in the two fonts that have no others, and what looks like a Latin letter is that one
        assert_eq!(picture(Font::Big, 'щ'), ["#.#.#", "#.#.#", "#.#.#", "#.#.#", "#.#.#", "#####", "....#"]);
        assert_eq!(picture(Font::Big, 'р'), picture(Font::Big, 'P'));
        assert_eq!(picture(Font::Big, 'ї'), picture(Font::Big, 'ï'));
        assert_eq!(picture(Font::Tiny, 'х'), ["#.#", "#.#", ".#.", "#.#", "#.#"], "a letter, not the cross");
        assert_eq!((book('с'), book('Ё')), (book('c'), book('Ë')));
        assert_ne!(book('к'), book('k'));
    }

    #[test]
    fn a_font_says_what_it_shows() {
        for font in [Font::Big, Font::Tiny, Font::Book] {
            for c in "aZ9?ßéŁ’№“ \n\u{a0}ґЇʼ".chars() {
                assert!(shows(font, c), "{c:?} in {font:?}");
            }
            for c in "عनΩ🙂\u{301}".chars() {
                assert!(!shows(font, c), "{c:?} in {font:?}");
            }
        }
        // Japanese: kana and its signs in the two fonts that have room for them
        for c in "あんがぱっャヴー〜、。「」『』・！？Ａｚ９｢ｶﾞ　漢龍们々한ㅋไทยก็ฯ฿๙\u{e49}\u{200b}".chars() {
            assert!(shows(Font::Big, c) && shows(Font::Book, c), "{c:?}");
        }
        assert!("あ漢한ก".chars().all(|c| !shows(Font::Tiny, c)) && shows(Font::Tiny, 'Ａ'));
        // (three columns are too few for it)
        assert!(shows(Font::Big, '@') && !shows(Font::Tiny, '@'));
    }

    #[test]
    fn widths_follow_the_advance() {
        assert_eq!(line_width(Font::Big, "Hi!"), 17);
        assert_eq!(line_width(Font::Tiny, "A1x"), 11);
        assert_eq!(line_width(Font::Big, ""), 0);
        // ß is SS, as JavaScript's toUpperCase makes it
        assert_eq!(line_width(Font::Big, "ß"), 11);
        assert_eq!(width("AB\nABCD"), 15);
        // the font for reading: each letter as wide as it is, and a pixel between two
        assert_eq!(line_width(Font::Book, "i"), 1);
        assert_eq!(line_width(Font::Book, "mil"), 7 + 1 + 1 + 1 + 2);
        assert_eq!(line_width(Font::Book, "a a"), 4 + 1 + 3 + 4);
        assert_eq!(line_width(Font::Book, "ß"), 4);
        assert_eq!(line_width(Font::Book, ""), 0);
        // kana: 8 a letter, 6 a small one, and it stands among Latin letters
        for font in [Font::Big, Font::Book] {
            assert_eq!(line_width(font, "さかな"), 3 * 8 - 1);
            assert_eq!(line_width(font, "きって"), 8 + 6 + 8 - 1);
        }
        assert_eq!(line_width(Font::Big, "HPが"), 6 + 6 + 7);
        // 10 a Chinese character or a Korean syllable; a mark of Thai takes nothing
        assert_eq!((line_width(Font::Big, "开始游戏"), line_width(Font::Book, "게임")), (39, 19));
        assert_eq!((line_width(Font::Book, "ก"), line_width(Font::Book, "กี้"), line_width(Font::Big, "ก\u{200b}ก")), (5, 5, 11));
        assert_eq!((step(Font::Book, "game\nover"), step(Font::Book, "game\nเกม")), (11, 16));
    }

    #[test]
    fn a_text_is_broken_into_lines() {
        let lines = |font, text: &str, width| {
            let mut out = vec![];
            wrap(font, text, width, |l| Ok::<_, ()>(out.push(l.to_string()))).unwrap();
            assert!(out.iter().all(|l| line_width(font, l) <= width.max(7)), "{out:?}");
            out
        };
        assert_eq!(lines(Font::Big, "one two three", 41), ["one two", "three"], "seven letters are 41 pixels");
        assert_eq!(lines(Font::Big, "one two three", 40), ["one", "two", "three"]);
        assert_eq!(lines(Font::Tiny, "one two three", 27), ["one two", "three"]);
        assert_eq!(lines(Font::Book, "ill ill ill", 21), ["ill ill", "ill"]);
        // a newline is a new line, spaces before, after and between are one or none
        assert_eq!(lines(Font::Big, " a  b \n\n c", 100), ["a b", "", "c"]);
        assert_eq!(lines(Font::Big, "", 100), [""]);
        // a word wider than a line is broken, and what comes after it goes on behind its end
        assert_eq!(lines(Font::Big, "x abcdefgh ij", 29), ["x", "abcde", "fgh", "ij"]);
        assert_eq!(lines(Font::Big, "abcdefg hi", 29), ["abcde", "fg hi"]);
        assert_eq!(lines(Font::Book, "mm", 0), ["m", "m"], "one letter at least");
        // Japanese: at its spaces, and without any at every letter, but no line begins with a sign or a small letter
        assert_eq!(lines(Font::Big, "ねこが いる", 30), ["ねこが", "いる"]);
        assert_eq!(lines(Font::Big, "ねこ　いる", 100), ["ねこ いる"]);
        assert_eq!(lines(Font::Big, "ねことまって。", 31), ["ねこと", "まって。"]);
        assert_eq!(lines(Font::Big, "ねこねこ。あ", 31), ["ねこね", "こ。あ"]);
        // Chinese anywhere, but 。 begins no line and 「 ends none; with kanji before them, and Korean at its spaces
        assert_eq!(lines(Font::Book, "把鱼带回家。风暴来了", 52), ["把鱼带回", "家。风暴来", "了"]);
        assert_eq!(lines(Font::Book, "他说「好的」", 31), ["他说", "「好的」"]);
        assert_eq!(lines(Font::Book, "魚を持って帰る", 40), ["魚を", "持って", "帰る"]);
        assert_eq!(lines(Font::Book, "HP 10 获得钥匙", 60), ["HP 10 获得钥", "匙"]);
        assert_eq!(lines(Font::Book, "게임 시작", 30), ["게임", "시작"]);
        // Thai where the space of no width stands, else between letters, never between a letter and what belongs to it
        assert_eq!(lines(Font::Book, "เริ่ม\u{200b}เกม", 25), ["เริ่ม\u{200b}", "เกม"]);
        assert_eq!(lines(Font::Book, "ที่นี่น้ำ", 20), ["ที่นี่", "น้ำ"]);
        // a space that does not break holds a sign to its word
        assert_eq!(lines(Font::Big, "ab cd\u{a0}?", 40), ["ab", "cd\u{a0}?"]);
    }
}
