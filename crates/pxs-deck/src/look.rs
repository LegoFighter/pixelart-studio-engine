//! The game's own picture on a slide: how it is laid there, always by whole pixels, and which of its places are worth a
//! slide of their own. The places are looked for once, when the picture comes to the slide: the same picture has the
//! same ones, and none lies past its edges.

use crate::pixels::{Paper, Rgb, apart, bayer, lab, luma, mixed};
use pxs_runtime::sheet::Image;

/// How many times as large a picture is shown (`k`), or how many of its pixels, across and down, one stands for (`less`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    pub k: i32,
    pub less: i32,
}

/// All of a picture of `iw` × `ih` on a paper of `w` × `h`, as near to its size as whole pixels come; and how far off that
/// is, 0 being exact.
pub fn whole((iw, ih): (i32, i32), (w, h): (i32, i32)) -> (Scale, f32) {
    let off = |s: Scale| {
        let one = |i: i32, room: i32| ((i * s.k / s.less - room) as f32 / room as f32).abs();
        one(iw, w).max(one(ih, h))
    };
    let all = (1..=30).map(|k| Scale { k, less: 1 }).chain((2..=8).map(|less| Scale { k: 1, less }));
    all.map(|s| (s, off(s))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((Scale { k: 1, less: 1 }, 0.0))
}

/// So near that only a part of it is seen, a good step larger than all of it.
pub fn near((iw, ih): (i32, i32), (w, h): (i32, i32)) -> Scale {
    let k = (1..30).find(|k| iw * k * 5 >= w * 7 && ih * k * 5 >= h * 7).unwrap_or(30);
    Scale { k, less: 1 }
}

/// Lays the picture on the paper so that its place `at` comes to the paper's place `to`, as far as its edges allow. Where it
/// is smaller than the paper it stands in the middle, goes on as in a mirror and gets dark, so that a sky and a
/// ground run out and no frame stands round it.
pub fn lay(p: &mut Paper, img: &Image, s: Scale, at: (f32, f32), to: (i32, i32), dark: Rgb) {
    let (iw, ih) = (img.w as i32, img.h as i32);
    let (aw, ah) = (iw * s.k / s.less, ih * s.k / s.less);
    let from = |at: f32, to: i32, all: i32, room: i32| if all <= room { (room - all) / 2 } else { (to - (at * s.k as f32 / s.less as f32) as i32).clamp(room - all, 0) };
    let (ox, oy) = (from(at.0, to.0, aw, p.w), from(at.1, to.1, ah, p.h));
    // (beyond its edges the picture goes on as in a mirror: its last row of pixels drawn on and on would be stripes)
    let mirror = |v: i32, n: i32| { let v = v.rem_euclid(2 * n); if v < n { v } else { 2 * n - 1 - v } };
    let pixel = |x: i32, y: i32| {
        let i = ((mirror(y, ih) * iw + mirror(x, iw)) * 4) as usize;
        [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2]]
    };
    let beside = |v: i32, o: i32, all: i32| (o - v).max(v + 1 - o - all).max(0);
    for y in 0..p.h {
        let (sy, fy) = (((y - oy) * s.less).div_euclid(s.k), beside(y, oy, ah));
        for x in 0..p.w {
            let sx = ((x - ox) * s.less).div_euclid(s.k);
            let mut c = if s.less == 1 { pixel(sx, sy) } else { chosen(s.less, |i, j| pixel(sx + i, sy + j)) };
            let far = beside(x, ox, aw).max(fy);
            if far > 0 {
                c = mixed(c, dark, ((0.15 + far as f32 / 20.0) * 8.0 + bayer(x, y)).floor().min(7.0) / 8.0);
            }
            let i = ((y * p.w + x) * 4) as usize;
            p.px[i..i + 3].copy_from_slice(&c);
        }
    }
}

/// One pixel for `n` × `n`: of them the one nearest to their mean, so that no colour is mixed.
fn chosen(n: i32, at: impl Fn(i32, i32) -> Rgb) -> Rgb {
    let all = || (0..n * n).map(|i| at(i % n, i / n));
    let sum = all().fold([0; 3], |s, c| std::array::from_fn(|i| s[i] + c[i] as i32));
    all().min_by_key(|c| (0..3).map(|i| (c[i] as i32 * n * n - sum[i]).pow(2)).sum::<i32>()).unwrap_or_default()
}

/// The side of the squares a picture is looked at in.
const CELL: i32 = 8;
/// How many places a picture has: for the goal, what stands in the way, the twist, and each step of the loop.
pub const PLACES: usize = 8;

