//! Which way a line runs. Hebrew and Arabic are read from the right, and what stands among them in other letters, and every
//! number, from the left: `placed` puts a line's characters in the order they are drawn in, from the left. (The rules are
//! Unicode's, UAX #9, for one line of text without control characters, with one kindness: a plus or minus before a number stays
//! before it.) The letters that change with their neighbours get their shape on the way (arabic.rs, hindi.rs, thai.rs).

use crate::{arabic, hebrew, hindi, thai};

/// Whether a line needs any of this.
pub(crate) fn needed(line: &str) -> bool {
    line.chars().any(|c| matches!(c, '\u{590}'..='\u{97f}'))
}

/// Whether a character is read from the right.
pub(crate) fn from_right(c: char) -> bool {
    hebrew::is(c) || c == '₪' || arabic::is(c) && !matches!(c, '٠'..='٩' | '۰'..='۹') || arabic::SIGNS.contains(&c)
}

/// What nobody sees by itself: the points of Hebrew and Arabic, and the signs that only say how letters hold together.
fn unseen(c: char) -> bool {
    hebrew::point(c) || arabic::point(c) || matches!(c, '\u{200c}'..='\u{200f}' | '\u{61c}')
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Way {
    Left,
    Right,
    Number,
    /// a space or a sign: it goes the way of what is around it
    Either,
}

fn way(c: char) -> Way {
    match c {
        _ if from_right(c) => Way::Right,
        '0'..='9' | '٠'..='٩' | '۰'..='۹' => Way::Number,
        _ if c.is_alphabetic() || (c as u32) >= 0xf0000 => Way::Left,
        _ => Way::Either,
    }
}

/// A line's characters from the left to the right, each in the shape it has there.
pub(crate) fn placed(line: &str) -> Vec<char> {
    // (the sign of no width that keeps two letters of Persian apart has done its work once they are joined)
    let text: Vec<char> = line.chars().filter(|&c| c == '\u{200c}' || !unseen(c)).collect();
    let text: Vec<char> = thai::placed(hindi::placed(&arabic::joined(&text)).into_iter()).filter(|&c| !unseen(c)).collect();
    if text.iter().any(|&c| from_right(c)) { ordered(text) } else { text }
}

fn ordered(mut text: Vec<char>) -> Vec<char> {
    let mut ways: Vec<Way> = text.iter().map(|&c| way(c)).collect();
    let (left, right) = (ways.iter().filter(|w| **w == Way::Left).count(), ways.iter().filter(|w| **w == Way::Right).count());
    // Read from the right if it begins so. (A line is often the rest of a sentence and begins with a name in other letters:
    // it is what most of it is.)
    let from_right = ways.iter().find(|w| matches!(w, Way::Left | Way::Right)) == Some(&Way::Right) || right >= left;
    let base = if from_right { Way::Right } else { Way::Left };
    // what belongs to a number
    for at in 0..text.len() {
        let near = |i: usize| ways.get(i) == Some(&Way::Number);
        let before = at > 0 && near(at - 1);
        let belongs = match text[at] {
            '.' | ',' | ':' | '/' | '٫' | '٬' => before && near(at + 1),
            '+' | '-' | '−' => near(at + 1) && (before || at == 0 || ways[at - 1] == Way::Either),
            '%' | '٪' | '°' | '€' | '$' | '£' | '₹' => before || near(at + 1),
            _ => false,
        };
        if belongs {
            ways[at] = Way::Number;
        }
    }
    // a number among words from the left is one of them
    let mut last = base;
    for w in &mut ways {
        match w {
            Way::Number if last == Way::Left => *w = Way::Left,
            Way::Left | Way::Right => last = *w,
            _ => {}
        }
    }
    // a sign goes with its two neighbours if they agree, else with the line
    let mut at = 0;
    while at < ways.len() {
        let end = (at..ways.len()).find(|&i| ways[i] != Way::Either).unwrap_or(ways.len());
        let side = |i: Option<usize>| i.and_then(|i| ways.get(i)).map_or(base, |w| if *w == Way::Number { Way::Right } else { *w });
        let (a, b) = (side(at.checked_sub(1)), side(Some(end)));
        ways[at..end].fill(if a == b { a } else { base });
        at = end + 1;
    }
    let level = |w: Way| match w {
        Way::Right => 1,
        Way::Number => 2,
        _ => if from_right { 2 } else { 0 },
    };
    let mut levels: Vec<u8> = ways.into_iter().map(level).collect();
    for (c, l) in text.iter_mut().zip(&levels) {
        if *l == 1 {
            *c = mirrored(*c);
        }
    }
    for l in [2, 1] {
        let mut at = 0;
        while at < text.len() {
            let end = (at..text.len()).find(|&i| levels[i] < l).unwrap_or(text.len());
            text[at..end].reverse();
            levels[at..end].reverse();
            at = end + 1;
        }
    }
    text
}

/// A bracket opens the way the line runs.
fn mirrored(c: char) -> char {
    const PAIRS: &str = "()[]{}<>«»‹›→←";
    let at = PAIRS.chars().position(|p| p == c);
    at.and_then(|at| PAIRS.chars().nth(at ^ 1)).unwrap_or(c)
}
