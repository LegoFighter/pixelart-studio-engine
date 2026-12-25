//! What the runtime draws into, and how. The screen is a `Frame` (0x00RRGGBB, what the hosts read); the images a
//! game makes are RGBA. Every primitive draws through one `Pen` into either, and the primitives are those of
//! pixel-core, the small engine of our earlier browser games (ARCHITECTURE.md), number for number: the Bayer 4 × 4 matrix, the circle rule
//! r² + 0.4 r, the glow's falloff² gated by Bayer, the banded dithered gradient, panels, dashed rings, ASCII sprites
//! with their outline, the 5 × 7 and 3 × 5 fonts, hash2d and Mulberry32. Positions reach the pen as whole pixels
//! (the Lua side floors them); radii, strengths and ratios stay fractional, as there, and so does the centre of a
//! circle, a ring and a glow (`circle_at`, `ring_at`, `glow_at`), which pixel-core measures from wherever it lies:
//! a sun that drifts with the camera, the corner of a bolt.

use crate::font::{self, Font};
use crate::sheet::{Image, Sheet};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

/// Pixels as 0x00RRGGBB, row by row.
pub struct Frame {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u32>,
}

// ---- colours

/// A colour: 0x00RRGGBB and how much of it shows (255: solid).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba {
    pub rgb: u32,
    pub a: u8,
}

impl Rgba {
    /// What a colour that cannot be read is drawn in, so a mistake shows.
    pub const MAGENTA: Rgba = Rgba { rgb: 0xff00ff, a: 255 };
    pub const BLACK: Rgba = Rgba { rgb: 0, a: 255 };
    pub const WHITE: Rgba = Rgba { rgb: 0xffffff, a: 255 };

    pub fn solid(rgb: u32) -> Rgba {
        Rgba { rgb, a: 255 }
    }

    /// "#rrggbb" (its alpha left out).
    pub fn hex(self) -> String {
        format!("#{:06x}", self.rgb)
    }
}

/// Reads "#rgb", "#rrggbb" or "#rrggbbaa"; None for anything else. The "#" must be there (pixel-core's `hex` lets it
/// go): without it a colour reads as a name, and a name the palette does not have is magenta ("decade" is a typo, not
/// #decade).
pub fn parse_hex(s: &str) -> Option<Rgba> {
    let h = s.trim().strip_prefix('#')?;
    if !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let v = |i: usize, n: usize| u32::from_str_radix(&h[i..i + n], 16).unwrap_or(0);
    match h.len() {
        3 => Some(Rgba::solid((v(0, 1) * 17) << 16 | (v(1, 1) * 17) << 8 | v(2, 1) * 17)),
        6 => Some(Rgba::solid(v(0, 6))),
        8 => Some(Rgba { rgb: v(0, 6), a: v(6, 2) as u8 }),
        _ => None,
    }
}

/// Reads "#rrggbb" (or "#rgb"); anything else is magenta, so a mistake shows. An alpha ("#rrggbbaa") is dropped.
pub fn color(s: &str) -> u32 {
    color_alpha(s).0
}

/// Reads "#rrggbb", "#rgb" or "#rrggbbaa" (for a flash over the screen, a dimmed end screen): the colour and its alpha, 255 without one.
pub fn color_alpha(s: &str) -> (u32, u32) {
    let c = parse_hex(s).unwrap_or(Rgba::MAGENTA);
    (c.rgb, c.a as u32)
}

/// The game's palette (game.json "palette": `"sky0": "#070717"`, as Glass Parry names its 28 colours), each name
/// resolved once. The one resolver for the game's drawing and for its compiled models (models.rs): a name is found
/// as written first, then in any case (where two names differ only in case, the first in name order); a value may
/// name another entry, up to 16 steps; what does not end in a colour (a loop, a typo) is magenta, so it shows.
#[derive(Clone, Debug, Default)]
pub struct Palette {
    names: HashMap<String, Rgba>,
    /// the same colours by the name in lower case
    lower: HashMap<String, Rgba>,
}

impl Palette {
    pub fn new(def: &BTreeMap<String, String>) -> Palette {
        let mut low: HashMap<String, &str> = HashMap::new();
        for (k, v) in def {
            low.entry(k.to_lowercase()).or_insert(v);
        }
        let find = |n: &str| def.get(n).map(String::as_str).or_else(|| low.get(&n.to_lowercase()).copied());
        let (mut names, mut lower) = (HashMap::new(), HashMap::new());
        for (name, value) in def {
            let mut v = value.as_str();
            let mut c = Rgba::MAGENTA;
            for _ in 0..16 {
                if let Some(next) = find(v.trim()) {
                    v = next;
                    continue;
                }
                c = parse_hex(v).unwrap_or(Rgba::MAGENTA);
                break;
            }
            names.insert(name.clone(), c);
            lower.entry(name.to_lowercase()).or_insert(c);
        }
        Palette { names, lower }
    }

    /// The colour of a name of the palette, as written or in any case; None: no such name.
    pub fn get(&self, name: &str) -> Option<Rgba> {
        let n = name.trim();
        match self.names.get(n) {
            Some(c) => Some(*c),
            None if self.lower.is_empty() || n.starts_with('#') => None,
            None => self.lower.get(&n.to_lowercase()).copied(),
        }
    }

    /// A colour as a game writes it: a name of the palette, "#rgb", "#rrggbb" or "#rrggbbaa"; magenta for anything
    /// else, so a mistake shows.
    pub fn color(&self, s: &str) -> Rgba {
        self.get(s).or_else(|| parse_hex(s)).unwrap_or(Rgba::MAGENTA)
    }

    /// Every name and its colour.
    pub fn entries(&self) -> impl Iterator<Item = (&str, Rgba)> {
        self.names.iter().map(|(k, v)| (k.as_str(), *v))
    }
}

/// JavaScript's Math.round for the numbers drawing meets: a half goes up.
#[inline]
fn round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// pixel-core's mixColor: from a towards b by t (0..1), each channel rounded.
pub fn mix(a: Rgba, b: Rgba, t: f64) -> Rgba {
    let k = t.clamp(0.0, 1.0);
    let ch = |x: u32, y: u32| round(x as f64 + (y as f64 - x as f64) * k) as u32;
    let c = |sh: u32| ch((a.rgb >> sh) & 255, (b.rgb >> sh) & 255) << sh;
    Rgba { rgb: c(16) | c(8) | c(0), a: ch(a.a as u32, b.a as u32) as u8 }
}

// ---- pixel-core's numbers

/// pixel-core's BAYER4: the 4 × 4 ordered-dither thresholds, 0..15.
pub const BAYER4: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

/// The Bayer threshold at a pixel, 0..1 (pixel-core's `(BAYER4[...] + 0.5) / 16`).
pub fn bayer(x: i32, y: i32) -> f64 {
    (BAYER4[((y & 3) * 4 + (x & 3)) as usize] as f64 + 0.5) / 16.0
}

/// JavaScript's `x | 0`: towards zero, wrapped to 32 bits (so hash2d and makeRng take the same numbers there).
pub fn js_i32(x: f64) -> i32 {
    if x.is_finite() { (x.trunc() % 4294967296.0) as i64 as i32 } else { 0 }
}

/// pixel-core's hash2d: a fast fixed hash of whole coordinates and a seed, 0..1; the same numbers as there.
pub fn hash2d(x: i32, y: i32, seed: i32) -> f64 {
    let h = x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263)).wrapping_add(seed.wrapping_mul(1442695041)) as u32;
    let h = h ^ (h >> 13);
    let h = h.wrapping_mul(1274126177);
    (h ^ (h >> 16)) as f64 / 4294967296.0
}

/// pixel-core's makeRng (Mulberry32): a seed gives the numbers it gives there.
#[derive(Clone, Debug)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: i32) -> Rng {
        Rng(seed as u32)
    }

    /// The next number, 0..1.
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b79f5);
        let s = self.0;
        let t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        let t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ (t >> 14)) as f64 / 4294967296.0
    }
}

// ---- targets

/// How a draw lays its colours on what is there: "normal" (alpha), "add" (light: each channel
/// min(255, dst + src·a), pixel-core's addPx) or "multiply" (shade: each channel dst·src/255, laid over by a: white
/// leaves what is there, black takes it away; what the old games do by hand where a lamp or a shadow darkens a
/// picture).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Blend {
    #[default]
    Normal,
    Add,
    Multiply,
}

impl Blend {
    /// The word gfx.blend takes and gives for it.
    pub fn name(self) -> &'static str {
        match self {
            Blend::Normal => "normal",
            Blend::Add => "add",
            Blend::Multiply => "multiply",
        }
    }

    pub fn named(name: &str) -> Option<Blend> {
        [Blend::Normal, Blend::Add, Blend::Multiply].into_iter().find(|b| b.name() == name)
    }
}

/// Every pixel of the block [x0, x1) × [y0, y1) of a target `w` wide, by its index.
#[inline]
fn each(x0: usize, x1: usize, y0: usize, y1: usize, w: usize, mut lay: impl FnMut(usize)) {
    for y in y0..y1 {
        for i in y * w + x0..y * w + x1 {
            lay(i);
        }
    }
}

/// What the primitives draw into: the screen's frame or an image.
pub trait Target {
    fn size(&self) -> (i32, i32);
    /// lays `rgb` over pixel `i`, `a` of it (0 < a ≤ 1): pixel-core's px and blendPx
    fn over(&mut self, i: usize, rgb: u32, a: f64);
    /// adds `rgb`·k to pixel `i`, each channel at most 255: pixel-core's addPx
    fn plus(&mut self, i: usize, rgb: u32, k: f64);
    /// multiplies pixel `i` by `rgb` (each channel dst·src/255), `a` of it (0 < a ≤ 1)
    fn times(&mut self, i: usize, rgb: u32, a: f64);
    /// every pixel this colour (gfx.clear)
    fn fill(&mut self, c: Rgba, blend: Blend);
    /// lays the pixels of a picture's row beside each other from pixel `i` on: the same as one by one
    fn row(&mut self, i: usize, px: impl Iterator<Item = [u8; 4]>, lay: &Lay);
}

/// How the rows of one picture are laid, and what its solid pixels add in "add" (worked out once a picture).
pub struct Lay {
    alpha: f64,
    tint: Option<u32>,
    blend: Blend,
    light: [u8; 256],
    /// whether `light` may be used: no product lies a hair beside a half, where the sum with what is there decides
    clean: bool,
}

impl Lay {
    fn new(alpha: f64, tint: Option<u32>, blend: Blend) -> Lay {
        let (mut light, mut clean) = ([0; 256], blend == Blend::Add);
        if clean {
            for (c, l) in light.iter_mut().enumerate() {
                let v = c as f64 * alpha;
                *l = round(v).min(255.0) as u8;
                let off = (v - v.floor() - 0.5).abs();
                clean &= off == 0.0 || off > 1e-9;
            }
        }
        Lay { alpha, tint, blend, light, clean }
    }
}

#[inline]
fn channel(c: u32, sh: u32) -> f64 {
    ((c >> sh) & 255) as f64
}

/// d·(1 - a) + c·a per channel, rounded (pixel-core's px with an alpha, and blendPx).
#[inline]
fn lerp(d: u32, c: u32, a: f64) -> u32 {
    let inv = 1.0 - a;
    let ch = |sh: u32| (round(channel(d, sh) * inv + channel(c, sh) * a) as u32).min(255) << sh;
    ch(16) | ch(8) | ch(0)
}

/// d + c·k per channel, rounded, at most 255 (pixel-core's addPx).
#[inline]
fn lighten(d: u32, c: u32, k: f64) -> u32 {
    let ch = |sh: u32| (round(channel(d, sh) + channel(c, sh) * k).min(255.0) as u32) << sh;
    ch(16) | ch(8) | ch(0)
}

/// One channel multiplied: d·s/255, `a` of it over d, not yet rounded.
#[inline]
fn shaded(d: f64, s: f64, a: f64) -> f64 {
    if a >= 1.0 { d * s / 255.0 } else { d * (1.0 - a) + d * s / 255.0 * a }
}

/// d·c/255 per channel, `a` of it laid over d, rounded.
#[inline]
fn shade(d: u32, c: u32, a: f64) -> u32 {
    let ch = |sh: u32| (round(shaded(channel(d, sh), channel(c, sh), a)) as u32).min(255) << sh;
    ch(16) | ch(8) | ch(0)
}

impl Target for Frame {
    fn size(&self) -> (i32, i32) {
        (self.w as i32, self.h as i32)
    }