/// What there is to see in a picture, and where, in its own pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub size: (i32, i32),
    /// where much is drawn, each far from the ones before: the first in the light, the second in the dark, the third in
    /// colour
    pub places: Vec<(f32, f32)>,
    /// the brightest place where something is drawn
    pub light: (f32, f32),
    /// where the lines stand closest
    pub lines: (f32, f32),
}

impl Look {
    pub fn at(img: &Image) -> Look {
        let (iw, ih) = (img.w as i32, img.h as i32);
        let (w, h) = ((iw / CELL).max(1), (ih / CELL).max(1));
        let pixel = |x: i32, y: i32| {
            let i = ((y.min(ih - 1) * iw + x.min(iw - 1)) * 4) as usize;
            [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2]]
        };
        // of each square: how light it is, how many of its pixels are the edge of something, how much colour it has, how
        // many are as those beside them; summed up from the upper left corner on, so that a sum over any box is four of these
        const LIGHT: usize = 0;
        const LINES: usize = 1;
        const COLOUR: usize = 2;
        const CALM: usize = 3;
        let mut sums = vec![[0i32; 4]; ((w + 1) * (h + 1)) as usize];
        for cy in 0..h {
            let mut row = [0; 4];
            for cx in 0..w {
                for (x, y) in (0..CELL * CELL).map(|i| (cx * CELL + i % CELL, cy * CELL + i / CELL)) {
                    let c = pixel(x, y);
                    let l = luma(c);
                    let step = (l - luma(pixel(x + 1, y))).abs().max((l - luma(pixel(x, y + 1))).abs());
                    row[LIGHT] += l;
                    row[LINES] += (step > 24) as i32;
                    row[COLOUR] += (*c.iter().max().unwrap() - *c.iter().min().unwrap()) as i32;
                    row[CALM] += (step < 6) as i32;
                }
                let above = sums[(cy * (w + 1) + cx + 1) as usize];
                sums[((cy + 1) * (w + 1) + cx + 1) as usize] = std::array::from_fn(|i| above[i] + row[i]);
            }
        }
        // every box of that size a place may be the middle of, each value from 0 to the most there is of it (what a game
        // writes along its edges is left out)
        let edge = h / 10;
        let boxes = |bw: i32, bh: i32| {
            let (bw, bh) = (bw.max(1), bh.max(1));
            let mut all: Vec<((f32, f32), [f32; 4])> = vec![];
            for (x, y) in (edge.min(h - bh)..=(h - bh - edge).max(0)).flat_map(|y| (0..=w - bw).map(move |x| (x, y))) {
                let s = |x: i32, y: i32| sums[(y * (w + 1) + x) as usize];
                let (a, b, c, d) = (s(x, y), s(x + bw, y), s(x, y + bh), s(x + bw, y + bh));
                let middle = ((x as f32 + bw as f32 / 2.0) * CELL as f32, (y as f32 + bh as f32 / 2.0) * CELL as f32);
                all.push((middle, std::array::from_fn(|i| (d[i] - b[i] - c[i] + a[i]) as f32)));
            }
            let most: [f32; 4] = std::array::from_fn(|i| all.iter().map(|a| a.1[i]).fold(1.0, f32::max));
            all.iter_mut().for_each(|a| (0..4).for_each(|i| a.1[i] /= most[i]));
            all
        };
        let (fw, fh) = (iw as f32, ih as f32);
        let best = |all: &[((f32, f32), [f32; 4])], not: &[(f32, f32)], worth: fn([f32; 4]) -> f32| {
            let score = |((x, y), v): &((f32, f32), [f32; 4])| {
                let taken: f32 = not.iter().map(|n| 1.0 - (-(((x - n.0) / fw * 3.6).powi(2) + ((y - n.1) / fh * 2.6).powi(2))).exp()).product();
                let out = ((x / fw - 0.5).powi(2) + (y / fh - 0.5).powi(2)) * 0.8;
                worth(*v) * taken * (1.0 - out)
            };
            all.iter().map(|a| (score(a), a.0)).reduce(|a, b| if b.0 > a.0 { b } else { a }).map_or((fw / 2.0, fh / 2.0), |b| b.1)
        };
        let all = boxes(w / 5, h / 4);
        let ways: [fn([f32; 4]) -> f32; 4] = [|v| v[LINES] * (0.2 + v[LIGHT]), |v| v[LINES] * (1.2 - v[LIGHT]), |v| v[LINES] * (0.2 + v[COLOUR]), |v| v[LINES]];
        let mut places = vec![];
        for i in 0..PLACES {
            places.push(best(&all, &places, ways[i.min(3)]));
        }
        let light = best(&all, &[], |v| v[LIGHT] * v[LIGHT] * (0.2 + v[LINES]));
        // (lines round something, not a thicket of them)
        let lines = best(&boxes(w / 7, h / 7), &[], |v| v[LINES] * (0.3 + v[CALM]) * (0.4 + v[COLOUR]));
        Look { size: (iw, ih), places, light, lines }
    }
}

