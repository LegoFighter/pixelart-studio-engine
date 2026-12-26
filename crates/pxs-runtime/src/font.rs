//! The runtime's pixel fonts: glyph for glyph those of pixel-core, the small engine of our earlier browser games
//! (ARCHITECTURE.md). FONT5X7 (advance 6) is what `gfx.text` draws; FONT3X5 (advance 4) is the tiny one,
//! `font = "tiny"`, and what the runtime's own lines (the error overlay) use. Lower case is drawn as upper case.
//!
//! pixel-core's games speak English; the makers here do not all. So the letters of the other languages that write in
//! Latin letters are here too (`MARKS`, `MORE`): in the 5 × 7 font with their marks, in the tiny one Ä, Ö and Ü with
//! theirs and the others without. Every glyph stays in its cell, so a text is as wide and as high as before. A
//! character neither font knows is drawn as its space.

use std::collections::HashMap;
use std::sync::OnceLock;

/// One of the two fonts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Font {
    /// pixel-core's FONT5X7: 5 × 7 glyphs, advance 6
    #[default]
    Big,
    /// pixel-core's FONT3X5: 3 × 5 glyphs, advance 4
    Tiny,
}

impl Font {
    /// How far one character moves the pen.
    pub fn advance(self) -> i32 {
        match self {
            Font::Big => 6,
            Font::Tiny => 4,
        }
    }

    /// How tall a glyph is.
    pub fn height(self) -> i32 {
        match self {
            Font::Big => 7,
            Font::Tiny => 5,
        }
    }

    /// How far a newline moves down (pixel-core draws one line at a time; two pixels between 5 × 7 lines, one
    /// between tiny ones as before).
    pub fn line(self) -> i32 {
        match self {
            Font::Big => 9,
            Font::Tiny => 6,
        }
    }

    fn cols(self) -> i32 {
        match self {
            Font::Big => 5,
            Font::Tiny => 3,
        }
    }

    /// The glyph's rows, the top first; bit `cols - 1` is the left column. A letter whose mark the font lacks is drawn
    /// without it, any other character it lacks is its space.
    fn rows(self, c: char) -> [u8; 7] {
        let g = glyphs();
        let table = if self == Font::Big { &g.big } else { &g.tiny };
        table.get(&c).or_else(|| table.get(&bare(c)?)).copied().unwrap_or([0; 7])
    }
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

/// What a character is drawn as where a font has no glyph of its own for it: a letter without its mark, a typeset
/// quotation mark or dash as the plain one.
fn bare(c: char) -> Option<char> {
    if let Some(l) = MARKS.iter().find_map(|(with, without, ..)| Some(without.chars().nth(with.chars().position(|m| m == c)?)?)) {
        return Some(l);
    }
    Some(match c {
        '“' | '”' | '„' | '‟' => '"',
        '‘' | '’' | '‛' | '`' | '´' => '\'',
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
        for (c, bits) in TINY_MARKED.iter().chain(TINY_MORE).chain(FONT3X5) {
            let mut g = [0u8; 7];
            for (i, b) in bits.bytes().enumerate() {
                g[i / 3] |= ((b == b'1') as u8) << (2 - i % 3);
            }
            tiny.insert(*c, g);
        }
        Glyphs { big, tiny }
    })
}

/// The characters of one line as a font draws them: upper case (pixel-core's `toUpperCase`), one glyph each.
pub fn chars_of(line: &str) -> impl Iterator<Item = char> + '_ {
    line.chars().filter(|&c| c != '\r').flat_map(char::to_uppercase)
}

/// The width of one line at size 1: pixel-core's `length * advance - 1`, 0 for an empty line.
pub fn line_width(font: Font, line: &str) -> i32 {
    let n = chars_of(line).count() as i32;
    if n == 0 { 0 } else { n * font.advance() - 1 }
}

/// Whether pixel-core's own font has a character: the others are ours, and it left them empty.
pub(crate) fn of_pixel_core(font: Font, c: char) -> bool {
    match font {
        Font::Tiny => FONT3X5.iter().any(|(g, _)| *g == c),
        _ => FONT5X7.iter().any(|(g, _)| *g == c),
    }
}

/// Calls `dot(dx, dy)` for every lit pixel of one character's glyph, (0, 0) its top left.
pub fn glyph_dots(font: Font, c: char, mut dot: impl FnMut(i32, i32)) {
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
        assert_eq!(picture(Font::Big, '漢'), vec!["....."; 7]);
        assert_eq!(picture(Font::Tiny, 'A'), [".#.", "#.#", "###", "#.#", "#.#"]);
        assert_eq!(picture(Font::Tiny, 'x'), ["...", "#.#", ".#.", "#.#", "..."], "pixel-core's small cross");
        assert_eq!(picture(Font::Tiny, '?'), ["##.", "..#", ".#.", "...", ".#."], "kept from the runtime's own font");
        assert_eq!(picture(Font::Tiny, '漢'), vec!["..."; 5]);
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
        for (c, _) in TINY_MARKED {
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

    /// Every letter the languages of the Engine write in Latin letters shows in both fonts.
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
        }
    }

    #[test]
    fn widths_follow_the_advance() {
        assert_eq!(line_width(Font::Big, "Hi!"), 17);
        assert_eq!(line_width(Font::Tiny, "A1x"), 11);
        assert_eq!(line_width(Font::Big, ""), 0);
        // ß is SS, as JavaScript's toUpperCase makes it
        assert_eq!(line_width(Font::Big, "ß"), 11);
        assert_eq!(width("AB\nABCD"), 15);
    }
}
