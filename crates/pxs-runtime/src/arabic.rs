//! Arabic, and the letters Persian has beside it, for the 5 × 7 font and the one for reading. Ours, drawn for pixels. The letters
//! of a word hold on to each other, and each has up to four shapes: alone, at the end of a run, at its beginning, in its middle.
//! A shape that holds on to the letter before it (which stands at its right) ends in a column that is only the stroke between the two.
//!
//! Most letters are one of a few shapes and dots over or under it (`SHAPES`, `LETTERS`). A line goes through `joined` first,
//! which puts signs of our own (from U+F8000 on) in the letters' place: one for each letter and shape. Which way a line runs
//! is decided in order.rs. The marks for short vowels are left out, as in most of what is printed.

use crate::letters::{drawn, Letter};
use std::collections::HashMap;
use std::sync::OnceLock;

/// The first of our signs: the shape (`ALONE` and the others) in its hundreds, the letter in the rest.
pub(crate) const SIGNS: std::ops::RangeInclusive<char> = '\u{f8000}'..='\u{f84ff}';
const ALONE: u32 = 0;
const END: u32 = 1;
const BEGIN: u32 = 2;
const MIDDLE: u32 = 3;
/// ل and ا are one sign together: alone and at the end, for each of the four letters ا can be.
const LAM_ALEF: u32 = 0x400;
const ALEFS: [char; 4] = ['ا', 'أ', 'إ', 'آ'];

/// Whether a character is one of Arabic.
pub(crate) fn is(c: char) -> bool {
    matches!(c, '\u{600}'..='\u{6ff}')
}

/// The marks for short vowels and for reading aloud.
pub(crate) fn point(c: char) -> bool {
    matches!(c, '\u{610}'..='\u{61a}' | '\u{64b}'..='\u{65f}' | '\u{670}' | '\u{6d6}'..='\u{6dc}' | '\u{6df}'..='\u{6e8}' | '\u{6ea}'..='\u{6ed}')
}

/// How a sign is drawn, and whether it holds on to the letter at its right.
pub(crate) fn letter(c: char) -> Option<(Letter, bool)> {
    static ALL: OnceLock<HashMap<char, (Letter, bool)>> = OnceLock::new();
    if !is(c) && !SIGNS.contains(&c) {
        return None;
    }
    ALL.get_or_init(all).get(&c).copied()
}

fn sign(c: char, shape: u32) -> char {
    char::from_u32(*SIGNS.start() as u32 + (shape << 8) + (c as u32 & 0xff)).unwrap_or(c)
}

fn lam_alef(n: usize, end: bool) -> char {
    char::from_u32(*SIGNS.start() as u32 + LAM_ALEF + n as u32 * 2 + end as u32).unwrap_or('ا')
}

/// Whether it takes hold of the letter after it: none for what is no letter.
fn holds(c: char) -> Option<bool> {
    if c == 'ـ' {
        return Some(true);
    }
    let shape = LETTERS.iter().find(|l| l.0 == c)?.1;
    Some(SHAPES.iter().any(|s| s.0 == shape && s.1 == BEGIN))
}

/// A text's characters, each letter as the sign for the shape it has there.
pub(crate) fn joined(text: &[char]) -> Vec<char> {
    let mut to = vec![];
    let mut held = false; // (the letter before takes hold of this one)
    let mut at = 0;
    while let Some(&c) = text.get(at) {
        at += 1;
        let Some(on) = holds(c) else {
            held = false;
            to.push(c);
            continue;
        };
        if let Some(n) = text.get(at).filter(|_| c == 'ل').and_then(|n| ALEFS.iter().position(|a| a == n)) {
            to.push(lam_alef(n, held));
            (held, at) = (false, at + 1);
            continue;
        }
        let next = text.get(at).is_some_and(|&n| n != 'ء' && holds(n).is_some());
        let held_here = held && c != 'ء';
        held = on && next;
        to.push(match (c, held_here, held) {
            ('ـ', ..) => c,
            (_, false, false) => sign(c, ALONE),
            (_, true, false) => sign(c, END),
            (_, false, true) => sign(c, BEGIN),
            (_, true, true) => sign(c, MIDDLE),
        });
    }
    to
}