    fn row(&mut self, i: usize, px: impl Iterator<Item = [u8; 4]>, lay: &Lay) {
        let row = &mut self.px[i..];
        let rgb = |p: [u8; 4]| lay.tint.unwrap_or((p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32);
        match lay.blend {
            Blend::Normal if lay.alpha >= 1.0 => {
                for (d, p) in row.iter_mut().zip(px) {
                    match p[3] {
                        255 => *d = rgb(p),
                        0 => {}
                        a => *d = lerp(*d, rgb(p), a as f64 / 255.0),
                    }
                }
            }
            Blend::Add => {
                for (d, p) in row.iter_mut().zip(px) {
                    let c = rgb(p);
                    match p[3] {
                        255 if lay.clean => {
                            let ch = |sh: u32| (((*d >> sh) & 255) + lay.light[((c >> sh) & 255) as usize] as u32).min(255) << sh;
                            *d = ch(16) | ch(8) | ch(0);
                        }
                        0 => {}
                        a => *d = lighten(*d, c, lay.alpha * (a as f64 / 255.0)),
                    }
                }
            }
            _ => {
                for (d, p) in row.iter_mut().zip(px) {
                    if p[3] > 0 {
                        let a = lay.alpha * (p[3] as f64 / 255.0);
                        *d = if lay.blend == Blend::Normal { lerp(*d, rgb(p), a) } else { shade(*d, rgb(p), a) };
                    }
                }
            }
        }
    }

    #[inline]
    fn over(&mut self, i: usize, rgb: u32, a: f64) {
        let p = &mut self.px[i];
        *p = if a >= 1.0 { rgb } else { lerp(*p, rgb, a) };
    }

    #[inline]
    fn plus(&mut self, i: usize, rgb: u32, k: f64) {
        let p = &mut self.px[i];
        *p = lighten(*p, rgb, k);
    }

    #[inline]
    fn times(&mut self, i: usize, rgb: u32, a: f64) {
        let p = &mut self.px[i];
        *p = shade(*p, rgb, a);
    }

    fn fill(&mut self, c: Rgba, blend: Blend) {
        if blend == Blend::Normal && c.a == 255 {
            return self.px.fill(c.rgb);
        }
        let a = c.a as f64 / 255.0;
        if !(a > 0.0) {
            return;
        }
        for i in 0..self.px.len() {
            match blend {
                Blend::Normal => self.over(i, c.rgb, a),
                Blend::Add => self.plus(i, c.rgb, a),
                Blend::Multiply => self.times(i, c.rgb, a),
            }
        }
    }
}

// An image's own alpha: over a solid pixel the frame's rule exactly; over a see-through one, Porter-Duff "over"
// (and "plus" for light), so a colour laid into an empty canvas keeps its colour and takes the alpha.
impl Target for Image {
    fn size(&self) -> (i32, i32) {
        (self.w as i32, self.h as i32)
    }

    fn row(&mut self, i: usize, px: impl Iterator<Item = [u8; 4]>, lay: &Lay) {
        for (i, p) in (i..).zip(px) {
            if p[3] == 0 {
                continue;
            }
            let c = lay.tint.map_or([p[0], p[1], p[2]], |t| [(t >> 16) as u8, (t >> 8) as u8, t as u8]);
            let d = &mut self.rgba[i * 4..i * 4 + 4];
            match lay.blend {
                Blend::Normal if lay.alpha >= 1.0 && p[3] == 255 => d.copy_from_slice(&[c[0], c[1], c[2], 255]),
                Blend::Add if lay.clean && p[3] == 255 && d[3] == 255 => {
                    for (d, c) in d.iter_mut().zip(c) {
                        *d = d.saturating_add(lay.light[c as usize]);
                    }
                }
                // (d·s/255 never lies nearer to a half than 1/510: whole numbers round it as the fractions do)
                Blend::Multiply if lay.alpha >= 1.0 && p[3] == 255 && d[3] == 255 => {
                    for (d, c) in d.iter_mut().zip(c) {
                        *d = ((*d as u32 * c as u32 * 2 + 255) / 510) as u8;
                    }
                }
                _ => {
                    let (rgb, a) = ((c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32, lay.alpha * (p[3] as f64 / 255.0));
                    match lay.blend {
                        Blend::Normal => self.over(i, rgb, a),
                        Blend::Add => self.plus(i, rgb, a),
                        Blend::Multiply => self.times(i, rgb, a),
                    }
                }
            }
        }
    }

    #[inline]
    fn over(&mut self, i: usize, rgb: u32, a: f64) {
        let p = &mut self.rgba[i * 4..i * 4 + 4];
        let src = [channel(rgb, 16), channel(rgb, 8), channel(rgb, 0)];
        if a >= 1.0 {
            p.copy_from_slice(&[src[0] as u8, src[1] as u8, src[2] as u8, 255]);
        } else if p[3] == 255 {
            for (d, s) in p.iter_mut().zip(src) {
                *d = round(*d as f64 * (1.0 - a) + s * a).min(255.0) as u8;
            }
        } else {
            let da = p[3] as f64 / 255.0;
            let oa = a + da * (1.0 - a);
            for (d, s) in p.iter_mut().zip(src) {
                *d = round((s * a + *d as f64 * da * (1.0 - a)) / oa).min(255.0) as u8;
            }
            p[3] = round(oa * 255.0).min(255.0) as u8;
        }
    }

    #[inline]
    fn plus(&mut self, i: usize, rgb: u32, k: f64) {
        let p = &mut self.rgba[i * 4..i * 4 + 4];
        let src = [channel(rgb, 16), channel(rgb, 8), channel(rgb, 0)];
        if p[3] == 255 {
            for (d, s) in p.iter_mut().zip(src) {
                *d = round(*d as f64 + s * k).min(255.0) as u8;
            }
        } else {
            let da = p[3] as f64 / 255.0;
            let oa = (da + k).min(1.0);
            if oa <= 0.0 {
                return;
            }
            for (d, s) in p.iter_mut().zip(src) {
                *d = round((*d as f64 * da + s * k).min(255.0) / oa).min(255.0) as u8;
            }
            p[3] = round(oa * 255.0) as u8;
        }
    }

    // Over a solid pixel the frame's rule; over a see-through one the colour itself shows through as far as the
    // pixel is see-through (the multiply of compositing: (1 - da)·s + da·d·s/255), laid over by a. So a shade drawn
    // into an empty canvas is the shade's colour, and the canvas can be drawn with "multiply" in its turn.
    #[inline]
    fn times(&mut self, i: usize, rgb: u32, a: f64) {
        let p = &mut self.rgba[i * 4..i * 4 + 4];
        let src = [channel(rgb, 16), channel(rgb, 8), channel(rgb, 0)];
        if p[3] == 255 {
            for (d, s) in p.iter_mut().zip(src) {
                *d = round(shaded(*d as f64, s, a)).min(255.0) as u8;
            }
        } else {
            let da = p[3] as f64 / 255.0;
            let oa = a + da * (1.0 - a);
            if oa <= 0.0 {
                return;
            }
            for (d, s) in p.iter_mut().zip(src) {
                let m = (1.0 - da) * s + da * (*d as f64 * s / 255.0);
                *d = round((m * a + *d as f64 * da * (1.0 - a)) / oa).min(255.0) as u8;
            }
            p[3] = round(oa * 255.0).min(255.0) as u8;
        }
    }

    /// An image is cleared to exactly the colour, see-through too (gfx.clear("#00000000") empties a canvas).
    fn fill(&mut self, c: Rgba, _: Blend) {
        let px = [(c.rgb >> 16) as u8, (c.rgb >> 8) as u8, c.rgb as u8, c.a];
        for p in self.rgba.chunks_exact_mut(4) {
            p.copy_from_slice(&px);
        }
    }
}

// ---- the pen

/// Where a draw goes: a target, where the draw's own (0, 0) lies on it (the camera for world draws), and how its
/// colours are laid. The Bayer patterns follow the draw's own coordinates, as pixel-core's follow them under its
/// shake offset, so a dithered sky moves with the world instead of swimming.
pub struct Pen<'a, T: Target> {
    t: &'a mut T,
    ox: i32,
    oy: i32,
    blend: Blend,
    /// the blend is "normal": asked first for every pixel (see `paint`)
    plain: bool,
    w: i32,
    h: i32,
    /// how many pixels of the target one row is, and which of them the draw's part of it begins with (`Pen::part`)
    row: usize,
    base: usize,
}

impl<'a> Pen<'a, Frame> {
    /// A pen for a part of the frame, w by h pixels from (x, y) on: for this pen it is the whole frame.
    pub fn part(t: &'a mut Frame, (x, y, w, h): (u32, u32, u32, u32), ox: i32, oy: i32, blend: Blend) -> Self {
        assert!(x + w <= t.w && y + h <= t.h);
        let row = t.w as usize;
        Pen { t, ox, oy, blend, plain: blend == Blend::Normal, w: w as i32, h: h as i32, row, base: y as usize * row + x as usize }
    }
}

impl<'a, T: Target> Pen<'a, T> {
    pub fn new(t: &'a mut T, ox: i32, oy: i32, blend: Blend) -> Self {
        let (w, h) = t.size();
        Pen { t, ox, oy, blend, plain: blend == Blend::Normal, w, h, row: w as usize, base: 0 }
    }

    /// The target's index of a pixel of the draw, if it is on the target.
    #[inline]
    fn at(&self, x: i32, y: i32) -> Option<usize> {
        let (x, y) = (x as i64 + self.ox as i64, y as i64 + self.oy as i64);
        (x >= 0 && y >= 0 && x < self.w as i64 && y < self.h as i64).then(|| self.base + y as usize * self.row + x as usize)
    }

    /// The draw's pixels that are on the target: x0, y0, x1, y1 (inclusive).
    fn view(&self) -> (i32, i32, i32, i32) {
        (self.ox.saturating_neg(), self.oy.saturating_neg(), (self.w - 1).saturating_sub(self.ox), (self.h - 1).saturating_sub(self.oy))
    }

    /// The whole pixels from (x0, y0) to (x1, y1), inclusive, as far as they are on the target.
    fn span(&self, x0: f64, y0: f64, x1: f64, y1: f64) -> (i32, i32, i32, i32) {
        let (vx0, vy0, vx1, vy1) = self.view();
        ((x0 as i32).max(vx0), (y0 as i32).max(vy0), (x1 as i32).min(vx1), (y1 as i32).min(vy1))
    }

    /// Lays a colour on pixel i of the target, `a` of it: alpha in "normal", light in "add", shade in "multiply".
    #[inline]
    fn paint(&mut self, i: usize, rgb: u32, a: f64) {
        // ("normal" first and by a flag of its own: one question a pixel for nearly every draw, as it was when
        // there were two blends; asked as one of three, text, dither and gradient measured 4 to 6 % slower)
        if self.plain {
            self.t.over(i, rgb, a.min(1.0));
        } else if self.blend == Blend::Add {
            self.t.plus(i, rgb, a);
        } else {
            self.t.times(i, rgb, a.min(1.0));
        }
    }

    #[inline]
    fn put(&mut self, x: i32, y: i32, rgb: u32, a: f64) {
        if a > 0.0 {
            if let Some(i) = self.at(x, y) {
                self.paint(i, rgb, a);
            }
        }
    }

    /// One pixel of colour c at k of its strength (pixel-core's px, blendPx for k < 1, addPx in "add"). k is a
    /// fraction as pixel-core takes it: the blend is done with k·(c.a / 255) itself, not with a rounded alpha.
    #[inline]
    pub fn px(&mut self, x: i32, y: i32, c: Rgba, k: f64) {
        self.put(x, y, c.rgb, k * (c.a as f64 / 255.0));
    }

    /// pixel-core's rect: [x, x + w) × [y, y + h), filled.
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgba) {
        if c.a == 0 || w <= 0 || h <= 0 {
            return;
        }
        let x0 = (x as i64 + self.ox as i64).max(0);
        let y0 = (y as i64 + self.oy as i64).max(0);
        let x1 = (x as i64 + w as i64 + self.ox as i64).min(self.w as i64);
        let y1 = (y as i64 + h as i64 + self.oy as i64).min(self.h as i64);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let (a, rgb, t) = (c.a as f64 / 255.0, c.rgb, &mut *self.t);
        let (x0, x1, y0, y1, w) = (self.base + x0 as usize, self.base + x1 as usize, y0 as usize, y1 as usize, self.row);
        // (the blend is chosen once for the rect, not for each of its pixels: each loop is one plain operation a
        // pixel, as it was when there were two blends)
        match self.blend {
            Blend::Normal => each(x0, x1, y0, y1, w, |i| t.over(i, rgb, a)),
            Blend::Add => each(x0, x1, y0, y1, w, |i| t.plus(i, rgb, a)),
            Blend::Multiply => each(x0, x1, y0, y1, w, |i| t.times(i, rgb, a)),
        }
    }

