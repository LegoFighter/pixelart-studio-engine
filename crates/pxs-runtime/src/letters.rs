//! The font for reading, `font = "book"`: small letters and capitals, each as wide as it is, so that a story of many
//! lines tires nobody. Ours, drawn for pixels: small letters 5 high and mostly 4 wide, capitals 7 high like the 5 × 7
//! font beside which it stands, with the capitals' top at a text's `y` and the line 7 below it. g, j, p, q and y hang 2
//! pixels under the line, and the marks of the capitals rise 2 over them (3 for Å, 5 where Vietnamese stacks two).
//!
//! What has a mark is put together from the letter and the mark (`ABOVE`, `BELOW`), small letters like their capitals. A
//! capital under a mark of two rows gives one of its own seven, so that there is air between them. The letters of Russian
//! and Ukrainian stand among the others, but for those that look like Latin ones (`ALIKE`); Д, Ц and Щ have their feet
//! under the line. Japanese letters lie in kana.rs, Thai in thai.rs, Chinese and Korean in han.rs.

use crate::font::ALIKE;
use std::collections::HashMap;
use std::sync::OnceLock;

/// The rows of a letter: the first is `TOP` rows above the top of the capitals.
const TOP: usize = 6;
const ROWS: usize = TOP + 10;

/// How it is drawn: how wide, and its rows, the left column in the highest bit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Letter {
    pub wide: i32,
    rows: [u16; ROWS],
}

/// How wide a space is; with the pixel after it as after every letter.
pub(crate) const SPACE: Letter = Letter { wide: 2, rows: [0; ROWS] };

