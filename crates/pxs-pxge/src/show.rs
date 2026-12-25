//! A clip as it is shown, without a window: the cuts one after the other without an end, and the change from one picture
//! to the next, which is never a hard cut and never a fade: pixel by pixel, in the order of a dither. The Engine draws
//! with it (its `clip.rs`), and so can a page (docs/preview.md).

use crate::clip::{Clip, Cut, Held};

/// An 8 by 8 ordered dither: in which order the pixels of a square turn.
#[rustfmt::skip]
const BAYER: [u8; 64] = [
     0, 32,  8, 40,  2, 34, 10, 42,
    48, 16, 56, 24, 50, 18, 58, 26,
    12, 44,  4, 36, 14, 46,  6, 38,
    60, 28, 52, 20, 62, 30, 54, 22,
     3, 35, 11, 43,  1, 33,  9, 41,
    51, 19, 59, 27, 49, 17, 57, 25,
    15, 47,  7, 39, 13, 45,  5, 37,
    63, 31, 55, 23, 61, 29, 53, 21,
];

/// How long a change takes, in steps of 1/60 s.
pub const CHANGE: u32 = 30;

/// Whether a pixel already shows what comes, `t` of the change (0 to 1) being over: a wave runs over the picture from
/// left to right, half of the picture wide, and inside it the pixels turn in the order of the dither.
pub fn turned(x: usize, y: usize, w: usize, t: f32) -> bool {
    let order = (BAYER[y % 8 * 8 + x % 8] as f32 + 0.5) / 64.0;
    let along = x as f32 / w.max(1) as f32;
    (along + order) / 2.0 < t * 1.004
}

/// One picture laid over the other, `t` of the change being over (0: `from`, 1: `to`). Pixels row by row, `w` wide.
pub fn change<T: Copy>(from: &[T], to: &[T], w: usize, t: f32, out: &mut Vec<T>) {
    out.clear();
    out.extend(from.iter().zip(to).enumerate().map(|(i, (a, b))| if turned(i % w, i / w, w, t) { *b } else { *a }));
}