fn all() -> HashMap<char, (Letter, bool)> {
    let mut all: HashMap<char, (Letter, bool)> = SIGNS_OF_ITS_OWN.iter().map(|&(c, first, rows)| (c, (drawn(first, rows), c == 'ـ'))).collect();
    for &(c, shape, marks, high) in LETTERS {
        for &(_, form, first, rows, over, under) in SHAPES.iter().filter(|s| s.0 == shape) {
            let mut l = drawn(first, rows);
            for m in marks.split(' ').filter(|m| !m.is_empty()) {
                // (one dot, or two, or three; a hamza; the stroke of گ)
                let (rows, below) = match m {
                    "1" => ("#", false),
                    "2" => ("#.#", false),
                    "3" => (".#. #.#", false),
                    "-1" => ("#", true),
                    "-2" => ("#.#", true),
                    "-3" => ("#.# .#.", true),
                    "ء" => ("## #. ##", false),
                    _ => ("...## .##..", false),
                };
                let (wide, tall) = (rows.find(' ').unwrap_or(rows.len()) as i32, rows.split(' ').count() as i32);
                let (middle, row) = if below { under } else { over };
                let row = if below { row } else { row - high - tall + 1 };
                l.join(&drawn(row, rows), (middle - wide / 2).max(0));
            }
            all.insert(sign(c, form), (l, form & 1 == 1));
            if form == ALONE {
                all.insert(c, (l, false));
            }
        }
    }
    for (n, (first, rows)) in LAM_ALEFS.into_iter().enumerate() {
        all.insert(lam_alef(n / 2, n % 2 == 1), (drawn(first, rows), n % 2 == 1));
    }
    all
}

// The letters: the shape each is drawn as, what lies over or under it (dots; `-` for those under it), and how many rows
// higher than usual.
const LETTERS: &[(char, &str, &str, i32)] = &[
    ('ا', "ا", "", 0),
    ('أ', "أ", "", 0),
    ('إ', "إ", "", 0),
    ('آ', "آ", "", 0),
    ('ٱ', "ا", "", 0),
    ('ب', "ب", "-1", 0),
    ('ت', "ت", "2", 0),
    ('ث', "ت", "3", 0),
    ('پ', "ب", "-3", 0),
    ('ن', "ن", "1", 0),
    ('ي', "ي", "-2", 0),
    ('ى', "ي", "", 0),
    ('ی', "ی", "", 0),
    ('ئ', "ي", "ء", 0),
    ('ج', "ح", "-1", 0),
    ('ح', "ح", "", 0),
    ('خ', "ح", "1", 0),
    ('چ', "ح", "-3", 0),
    ('د', "د", "", 0),
    ('ذ', "د", "1", 0),
    ('ر', "ر", "", 0),
    ('ز', "ر", "1", 0),
    ('ژ', "ر", "3", 0),
    ('س', "س", "", 0),
    ('ش', "س", "3", 0),
    ('ص', "ص", "", 0),
    ('ض', "ص", "1", 0),
    ('ط', "ط", "", 0),
    ('ظ', "ط", "1", 0),
    ('ع', "ع", "", 0),
    ('غ', "ع", "1", 0),
    ('ف', "ف", "1", 0),
    ('ق', "ق", "2", 0),
    ('ك', "ك", "", 0),
    ('ک', "ک", "", 0),
    ('گ', "ک", "/", 0),
    ('ل', "ل", "", 0),
    ('م', "م", "", 0),
    ('ه', "ه", "", 0),
    ('ة', "ة", "2", 0),
    ('و', "و", "", 0),
    ('ؤ', "و", "ء", 0),
    ('ء', "ء", "", 0),
];

type Shape = (&'static str, u32, i32, &'static str, (i32, i32), (i32, i32));