// A letter, the row it begins in (0 is the top of the capitals, 7 the first under the line), and its rows.
const LETTERS: &[(char, i32, &str)] = &[
    ('A', 0, ".###. #...# #...# ##### #...# #...# #...#"),
    ('B', 0, "####. #...# #...# ####. #...# #...# ####."),
    ('C', 0, ".###. #...# #.... #.... #.... #...# .###."),
    ('D', 0, "####. #...# #...# #...# #...# #...# ####."),
    ('E', 0, "#### #... #... ###. #... #... ####"),
    ('F', 0, "#### #... #... ###. #... #... #..."),
    ('G', 0, ".###. #...# #.... #..## #...# #...# .####"),
    ('H', 0, "#...# #...# #...# ##### #...# #...# #...#"),
    ('I', 0, "### .#. .#. .#. .#. .#. ###"),
    ('J', 0, "..## ...# ...# ...# ...# #..# .##."),
    ('K', 0, "#...# #..#. #.#.. ##... #.#.. #..#. #...#"),
    ('L', 0, "#... #... #... #... #... #... ####"),
    ('M', 0, "#...# ##.## #.#.# #.#.# #...# #...# #...#"),
    ('N', 0, "#...# #...# ##..# #.#.# #..## #...# #...#"),
    ('O', 0, ".###. #...# #...# #...# #...# #...# .###."),
    ('P', 0, "####. #...# #...# ####. #.... #.... #...."),
    ('Q', 0, ".###. #...# #...# #...# #.#.# #..#. .##.#"),
    ('R', 0, "####. #...# #...# ####. #.#.. #..#. #...#"),
    ('S', 0, ".###. #...# #.... .###. ....# #...# .###."),
    ('T', 0, "##### ..#.. ..#.. ..#.. ..#.. ..#.. ..#.."),
    ('U', 0, "#...# #...# #...# #...# #...# #...# .###."),
    ('V', 0, "#...# #...# #...# #...# .#.#. .#.#. ..#.."),
    ('W', 0, "#...# #...# #.#.# #.#.# #.#.# #.#.# .#.#."),
    ('X', 0, "#...# #...# .#.#. ..#.. .#.#. #...# #...#"),
    ('Y', 0, "#...# #...# .#.#. ..#.. ..#.. ..#.. ..#.."),
    ('Z', 0, "##### ....# ...#. ..#.. .#... #.... #####"),
    ('a', 2, ".##. ...# .### #..# .###"),
    ('b', 0, "#... #... ###. #..# #..# #..# ###."),
    ('c', 2, ".##. #..# #... #..# .##."),
    ('d', 0, "...# ...# .### #..# #..# #..# .###"),
    ('e', 2, ".##. #..# #### #... .###"),
    ('f', 0, ".## #.. ### #.. #.. #.. #.."),
    ('g', 2, ".### #..# #..# #..# .### ...# ###."),
    ('h', 0, "#... #... ###. #..# #..# #..# #..#"),
    ('i', 0, "# . # # # # #"),
    ('j', 0, ".# .. .# .# .# .# .# .# #."),
    ('k', 0, "#... #... #..# #.#. ##.. #.#. #..#"),
    ('l', 0, "#. #. #. #. #. #. .#"),
    ('m', 2, "######. #..#..# #..#..# #..#..# #..#..#"),
    ('n', 2, "###. #..# #..# #..# #..#"),
    ('o', 2, ".##. #..# #..# #..# .##."),
    ('p', 2, "###. #..# #..# #..# ###. #... #..."),
    ('q', 2, ".### #..# #..# #..# .### ...# ...#"),
    ('r', 2, "#.# ##. #.. #.. #.."),
    ('s', 2, ".### #... .##. ...# ###."),
    ('t', 0, ".#. .#. ### .#. .#. .#. ..#"),
    ('u', 2, "#..# #..# #..# #..# .###"),
    ('v', 2, "#...# #...# .#.#. .#.#. ..#.."),
    ('w', 2, "#...# #.#.# #.#.# #.#.# .#.#."),
    ('x', 2, "#...# .#.#. ..#.. .#.#. #...#"),
    ('y', 2, "#..# #..# #..# #..# .### ...# ###."),
    ('z', 2, "#### ..#. .#.. #... ####"),
    // letters of their own, and those whose mark does not simply stand over or under them
    ('Æ', 0, ".###### #..#... #..#... ######. #..#... #..#... #..####"),
    ('Œ', 0, ".###### #..#... #..#... #..###. #..#... #..#... .######"),
    ('Ø', -1, "....# .###. #..## #.#.# #.#.# #.#.# ##..# .###. #...."),
    ('Ł', 0, ".#... .#... .#.#. .##.. ##... .#... .####"),
    ('Đ', 0, ".###. .#..# .#..# ###.# .#..# .#..# .###."),
    ('Ð', 0, ".###. .#..# .#..# ###.# .#..# .#..# .###."),
    ('Þ', 0, "#.... #.... ####. #...# ####. #.... #...."),
    ('Ơ', 0, ".###.# #...## #...#. #...#. #...#. #...#. .###.."),
    ('Ư', 0, "#...#.# #...##. #...#.. #...#.. #...#.. #...#.. .###..."),
    ('ẞ', 0, ".###. #...# #..#. #.##. #...# #...# #.##."),
    ('Ľ', 0, "#..# #..# #... #... #... #... ####"),
    ('İ', -2, ".#. ... ### .#. .#. .#. .#. .#. ###"),
    ('Į', 0, "###. .#.. .#.. .#.. .#.. .#.. ###. .#.. .##."),
    ('Ĵ', -2, "...#. ..#.# ..... ..##. ...#. ...#. #..#. #..#. .##.."),
    ('Ħ', 0, ".#...#. ####### .#...#. .#####. .#...#. .#...#. .#...#."),
    ('Ŋ', 0, "#...# #...# ##..# #.#.# #..## #...# #...# ....# ..##."),
    ('Ŧ', 0, "##### ..#.. ..#.. .###. ..#.. ..#.. ..#.."),
    ('æ', 2, ".##.##. ...#..# .###### #..#... .######"),
    ('œ', 2, ".##.##. #..#..# #..#### #..#... .##.###"),
    ('ø', 1, "....# .###. #..## #.#.# ##..# .###. #...."),
    ('ł', 0, ".#. .#. .## ##. .#. .#. ..#"),
    ('đ', -1, "...#. ..### ...#. .###. #..#. #..#. #..#. .###."),
    ('ð', 0, ".#.#. ..#.. .#.#. .#### #...# #...# .###."),
    ('þ', 0, "#... #... ###. #..# #..# #..# ###. #... #..."),
    ('ơ', 1, "....# .##.# #..#. #..#. #..#. .##.."),
    ('ư', 1, "....# #..## #..#. #..#. #..#. .###."),
    ('ß', 0, ".##. #..# #..# #.#. #..# #..# #.#."),
    ('ď', 0, "...#.# ...#.# .###.. #..#.. #..#.. #..#.. .###.."),
    ('ť', 0, ".#..# .#..# ###.. .#... .#... .#... ..#.."),
    ('ľ', 0, "#..# #..# #... #... #... #... .#.."),
    ('ĵ', -1, ".#. #.# ... .#. .#. .#. .#. .#. .#. #.."),
    ('ħ', 0, ".#... ###.. .###. .#..# .#..# .#..# .#..#"),
    ('ŋ', 2, "###. #..# #..# #..# #..# ...# .##."),
    ('ŧ', 0, ".#. .#. ### .#. ### .#. ..#"),
    ('ı', 2, "# # # # #"),
    ('į', 0, "#. .. #. #. #. #. #. #. ##"),
    ('ỵ', 2, "#..#. #..#. #..#. #..#. .###. ...#. ###.#"),
    ('Б', 0, "##### #.... #.... ####. #...# #...# ####."),
    ('Г', 0, "#### #... #... #... #... #... #..."),
    ('Ґ', -1, "...# #### #... #... #... #... #... #..."),
    ('Д', 0, "..###. ..#.#. ..#.#. ..#.#. .#..#. .#..#. ###### #....#"),
    ('Є', 0, ".###. #...# #.... ####. #.... #...# .###."),
    ('Ж', 0, "#..#..# #..#..# .#.#.#. ..###.. .#.#.#. #..#..# #..#..#"),
    ('З', 0, ".###. #...# ....# ..##. ....# #...# .###."),
    ('И', 0, "#...# #...# #..## #.#.# ##..# #...# #...#"),
    ('Л', 0, ".#### .#..# .#..# .#..# .#..# .#..# #...#"),
    ('П', 0, "##### #...# #...# #...# #...# #...# #...#"),
    ('У', 0, "#...# #...# .#.#. .#.#. ..#.. .#... #...."),
    ('Ф', 0, "...#... .#####. #..#..# #..#..# #..#..# .#####. ...#..."),
    ('Ц', 0, "#...#. #...#. #...#. #...#. #...#. #...#. ###### .....#"),
    ('Ч', 0, "#...# #...# #...# .#### ....# ....# ....#"),
    ('Ш', 0, "#..#..# #..#..# #..#..# #..#..# #..#..# #..#..# #######"),
    ('Щ', 0, "#..#..#. #..#..#. #..#..#. #..#..#. #..#..#. #..#..#. ######## .......#"),
    ('Ъ', 0, "##... .#... .#... .###. .#..# .#..# .###."),
    ('Ы', 0, "#....# #....# #....# ###..# #..#.# #..#.# ###..#"),
    ('Ь', 0, "#... #... #... ###. #..# #..# ###."),
    ('Э', 0, ".###. #...# ....# .#### ....# #...# .###."),
    ('Ю', 0, "#..###. #.#...# #.#...# ###...# #.#...# #.#...# #..###."),
    ('Я', 0, ".#### #...# #...# .#### ..#.# .#..# #...#"),
    ('б', 0, "...# .##. #... ###. #..# #..# .##."),
    ('в', 2, "###. #..# ###. #..# ###."),
    ('г', 2, "### #.. #.. #.. #.."),
    ('ґ', 1, "..# ### #.. #.. #.. #.."),
    ('д', 2, ".###. .#.#. .#.#. .#.#. ##### #...#"),
    ('є', 2, ".### #... ###. #... .###"),
    ('ж', 2, "#.#.# #.#.# .###. #.#.# #.#.#"),
    ('з', 2, "###. ...# .##. ...# ###."),
    ('и', 2, "#..# #..# #.## ##.# #..#"),
    ('к', 2, "#..# #.#. ##.. #.#. #..#"),
    ('л', 2, ".### .#.# .#.# .#.# #..#"),
    ('м', 2, "#...# ##.## #.#.# #...# #...#"),
    ('н', 2, "#..# #..# #### #..# #..#"),
    ('п', 2, "#### #..# #..# #..# #..#"),
    ('т', 2, "##### ..#.. ..#.. ..#.. ..#.."),
    ('ф', 0, "..#.. ..#.. .###. #.#.# #.#.# #.#.# .###. ..#.. ..#.."),
    ('ц', 2, "#..#. #..#. #..#. #..#. ##### ....#"),
    ('ч', 2, "#..# #..# .### ...# ...#"),
    ('ш', 2, "#.#.# #.#.# #.#.# #.#.# #####"),
    ('щ', 2, "#.#.#. #.#.#. #.#.#. #.#.#. ###### .....#"),
    ('ъ', 2, "##... .#... .###. .#..# .###."),
    ('ы', 2, "#....# #....# ###..# #..#.# ###..#"),
    ('ь', 2, "#... #... ###. #..# ###."),
    ('э', 2, ".##. #..# ..## #..# .##."),
    ('ю', 2, "#..##. #.#..# ###..# #.#..# #..##."),
    ('я', 2, ".### #..# .### .#.# #..#"),
    ('0', 0, ".##. #..# #.## ##.# #..# #..# .##."),
    ('1', 0, ".#. ##. .#. .#. .#. .#. ###"),
    ('2', 0, ".##. #..# ...# ..#. .#.. #... ####"),
    ('3', 0, "###. ...# ...# .##. ...# ...# ###."),
    ('4', 0, "..#. .##. #.#. #.#. #### ..#. ..#."),
    ('5', 0, "#### #... ###. ...# ...# #..# .##."),
    ('6', 0, ".##. #... #... ###. #..# #..# .##."),
    ('7', 0, "#### ...# ..#. ..#. .#.. .#.. .#.."),
    ('8', 0, ".##. #..# #..# .##. #..# #..# .##."),
    ('9', 0, ".##. #..# #..# .### ...# ...# .##."),
    ('!', 0, "# # # # # . #"),
    ('?', 0, ".##. #..# ...# ..#. .#.. .... .#.."),
    ('\'', 0, "# #"),
    ('"', 0, "#.# #.#"),
    ('‘', 0, ".# #. #."),
    ('’', 0, ".# .# #."),
    ('“', 0, ".#.# #.#. #.#."),
    ('”', 0, ".#.# .#.# #.#."),
    ('°', 0, ".#. #.# .#."),
    ('(', 0, ".# #. #. #. #. #. .#"),
    (')', 0, "#. .# .# .# .# .# #."),
    ('[', 0, "## #. #. #. #. #. ##"),
    (']', 0, "## .# .# .# .# .# ##"),
    ('{', 0, "..# .#. .#. #.. .#. .#. ..#"),
    ('}', 0, "#.. .#. .#. ..# .#. .#. #.."),
    ('/', 0, "...# ...# ..#. ..#. .#.. #... #..."),
    ('\\', 0, "#... #... .#.. ..#. ..#. ...# ...#"),
    ('|', 0, "# # # # # # # # #"),
    ('%', 0, "##..# ##.#. ...#. ..#.. .#... .#.## #..##"),
    ('&', 0, ".##.. #..#. #.#.. .#... #.#.# #..#. .##.#"),
    ('#', 0, ".#.#. .#.#. ##### .#.#. ##### .#.#. .#.#."),
    ('$', 0, "..#.. .#### #.#.. .###. ..#.# ####. ..#.."),
    ('€', 0, "..##. .#..# ####. .#... ####. .#..# ..##."),
    ('£', 0, "..##. .#..# .#... ###.. .#... .#... #####"),
    ('@', 0, ".###. #...# #.### #.#.# #.### #.... .####"),
    ('*', 0, "#.# .#. #.#"),
    ('^', 0, ".#. #.#"),
    ('`', 0, "#. .#"),
    ('´', 0, ".# #."),
    ('★', 0, "...#... ...#... ####### .#####. ..###.. .##.##. .#...#."),
    ('№', 0, "#..#.... ##.#.... ##.#..#. #.##.#.# #.##..#. #..#.... #..#.###"),
    ('§', 0, ".### #... .##. #..# .##. ...# ###."),
    ('+', 2, "..#.. ..#.. ##### ..#.. ..#.."),
    ('<', 2, "..# .#. #.. .#. ..#"),
    ('>', 2, "#.. .#. ..# .#. #.."),
    ('«', 2, ".#..# #..#. .#..#"),
    ('»', 2, "#..#. .#..# #..#."),
    ('‹', 2, ".# #. .#"),
    ('›', 2, "#. .# #."),
    ('×', 2, "#.# .#. #.#"),
    ('♥', 2, ".#.#. ##### ##### .###. ..#.."),
    ('♦', 2, "..#.. .###. ##### .###. ..#.."),
    ('→', 2, "..#.. ...#. ##### ...#. ..#.."),
    ('←', 2, "..#.. .#... ##### .#... ..#.."),
    ('¡', 2, "# . # # # # #"),
    ('↑', 1, "..#.. .###. #.#.# ..#.. ..#.. ..#.."),
    ('↓', 1, "..#.. ..#.. ..#.. #.#.# .###. ..#.."),
    ('¿', 2, "..#. .... ..#. .#.. #... #..# .##."),
    ('.', 6, "#"),
    (',', 6, ".# #."),
    ('‚', 6, ".# #."),
    ('„', 6, ".#.# #.#."),
    ('…', 6, "#.#.#"),
    (':', 3, "# . . #"),
    (';', 3, ".# .. .. .# #."),
    ('=', 3, "#### .... ####"),
    ('•', 3, "### ### ###"),
    ('-', 4, "###"),
    ('–', 4, "#####"),
    ('—', 4, "#######"),
    ('~', 4, ".#.# #.#."),
    ('·', 4, "#"),
    ('_', 8, "#####"),
    ('␣', 5, "#.....# #.....# #######"),
];

