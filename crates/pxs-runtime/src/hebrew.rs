//! Hebrew, for the 5 × 7 font and the one for reading. Ours, drawn for pixels: the letters are 6 high and stand on the line, ל
//! rises over the capitals, and ק and four of the five letters that have another shape at the end of a word hang under the line. The points that
//! stand for vowels are left out, as in most of what is printed. Which way a line runs is decided in order.rs.

use crate::letters::{drawn, Letter};
use std::collections::HashMap;
use std::sync::OnceLock;

/// Whether a character is one of Hebrew.
pub(crate) fn is(c: char) -> bool {
    matches!(c, '\u{590}'..='\u{5ff}')
}

/// The points and the signs for singing.
pub(crate) fn point(c: char) -> bool {
    matches!(c, '\u{591}'..='\u{5bd}' | '\u{5bf}' | '\u{5c1}' | '\u{5c2}' | '\u{5c4}' | '\u{5c5}' | '\u{5c7}')
}

pub(crate) fn letter(c: char) -> Option<Letter> {
    static ALL: OnceLock<HashMap<char, Letter>> = OnceLock::new();
    if !is(c) && c != '₪' {
        return None;
    }
    ALL.get_or_init(|| LETTERS.iter().map(|&(c, first, rows)| (c, drawn(first, rows))).collect()).get(&c).copied()
}

// Each with the row its picture begins in: 0 is the capitals' top, 6 the last one over the line.
const LETTERS: &[(char, i32, &str)] = &[
    ('א', 1, "#...# .#..# .##.# #.##. #..#. #...#"),
    ('ב', 1, "####. ...#. ...#. ...#. ...#. #####"),
    ('ג', 1, "##. ..# ..# ..# .## #.#"),
    ('ד', 1, "##### ...#. ...#. ...#. ...#. ...#."),
    ('ה', 1, "##### ....# ....# #...# #...# #...#"),
    ('ו', 1, "## .# .# .# .# .#"),
    ('ז', 1, "### .#. .#. .#. .#. .#."),
    ('ח', 1, "##### #...# #...# #...# #...# #...#"),
    ('ט', 1, "#..## #.#.# #...# #...# #...# ####."),
    ('י', 1, "## .# .#"),
    ('ך', 1, "#### ...# ...# ...# ...# ...# ...# ...#"),
    ('כ', 1, "####. ....# ....# ....# ....# ####."),
    ('ל', -1, "#.... #.... ##### ....# ....# ...#. ..#.. ..#.."),
    ('ם', 1, "##### #...# #...# #...# #...# #####"),
    ('מ', 1, "#.##. .#..# #...# #...# #...# #.###"),
    ('ן', 1, "## .# .# .# .# .# .# .#"),
    ('נ', 1, ".## ..# ..# ..# ..# ###"),
    ('ס', 1, "##### #...# #...# #...# .#.#. ..#.."),
    ('ע', 1, "#...# #...# .#..# .#.#. ..##. ##..."),
    ('ף', 1, "##### #...# ##..# ....# ....# ....# ....# ....#"),
    ('פ', 1, "####. #...# ##..# ....# ....# ####."),
    ('ץ', 1, "#..# #..# #.#. ##.. #... #... #... #..."),
    ('צ', 1, "#...# .#..# ..##. ...#. ....# #####"),
    ('ק', 1, "##### ....# #...# #...# #..#. #.#.. #.... #...."),
    ('ר', 1, "####. ....# ....# ....# ....# ....#"),
    ('ש', 1, "#.#.# #.#.# #.#.# ##..# #...# ####."),
    ('ת', 1, "####. .#..# .#..# .#..# .#..# ##..#"),
    ('־', 1, "####"),
    ('׀', 0, "# # # # # # #"),
    ('׃', 3, "# . . #"),
    ('׳', 0, ".# #."),
    ('״', 0, ".#.# #.#."),
    ('₪', 0, "###..# #..#.# #..#.# #.##.# #.#..# #.#..# #..###"),
];