/// The time of a change, 0 to 1, with a slow beginning and a slow end.
pub fn ease(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// What a clip is being played as: the cut that runs and, while they change, the one that comes.
pub struct Loop {
    clip: Clip,
    cut: usize,
    now: Cut,
    next: Option<(usize, Cut)>,
    /// the only cut that is played (none: all of them)
    only: Option<usize>,
    /// steps of the change that are over
    turn: u32,
}

impl Loop {
    /// From before the first picture of the first cut on.
    pub fn begin(clip: Clip) -> Option<Loop> {
        let now = clip.cut(0)?;
        Some(Loop { clip, cut: 0, now, next: None, only: None, turn: 0 })
    }

    pub fn clip(&self) -> &Clip {
        &self.clip
    }

    /// Plays one cut from now on, over and over, counted on past the last one: it comes in at once. None: all of them
    /// again, one after the other. True: another one comes in now.
    pub fn only(&mut self, cut: Option<usize>) -> bool {
        self.only = cut.map(|c| c % self.clip.lengths().len());
        let Some(c) = self.only.filter(|c| *c != self.next.as_ref().map_or(self.cut, |n| n.0)) else { return false };
        self.next = self.clip.cut(c).map(|n| (c, n));
        self.turn = 0;
        true
    }

    /// The cut that comes next.
    fn after(&self) -> usize {
        self.next.as_ref().map(|n| n.0).or(self.only).unwrap_or((self.cut + 1) % self.clip.lengths().len())
    }

    /// The steps a change from this cut to the next has room for: never more than half of either.
    fn room(&self) -> u32 {
        let n = self.clip.lengths();
        CHANGE.min(n[self.cut].min(n[self.after()]) * self.clip.every() / 2)
    }

    /// One picture on; it never ends. None: the clip's bytes do not hold.
    pub fn go(&mut self) -> Option<()> {
        if self.next.is_none() && self.now.left() * self.clip.every() <= self.room() {
            self.next = self.clip.cut(self.after()).map(|n| (self.after(), n));
            self.turn = 0;
        }
        let on = self.now.next().ok()?;
        if let Some((_, next)) = &mut self.next {
            next.next().ok()?.then_some(())?;
            self.turn += self.clip.every();
        }
        if !on || self.now.left() == 0 || self.next.is_some() && self.turn >= self.room() {
            self.cut = self.after();
            self.now = match self.next.take() {
                Some((_, next)) => next,
                // (cuts too short for a change)
                None => {
                    let mut next = self.clip.cut(self.cut)?;
                    next.next().ok()?;
                    next
                }
            };
        }
        Some(())
    }

    /// The picture as it stands, a change included, into `out`. (`one` and `two`: room it needs, kept by the caller.)
    pub fn paint(&self, one: &mut Vec<u32>, two: &mut Vec<u32>, out: &mut Vec<u32>) {
        self.now.paint(one);
        match &self.next {
            Some((_, next)) => {
                next.paint(two);
                change(one, two, self.clip.size().0, ease(self.turn as f32 / self.room().max(1) as f32), out);
            }
            None => std::mem::swap(one, out),
        }
    }

    /// What is held: the keys of the picture one sees more of.
    pub fn held(&self) -> Held {
        self.next.as_ref().filter(|_| self.turn * 2 > self.room()).map_or(&self.now, |n| &n.1).held()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clip::Writer;

    #[test]
    fn cuts_too_short_for_a_change_loop_too() {
        let mut w = Writer::new(4, 2, 1).unwrap();
        for c in [0xff0000u32, 0x00ff00] {
            w.cut();
            w.picture(&[c; 8], std::iter::empty(), None);
        }
        let mut l = Loop::begin(w.done().unwrap()).unwrap();
        let (mut one, mut two, mut out, mut seen) = (vec![], vec![], vec![], std::collections::BTreeSet::new());
        for _ in 0..50 {
            l.go().unwrap();
            l.paint(&mut one, &mut two, &mut out);
            seen.insert(out[0]);
        }
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), [0x00ff00, 0xff0000]);
    }

    // A slide asks for one cut: it comes in at once, as a dither, and is alone until all of them are asked for again.
    #[test]
    fn one_cut_can_be_played_alone() {
        const COLOURS: [u32; 3] = [0xff0000, 0x00ff00, 0x0000ff];
        let mut w = Writer::new(16, 16, 1).unwrap();
        for c in COLOURS {
            w.cut();
            (0..90).for_each(|_| w.picture(&[c; 256], std::iter::empty(), None));
        }
        let mut l = Loop::begin(w.done().unwrap()).unwrap();
        let (mut one, mut two, mut out) = (vec![], vec![], vec![]);
        let mut seen = |l: &mut Loop, n: u32| {
            let mut all = std::collections::BTreeSet::new();
            for _ in 0..n {
                l.go().unwrap();
                l.paint(&mut one, &mut two, &mut out);
                all.extend(out.iter().copied());
            }
            all
        };
        assert_eq!(seen(&mut l, 20), [COLOURS[0]].into());
        l.only(Some(5));
        assert_eq!(seen(&mut l, CHANGE), [COLOURS[2], COLOURS[0]].into(), "the third, at once");
        assert_eq!(seen(&mut l, 400), [COLOURS[2]].into());
        l.only(None);
        assert_eq!(seen(&mut l, 400), COLOURS.into());
    }

    #[test]
    fn a_change_turns_every_pixel_once() {
        let (a, b) = (vec![1u32; 64 * 32], vec![2u32; 64 * 32]);
        let mut out = vec![];
        change(&a, &b, 64, 0.0, &mut out);
        assert_eq!(out, a, "nothing yet");
        let mut last = 0;
        for i in 1..=20 {
            let before = out.clone();
            change(&a, &b, 64, i as f32 / 20.0, &mut out);
            assert!(before.iter().zip(&out).all(|(x, y)| *x <= *y), "a pixel that turned stays");
            let n = out.iter().filter(|p| **p == 2).count();
            assert!(n >= last);
            last = n;
        }
        assert_eq!(out, b, "all of it");
        // on the way: a dither, never a hard line (somewhere both stand beside each other), and further left than right
        change(&a, &b, 64, 0.5, &mut out);
        let half = |x: std::ops::Range<usize>| out.iter().enumerate().filter(|(i, p)| x.contains(&(i % 64)) && **p == 2).count();
        assert!(half(0..32) > half(32..64) && half(32..64) > 0 && half(0..32) < 32 * 32);
    }
}