// The marks above a letter: the letters that have it, the same letters without it in the same order, and its rows over a
// letter of an even width and over one of an odd width. (What stands on a letter that has a mark already comes later.)
const ABOVE: &[(&str, &str, &str, &str)] = &[
    ("ÄËÏÖÜŸ", "AEIOUY", "#..#", "#.#"),
    ("ÁÉÍÓÚÝĆŃŚŹŔĹ", "AEIOUYCNSZRL", "..#. .#..", "..# .#."),
    ("ģ", "g", "..#. .#..", "..# .#."),
    ("ÀÈÌÒÙỲ", "AEIOUY", ".#.. ..#.", "#.. .#."),
    ("ÂÊÎÔÛĈĜŜŴŶĤ", "AEIOUCGSWYH", ".##. #..#", ".#. #.#"),
    ("ČĎĚŇŘŠŤŽ", "CDENRSTZ", "#..# .##.", "#.# .#."),
    ("ÃÕÑĨŨẼỸ", "AONIUEY", ".#.# #.#.", ".##.# #..#."),
    ("ÅŮ", "AU", ".##. #..# .##.", ".#. #.# .#."),
    ("ĂĞŬŎЙ", "AGUOИ", "#..# .##.", "#...# .###."),
    ("ŻĖĠĊ", "ZEGC", ".##.", ".#."),
    ("ŐŰ", "OU", "..#..# .#..#.", ".#..# #..#."),
    ("ĀĒĪŌŪ", "AEIOU", "####", "###"),
    ("ẢẺỈỎỦỶỞỬ", "AEIOUYƠƯ", ".#.. ..#. .#..", ".#. ..# .#."),
    ("ẤẾỐẮỚỨ", "ÂÊÔĂƠƯ", "..#. .#..", "..# .#."),
    ("ẦỀỒẰỜỪ", "ÂÊÔĂƠƯ", ".#.. ..#.", "#.. .#."),
    ("ẨỂỔẲ", "ÂÊÔĂ", ".#.. ..#. .#..", ".#. ..# .#."),
    ("ẪỄỖẴ", "ÂÊÔĂ", ".#.# #.#. ....", ".##.# #..#. ....."),
    ("ỠỮ", "ƠƯ", ".#.# #.#.", ".##.# #..#."),
];