// The shapes: which form it is, the row its picture begins in (0 is the capitals' top, 6 the line the letters hold on to each
// other in), its rows, and where dots go: the column of their middle and the lowest row over it, and the highest row under it.
const SHAPES: &[Shape] = &[
    ("ا", ALONE, 0, "# # # # # # #", (0, 0), (0, 8)),
    ("ا", END, 0, "#. #. #. #. #. #. ##", (0, 0), (0, 8)),
    ("أ", ALONE, -3, "## #. ## .. #. #. #. #. #. #.", (0, 0), (0, 8)),
    ("أ", END, -3, "## #. ## .. #. #. #. #. #. ##", (0, 0), (0, 8)),
    ("إ", ALONE, 0, "#. #. #. #. #. #. #. .. ## #. ##", (0, 0), (0, 8)),
    ("إ", END, 0, "#. #. #. #. #. #. ## .. ## #. ##", (0, 0), (0, 8)),
    ("آ", ALONE, -2, "..## ##.. .... .#.. .#.. .#.. .#.. .#.. .#..", (0, 0), (0, 8)),
    ("آ", END, -2, "..## ##.. .... .#.. .#.. .#.. .#.. .#.. .###", (0, 0), (0, 8)),
    ("ب", ALONE, 4, "#.....# #.....# .#####.", (3, 3), (3, 8)),
    ("ب", END, 4, "#.....#. #.....#. .#######", (3, 3), (3, 8)),
    ("ب", BEGIN, 4, "..# ..# ###", (1, 2), (1, 8)),
    ("ب", MIDDLE, 4, "..#. ..#. ####", (2, 2), (2, 8)),
    ("ت", ALONE, 4, "#.....# #.....# .#####.", (3, 3), (3, 8)),
    ("ت", END, 4, "#.....#. #.....#. .#######", (3, 3), (3, 8)),
    ("ت", BEGIN, 4, "...# ...# ####", (2, 2), (2, 8)),
    ("ت", MIDDLE, 4, "..#.. ..#.. #####", (2, 2), (2, 8)),
    ("ن", ALONE, 4, "....# #...# #...# #...# .###.", (2, 3), (2, 8)),
    ("ن", END, 4, "....#. #...#. #...## #...#. .###..", (2, 3), (2, 8)),
    ("ن", BEGIN, 4, "..# ..# ###", (2, 2), (1, 8)),
    ("ن", MIDDLE, 4, "..#. ..#. ####", (2, 2), (2, 8)),
    ("ي", ALONE, 2, "....## ...#.. #..##. #....# #....# .####.", (1, 2), (3, 9)),
    ("ي", END, 4, "#...... #..##.. #....## .####..", (3, 3), (3, 9)),
    ("ي", BEGIN, 4, "...# ...# ####", (2, 2), (2, 8)),
    ("ي", MIDDLE, 4, "..#.. ..#.. #####", (2, 2), (2, 8)),
    ("ح", ALONE, 3, "#####. ...#.. .##... #..... #..... #....# .####.", (2, 1), (3, 7)),
    ("ح", END, 3, "####... ...##.. .##.#.. #....## #...... #....#. .####..", (2, 1), (3, 7)),
    ("ح", BEGIN, 3, "###.. ...## ..##. ###..", (2, 1), (2, 8)),
    ("ح", MIDDLE, 3, "###... ...#.. ..#.#. ######", (2, 1), (2, 8)),
    ("د", ALONE, 3, ".#.. ..#. ...# ####", (1, 1), (0, 8)),
    ("د", END, 3, ".#... ..#.. ...#. #####", (1, 1), (0, 8)),
    ("ر", ALONE, 4, "...# ...# ...# ..#. ##..", (3, 2), (0, 9)),
    ("ر", END, 4, "...#. ...#. ...## ..#.. ##...", (3, 2), (0, 9)),
    ("س", ALONE, 4, "....#.#.# #...#.#.# #...##### #...#.... .###.....", (6, 2), (0, 9)),
    ("س", END, 4, "....#.#.#. #...#.#.#. #...###### #...#..... .###......", (6, 2), (0, 9)),
    ("س", BEGIN, 4, ".#.#.# .#.#.# ######", (3, 2), (0, 9)),
    ("س", MIDDLE, 4, ".#.#.#. .#.#.#. #######", (3, 2), (0, 9)),
    ("ص", ALONE, 3, "......##. ....#.#..# #...##...# #...#####. #...#..... .###......", (7, 1), (0, 9)),
    ("ص", END, 3, "......##... ....#.#..#. #...##...#. #...####### #...#...... .###.......", (7, 1), (0, 9)),
    ("ص", BEGIN, 3, "...##.. .#.#..# .##...# ######.", (4, 1), (0, 9)),
    ("ص", MIDDLE, 3, "...##... .#.#..#. .##...#. ########", (4, 1), (0, 9)),
    ("ط", ALONE, 0, ".#..... .#..... .#..... .#.##.. .##..#. .#...#. ######.", (4, 1), (0, 9)),
    ("ط", END, 0, ".#..... .#..... .#..... .#.##.. .##..#. .#...#. #######", (4, 1), (0, 9)),
    ("ط", BEGIN, 0, ".#..... .#..... .#..... .#.##.. .##..#. .#...#. ######.", (4, 1), (0, 9)),
    ("ط", MIDDLE, 0, ".#..... .#..... .#..... .#.##.. .##..#. .#...#. #######", (4, 1), (0, 9)),
    ("ع", ALONE, 3, "..##. .#... .#### #.... #.... #...# .###.", (3, 1), (0, 9)),
    ("ع", END, 3, ".####. .#..#. ..##.. .#..## #..... #...#. .###..", (2, 1), (0, 9)),
    ("ع", BEGIN, 3, ".##. #... #... ####", (1, 1), (0, 9)),
    ("ع", MIDDLE, 3, ".####. .#..#. ..##.. ######", (2, 1), (0, 9)),
    ("ف", ALONE, 2, ".....##. ....#..# #....### #......# .######.", (6, 0), (0, 9)),
    ("ف", END, 3, ".....##.. #...#..#. #...#..#. .########", (5, 1), (0, 9)),
    ("ف", BEGIN, 2, ".##. #..# .### ...# ####", (1, 0), (0, 9)),
    ("ف", MIDDLE, 3, "..##.. .#..#. .#..#. ######", (2, 1), (0, 9)),
    ("ق", ALONE, 3, "...##. ..#..# #..### #....# #....# .####.", (4, 1), (0, 9)),
    ("ق", END, 3, "...##.. ..#..#. #.#..#. #..#### #....#. .####..", (4, 1), (0, 9)),
    ("ق", BEGIN, 2, ".##. #..# .### ...# ####", (2, 0), (0, 9)),
    ("ق", MIDDLE, 3, "..##.. .#..#. .#..#. ######", (2, 1), (0, 9)),
    ("ك", ALONE, 0, "......# ......# ...##.# ...#..# #...#.# #.....# .#####.", (0, 0), (0, 9)),
    ("ك", END, 0, "......#. ......#. ...##.#. ...#..#. #...#.#. #.....#. .#######", (0, 0), (0, 9)),
    ("ك", BEGIN, 0, "....## ..##.. .#.... ..##.. ....#. ....#. #####.", (0, 0), (0, 9)),
    ("ك", MIDDLE, 0, "....##. ..##... .#..... ..##... ....#.. ....#.. #######", (0, 0), (0, 9)),
    ("ک", ALONE, 0, "......## ....##.. ...#.... ....##.. #.....#. #......# .######.", (5, -1), (0, 9)),
    ("ک", END, 0, "......##. ....##... ...#..... ....##... #.....#.. #.....#.. .########", (5, -1), (0, 9)),
    ("ک", BEGIN, 0, "....## ..##.. .#.... ..##.. ....#. ....#. #####.", (3, -1), (0, 9)),
    ("ک", MIDDLE, 0, "....##. ..##... .#..... ..##... ....#.. ....#.. #######", (3, -1), (0, 9)),
    ("ل", ALONE, 0, "....# ....# ....# ....# ....# #...# #...# #...# .###.", (0, 0), (0, 9)),
    ("ل", END, 0, "....#. ....#. ....#. ....#. ....#. #...#. #...## #...#. .###..", (0, 0), (0, 9)),
    ("ل", BEGIN, 0, ".# .# .# .# .# .# ##", (0, 0), (0, 9)),
    ("ل", MIDDLE, 0, ".#. .#. .#. .#. .#. .#. ###", (0, 0), (0, 9)),
    ("م", ALONE, 4, ".##. #..# #### #... #... #...", (0, 0), (0, 9)),
    ("م", END, 4, ".##.. #..#. ##### #.... #.... #....", (0, 0), (0, 9)),
    ("م", BEGIN, 4, ".##. #..# ####", (0, 0), (0, 9)),
    ("م", MIDDLE, 4, "..##.. .#..#. ######", (0, 0), (0, 9)),
    ("ه", ALONE, 2, ".#.. .##. #..# #..# .##.", (1, 0), (0, 9)),
    ("ه", END, 3, ".###. #..#. .###. ...##", (2, 1), (0, 9)),
    ("ه", BEGIN, 3, "..##.. .#.##. .##..# ######", (0, 0), (0, 9)),
    ("ه", MIDDLE, 4, "..##.. .#..#. ###### .#..#. ..##..", (0, 0), (0, 9)),
    ("ة", ALONE, 2, ".#.. .##. #..# #..# .##.", (1, 0), (0, 9)),
    ("ة", END, 3, ".###. #..#. .###. ...##", (2, 1), (0, 9)),
    ("و", ALONE, 4, ".##. #..# .### ...# ###.", (1, 2), (0, 9)),
    ("و", END, 4, ".##.. #..#. .#### ...#. ###..", (1, 2), (0, 9)),
    ("ء", ALONE, 4, ".## #.. ###", (0, 0), (0, 9)),
    // (Persian: without the two dots at the end of a word, with them inside)
    ("ی", ALONE, 2, "....## ...#.. #..##. #....# #....# .####.", (1, 2), (3, 9)),
    ("ی", END, 4, "#...... #..##.. #....## .####..", (3, 3), (3, 9)),
    ("ی", BEGIN, 4, "...# ...# #### .... .#.#", (2, 2), (2, 8)),
    ("ی", MIDDLE, 4, "..#.. ..#.. ##### ..... .#.#.", (2, 2), (2, 8)),
];