    /// pixel-core's frame: a 1 px outline of four rects (its corners laid twice, as there).
    pub fn frame(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgba) {
        if w <= 0 || h <= 0 {
            return;
        }
        self.rect(x, y, w, 1, c);
        self.rect(x, y + h - 1, w, 1, c);
        self.rect(x, y, 1, h, c);
        self.rect(x + w - 1, y, 1, h, c);
    }

    /// pixel-core's panel: the fill inside, a 1 px border, and a light line under the top border, 2 px in from the
    /// sides (none on a panel 4 or less wide or 3 or less high).
    #[allow(clippy::too_many_arguments)]
    pub fn panel(&mut self, x: i32, y: i32, w: i32, h: i32, fill: Rgba, border: Rgba, light: Option<Rgba>) {
        self.rect(x + 1, y + 1, w - 2, h - 2, fill);
        self.frame(x, y, w, h, border);
        if let Some(l) = light {
            if w > 4 && h > 3 {
                self.rect(x + 2, y + 1, w - 4, 1, l);
            }
        }
    }

    /// A segment cut to the target (and `m` pixels round it), so a line far off it costs nothing; None when none of
    /// it comes near. A segment that stays near is kept as it is, so it draws pixel for pixel as pixel-core's.
    fn clip(&self, x0: i32, y0: i32, x1: i32, y1: i32, m: i32) -> Option<(i32, i32, i32, i32)> {
        let (vx0, vy0, vx1, vy1) = self.view();
        let (lx, ly) = (vx0 as f64 - m as f64, vy0 as f64 - m as f64);
        let (hx, hy) = (vx1 as f64 + m as f64, vy1 as f64 + m as f64);
        let near = |x: i32, y: i32| (x as f64) >= lx && (x as f64) <= hx && (y as f64) >= ly && (y as f64) <= hy;
        if near(x0, y0) && near(x1, y1) {
            return Some((x0, y0, x1, y1));
        }
        // (Liang-Barsky)
        let (fx, fy) = (x0 as f64, y0 as f64);
        let (dx, dy) = (x1 as f64 - fx, y1 as f64 - fy);
        let (mut t0, mut t1) = (0.0f64, 1.0f64);
        for (p, q) in [(-dx, fx - lx), (dx, hx - fx), (-dy, fy - ly), (dy, hy - fy)] {
            if p == 0.0 {
                if q < 0.0 {
                    return None;
                }
                continue;
            }
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return None;
                }
                t0 = t0.max(r);
            } else {
                if r < t0 {
                    return None;
                }
                t1 = t1.min(r);
            }
        }
        let p = |t: f64| (round(fx + t * dx) as i32, round(fy + t * dy) as i32);
        let ((ax, ay), (bx, by)) = (p(t0), p(t1));
        Some((ax, ay, bx, by))
    }

    /// pixel-core's line: Bresenham, both ends drawn. `width` > 1: a square brush that wide along it, every pixel laid
    /// once (so a see-through line has no darker knots).
    pub fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: Rgba, width: i32) {
        let width = width.max(1);
        let Some((x0, y0, x1, y1)) = self.clip(x0, y0, x1, y1, 256 + width) else { return };
        if width == 1 {
            return bresenham(x0, y0, x1, y1, |x, y| self.px(x, y, c, 1.0));
        }
        let (lo, hi) = (-(width - 1) / 2, width / 2);
        let mut mask = Mask::new(self, x0.min(x1) + lo, y0.min(y1) + lo, x0.max(x1) + hi, y0.max(y1) + hi);
        bresenham(x0, y0, x1, y1, |x, y| {
            for dy in lo..=hi {
                for dx in lo..=hi {
                    mask.set(x + dx, y + dy);
                }
            }
        });
        mask.paint(self, c);
    }

    /// pixel-core's filled circle: the pixels with dx² + dy² ≤ r² + 0.4·r round the centre.
    pub fn circle(&mut self, cx: i32, cy: i32, r: f64, c: Rgba) {
        self.circle_at(cx as f64, cy as f64, r, c);
    }

    /// The circle round a centre that may lie between pixels, as pixel-core measures it: dx and dy are counted from
    /// the centre as given (a whole number is the middle of that pixel), so a circle that moves by a fraction changes
    /// its rim a pixel at a time instead of jumping as a whole.
    pub fn circle_at(&mut self, fx: f64, fy: f64, r: f64, c: Rgba) {
        let ir = r.max(0.0);
        let r2 = ir * ir + ir * 0.4;
        let (x0, y0, x1, y1) = self.span((fx - ir).floor(), (fy - ir).floor(), (fx + ir).ceil(), (fy + ir).ceil());
        for y in y0..=y1 {
            let dy = y as f64 - fy;
            for x in x0..=x1 {
                let dx = x as f64 - fx;
                if dx * dx + dy * dy <= r2 {
                    self.px(x, y, c, 1.0);
                }
            }
        }
    }

    /// pixel-core's ring: max(16, round(r·6.5)) points round the circle, each rounded to its pixel; `dash` > 0 leaves
    /// out every other run of `dash` points, shifted by `phase` (a marching telegraph). `width` > 1: a band that
    /// wide centred on r, by the circle rule, dashed by the same points.
    #[allow(clippy::too_many_arguments)]
    pub fn ring(&mut self, cx: i32, cy: i32, r: f64, c: Rgba, width: f64, dash: f64, phase: f64) {
        self.ring_at(cx as f64, cy as f64, r, c, width, dash, phase);
    }

    /// The ring round a centre that may lie between pixels: each point is the centre plus its place on the circle,
    /// then rounded to its pixel (pixel-core's `px(cx + cos·r, cy + sin·r)`).
    #[allow(clippy::too_many_arguments)]
    pub fn ring_at(&mut self, fx: f64, fy: f64, r: f64, c: Rgba, width: f64, dash: f64, phase: f64) {
        let steps = round(r * 6.5).max(16.0).min(65536.0);
        let skip = |i: f64| dash > 0.0 && ((i + phase) / dash).floor() as i64 % 2 == 1;
        let tau = std::f64::consts::PI * 2.0;
        if !(width > 1.0) {
            for i in 0..steps as i64 {
                if skip(i as f64) {
                    continue;
                }
                let a = (i as f64 / steps) * std::f64::consts::PI * 2.0;
                self.px(round(fx + a.cos() * r) as i32, round(fy + a.sin() * r) as i32, c, 1.0);
            }
            return;
        }
        let ro = r + (width - 1.0) / 2.0;
        let ri = ro - width;
        let o2 = ro * ro + ro * 0.4;
        let i2 = if ri > 0.0 { ri * ri + ri * 0.4 } else { -1.0 };
        let (x0, y0, x1, y1) = self.span((fx - ro).floor(), (fy - ro).floor(), (fx + ro).ceil(), (fy + ro).ceil());
        for y in y0..=y1 {
            let dy = y as f64 - fy;
            for x in x0..=x1 {
                let dx = x as f64 - fx;
                let d2 = dx * dx + dy * dy;
                if d2 > o2 || d2 <= i2 {
                    continue;
                }
                if dash > 0.0 && skip(round(dy.atan2(dx).rem_euclid(tau) / tau * steps) % steps) {
                    continue;
                }
                self.px(x, y, c, 1.0);
            }
        }
    }

    /// A filled polygon (gfx.tri, gfx.poly): the whole pixels inside it and the pixels of its edges as gfx.line draws
    /// them, each laid once. Even-odd inside, as a scanline sees it.
    pub fn poly(&mut self, pts: &[(i32, i32)], c: Rgba) {
        let Some(&(fx, fy)) = pts.first() else { return };
        let (mut x0, mut y0, mut x1, mut y1) = (fx, fy, fx, fy);
        for &(x, y) in pts {
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
        let mut mask = Mask::new(self, x0, y0, x1, y1);
        if mask.bits.is_empty() {
            return;
        }
        let n = pts.len();
        let mut xs: Vec<f64> = vec![];
        for y in mask.y0..mask.y0 + mask.h {
            xs.clear();
            for k in 0..n {
                let ((ax, ay), (bx, by)) = (pts[k], pts[(k + 1) % n]);
                // (an edge counts from its top row up to, not with, its bottom one, so a corner counts once)
                if ay == by || y < ay.min(by) || y >= ay.max(by) {
                    continue;
                }
                xs.push(ax as f64 + (y - ay) as f64 * (bx - ax) as f64 / (by - ay) as f64);
            }
            xs.sort_by(f64::total_cmp);
            for pair in xs.chunks_exact(2) {
                let (l, r) = ((pair[0].ceil() as i32).max(mask.x0), (pair[1].floor() as i32).min(mask.x0 + mask.w - 1));
                for x in l..=r {
                    mask.set(x, y);
                }
            }
        }
        let edges = if n == 2 { 1 } else { n };
        for k in 0..edges {
            let ((ax, ay), (bx, by)) = (pts[k], pts[(k + 1) % n]);
            if let Some((ax, ay, bx, by)) = self.clip(ax, ay, bx, by, 2) {
                bresenham(ax, ay, bx, by, |x, y| mask.set(x, y));
            }
        }
        mask.paint(self, c);
    }

    /// pixel-core's glow: light added within r, falloff = 1 - d/r, strength falloff² · power, the edge gated by the
    /// Bayer matrix (falloff · 1.4 > threshold · 0.6), so the halo thins out in a dither. Always additive.
    pub fn glow(&mut self, cx: i32, cy: i32, r: f64, c: Rgba, power: f64) {
        self.glow_at(cx as f64, cy as f64, r, c, power);
    }

    /// The glow round a centre that may lie between pixels: the falloff is measured from the centre as given, the
    /// dither stays on the pixel grid (pixel-core's glow).
    pub fn glow_at(&mut self, fx: f64, fy: f64, r: f64, c: Rgba, power: f64) {
        let ir = r.ceil().max(1.0);
        let k = c.a as f64 / 255.0;
        let (x0, y0, x1, y1) = self.span((fx - ir).floor(), (fy - ir).floor(), (fx + ir).ceil(), (fy + ir).ceil());
        for y in y0..=y1 {
            let dy = y as f64 - fy;
            let row = ((y & 3) * 4) as usize;
            for x in x0..=x1 {
                let dx = x as f64 - fx;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist >= r {
                    continue;
                }
                let falloff = 1.0 - dist / r;
                let strength = falloff * falloff * power;
                let dither = (BAYER4[row + (x & 3) as usize] as f64 + 0.5) / 16.0;
                if falloff * 1.4 > dither * 0.6 {
                    if let Some(i) = self.at(x, y) {
                        self.t.plus(i, c.rgb, strength * k);
                    }
                }
            }
        }
    }

    /// pixel-core's ditherGradV: colour stops spread evenly (or at the places in `at`, 0..1, ascending) from top to
    /// bottom (or left to right); each pixel is the stop before or after it by the Bayer threshold, so one band
    /// dithers into the next.
    #[allow(clippy::too_many_arguments)]
    pub fn gradient(&mut self, x: i32, y: i32, w: i32, h: i32, stops: &[Rgba], at: Option<&[f64]>, horizontal: bool) {
        if stops.is_empty() || w <= 0 || h <= 0 {
            return;
        }
        if stops.len() == 1 {
            return self.rect(x, y, w, h, stops[0]);
        }
        let n = if horizontal { w } else { h };
        let segs = stops.len() - 1;
        // the two stops round step d of n, and how far it is from the first to the second
        let between = |d: i32| -> (Rgba, Rgba, f64) {
            let p = d as f64 / (n - 1).max(1) as f64;
            match at {
                None => {
                    let t = p * segs as f64;
                    let idx = (t.floor() as usize).min(segs - 1);
                    (stops[idx], stops[idx + 1], t - idx as f64)
                }
                Some(at) => match at.iter().rposition(|&a| a <= p) {
                    None => (stops[0], stops[0], 0.0),
                    Some(k) if k + 1 >= stops.len() || k + 1 >= at.len() => (stops[k], stops[k], 0.0),
                    Some(k) => {
                        let span = at[k + 1] - at[k];
                        (stops[k], stops[k + 1], if span > 0.0 { (p - at[k]) / span } else { 1.0 })
                    }
                },
            }
        };
        let (x0, y0, x1, y1) = self.span(x as f64, y as f64, (x as i64 + w as i64 - 1) as f64, (y as i64 + h as i64 - 1) as f64);
        if x1 < x0 || y1 < y0 {
            return;
        }
        let cols: Vec<(Rgba, Rgba, f64)> = if horizontal { (x0..=x1).map(|px| between(px - x)).collect() } else { vec![] };
        for py in y0..=y1 {
            let row = ((py & 3) * 4) as usize;
            let line = if horizontal { None } else { Some(between(py - y)) };
            for px in x0..=x1 {
                let (ca, cb, frac) = line.unwrap_or_else(|| cols[(px - x0) as usize]);
                let thresh = (BAYER4[row + (px & 3) as usize] as f64 + 0.5) / 16.0;
                self.px(px, py, if frac > thresh { cb } else { ca }, 1.0);
            }
        }
    }

    /// pixel-core's ditherRect: c2 where `ratio` passes the Bayer threshold, c1 elsewhere.
    #[allow(clippy::too_many_arguments)]
    pub fn dither(&mut self, x: i32, y: i32, w: i32, h: i32, c1: Rgba, c2: Rgba, ratio: f64) {
        if w <= 0 || h <= 0 {
            return;
        }
        let (x0, y0, x1, y1) = self.span(x as f64, y as f64, (x as i64 + w as i64 - 1) as f64, (y as i64 + h as i64 - 1) as f64);
        for py in y0..=y1 {
            let row = ((py & 3) * 4) as usize;
            for px in x0..=x1 {
                let thresh = (BAYER4[row + (px & 3) as usize] as f64 + 0.5) / 16.0;
                self.px(px, py, if ratio > thresh { c2 } else { c1 }, 1.0);
            }
        }
    }

    /// pixel-core's drawText (FONT5X7) and drawTiny (FONT3X5): each line placed by the alignment (pixel-core's
    /// `x - floor(width / 2)` centred, `x - width` right), every dot `size` pixels square, the shadow first, one size
    /// down and right. Returns the width of the widest line.
    pub fn text(&mut self, x: i32, y: i32, s: &str, c: Rgba, st: &TextStyle) -> i32 {
        let k = st.size.max(1);
        let (adv, step) = (st.font.advance() * k, st.font.line() * k);
        let pass = |pen: &mut Self, ox: i32, oy: i32, col: Rgba| {
            for (n, l) in s.split('\n').enumerate() {
                let w = font::line_width(st.font, l) * k;
                let lx = match st.align {
                    Align::Left => x,
                    Align::Center => x - w / 2,
                    Align::Right => x - w,
                } + ox;
                let ly = y + n as i32 * step + oy;
                for (i, ch) in font::chars_of(l).enumerate() {
                    let cx = lx + i as i32 * adv;
                    font::glyph_dots(st.font, ch, |gx, gy| {
                        if k == 1 {
                            pen.px(cx + gx, ly + gy, col, 1.0);
                        } else {
                            pen.rect(cx + gx * k, ly + gy * k, k, k, col);
                        }
                    });
                }
            }
        };
        if let Some(sh) = st.shadow {
            pass(self, k, k, sh);
        }
        pass(self, 0, 0, c);
        measure(s, st.font, k).0
    }

    /// The whole target in one colour (gfx.clear), wherever the draw's (0, 0) is.
    pub fn clear(&mut self, c: Rgba) {
        if (self.w, self.h) == self.t.size() {
            self.t.fill(c, self.blend);
        } else {
            self.rect(self.ox.saturating_neg(), self.oy.saturating_neg(), self.w, self.h, c);
        }
    }

    /// Draws an image through the one nearest-pixel sampler every sprite and image goes through: each pixel of the
    /// target takes the image's pixel under its middle (no blur, no new colours but alpha's), turned, scaled and
    /// mirrored as `look` says, with the outline round what shows (4-neighbour, 1 px of the target).
    pub fn image(&mut self, src: &Src, x: i32, y: i32, look: &Look) {
        let (kx, ky) = (look.scale as f64 * look.sx as f64, look.scale as f64 * look.sy as f64);
        if !(kx.abs() > 1e-6 && ky.abs() > 1e-6) || !(look.alpha > 0.0) || src.w == 0 || src.h == 0 {
            return;
        }
        let alpha = look.alpha.min(1.0);
        let (px, py) = src.pivot;
        // where the pivot lands: pixel floor(pivot) of the image lands on the pixel (x, y)
        let (cx, cy) = (x as f64 + (px - px.floor()) * kx.abs(), y as f64 + (py - py.floor()) * ky.abs());
        let turn = look.spin.rem_euclid(360.0) != 0.0;
        // (a place out where whole numbers end, or none at all, goes the slow way, which asks for every pixel)
        let near = (x as f64 - px).abs() < 1e9 && (y as f64 - py).abs() < 1e9;
        if !turn && near && !tests_slow() && look.outline.is_none() && kx == 1.0 && ky == 1.0 && src.x0 + src.w <= src.img.w && src.y0 + src.h <= src.img.h {
            return self.straight(src, x, y, look, alpha);
        }
        let (sin, cos) = if turn { (look.spin as f64).to_radians().sin_cos() } else { (0.0, 1.0) };
        let (mut bx0, mut by0, mut bx1, mut by1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for (sx, sy) in [(0.0, 0.0), (src.w as f64, 0.0), (0.0, src.h as f64), (src.w as f64, src.h as f64)] {
            let (vx, vy) = ((sx - px) * kx, (sy - py) * ky);
            let (dx, dy) = (cx + vx * cos - vy * sin, cy + vx * sin + vy * cos);
            (bx0, by0, bx1, by1) = (bx0.min(dx), by0.min(dy), bx1.max(dx), by1.max(dy));
        }
        let m = look.outline.is_some() as i32 as f64;
        let (x0, y0, x1, y1) = self.span(bx0.floor() - m - 1.0, by0.floor() - m - 1.0, bx1.ceil() + m, by1.ceil() + m);
        if x1 < x0 || y1 < y0 {
            return;
        }
        // the picture's pixel (its index) under the middle of the draw's pixel (tx, ty), if one shows there
        let (w, h, iw) = (src.w as i64, src.h as i64, src.img.w as i64);
        let index = |ix: i64, iy: i64| -> Option<usize> {
            if ix < 0 || iy < 0 || ix >= w || iy >= h {
                return None;
            }
            let ix = if look.flip { w - 1 - ix } else { ix } + src.x0 as i64;
            let iy = if look.flipy { h - 1 - iy } else { iy } + src.y0 as i64;
            if ix >= iw || iy >= src.img.h as i64 {
                return None;
            }
            let i = ((iy * iw + ix) * 4) as usize;
            (src.img.rgba[i + 3] > 0).then_some(i)
        };
        if turn {
            let sample = |tx: i32, ty: i32| {
                let (dx, dy) = (tx as f64 + 0.5 - cx, ty as f64 + 0.5 - cy);
                let (ux, uy) = (dx * cos + dy * sin, -dx * sin + dy * cos);
                index((px + ux / kx).floor() as i64, (py + uy / ky).floor() as i64)
            };
            self.sampled(src, look, alpha, (x0, y0, x1, y1), sample);
        } else {
            // (not turned: the column depends on x alone and the row on y alone, so each is worked out once)
            let cols: Vec<i64> = (x0 - 1..=x1 + 1).map(|tx| (px + (tx as f64 + 0.5 - cx) / kx).floor() as i64).collect();
            let rows: Vec<i64> = (y0 - 1..=y1 + 1).map(|ty| (py + (ty as f64 + 0.5 - cy) / ky).floor() as i64).collect();
            if look.outline.is_none() && !tests_slow() {
                let lay = Lay::new(alpha, look.tint, self.blend);
                let n = cols.len() - 1;
                for ty in y0..=y1 {
                    let row = rows[(ty - y0 + 1) as usize];
                    let px = cols[1..n].iter().map(|&ix| index(ix, row).map_or([0; 4], |i| [src.img.rgba[i], src.img.rgba[i + 1], src.img.rgba[i + 2], src.img.rgba[i + 3]]));
                    if let (Some(at), Some(_)) = (self.at(x0, ty), self.at(x1, ty)) {
                        self.t.row(at, px, &lay);
                    }
                }
                return;
            }
            let sample = |tx: i32, ty: i32| index(cols[(tx - x0 + 1) as usize], rows[(ty - y0 + 1) as usize]);
            self.sampled(src, look, alpha, (x0, y0, x1, y1), sample);
        }
    }

    /// A picture as large as it is and upright, row by row: by far the most of them.
    fn straight(&mut self, src: &Src, x: i32, y: i32, look: &Look, alpha: f64) {
        let (left, top) = (x as f64 - src.pivot.0.floor(), y as f64 - src.pivot.1.floor());
        let (w, h) = (src.w as i32, src.h as i32);
        let (x0, y0, x1, y1) = self.span(left, top, left + (w - 1) as f64, top + (h - 1) as f64);
        if x1 < x0 || y1 < y0 {
            return;
        }
        let (left, top) = (left as i32, top as i32);
        let lay = Lay::new(alpha, look.tint, self.blend);
        let n = (x1 - x0 + 1) as usize;
        let from = if look.flip { w - 1 - (x1 - left) } else { x0 - left } as usize + src.x0 as usize;
        for ty in y0..=y1 {
            let sy = if look.flipy { h - 1 - (ty - top) } else { ty - top } as usize + src.y0 as usize;
            let i = (sy * src.img.w as usize + from) * 4;
            let (px, _) = src.img.rgba[i..i + n * 4].as_chunks::<4>();
            let (Some(at), Some(_)) = (self.at(x0, ty), self.at(x1, ty)) else { continue };
            if look.flip {
                self.t.row(at, px.iter().rev().copied(), &lay);
            } else {
                self.t.row(at, px.iter().copied(), &lay);
            }
        }
    }

    fn sampled(&mut self, src: &Src, look: &Look, alpha: f64, (x0, y0, x1, y1): (i32, i32, i32, i32), sample: impl Fn(i32, i32) -> Option<usize>) {
        let px = &src.img.rgba;
        let show = |pen: &mut Self, tx: i32, ty: i32, i: usize| {
            let rgb = look.tint.unwrap_or((px[i] as u32) << 16 | (px[i + 1] as u32) << 8 | px[i + 2] as u32);
            pen.put(tx, ty, rgb, alpha * (px[i + 3] as f64 / 255.0));
        };
        let Some(oc) = look.outline else {
            for ty in y0..=y1 {
                for tx in x0..=x1 {
                    if let Some(i) = sample(tx, ty) {
                        show(self, tx, ty, i);
                    }
                }
            }
            return;
        };
        // what shows, one pixel round the part on the target too, so an outline at the target's edge is right
        let (w, h) = ((x1 - x0 + 3) as usize, (y1 - y0 + 3) as usize);
        let mut shows = Vec::with_capacity(w * h);
        for ty in y0 - 1..=y1 + 1 {
            for tx in x0 - 1..=x1 + 1 {
                shows.push(sample(tx, ty));
            }
        }
        for ty in y0..=y1 {
            let r = (ty - y0 + 1) as usize;
            for tx in x0..=x1 {
                let c = (tx - x0 + 1) as usize;
                match shows[r * w + c] {
                    Some(i) => show(self, tx, ty, i),
                    None if shows[r * w + c - 1].is_some() || shows[r * w + c + 1].is_some() || shows[(r - 1) * w + c].is_some() || shows[(r + 1) * w + c].is_some() => {
                        self.px(tx, ty, oc, alpha)
                    }
                    None => {}
                }
            }
        }
    }
}

/// Bresenham from (x0, y0) to (x1, y1), both ends included (pixel-core's line).
fn bresenham(x0: i32, y0: i32, x1: i32, y1: i32, mut f: impl FnMut(i32, i32)) {
    let (mut x, mut y, ex, ey) = (x0 as i64, y0 as i64, x1 as i64, y1 as i64);
    let (dx, dy) = ((ex - x).abs(), -(ey - y).abs());
    let (sx, sy) = (if x < ex { 1 } else { -1 }, if y < ey { 1 } else { -1 });
    let mut err = dx + dy;
    loop {
        f(x as i32, y as i32);
        if x == ex && y == ey {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

/// Which pixels of a region a shape covers, so each is laid once however often the shape touches it.
struct Mask {
    x0: i32,
    y0: i32,
    w: i32,
    h: i32,
    bits: Vec<bool>,
}

impl Mask {
    /// Over the draw's pixels x0..=x1, y0..=y1, as far as they are on the pen's target.
    fn new<T: Target>(pen: &Pen<T>, x0: i32, y0: i32, x1: i32, y1: i32) -> Mask {
        let (vx0, vy0, vx1, vy1) = pen.view();
        let (x0, y0, x1, y1) = (x0.max(vx0), y0.max(vy0), x1.min(vx1), y1.min(vy1));
        let (w, h) = ((x1 as i64 - x0 as i64 + 1).max(0) as i32, (y1 as i64 - y0 as i64 + 1).max(0) as i32);
        Mask { x0, y0, w, h, bits: vec![false; w as usize * h as usize] }
    }

    #[inline]
    fn set(&mut self, x: i32, y: i32) {
        let (dx, dy) = (x as i64 - self.x0 as i64, y as i64 - self.y0 as i64);
        if dx >= 0 && dy >= 0 && dx < self.w as i64 && dy < self.h as i64 {
            self.bits[(dy * self.w as i64 + dx) as usize] = true;
        }
    }

    fn paint<T: Target>(&self, pen: &mut Pen<T>, c: Rgba) {
        for (i, _) in self.bits.iter().enumerate().filter(|(_, b)| **b) {
            pen.px(self.x0 + i as i32 % self.w, self.y0 + i as i32 / self.w, c, 1.0);
        }
    }
}

// ---- text

/// Where x is for a line of text: its left edge, its middle, its right edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// How gfx.text sets words: the size (each dot size × size), the font, a shadow one size down and right, the alignment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextStyle {
    pub size: i32,
    pub font: Font,
    pub shadow: Option<Rgba>,
    pub align: Align,
}

impl Default for TextStyle {
    fn default() -> TextStyle {
        TextStyle { size: 1, font: Font::Big, shadow: None, align: Align::Left }
    }
}

/// The width and height of text: the widest line, and from the first line's top to the last one's bottom (shadow
/// not counted, as pixel-core's measureText).
pub fn measure(s: &str, font: Font, size: i32) -> (i32, i32) {
    if s.is_empty() {
        return (0, 0);
    }
    let k = size.max(1);
    let lines = s.split('\n').count() as i32;
    let w = s.split('\n').map(|l| font::line_width(font, l)).max().unwrap_or(0);
    (w * k, ((lines - 1) * font.line() + font.height()) * k)
}

/// The box text covers, its shadow too: left, top, width, height.
pub fn text_box(x: i32, y: i32, s: &str, st: &TextStyle) -> (i32, i32, i32, i32) {
    let (w, h) = measure(s, st.font, st.size);
    let left = match st.align {
        Align::Left => x,
        Align::Center => x - w / 2,
        Align::Right => x - w,
    };
    let sh = if st.shadow.is_some() { st.size.max(1) } else { 0 };
    (left, y, w + sh, h + sh)
}

// ---- images

/// Where an image's pixels come from: a picture, the part of it drawn (a sheet's cell, or all of it), and its pivot:
/// the point of that part, in its pixels, that it is placed and turned by. Pixel `floor(pivot)` lands on the pixel
/// (x, y); a sheet's anchor a is the pivot a + 0.5 (the middle of its pixel), an image's "center" its true middle.
pub struct Src<'a> {
    pub img: &'a Image,
    pub x0: u32,
    pub y0: u32,
    pub w: u32,
    pub h: u32,
    pub pivot: (f64, f64),
}

impl<'a> Src<'a> {
    /// One cell of a sheet, by its anchor.
    pub fn cell(sheet: &'a Sheet, side: u32, frame: u32) -> Src<'a> {
        let [cw, ch] = sheet.cell;
        let (frame, side) = (frame.min(sheet.frames.max(1) - 1), side.min(sheet.sides.max(1) - 1));
        Src { img: &sheet.image, x0: frame * cw, y0: side * ch, w: cw, h: ch, pivot: (sheet.anchor[0] as f64 + 0.5, sheet.anchor[1] as f64 + 0.5) }
    }

    /// All of a picture.
    pub fn whole(img: &'a Image, pivot: (f64, f64)) -> Src<'a> {
        Src { img, x0: 0, y0: 0, w: img.w, h: img.h, pivot }
    }
}

/// How an image is drawn: its size (scale, then sx and sy on top of it: squash and stretch), its turn in degrees
/// clockwise, mirrored left-right or upside down, all in one colour (tint: the flash of a hit), a 1 px outline round
/// what shows, how much of it shows (alpha, 0..1; in full precision, as every other alpha the pens take: a blend that
/// falls right between two levels is rounded the way pixel-core rounds it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub scale: f32,
    pub sx: f32,
    pub sy: f32,
    pub spin: f32,
    pub flip: bool,
    pub flipy: bool,
    pub tint: Option<u32>,
    pub outline: Option<Rgba>,
    pub alpha: f64,
}

impl Default for Look {
    fn default() -> Look {
        Look { scale: 1.0, sx: 1.0, sy: 1.0, spin: 0.0, flip: false, flipy: false, tint: None, outline: None, alpha: 1.0 }
    }
}

/// pixel-core's ASCII art: one character a pixel, "." and " " see-through, any other the colour `colour` gives it.
/// As wide as its longest row.
pub fn ascii(rows: &[String], mut colour: impl FnMut(char) -> Rgba) -> Image {
    let w = rows.iter().map(|r| r.chars().count()).max().unwrap_or(0);
    let mut img = Image { w: w as u32, h: rows.len() as u32, rgba: vec![0; w * rows.len() * 4] };
    for (y, row) in rows.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            if ch == '.' || ch == ' ' {
                continue;
            }
            let c = colour(ch);
            let i = (y * w + x) * 4;
            img.rgba[i..i + 4].copy_from_slice(&[(c.rgb >> 16) as u8, (c.rgb >> 8) as u8, c.rgb as u8, c.a]);
        }
    }
    img
}

/// How big ASCII art comes out: the longest row by the rows.
pub fn ascii_size(rows: &[String]) -> (usize, usize) {
    (rows.iter().map(|r| r.chars().count()).max().unwrap_or(0), rows.len())
}

/// The most pixels the images a game makes may hold together (gfx.art, gfx.canvas, sprite.art): 16 M, 64 MB.
pub const IMAGE_PIXELS: usize = 16 << 20;

/// The most images a game keeps at a time, and the most bytes of the texts its art was made from: tiny images and art
/// without a pixel take room too.
pub const IMAGES_MOST: usize = 100_000;
const ART_TEXT_MOST: usize = 64 << 20;

/// An image a game made (gfx.art, gfx.canvas). Its pixels are shared with the draws of this frame that show it and
/// copied only when it is drawn into while one of them still holds them, so a draw shows the image as it was when it
/// was asked for.
pub struct Picture {
    px: RefCell<Rc<Image>>,
    /// made by gfx.art: one image for everything that asks for the same art, so nothing draws into it
    pub art: bool,
    size: usize,
    used: Rc<Cell<usize>>,
}

impl Picture {
    pub fn w(&self) -> u32 {
        self.px.borrow().w
    }

    pub fn h(&self) -> u32 {
        self.px.borrow().h
    }

    /// Whether a draw of this picture shows it, so that drawing into it copies it first.
    pub fn shown(&self) -> bool {
        Rc::strong_count(&self.px.borrow()) > 1
    }

    /// Its pixels as they are now.
    pub fn pixels(&self) -> Rc<Image> {
        self.px.borrow().clone()
    }

    /// Its pixels to write into at once.
    pub fn edit(&self, f: impl FnOnce(&mut Image)) {
        f(Rc::make_mut(&mut self.px.borrow_mut()));
    }

    /// Draws into it at once.
    pub fn draw(&self, blend: Blend, f: impl FnOnce(&mut Pen<Image>)) {
        let mut px = self.px.borrow_mut();
        f(&mut Pen::new(Rc::make_mut(&mut px), 0, 0, blend));
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        self.used.set(self.used.get().saturating_sub(self.size));
    }
}

/// Room taken among a game's images.
pub struct Room {
    size: usize,
    used: Rc<Cell<usize>>,
}

impl Room {
    /// Gives back all but so much of it.
    pub fn shrink(&mut self, size: usize) {
        if size < self.size {
            self.used.set(self.used.get().saturating_sub(self.size - size));
            self.size = size;
        }
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        self.shrink(0);
    }
}

/// The images of a running game: the pixels they hold together, gfx.art's by content, sprite.art's by asset.
#[derive(Default)]
pub struct Images {
    used: Rc<Cell<usize>>,
    art: HashMap<String, Rc<Picture>>,
    /// the bytes of `art`'s texts
    text: usize,
    /// sprite.art's assets: what each was made from, and its pixels
    pub(crate) assets: HashMap<String, (String, usize)>,
}

impl Images {
    /// The pixels all of them hold.
    pub fn used(&self) -> usize {
        self.used.get() + self.assets.values().map(|a| a.1).sum::<usize>()
    }

    /// Whether one more image of n pixels fits: under IMAGE_PIXELS, IMAGES_MOST and the texts' limit.
    pub fn fits(&self, n: usize) -> bool {
        self.used().saturating_add(n) <= IMAGE_PIXELS && !self.many()
    }

    /// Whether the game has as many images, or as much text of art, as it may.
    pub fn many(&self) -> bool {
        // (each picture holds the counter)
        let images = Rc::strong_count(&self.used) - 1 + self.assets.len();
        images >= IMAGES_MOST || self.text + self.assets.iter().map(|(name, a)| name.len() + a.0.len()).sum::<usize>() > ART_TEXT_MOST
    }

    /// Forgets the art nothing holds any more but this cache.
    pub fn forget_unused_art(&mut self) {
        self.art.retain(|_, p| Rc::strong_count(p) > 1);
        self.text = self.art.keys().map(String::len).sum();
    }

    /// Room for something else a game draws with (gfx.depth, gfx.inks), counted as so many pixels until it is dropped
    /// (the caller made sure it fits).
    pub fn room(&mut self, size: usize) -> Room {
        self.used.set(self.used.get() + size);
        Room { size, used: self.used.clone() }
    }

    /// A picture of these pixels (the caller made room).
    pub fn picture(&mut self, img: Image, art: bool) -> Rc<Picture> {
        let size = img.w as usize * img.h as usize;
        self.used.set(self.used.get() + size);
        Rc::new(Picture { px: RefCell::new(Rc::new(img)), art, size, used: self.used.clone() })
    }

    /// gfx.art's picture of this content, if it was made before.
    pub fn art(&self, key: &str) -> Option<Rc<Picture>> {
        self.art.get(key).cloned()
    }

    pub fn keep_art(&mut self, key: String, p: Rc<Picture>) {
        self.text += key.len();
        self.art.insert(key, p);
    }
}

// ---- recorded draws

/// One draw, its colours resolved: what gfx records for the screen and does at once into an image.
#[derive(Clone, Debug)]
pub enum Op {
    Clear(Rgba),
    /// x, y, colour, how much of it (pixel-core's blendPx alpha, addPx strength)
    Pixel(i32, i32, Rgba, f64),
    Rect(i32, i32, i32, i32, Rgba),
    Frame(i32, i32, i32, i32, Rgba),
    /// fill, border, light
    Panel(i32, i32, i32, i32, Rgba, Rgba, Option<Rgba>),
    /// x1, y1, x2, y2, colour, width
    Line(i32, i32, i32, i32, Rgba, i32),
    /// the centre (it may lie between pixels), radius, colour
    Circle(f64, f64, f64, Rgba),
    Ring { x: f64, y: f64, r: f64, c: Rgba, w: f64, dash: f64, phase: f64 },
    Poly(Vec<(i32, i32)>, Rgba),
    /// the centre (it may lie between pixels), radius, colour, power
    Glow(f64, f64, f64, Rgba, f64),
    Gradient { x: i32, y: i32, w: i32, h: i32, stops: Vec<Rgba>, at: Option<Vec<f64>>, horizontal: bool },
    /// colour 1, colour 2, ratio
    Dither(i32, i32, i32, i32, Rgba, Rgba, f64),
    Text { x: i32, y: i32, text: String, c: Rgba, style: TextStyle },
    Image { img: Rc<Image>, pivot: (f64, f64), x: i32, y: i32, look: Look },
}

impl Op {
    /// Draws it with the pen.
    pub fn run<T: Target>(&self, pen: &mut Pen<T>) {
        match self {
            Op::Clear(c) => pen.clear(*c),
            Op::Pixel(x, y, c, k) => pen.px(*x, *y, *c, *k),
            Op::Rect(x, y, w, h, c) => pen.rect(*x, *y, *w, *h, *c),
            Op::Frame(x, y, w, h, c) => pen.frame(*x, *y, *w, *h, *c),
            Op::Panel(x, y, w, h, fill, border, light) => pen.panel(*x, *y, *w, *h, *fill, *border, *light),
            Op::Line(x1, y1, x2, y2, c, w) => pen.line(*x1, *y1, *x2, *y2, *c, *w),
            Op::Circle(x, y, r, c) => pen.circle_at(*x, *y, *r, *c),
            Op::Ring { x, y, r, c, w, dash, phase } => pen.ring_at(*x, *y, *r, *c, *w, *dash, *phase),
            Op::Poly(pts, c) => pen.poly(pts, *c),
            Op::Glow(x, y, r, c, power) => pen.glow_at(*x, *y, *r, *c, *power),
            Op::Gradient { x, y, w, h, stops, at, horizontal } => pen.gradient(*x, *y, *w, *h, stops, at.as_deref(), *horizontal),
            Op::Dither(x, y, w, h, c1, c2, ratio) => pen.dither(*x, *y, *w, *h, *c1, *c2, *ratio),
            Op::Text { x, y, text, c, style } => {
                pen.text(*x, *y, text, *c, style);
            }
            Op::Image { img, pivot, x, y, look } => pen.image(&Src::whole(img, *pivot), *x, *y, look),
        }
    }

    /// The bytes it keeps beside itself: a text, corners, colours. (An image is counted where it is made.)
    pub fn beside(&self) -> usize {
        match self {
            Op::Poly(pts, _) => pts.len() * 8,
            Op::Gradient { stops, .. } => stops.len() * 16,
            Op::Text { text, .. } => text.len(),
            _ => 0,
        }
    }

    /// The box of a panel-like draw (rect, panel, frame): the game's own screen names what is drawn on one.
    pub fn panel_box(&self) -> Option<(i32, i32, i32, i32)> {
        match self {
            Op::Rect(x, y, w, h, _) | Op::Frame(x, y, w, h, _) | Op::Panel(x, y, w, h, ..) => Some((*x, *y, *w, *h)),
            _ => None,
        }
    }
}

// ---- the frame

impl Frame {
    pub fn new(w: u32, h: u32) -> Frame {
        Frame { w, h, px: vec![0; (w * h) as usize] }
    }

    /// Another size; what it shows then is whatever was there.
    pub(crate) fn size_to(&mut self, w: u32, h: u32) {
        (self.w, self.h) = (w, h);
        self.px.resize((w * h) as usize, 0);
    }

    /// A pen on the frame, screen pixels, normal blending.
    pub fn pen(&mut self) -> Pen<'_, Frame> {
        Pen::new(self, 0, 0, Blend::Normal)
    }

    pub fn clear(&mut self, c: u32) {
        self.px.fill(c);
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        self.pen().rect(x, y, w, h, Rgba::solid(c));
    }

    /// A rectangle laid over what is there, `a` of 255 strong.
    pub fn rect_alpha(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32, a: u32) {
        self.pen().rect(x, y, w, h, Rgba { rgb: c, a: a.min(255) as u8 });
    }

    /// Text in the tiny font (the runtime's own lines: the error).
    pub fn text(&mut self, x: i32, y: i32, s: &str, c: u32) {
        self.text_scaled(x, y, s, c, 1);
    }

    /// Text in the tiny font with every dot `scale` pixels square (a title).
    pub fn text_scaled(&mut self, x: i32, y: i32, s: &str, c: u32, scale: i32) {
        self.pen().text(x, y, s, Rgba::solid(c), &TextStyle { size: scale.max(1), font: Font::Tiny, ..Default::default() });
    }

    /// Draws one cell of a sheet with its anchor at (x, y), blending by alpha; `scale` repeats every pixel.
    /// `tint`: every pixel that shows is drawn in this colour instead (the white flash of a hit).
    #[allow(clippy::too_many_arguments)]
    pub fn sprite(&mut self, sheet: &Sheet, side: u32, frame: u32, x: i32, y: i32, flip: bool, scale: u32, tint: Option<u32>) {
        let look = Look { scale: scale.max(1) as f32, flip, tint, ..Look::default() };
        self.pen().image(&Src::cell(sheet, side, frame), x, y, &look);
    }

    /// A cell of a sheet turned in its own plane by `deg` degrees clockwise about its anchor, pixel for pixel: each
    /// pixel on the screen takes the nearest pixel of the cell (no blur, no new colours).
    #[allow(clippy::too_many_arguments)]
    pub fn sprite_turned(&mut self, sheet: &Sheet, side: u32, frame: u32, x: i32, y: i32, flip: bool, scale: u32, deg: f32, tint: Option<u32>) {
        let look = Look { scale: scale.max(1) as f32, flip, tint, spin: deg, ..Look::default() };
        self.pen().image(&Src::cell(sheet, side, frame), x, y, &look);
    }

    /// The frame as an RGBA picture (for screenshots and tests).
    pub fn image(&self) -> Image {
        let rgba = self.px.iter().flat_map(|&p| [(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]).collect();
        Image { w: self.w, h: self.h, rgba }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The frame's pixels as rows of characters: `key` names a colour, '.' everything else.
    fn rows(f: &Frame, key: &[(u32, char)]) -> Vec<String> {
        (0..f.h).map(|y| (0..f.w).map(|x| key.iter().find(|k| k.0 == f.px[(y * f.w + x) as usize]).map_or('.', |k| k.1)).collect()).collect()
    }

    fn lit(f: &Frame) -> Vec<String> {
        (0..f.h).map(|y| (0..f.w).map(|x| if f.px[(y * f.w + x) as usize] != 0 { '#' } else { '.' }).collect()).collect()
    }

    fn c(s: &str) -> Rgba {
        parse_hex(s).unwrap()
    }

    #[test]
    fn colours_read_with_names_and_alpha() {
        let mut def = BTreeMap::new();
        def.insert("sky0".to_string(), "#070717".to_string());
        def.insert("deep".to_string(), "sky0".to_string());
        def.insert("veil".to_string(), "#05060b80".to_string());
        def.insert("loop".to_string(), "loop".to_string());
        def.insert("bad".to_string(), "#12".to_string());
        let p = Palette::new(&def);
        assert_eq!(p.color("sky0"), Rgba::solid(0x070717));
        assert_eq!(p.color("deep"), Rgba::solid(0x070717), "a value may name another entry");
        assert_eq!(p.color("veil"), Rgba { rgb: 0x05060b, a: 0x80 });
        assert_eq!(p.color("loop"), Rgba::MAGENTA);
        assert_eq!(p.color("bad"), Rgba::MAGENTA);
        assert_eq!(p.color("#abc"), Rgba::solid(0xaabbcc));
        assert_eq!(p.color("#6ce8ff"), Rgba::solid(0x6ce8ff));
        assert_eq!(p.color("#ffffff40"), Rgba { rgb: 0xffffff, a: 0x40 });
        assert_eq!(p.color("nosuch"), Rgba::MAGENTA, "an unknown name shows");
        assert_eq!(p.color("decade"), Rgba::MAGENTA, "hex digits without # are a name, not a colour");
        assert_eq!(p.color("fff"), Rgba::MAGENTA);
        // a name in another case is the same name, wherever it stands (one resolver for drawing and models)
        assert_eq!(p.color("SKY0"), Rgba::solid(0x070717));
        assert_eq!(p.get("Deep"), Some(Rgba::solid(0x070717)));
        assert_eq!(p.get("nosuch"), None);
        def.insert("glass".to_string(), "SKY0".to_string());
        def.insert("Sky0".to_string(), "#ffffff".to_string());
        let p = Palette::new(&def);
        // (SKY0 is written nowhere: in any case it is Sky0 or sky0, and the first in name order wins, Sky0)
        assert_eq!(p.color("glass"), Rgba::solid(0xffffff), "a value's name is found in any case too");
        assert_eq!(p.color("sky0"), Rgba::solid(0x070717), "as written comes first");
        assert_eq!(p.color("SKY0"), Rgba::solid(0xffffff));
        assert_eq!(p.color("#ggg"), Rgba::MAGENTA);
        assert_eq!(color_alpha("#ff000080"), (0xff0000, 0x80));
        assert_eq!(color("oops"), 0xff00ff);
        // pixel-core's mixColor
        assert_eq!(mix(c("#070717"), c("#6ce8ff"), 0.3), Rgba::solid(0x254b5d));
    }

    // The numbers of pixel-core's hash2d and makeRng, as node computed them from surface.ts.
    #[test]
    fn hash_and_rng_are_pixel_cores() {
        let want = [0.0, 0.5081244609318674, 0.7682745542842895, 0.9769913090858608, 0.2583748383913189, 0.17165503604337573, 0.45341640221886337];
        let args = [(0, 0, 0), (1, 0, 0), (0, 1, 0), (3, 7, 42), (-5, 9, 108), (123456, -789, 303), (2147483647, 1, -1)];
        for ((x, y, s), w) in args.iter().zip(want) {
            assert_eq!(hash2d(*x, *y, *s), w, "hash2d({x}, {y}, {s})");
        }
        let mut r = Rng::new(0);
        assert_eq!([r.next(), r.next(), r.next(), r.next()], [0.26642920868471265, 0.0003297457005828619, 0.2232720274478197, 0.1462021479383111]);
        let mut r = Rng::new(12345);
        assert_eq!([r.next(), r.next(), r.next()], [0.9797282677609473, 0.3067522644996643, 0.484205421525985]);
        let mut r = Rng::new(js_i32(-7.9));
        assert_eq!([r.next(), r.next()], [0.43306733411736786, 0.32539576734416187]);
        assert_eq!(bayer(0, 0), 0.5 / 16.0);
        assert_eq!(bayer(-1, -1), 5.5 / 16.0, "negative coordinates wrap as in JavaScript");
    }

    #[test]
    fn blending_is_pixel_cores() {
        let mut f = Frame::new(1, 1);
        f.px[0] = 0x0ac81e;
        f.pen().px(0, 0, Rgba { rgb: 0xfa1464, a: 128 }, 1.0);
        assert_eq!(f.px[0], 130 << 16 | 110 << 8 | 65);
        f.px[0] = 0x0ac81e;
        f.pen().px(0, 0, c("#fa1464"), 0.37);
        assert_eq!(f.px[0], 99 << 16 | 133 << 8 | 56);
        // additive: min(255, dst + src·a)
        f.px[0] = 200 << 16 | 10 << 8 | 30;
        Pen::new(&mut f, 0, 0, Blend::Add).px(0, 0, Rgba { rgb: 0x646464, a: 115 }, 1.0);
        assert_eq!(f.px[0], 245 << 16 | 55 << 8 | 75);
        Pen::new(&mut f, 0, 0, Blend::Add).px(0, 0, c("#646464"), 1.0);
        assert_eq!(f.px[0], 255 << 16 | 155 << 8 | 175, "light saturates at 255");
        // into an empty image a colour keeps itself and takes the alpha
        let mut img = Image { w: 1, h: 1, rgba: vec![0; 4] };
        Pen::new(&mut img, 0, 0, Blend::Normal).px(0, 0, Rgba { rgb: 0xff8000, a: 128 }, 1.0);
        assert_eq!(img.rgba, [255, 128, 0, 128]);
    }

    #[test]
    fn shapes_draw_pixel_cores_pixels() {
        let mut f = Frame::new(11, 11);
        f.pen().circle(5, 5, 3.0, Rgba::WHITE);
        assert_eq!(lit(&f), ["...........", "...........", "....###....", "...#####...", "..#######..", "..#######..", "..#######..", "...#####...", "....###....", "...........", "..........."]);
        let mut f = Frame::new(11, 11);
        f.pen().circle(5, 5, 2.5, Rgba::WHITE);
        assert_eq!(lit(&f)[3..8], ["....###....", "...#####...", "...#####...", "...#####...", "....###...."]);

        let mut f = Frame::new(17, 17);
        f.pen().ring(8, 8, 5.0, Rgba::WHITE, 1.0, 3.0, 1.0);
        assert_eq!(
            lit(&f)[3..14],
            [
                "......###........",
                ".................",
                "............#....",
                "....#........#...",
                "...#.............",
                "...#.........#...",
                ".............#...",
                ".................",
                "....#............",
                ".....##....#.....",
                ".........##......"
            ]
        );

        let mut f = Frame::new(8, 5);
        f.pen().line(0, 0, 7, 3, Rgba::WHITE, 1);
        assert_eq!(lit(&f), ["##......", "..##....", "....##..", "......##", "........"]);
        // a thick line: a square brush 2 wide along Bresenham's pixels
        let mut f = Frame::new(8, 5);
        f.pen().line(1, 1, 6, 1, Rgba::WHITE, 2);
        assert_eq!(lit(&f), ["........", ".#######", ".#######", "........", "........"]);

        let mut f = Frame::new(8, 6);
        f.pen().panel(0, 0, 8, 6, c("#111111"), c("#222222"), Some(c("#333333")));
        assert_eq!(rows(&f, &[(0x111111, '1'), (0x222222, '2'), (0x333333, '3')]), ["22222222", "21333312", "21111112", "21111112", "21111112", "22222222"]);
        let mut f = Frame::new(6, 4);
        f.pen().frame(1, 0, 4, 3, Rgba::WHITE);
        assert_eq!(lit(&f), [".####.", ".#..#.", ".####.", "......"]);

        let mut f = Frame::new(6, 6);
        f.pen().poly(&[(0, 0), (4, 0), (0, 4)], Rgba::WHITE);
        assert_eq!(lit(&f), ["#####.", "####..", "###...", "##....", "#.....", "......"]);
    }

    #[test]
    fn glow_and_dither_are_pixel_cores() {
        // a 16 × 16 frame of #101010, glow(8, 8, 6, "#ff8040") as pixel-core lays it
        let mut f = Frame::new(16, 16);
        f.clear(0x101010);
        f.pen().glow(8, 8, 6.0, c("#ff8040"), 0.45);
        let hex: Vec<String> = (0..16).map(|y| (0..16).map(|x| format!("{:06x}", f.px[y * 16 + x])).collect::<Vec<_>>().join(" ")).collect();
        assert_eq!(
            hex,
            [
                "101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010",
                "101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010",
                "101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010",
                "101010 101010 101010 101010 101010 101010 101010 131111 101010 101010 101010 101010 101010 101010 101010 101010",
                "101010 101010 101010 101010 101010 101010 171412 1b1613 1d1613 1b1613 171412 101010 101010 101010 101010 101010",
                "101010 101010 101010 101010 101010 1a1512 221915 2a1d16 2d1e17 2a1d16 221915 1a1512 101010 101010 101010 101010",
                "101010 101010 101010 101010 171412 221915 302018 3d271b 432a1d 3d271b 302018 221915 171412 101010 101010 101010",
                "101010 101010 101010 131111 101010 2a1d16 3d271b 533221 603824 533221 3d271b 2a1d16 101010 101010 101010 101010",
                "101010 101010 101010 101010 1d1613 2d1e17 432a1d 603824 834a2d 603824 432a1d 2d1e17 1d1613 101010 101010 101010",
                "101010 101010 101010 101010 101010 2a1d16 3d271b 533221 603824 533221 3d271b 2a1d16 101010 131111 101010 101010",
                "101010 101010 101010 101010 171412 221915 302018 3d271b 432a1d 3d271b 302018 221915 171412 101010 101010 101010",
                "101010 101010 101010 101010 101010 1a1512 221915 2a1d16 2d1e17 2a1d16 221915 1a1512 101010 101010 101010 101010",
                "101010 101010 101010 101010 101010 101010 171412 1b1613 1d1613 1b1613 171412 101010 101010 101010 101010 101010",
                "101010 101010 101010 101010 101010 101010 101010 101010 101010 131111 101010 101010 101010 101010 101010 101010",
                "101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010",
                "101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010 101010",
            ]
        );

        let mut f = Frame::new(8, 12);
        f.pen().gradient(0, 0, 8, 12, &[c("#000000"), c("#0000ff"), c("#00ff00"), c("#ff0000")], None, false);
        let key = [(0xff0000, 'r'), (0x00ff00, 'g'), (0x0000ff, 'b')];
        assert_eq!(rows(&f, &key), ["........", "........", "b.b.b.b.", ".b.b.b.b", "gbbbgbbb", "bgbbbgbb", "gbgggbgg", "bgggbggg", "rgrgrgrg", "grgrgrgr", "rrrrrrrr", "rrrrrrrr"]);
        // the same stops placed by hand where even spacing puts them give the same picture
        let mut g = Frame::new(8, 12);
        g.pen().gradient(0, 0, 8, 12, &[c("#000000"), c("#0000ff"), c("#00ff00"), c("#ff0000")], Some(&[0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0]), false);
        assert_eq!(rows(&g, &key), rows(&f, &key));
        // left to right
        let mut h = Frame::new(12, 2);
        h.pen().gradient(0, 0, 12, 2, &[c("#000000"), c("#ff0000")], None, true);
        assert_eq!(rows(&h, &key), ["..r.r.r.rrrr", ".....r.r.rrr"]);

        let mut f = Frame::new(8, 4);
        f.pen().dither(0, 0, 8, 4, Rgba::BLACK, Rgba::WHITE, 0.4);
        assert_eq!(lit(&f), ["#.#.#.#.", ".#...#..", "#.#.#.#.", "...#...#"]);
    }

    // What node drew with surface.ts for centres between pixels: circle, ring and glow measure from the centre as it
    // is given; a whole number is the middle of its pixel, so the whole-number pictures above stay as they are.
    #[test]
    fn centres_between_pixels_are_pixel_cores() {
        let mut f = Frame::new(11, 11);
        f.pen().circle_at(5.5, 5.3, 3.0, Rgba::WHITE);
        assert_eq!(lit(&f)[3..9], ["....####...", "...######..", "...######..", "...######..", "...######..", "....####..."]);
        let mut f = Frame::new(11, 11);
        f.pen().circle_at(4.8, 5.5, 2.5, Rgba::WHITE);
        assert_eq!(lit(&f)[3..9], ["....##.....", "...#####...", "...#####...", "...#####...", "...#####...", "....##....."]);
        let mut f = Frame::new(11, 11);
        f.pen().circle_at(5.25, 4.75, 0.6, Rgba::WHITE);
        assert_eq!(lit(&f)[4..7], ["...........", ".....#.....", "..........."]);
        // (a whole-number centre is the same call)
        let (mut a, mut b) = (Frame::new(11, 11), Frame::new(11, 11));
        a.pen().circle(5, 5, 3.0, Rgba::WHITE);
        b.pen().circle_at(5.0, 5.0, 3.0, Rgba::WHITE);
        assert_eq!(a.px, b.px);

        let mut f = Frame::new(17, 17);
        f.pen().ring_at(8.4, 8.6, 5.0, Rgba::WHITE, 1.0, 3.0, 1.0);
        assert_eq!(
            lit(&f)[4..14],
            [
                ".......###.......",
                "............#....",
                "....#........#...",
                "....#........#...",
                "...#.............",
                ".............#...",
                ".............#...",
                ".................",
                "....##...........",
                "......#...##.....",
            ]
        );
        let mut f = Frame::new(17, 17);
        f.pen().ring_at(8.5, 7.5, 5.5, Rgba::WHITE, 1.0, 0.0, 0.0);
        assert_eq!(
            lit(&f)[2..14],
            [
                ".......####......",
                ".....##....##....",
                "....#........#...",
                "....#........#...",
                "...#..........#..",
                "...#..........#..",
                "...#..........#..",
                "...#..........#..",
                "....#........#...",
                "....#........#...",
                ".....##....##....",
                ".......####......",
            ]
        );
        // a band takes the same centre: 3 wide round r 5.5 at (8.5, 7.5) is mirrored about the lines between pixels
        let mut f = Frame::new(17, 17);
        f.pen().ring_at(8.5, 7.5, 5.5, Rgba::WHITE, 3.0, 0.0, 0.0);
        let band = lit(&f);
        for y in 0..17 {
            let row = band[y].as_bytes();
            assert!((0..17).all(|x| row[x] == row[17 - x.max(1)] || x == 0), "left and right of 8.5: {band:?}");
            assert!(y == 0 || y >= 16 || band[y] == band[15 - y], "above and below 7.5: {band:?}");
        }
        // (the row just above the centre: dx² + 0.25 within 6.5² + 2.6 and beyond 3.5² + 1.4)
        assert_eq!(band[7], "..###........###.");

        let hex = |f: &Frame| -> Vec<String> { (0..16).map(|y| (0..16).map(|x| format!("{:06x}", f.px[y * 16 + x])).collect::<Vec<_>>().join(" ")).collect() };
        let mut f = Frame::new(16, 16);
        f.clear(0x101010);
        f.pen().glow_at(8.3, 7.6, 6.0, c("#ff8040"), 0.45);
        assert_eq!(
            hex(&f)[3..13],
            [
                "101010 101010 101010 101010 101010 101010 101010 151211 101010 161311 101010 101010 101010 101010 101010 101010",
                "101010 101010 101010 101010 101010 101010 1a1512 1f1814 221915 211914 1d1713 101010 121111 101010 101010 101010",
                "101010 101010 101010 101010 101010 1a1513 241a15 2e1f18 342219 332219 2b1d17 201814 101010 101010 101010 101010",
                "101010 101010 101010 101010 161312 211914 312018 41291c 4d2f1f 4a2d1e 3b251b 2a1d17 1c1613 101010 101010 101010",
                "101010 101010 101010 101010 101010 261b16 3a251b 533121 6b3d27 623925 482c1e 312118 101010 151311 101010 101010",
                "101010 101010 101010 101010 191512 271b16 3b251b 553221 704028 663b26 4a2d1e 322119 211814 101010 101010 101010",
                "101010 101010 101010 101010 101010 231915 332219 452b1d 533121 4f2f20 3e271c 2c1e17 1d1713 141211 101010 101010",
                "101010 101010 101010 101010 141211 1c1613 271b16 322119 39251a 37241a 2e1f17 221915 181412 101010 101010 101010",
                "101010 101010 101010 101010 101010 151311 101010 221914 251b15 241a15 1f1814 191412 101010 101010 101010 101010",
                "101010 101010 101010 101010 101010 101010 131211 101010 181412 181412 151311 101010 101010 101010 101010 101010",
            ]
        );
        assert!(hex(&f)[..3].iter().chain(&hex(&f)[13..]).all(|row| row.split(' ').all(|p| p == "101010")));
        let mut f = Frame::new(16, 16);
        f.clear(0x101010);
        f.pen().glow_at(7.5, 8.5, 4.5, c("#ff8040"), 0.6);
        assert_eq!(
            hex(&f)[5..13],
            [
                "101010 101010 101010 101010 101010 101010 101010 171412 101010 141211 101010 101010 101010 101010 101010 101010",
                "101010 101010 101010 101010 101010 101010 231a15 2d1e17 2d1e17 231a15 171412 101010 101010 101010 101010 101010",
                "101010 101010 101010 101010 101010 231a15 3b251b 503020 503020 3b251b 101010 141211 101010 101010 101010 101010",
                "101010 101010 101010 101010 171412 2d1e17 503020 7d472b 7d472b 503020 2d1e17 101010 101010 101010 101010 101010",
                "101010 101010 101010 101010 101010 2d1e17 503020 7d472b 7d472b 503020 2d1e17 171412 101010 101010 101010 101010",
                "101010 101010 101010 101010 141211 231a15 3b251b 503020 503020 3b251b 231a15 101010 101010 101010 101010 101010",
                "101010 101010 101010 101010 101010 171412 101010 2d1e17 2d1e17 231a15 101010 101010 101010 101010 101010 101010",
                "101010 101010 101010 101010 101010 101010 141211 101010 171412 101010 101010 101010 101010 101010 101010 101010",
            ]
        );
    }

    // pixel-core's blendPx and addPx take a fraction and blend with it as it is (node, surface.ts): 0.37 of a colour
    // is not 94 of 255 of it, and laid twice the two ways end a level apart.
    #[test]
    fn a_fraction_of_a_colour_is_blended_as_it_is() {
        let mut f = Frame::new(4, 1);
        f.clear(0x0ac81e);
        f.pen().px(0, 0, c("#fa1464"), 0.37);
        f.pen().px(1, 0, c("#fa1464"), 0.28);
        f.pen().px(1, 0, c("#fa1464"), 0.28);
        f.pen().px(2, 0, Rgba { rgb: 0xfa1464, a: 128 }, 0.5);
        Pen::new(&mut f, 0, 0, Blend::Add).px(3, 0, c("#646464"), 1.5);
        assert_eq!(f.px, [0x638538, 0x7d7240, 0x469b30, 0xa0ffb4]);
        // the same 0.28 as the nearest of 256 steps (71 of 255), twice: one level off in two channels
        let mut g = Frame::new(1, 1);
        g.clear(0x0ac81e);
        g.pen().px(0, 0, Rgba { rgb: 0xfa1464, a: 71 }, 1.0);
        g.pen().px(0, 0, Rgba { rgb: 0xfa1464, a: 71 }, 1.0);
        assert_ne!(g.px[0], f.px[1]);
    }

    #[test]
    fn multiply_shades_what_is_there() {
        let shade = |dst: u32, col: Rgba, k: f64| {
            let mut f = Frame::new(1, 1);
            f.px[0] = dst;
            Pen::new(&mut f, 0, 0, Blend::Multiply).px(0, 0, col, k);
            f.px[0]
        };
        // each channel dst·src/255, rounded
        assert_eq!(shade(0x80c040, c("#ff8000"), 1.0), 128 << 16 | 96 << 8);
        assert_eq!(shade(0x80c040, Rgba::WHITE, 1.0), 0x80c040, "white leaves what is there");
        assert_eq!(shade(0x80c040, Rgba::BLACK, 1.0), 0, "black takes it away");
        // a see-through colour, or a part of one, shades that much less: dst·(1 - a) + dst·src/255·a
        assert_eq!(shade(0x80c040, Rgba { rgb: 0, a: 128 }, 1.0), 64 << 16 | 96 << 8 | 32);
        assert_eq!(shade(0xc8c8c8, Rgba::BLACK, 0.1), 0xb4b4b4, "a tenth darker");
        assert_eq!(shade(0xc8c8c8, c("#808080"), 0.5), 0x969696);
        assert_eq!(shade(0xc8c8c8, Rgba::BLACK, 0.0), 0xc8c8c8);
        assert_eq!(shade(0xc8c8c8, Rgba::BLACK, 7.0), 0, "never more than all of it");
        // every shape and image goes the same way
        let mut f = Frame::new(4, 2);
        f.clear(0xc86432);
        Pen::new(&mut f, 0, 0, Blend::Multiply).rect(1, 0, 2, 2, c("#80808080"));
        assert_eq!(f.px[..4], [0xc86432, 0x964b26, 0x964b26, 0xc86432]);
        Pen::new(&mut f, 0, 0, Blend::Multiply).clear(c("#ff0000"));
        assert_eq!(f.px[..2], [0xc80000, 0x960000]);
        // a glow stays light under it, as under "normal"
        let (mut a, mut b) = (Frame::new(9, 9), Frame::new(9, 9));
        Pen::new(&mut a, 0, 0, Blend::Multiply).glow(4, 4, 3.0, c("#ff8040"), 0.45);
        b.pen().glow(4, 4, 3.0, c("#ff8040"), 0.45);
        assert_eq!(a.px, b.px);
        // into an image: over a solid pixel the same rule; into an empty one the shade itself, so a canvas of shade
        // can be made and then drawn with "multiply"
        let mut img = Image { w: 2, h: 1, rgba: vec![200, 100, 50, 255, 0, 0, 0, 0] };
        Pen::new(&mut img, 0, 0, Blend::Multiply).rect(0, 0, 2, 1, c("#808080"));
        assert_eq!(img.rgba, [100, 50, 25, 255, 128, 128, 128, 255]);
        assert_eq!((Blend::named("multiply"), Blend::Multiply.name(), Blend::named("screen")), (Some(Blend::Multiply), "multiply", None));
    }

    #[test]
    fn text_is_pixel_cores_in_both_fonts() {
        let mut f = Frame::new(40, 9);
        let st = TextStyle { shadow: Some(c("#ff0000")), ..Default::default() };
        assert_eq!(f.pen().text(1, 1, "Hi!", Rgba::WHITE, &st), 17);
        assert_eq!(
            rows(&f, &[(0xffffff, '#'), (0xff0000, 's')])[..9],
            [
                "........................................",
                ".#...#..###....#........................",
                ".#s..#s..#ss...#s.......................",
                ".#s..#s..#s....#s.......................",
                ".#####s..#s....#s.......................",
                ".#sss#s..#s....#s.......................",
                ".#s..#s..#s.....s.......................",
                ".#s..#s.###....#........................",
                "..s...s..sss....s......................."
            ]
        );
        // the tiny font, right-aligned: x is the right edge
        let mut f = Frame::new(20, 6);
        let tiny = TextStyle { font: Font::Tiny, align: Align::Right, ..Default::default() };
        assert_eq!(f.pen().text(19, 0, "A1x", Rgba::WHITE, &tiny), 11);
        assert_eq!(lit(&f), [".........#...#......", "........#.#.##..#.#.", "........###..#...#..", "........#.#..#..#.#.", "........#.#.###.....", "...................."]);
        // centred: x is the middle (pixel-core's x - floor(width / 2)); each line on its own
        let mid = TextStyle { align: Align::Center, ..Default::default() };
        let mut f = Frame::new(24, 18);
        f.pen().text(12, 0, "I\nIII", Rgba::WHITE, &mid);
        let lines = lit(&f);
        assert_eq!(lines[0], "...........###.........."); // "I" is 5 wide: from 12 - 2
        assert_eq!(lines[9], ".....###...###...###...."); // "III" is 17 wide: from 12 - 8, one line (9 px) down
        assert_eq!(measure("I\nIII", Font::Big, 1), (17, 16));
        assert_eq!(measure("SCORE", Font::Big, 2), (58, 14));
        assert_eq!(measure("SCORE", Font::Tiny, 1), (19, 5));
        assert_eq!(text_box(12, 0, "III", &mid), (4, 0, 17, 7));
    }

    #[test]
    fn the_sampler_scales_stretches_mirrors_and_outlines() {
        // pixel-core's sprite(["ab.", ".a."], ..., 2, 2, {flipX, outline}) on 8 × 6
        let rows_ = ["ab.".to_string(), ".a.".to_string()];
        let img = ascii(&rows_, |ch| if ch == 'a' { c("#ff0000") } else { c("#00ff00") });
        let key = [(0xff0000, 'r'), (0x00ff00, 'g'), (0x0000ff, 'o')];
        let mut f = Frame::new(8, 6);
        f.pen().image(&Src::whole(&img, (0.5, 0.5)), 2, 2, &Look { flip: true, outline: Some(c("#0000ff")), ..Look::default() });
        assert_eq!(rows(&f, &key), ["........", "...oo...", "..ogro..", "..oro...", "...o....", "........"]);
        // upside down
        let mut f = Frame::new(5, 4);
        f.pen().image(&Src::whole(&img, (0.5, 0.5)), 1, 1, &Look { flipy: true, ..Look::default() });
        assert_eq!(rows(&f, &key), [".....", "..r..", ".rg..", "....."]);
        // scale 2, then sx 1.5 on top: 3 × 2 pixels each; the outline stays 1 px of the screen
        let dot = ascii(&["a".to_string()], |_| c("#ff0000"));
        let mut f = Frame::new(7, 6);
        f.pen().image(&Src::whole(&dot, (0.5, 0.5)), 2, 2, &Look { scale: 2.0, sx: 1.5, outline: Some(c("#0000ff")), ..Look::default() });
        assert_eq!(rows(&f, &key), [".......", "..ooo..", ".orrro.", ".orrro.", "..ooo..", "......."]);
        // squashed: sy 0.5 of 2 rows is one
        let bar = ascii(&["a".to_string(), "a".to_string()], |_| c("#ff0000"));
        let mut f = Frame::new(3, 3);
        f.pen().image(&Src::whole(&bar, (0.5, 0.5)), 1, 1, &Look { sy: 0.5, ..Look::default() });
        assert_eq!(rows(&f, &key), ["...", ".r.", "..."]);
        // half see-through: pixel-core's blendPx
        let mut f = Frame::new(1, 1);
        f.px[0] = 0x0ac81e;
        let pink = ascii(&["a".to_string()], |_| c("#fa1464"));
        f.pen().image(&Src::whole(&pink, (0.5, 0.5)), 0, 0, &Look { alpha: 0.37, ..Look::default() });
        assert_eq!(f.px[0], 99 << 16 | 133 << 8 | 56);
        // tint: every pixel that shows in one colour
        let mut f = Frame::new(3, 2);
        f.pen().image(&Src::whole(&img, (0.5, 0.5)), 0, 0, &Look { tint: Some(0x0000ff), ..Look::default() });
        assert_eq!(rows(&f, &key), ["oo.", ".o."]);
        // a quarter turn of a bar 5 wide about its middle pixel stands 5 high on that pixel's column
        let bar5 = ascii(&["aaaaa".to_string()], |_| c("#ff0000"));
        let mut f = Frame::new(9, 9);
        f.pen().image(&Src::whole(&bar5, (2.5, 0.5)), 4, 4, &Look { spin: 90.0, ..Look::default() });
        assert_eq!(rows(&f, &key), [".........", ".........", "....r....", "....r....", "....r....", "....r....", "....r....", ".........", "........."]);
    }
}

// (a test asks for the slow way as well, pixel by pixel, to hold the two against each other)
#[cfg(not(test))]
#[inline(always)]
fn tests_slow() -> bool {
    false
}
#[cfg(test)]
thread_local! { static SLOW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
#[cfg(test)]
fn tests_slow() -> bool {
    SLOW.with(|s| s.get())
}

#[cfg(test)]
mod straight {
    use super::*;

    #[test]
    fn rows_are_laid_as_pixels_are() {
        let mut seed = 7u64;
        let mut rnd = move |n: u64| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; seed % n };
        let mut drawn = 0u64;
        for turn in 0..80000 {
            let (w, h) = (1 + rnd(24) as u32, 1 + rnd(20) as u32);
            let solid = rnd(2) == 0;
            let rgba: Vec<u8> = (0..w * h).flat_map(|_| [rnd(256) as u8, rnd(256) as u8, rnd(256) as u8, if solid { [0, 255][rnd(2) as usize] } else { [0, 255, rnd(256) as u8][rnd(3) as usize] }]).collect();
            let img = Image { w, h, rgba };
            let look = Look { alpha: [1.0, 0.5, 0.1, 0.35, rnd(1000) as f64 / 999.0][rnd(5) as usize], flip: rnd(2) == 0, flipy: rnd(3) == 0, tint: (rnd(5) == 0).then(|| rnd(1 << 24) as u32), sx: [1.0, 1.0, -1.0, 0.37, 1.7][rnd(5) as usize], sy: [1.0, 1.0, 2.0, 0.61][rnd(4) as usize], ..Look::default() };
            let blend = [Blend::Normal, Blend::Add, Blend::Multiply][rnd(3) as usize];
            let pivot = (rnd(60) as f64 / 2.0 - 6.0, rnd(60) as f64 / 2.0 - 6.0);
            let (x, y, ox, oy) = (rnd(50) as i32 - 10, rnd(40) as i32 - 10, rnd(9) as i32 - 4, rnd(9) as i32 - 4);
            let (mut a, mut c) = (Frame::new(32, 24), Image { w: 32, h: 24, rgba: vec![0; 32 * 24 * 4] });
            for p in a.px.iter_mut() { *p = rnd(1 << 24) as u32; }
            for p in c.rgba.iter_mut() { *p = [0, 255, rnd(256) as u8][rnd(3) as usize]; }
            let (mut b, mut d) = (Frame { w: 32, h: 24, px: a.px.clone() }, Image { w: 32, h: 24, rgba: c.rgba.clone() });
            let before = a.px.clone();
            for slow in [false, true] {
                SLOW.with(|s| s.set(slow));
                // (now and then a part of a sheet instead of the whole picture)
                let src = if turn % 3 == 0 { Src { img: &img, x0: w / 3, y0: h / 4, w: w - w / 3, h: h - h / 4 - (h > 4) as u32, pivot } } else { Src::whole(&img, pivot) };
                if slow { Pen::new(&mut b, ox, oy, blend).image(&src, x, y, &look); Pen::new(&mut d, ox, oy, blend).image(&src, x, y, &look) }
                else { Pen::new(&mut a, ox, oy, blend).image(&src, x, y, &look); Pen::new(&mut c, ox, oy, blend).image(&src, x, y, &look) }
            }
            drawn += a.px.iter().zip(&before).filter(|(a, b)| a != b).count() as u64;
            assert!(a.px == b.px, "frame differs: turn {turn}, {blend:?}, alpha {}", look.alpha);
            assert!(c.rgba == d.rgba, "image differs: turn {turn}, {blend:?}, alpha {}", look.alpha);
        }
        assert!(drawn > 500_000, "{drawn}");
    }
}
