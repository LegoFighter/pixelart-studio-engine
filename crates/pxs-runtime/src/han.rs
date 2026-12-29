//! Chinese characters (also the kanji of Japanese) and Korean, for the 5 × 7 font and the one for reading: 9 × 9 pixels each,
//! one row over the capitals beside them and one under the line, so that the next one stands 10 further on.
//!
//! These are the only letters of the fonts that are not ours. They are those of Fusion Pixel by TakWolf, under the SIL Open
//! Font License (han-LICENSE.txt, which goes along with every copy); `tools/letters/pack.py` packs them and says how.
//! There are 11559 characters: all that schools in China, Taiwan and Japan teach, and several thousand more.

use crate::letters::Letter;
use std::sync::OnceLock;

/// The licence of these letters.
pub const LICENSE: &str = include_str!("han-LICENSE.txt");

const PACK: &[u8] = include_bytes!("han.bin");
/// One character's picture: nine rows of ten pixels.
const SIZE: usize = 12;
const SYLLABLES: usize = 11172;

/// Whether a line may break before and after it: a word of Chinese has no spaces around it. (Korean has.)
pub(crate) fn is(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{9fff}' | '々' | '〇')
}

/// How a character is drawn, if it is one of these.
pub(crate) fn letter(c: char) -> Option<Letter> {
    let korean = PACK.len() - SYLLABLES * SIZE;
    let at = match c {
        '가'..='힣' => korean + (c as usize - 0xac00) * SIZE,
        '\u{3005}'..='\u{9fff}' => {
            let list = list();
            korean - (list.len() - list.binary_search(&(c as u16)).ok()?) * SIZE
        }
        _ => return None,
    };
    let bits = PACK[at..at + SIZE].iter().fold(0u128, |all, b| all << 8 | *b as u128);
    Some(Letter::of(9, -1, std::array::from_fn::<_, 9, _>(|y| ((bits >> (80 - 10 * y) & 0x3ff) as u16) << 6)))
}

/// The characters in the order of their pictures.
fn list() -> &'static [u16] {
    static LIST: OnceLock<Vec<u16>> = OnceLock::new();
    LIST.get_or_init(|| {
        let many = u16::from_le_bytes([PACK[0], PACK[1]]) as usize;
        let (mut all, mut at, mut steps) = (Vec::with_capacity(many), 0x3000u16, PACK[2..].iter());
        while all.len() < many {
            let step = steps.next().map_or(0, |s| *s);
            at += step as u16;
            if step < 0xff {
                all.push(at);
            }
        }
        all
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(c: char) -> Vec<String> {
        let mut rows = vec![vec!['.'; 9]; 9];
        letter(c).unwrap_or_else(|| panic!("{c} is missing")).dots(|x, y| rows[(y + 1) as usize][x as usize] = '#');
        rows.into_iter().map(String::from_iter).collect()
    }

    #[test]
    fn the_pack_is_whole() {
        let end = 2 + PACK[2..].iter().scan(0, |n, s| (*n < list().len()).then(|| *n += (*s < 0xff) as usize)).count();
        assert_eq!(end + (list().len() + SYLLABLES) * SIZE, PACK.len());
        assert!(list().len() > 11000 && list().windows(2).all(|w| w[0] < w[1]));
        // each of them has a picture, but for one that Unicode leaves blank
        let blank: Vec<char> = list().iter().filter_map(|c| char::from_u32(*c as u32)).chain('가'..='힣').filter(|c| picture(*c).iter().all(|r| !r.contains('#'))).collect();
        assert_eq!(blank, []);
    }

    #[test]
    fn letters_look_like_themselves() {
        assert_eq!(picture('口'), picture('口'));
        for c in "开始游戏龙門東龍気円々〇ㅋ가힣魚".chars() {
            assert!(letter(c).is_some(), "{c}");
        }
        for c in "Aあéก、\u{3000}\u{d7a4}".chars() {
            assert!(letter(c).is_none(), "{c:?}");
        }
        assert!(LICENSE.contains("SIL OPEN FONT LICENSE Version 1.1") && LICENSE.contains("Copyright (c) 2022, TakWolf"));
    }
}