// The marks below a letter, from the first row under the line on.
const BELOW: &[(&str, &str, &str, &str)] = &[
    ("ÇŞŢȘȚĢĶĻŅŖ", "CSTSTGKLNR", "..#. .#..", ".#. #.."),
    ("ĄĘŲ", "AEU", "..#. ..##", "...#. ...##"),
    ("ẠẸỊỌỤỴẬỆỘẶỢỰ", "AEIOUYÂÊÔĂƠƯ", ".... .##.", "... .#."),
];

/// How a character is drawn, if the font has it.
pub(crate) fn letter(c: char) -> Option<&'static Letter> {
    letters().get(&c)
}

fn letters() -> &'static HashMap<char, Letter> {
    static ALL: OnceLock<HashMap<char, Letter>> = OnceLock::new();
    ALL.get_or_init(all)
}

/// The small letter of a capital.
pub(crate) fn small(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

fn bits(row: &str) -> u16 {
    row.bytes().enumerate().fold(0, |all, (x, b)| all | ((b == b'#') as u16) << (15 - x))
}

fn all() -> HashMap<char, Letter> {
    let mut all: HashMap<char, Letter> = LETTERS.iter().map(|&(c, first, rows)| (c, drawn(first, rows))).collect();
    for (marks, above) in [(ABOVE, true), (BELOW, false)] {
        for (with, without, even, odd) in marks {
            for (c, of) in with.chars().zip(without.chars()) {
                // (an i loses its dot under another mark)
                let dotless = if of == 'I' && above { 'ı' } else { small(of) };
                for (c, of) in [(c, of), (small(c), dotless)] {
                    if !all.contains_key(&c) {
                        let bare = all[&of];
                        all.insert(c, marked(bare, if bare.wide % 2 == 0 { even } else { odd }, above, matches!(of, 'Â' | 'Ê' | 'Ô' | 'Ă' | 'â' | 'ê' | 'ô' | 'ă')));
                    }
                }
            }
        }
    }
    // (the small ones too, but those that have a shape of their own)
    for (c, latin) in ALIKE.0.chars().zip(ALIKE.1.chars()).chain([('У', 'Y')]) {
        for (c, latin) in [(c, latin), (small(c), small(latin))] {
            let same = all[&latin];
            all.entry(c).or_insert(same);
        }
    }
    all
}

pub(crate) fn drawn(first: i32, rows: &str) -> Letter {
    let mut l = Letter { wide: rows.find(' ').unwrap_or(rows.len()) as i32, rows: [0; ROWS] };
    for (row, to) in rows.split(' ').zip(&mut l.rows[(TOP as i32 + first) as usize..]) {
        *to = bits(row);
    }
    l
}

/// A letter with a mark over or under its middle; `second`: over the mark it has already.
fn marked(mut l: Letter, mark: &str, above: bool, second: bool) -> Letter {
    let high = mark.split(' ').count();
    let mut top = l.rows.iter().position(|r| *r != 0).unwrap_or(TOP);
    if above && top == TOP && high > 1 {
        let twice = (top + 1..TOP + 7).find(|&r| l.rows[r] == l.rows[r - 1]).unwrap_or(top + 1);
        l.rows.copy_within(top..twice, top + 1);
        l.rows[top] = 0;
        top += 1;
    }
    let first = if above { top - high - !second as usize } else { TOP + 7 };
    let m = drawn(first as i32 - TOP as i32, mark);
    let wide = l.wide.max(m.wide);
    let (dl, dm) = ((wide - l.wide) / 2, (wide - m.wide) / 2);
    for (row, m) in l.rows.iter_mut().zip(m.rows) {
        *row = *row >> dl | m >> dm;
    }
    // (columns that stayed empty go)
    let lit = l.rows.iter().fold(0, |all, r| all | r);
    let left = lit.leading_zeros();
    l.rows.iter_mut().for_each(|r| *r <<= left);
    l.wide = 16 - (left + lit.trailing_zeros()) as i32;
    l
}

impl Letter {
    /// One of so many columns; its rows begin in row `first` (0: the capitals' top), the left column in the highest bit.
    pub(crate) fn of<const N: usize>(wide: i32, first: i32, picture: [u16; N]) -> Letter {
        let mut rows = [0; ROWS];
        rows[(TOP as i32 + first) as usize..][..N].copy_from_slice(&picture);
        Letter { wide, rows }
    }

    /// Another one in the same cell, so many columns to the right.
    pub(crate) fn join(&mut self, other: &Letter, at: i32) {
        self.rows.iter_mut().zip(other.rows).for_each(|(row, more)| *row |= more >> at);
        self.wide = self.wide.max(at + other.wide);
    }

    /// Calls `dot(dx, dy)` for every lit pixel, (0, 0) at the left of the capitals' top row.
    pub fn dots(&self, mut dot: impl FnMut(i32, i32)) {
        for (y, row) in self.rows.iter().enumerate() {
            for x in (0..self.wide).filter(|x| row & 0x8000 >> x != 0) {
                dot(x, y as i32 - TOP as i32);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rows of a letter from the first that has something to the last.
    fn picture(c: char) -> (i32, Vec<String>) {
        let l = letter(c).unwrap_or_else(|| panic!("{c} is missing"));
        let (mut dots, mut rows) = (vec![], vec![]);
        l.dots(|x, y| dots.push((x, y)));
        let (first, last) = (dots.iter().map(|d| d.1).min().unwrap(), dots.iter().map(|d| d.1).max().unwrap());
        for y in first..=last {
            rows.push((0..l.wide).map(|x| if dots.contains(&(x, y)) { '#' } else { '.' }).collect());
        }
        (first, rows)
    }

    #[test]
    fn a_letter_and_its_mark() {
        assert_eq!(picture('g'), (2, [".###", "#..#", "#..#", "#..#", ".###", "...#", "###."].map(String::from).to_vec()));
        assert_eq!(picture('ä'), (0, ["#..#", "....", ".##.", "...#", ".###", "#..#", ".###"].map(String::from).to_vec()));
        // the dots of a capital lie over it, and it stays as high as it is
        assert_eq!(picture('Ä'), (-2, [".#.#.", ".....", ".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"].map(String::from).to_vec()));
        // a mark of two rows takes one of the capital's, and there is air between them
        assert_eq!(picture('É'), (-2, ["..#.", ".#..", "....", "####", "#...", "###.", "#...", "#...", "####"].map(String::from).to_vec()));
        // an i has the mark in its dot's place, and is as wide as the mark
        assert_eq!(picture('ï'), (0, ["#.#", "...", ".#.", ".#.", ".#.", ".#.", ".#."].map(String::from).to_vec()));
        assert_eq!(picture('ę').1.last().unwrap(), "..##");
    }

    /// No two letters or signs look the same, but those that do in every font of this size, and those of two alphabets that
    /// are drawn alike.
    #[test]
    fn letters_can_be_told_apart() {
        let same = ["ĐÐ", "ŞȘ", "şș", "ŢȚ", "ţț", ",‚"];
        let alike: Vec<(char, char)> = ALIKE.0.chars().zip(ALIKE.1.chars()).flat_map(|(a, b)| [(b, a), (small(b), small(a))]).chain([('y', 'у')]).collect();
        let mut all: Vec<char> = letters().keys().copied().collect();
        all.sort();
        assert!(all.len() > 330, "{}", all.len());
        for (i, a) in all.iter().enumerate() {
            assert!((1..=8).contains(&letters()[a].wide), "{a}");
            for b in &all[i + 1..] {
                let twins = same.iter().any(|s| s.contains(*a) && s.contains(*b));
                if !alike.contains(&(*a, *b)) {
                    assert_eq!(letters()[a] == letters()[b], twins, "{a} and {b}");
                }
            }
        }
    }
}
