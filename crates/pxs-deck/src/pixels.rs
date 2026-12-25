//! What the slides are painted with: a picture in whole pixels (`Paper`), a few of the game's own colours (`Pal`), and
//! the order of a dither, which breaks every change of light up into dots.
//!
//! A slide is 320 × 180 pixels, and a window that is no whole multiple of that shows some more round it (`Paper::ox`,
//! `oy`): a picture fills everything there is, and what matters stays inside.

/// The slide every picture is composed for.
pub const W: i32 = 320;
pub const H: i32 = 180;

pub type Rgb = [u8; 3];

// ---- colours

/// A colour the way the eye orders it (OKLab): how light it is, and two axes of hue.
pub fn lab(c: Rgb) -> [f32; 3] {
    let f = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    let (r, g, b) = (f(c[0]), f(c[1]), f(c[2]));
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s]
}

/// How far apart two of them are to the eye, squared.
pub fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

/// How light a colour is, 0 to 255, at the price of three multiplications.
pub fn luma(c: Rgb) -> i32 {
    (c[0] as i32 * 77 + c[1] as i32 * 151 + c[2] as i32 * 28) >> 8
}

pub fn mixed(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8)
}

/// A colour written `#rrggbb`; black where it is none.
pub fn hex_of(s: &str) -> Rgb {
    let n = s.strip_prefix('#').and_then(|s| u32::from_str_radix(s, 16).ok()).unwrap_or(0);
    [(n >> 16) as u8, (n >> 8) as u8, n as u8]
}

/// The darkest a sky gets whose game has no night of its own.
const NIGHT: Rgb = [14, 15, 28];
/// What a game without colours is shown in: a clear evening, ours.
const EVENING: [Rgb; 6] = [[0x14, 0x17, 0x26], [0x23, 0x2b, 0x47], [0x3a, 0x4a, 0x6e], [0x64, 0x83, 0xa3], [0xf6, 0xc6, 0x5b], [0xfa, 0xf0, 0xd7]];

/// What of a game's colours the slides need beside its picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Pal {
    /// what the pictures are darkened towards: the darkest colour, and dark in any game
    pub dark: Rgb,
    pub bright: Rgb,
    /// the one nearest to a lamp's light
    pub glow: Rgb,
    /// from the top down: the cool and the quiet colours, or steps from a night to the one there is
    pub sky: [Rgb; 4],
}

impl Pal {
    pub fn new(colours: &[Rgb]) -> Pal {
        let own = if colours.is_empty() { &EVENING[..] } else { colours };
        let mut all: Vec<(Rgb, [f32; 3])> = own.iter().map(|c| (*c, lab(*c))).collect();
        all.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
        all.dedup();
        let (low, bright) = (all[0].0, all[all.len() - 1].0);
        let lamp = lab([255, 200, 100]);
        let glow = all.iter().filter(|c| c.1[0] > 0.55).min_by(|a, b| apart(a.1, lamp).total_cmp(&apart(b.1, lamp))).map_or(bright, |c| c.0);
        let mut sky: Vec<Rgb> = all.iter().filter(|(_, [l, a, b])| *l < 0.7 && (*b < -0.012 && *a < 0.05 || a.hypot(*b) < 0.05)).map(|c| c.0).collect();
        if sky.len() < 3 {
            let to = sky.last().copied().unwrap_or(low);
            let to = if lab(to)[0] > 0.6 { mixed(to, NIGHT, 0.5) } else { to };
            sky = [0.85, 0.6, 0.3, 0.0].map(|k| mixed(to, NIGHT, k)).to_vec();
        }
        let sky = std::array::from_fn(|i| sky[(sky.len() - 1) * i / 3]);
        let dark = if crate::player::bright(low) > 0.02 { low.map(|c| (c as f32 * 0.2) as u8) } else { low };
        Pal { dark, bright, glow, sky }
    }
}

// ---- numbers

/// The ordered dither of the runtime (its Bayer matrix), 0 to 1.
pub fn bayer(x: i32, y: i32) -> f32 {
    const B: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
    (B[((y & 3) * 4 + (x & 3)) as usize] as f32 + 0.5) / 16.0
}

/// A number from 0 to 1 that belongs to a place.
fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x.wrapping_mul(374_761_393)).wrapping_add(y.wrapping_mul(668_265_263)) as u32;
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

/// Soft noise between the places of a grid.
pub fn noise(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let s = |v: f32| v * v * (3.0 - 2.0 * v);
    let (fx, fy) = (s(x - ix), s(y - iy));
    let h = |a: i32, b: i32| hash(ix as i32 + a, iy as i32 + b);
    let top = h(0, 0) + (h(1, 0) - h(0, 0)) * fx;
    let low = h(0, 1) + (h(1, 1) - h(0, 1)) * fx;
    top + (low - top) * fy
}

/// 0 to 1 while `t` goes from `a` to `b`, soft at both ends.
pub fn ease(t: f32, a: f32, b: f32) -> f32 {
    pxs_pxge::show::ease(((t - a) / (b - a)).clamp(0.0, 1.0))
}

// ---- the paper

/// A picture as RGBA, with the slide in its middle.
#[derive(Clone, Default)]
pub struct Paper {
    pub w: i32,
    pub h: i32,
    /// what is shown left of the slide, and above it
    pub ox: i32,
    pub oy: i32,
    pub px: Vec<u8>,
}

impl Paper {
    pub fn new(w: i32, h: i32) -> Paper {
        Paper { w, h, ox: (w - W).div_euclid(2), oy: (h - H).div_euclid(2), px: vec![255; (w * h * 4) as usize] }
    }

    /// Every pixel of a box, given its place on the slide and its colour.
    pub fn each(&mut self, x: i32, y: i32, w: i32, h: i32, mut f: impl FnMut(i32, i32, Rgb) -> Rgb) {
        for py in (y + self.oy).max(0)..(y + h + self.oy).min(self.h) {
            for px in (x + self.ox).max(0)..(x + w + self.ox).min(self.w) {
                let i = ((py * self.w + px) * 4) as usize;
                let c = f(px - self.ox, py - self.oy, [self.px[i], self.px[i + 1], self.px[i + 2]]);
                self.px[i..i + 3].copy_from_slice(&c);
            }
        }
    }

    pub fn all(&mut self, f: impl FnMut(i32, i32, Rgb) -> Rgb) {
        self.each(-self.ox, -self.oy, self.w, self.h, f);
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb) {
        self.each(x, y, w, h, |_, _, _| c);
    }

    /// Every pixel some of the way to a colour, 0 to 1 as `f` says of its place: in eight steps, broken up by the dither.
    pub fn toward(&mut self, to: Rgb, f: impl Fn(i32, i32, Rgb) -> f32) {
        self.all(|x, y, was| {
            let k = (f(x, y, was).clamp(0.0, 1.0) * 8.0 + bayer(x, y)).floor() / 8.0;
            if k > 0.0 { mixed(was, to, k.min(1.0)) } else { was }
        });
    }
}