// ل and ا, alone and at the end; then with each of the marks ا can have.
const LAM_ALEFS: [(i32, &str); 8] = [
    (0, "#....# #....# .#...# ..#..# ...##. .##.#. .####."),
    (0, "#...#. #...#. .#..#. .#..#. ..#.#. ...##. ....##"),
    (-3, "##.... #..... ##.... ...... #....# .#...# .#...# ..#..# ...##. .##.#. .####."),
    (-3, "##.... #..... ##.... ...... #...#. #...#. .#..#. .#..#. ..#.#. ...##. ....##"),
    (0, "#....# #....# .#...# ..#..# ...##. .##.#. .####. ...... ..##.. ..#... ..##.."),
    (0, "#...#. #...#. .#..#. .#..#. ..#.#. ...##. ....## ...... ...##. ...#.. ...##."),
    (-2, "..##... ##..... ....... #....# .#...# ..#..# ...##. .##.#. .####."),
    (-2, "..##.. ##.... ...... #...#. .#..#. .#..#. ..#.#. ...##. ....##"),
];

const SIGNS_OF_ITS_OWN: &[(char, i32, &str)] = &[
    ('ـ', 6, "##"),
    ('،', 4, ".# #. ##"),
    ('؛', 1, ".# #. ## .. .. ##"),
    ('؟', 0, ".###. #...# #.... .##.. ..#.. ..... ..#.."),
    ('٠', 3, ".#. #.# .#."),
    ('١', 0, "#. .# .# .# .# .# .#"),
    ('٢', 0, "#..# #..# ###. #... #... #... #..."),
    ('٣', 0, "#.#.# #.#.# ##### #.... #.... #.... #...."),
    ('٤', 0, "..## .#.. ..#. .#.. #... #... ####"),
    ('٥', 1, "..#.. .#.#. #...# #...# #...# .###."),
    ('٦', 0, "#### ...# ...# ...# ...# ...# ...#"),
    ('٧', 0, "#...# #...# #...# .#.#. .#.#. ..#.. ..#.."),
    ('٨', 0, "..#.. ..#.. .#.#. .#.#. #...# #...# #...#"),
    ('٩', 0, ".##. #..# #..# .### ...# ...# ...#"),
    ('۰', 3, ".#. #.# .#."),
    ('۱', 0, "#. .# .# .# .# .# .#"),
    ('۲', 0, "#..# #..# ###. #... #... #... #..."),
    ('۳', 0, "#.#.# #.#.# ##### #.... #.... #.... #...."),
    ('۴', 0, "#..## #.#.. ##### #.... #.... #.... #...."),
    ('۵', 0, "..#.. .#.#. #...# #...# #.#.# #.#.# .#.#."),
    ('۶', 0, ".### #... #... .### ..#. .#.. #..."),
    ('۷', 0, "#...# #...# #...# .#.#. .#.#. ..#.. ..#.."),
    ('۸', 0, "..#.. ..#.. .#.#. .#.#. #...# #...# #...#"),
    ('۹', 0, ".##. #..# #..# .### ...# ...# ...#"),
];