/// How many colours the slide of the palette shows at least, where the game's picture has them.
pub const COLOURS: usize = 8;

/// The colours on the slide of the palette, and which of them each pixel of the picture is nearest to.
#[derive(Clone, Debug)]
pub struct Colours {
    /// the game's own; where it names only a few, the main ones of its picture behind them
    pub rgb: Vec<Rgb>,
    /// those there is something of in the picture: they have their turn
    pub turns: Vec<usize>,
    /// the nearest one of each colour a screen has, in steps of 8 (`UNKNOWN`: not looked for yet)
    nearest: Vec<u8>,
    labs: Vec<[f32; 3]>,
}

const UNKNOWN: u8 = u8::MAX;
/// So near to each other two colours are the same one to the eye (`apart`).
const ALIKE: f32 = 0.004;

impl Colours {
    pub fn of(named: &[Rgb], img: Option<&Image>) -> Colours {
        let mut rgb = named.to_vec();
        // (every so manieth pixel is enough)
        let some = |img: &Image| {
            let step = (img.rgba.len() / 4 / 20_000).max(1) | 1;
            img.rgba.chunks_exact(4).step_by(step).map(|p| [p[0], p[1], p[2]]).collect::<Vec<Rgb>>()
        };
        let seen = img.map(some).unwrap_or_default();
        if named.len() < COLOURS - 2 {
            // each colour that is much used and unlike those there are, the most of both first
            let mut much = std::collections::BTreeMap::<Rgb, (u32, Rgb, u32)>::new();
            for c in &seen {
                // (of those that are nearly the same the one there is most of)
                let of = much.entry(c.map(|v| v >> 5)).or_insert((0, *c, 0));
                of.0 += 1;
                match (of.1 == *c, of.2) {
                    (true, _) => of.2 += 1,
                    (_, 0) => (of.1, of.2) = (*c, 1),
                    _ => of.2 -= 1,
                }
            }
            let much: Vec<(f32, Rgb, [f32; 3])> = much.into_values().filter(|m| m.0 as usize * 600 > seen.len()).map(|(n, c, _)| ((n as f32 / seen.len() as f32).powf(0.3), c, lab(c))).collect();
            while rgb.len() < COLOURS {
                let far = |m: &(f32, Rgb, [f32; 3])| rgb.iter().map(|c| apart(lab(*c), m.2)).fold(f32::MAX, f32::min);
                let next = much.iter().map(|m| (far(m), m)).filter(|(far, _)| *far > ALIKE).map(|(far, m)| (far * m.0, m.1));
                let Some((_, c)) = next.reduce(|a, b| if b.0 > a.0 { b } else { a }) else { break };
                rgb.push(c);
            }
        }
        let labs = rgb.iter().map(|c| lab(*c)).collect();
        let mut out = Colours { turns: vec![], nearest: vec![UNKNOWN; 1 << 15], labs, rgb };
        let mut n = vec![0usize; out.rgb.len()];
        for c in &seen {
            n[out.nearest(*c)] += 1;
        }
        out.turns = (0..n.len()).filter(|i| n[*i] * 500 > seen.len()).collect();
        if out.turns.is_empty() {
            out.turns = (0..n.len()).collect();
        }
        out
    }

    /// Which of them a colour is nearest to.
    pub fn nearest(&mut self, c: Rgb) -> usize {
        let i = (c[0] as usize >> 3) << 10 | (c[1] as usize >> 3) << 5 | c[2] as usize >> 3;
        if self.nearest[i] == UNKNOWN {
            let is = lab(c.map(|v| v & 0xf8 | 4));
            self.nearest[i] = (0..self.labs.len()).min_by(|a, b| apart(self.labs[*a], is).total_cmp(&apart(self.labs[*b], is))).unwrap_or(0) as u8;
        }
        self.nearest[i] as usize
    }
}
