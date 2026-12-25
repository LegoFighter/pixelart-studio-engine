//! The pixel sky of pixelart.studio, and with it every colour of the app: six moods, one for each part of the day, as
//! the site has them. The colours and the drawing are the site's (the test holds the two to the same pixels), so app and
//! site stand under one sky. It is drawn here once per mood and size and laid on side by side; nothing of it is a picture in the package.

use egui::{Color32, Painter, Rect, TextureHandle, TextureOptions, pos2, vec2};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

/// How many pixels a sky has before it repeats: its hills meet themselves there.
pub const WIDE: usize = 480;

/// One part of the day: what its sky is drawn with, and the colours that go with it, as 0xRRGGBB.
pub struct Mood {
    pub name: &'static str,
    sky: [u32; 4],
    glow: &'static [u32],
    hills: [u32; 3],
    /// the sky a page of few words ends in
    dawn: [u32; 3],
    /// words on the sky, and quieter ones
    pub ink: u32,
    pub ink_2: u32,
    /// the ground: the field the games play on, quieter words on it, a hollow in it, a step up from it
    pub dark: u32,
    pub dark_ink_2: u32,
    pub well: u32,
    pub rise: u32,
    /// what one presses, and the same while it is held down
    pub press: u32,
    pub press_down: u32,
    pub mark: u32,
}

/// Words on the ground, in every mood.
pub const DARK_INK: u32 = 0xf4f6fb;

pub static MOODS: [Mood; 6] = [
    Mood { name: "polarlicht", sky: [0x8b9dff, 0x6fb8ff, 0x55dcec, 0x5ff0bd], glow: &[0xc6ff9a], hills: [0x2fa9a8, 0x28669c, 0x223a78], dawn: [0x5fe8c8, 0x62cbff, 0xa3a4ff], ink: 0x0c1238, ink_2: 0x2a3368, dark: 0x0c1238, dark_ink_2: 0xa0a4b5, well: 0x080d27, rise: 0x2e3354, press: 0x6ff2c4, press_down: 0x5bc6a1, mark: 0x8b9dff },
    Mood { name: "zuckerwatte", sky: [0x8fd0ff, 0xb3bcff, 0xdcaeff, 0xffaee6], glow: &[0xffd3c4], hills: [0xc47be6, 0x8156c9, 0x4c3596], dawn: [0xffb4dc, 0xd9b0ff, 0x9ccbff], ink: 0x1c1346, ink_2: 0x54407c, dark: 0x1c1346, dark_ink_2: 0xa6a4ba, well: 0x140d31, rise: 0x3c3460, press: 0xffb0e6, press_down: 0xd190bd, mark: 0x8fd0ff },
    Mood { name: "lagune", sky: [0x4fd8ff, 0x4deadf, 0x74f3ac, 0xc5f77c], glow: &[0xfbf58c], hills: [0x22b39c, 0x147a86, 0x0d4a66], dawn: [0x7cf0b0, 0x4ee6dc, 0x6cc9ff], ink: 0x05213a, ink_2: 0x1a5673, dark: 0x05213a, dark_ink_2: 0xa0abb7, well: 0x041729, rise: 0x284056, press: 0x7df5b0, press_down: 0x66c990, mark: 0x4fd8ff },
    Mood { name: "vulkan", sky: [0xffd84f, 0xffb648, 0xff9553, 0xff7f78], glow: &[0xffc4a0], hills: [0xcc3f74, 0x852a6d, 0x4b1a58], dawn: [0xff8a7a, 0xffa552, 0xffd257], ink: 0x210a30, ink_2: 0x582742, dark: 0x210a30, dark_ink_2: 0xa8a1b2, well: 0x170722, rise: 0x402c4d, press: 0xffb84a, press_down: 0xd1973d, mark: 0xff7f78 },
    Mood { name: "abendrot", sky: [0xff8ed2, 0xff97b4, 0xffa78c, 0xffc46a], glow: &[0xffe27a], hills: [0xd8569f, 0x8f3a94, 0x51236f], dawn: [0xff9a9a, 0xff93c4, 0xe79bff], ink: 0x1e0f3c, ink_2: 0x5d3366, dark: 0x1e0f3c, dark_ink_2: 0xa7a3b6, well: 0x150a2a, rise: 0x3e3157, press: 0xff9ecb, press_down: 0xd182a6, mark: 0xffc46a },
    Mood { name: "neonnacht", sky: [0x120a3a, 0x24115f, 0x421989, 0x6a26ae], glow: &[0xc93bc4, 0xff7aa8], hills: [0x4a1c8c, 0x2b1263, 0x1a0c45], dawn: [0x4b1d92, 0x6b27b0, 0x3a2fb8], ink: DARK_INK, ink_2: 0xcebbe5, dark: 0x0f0830, dark_ink_2: 0xa2a0b2, well: 0x0a0622, rise: 0x312b4d, press: 0xff7ad0, press_down: 0xd164ab, mark: 0x9fd8ff },
];

pub fn colour(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

impl Mood {
    /// Whether its sky is a dark one, on which words are light.
    pub fn night(&self) -> bool {
        self.ink == DARK_INK
    }

    /// The block behind the word one stands at, on the sky, and the word in it.
    pub fn block(&self) -> (Color32, Color32) {
        if self.night() { (colour(self.press), colour(self.dark)) } else { (colour(self.ink), colour(self.sky[0])) }
    }

    /// One flat colour of its sky, from the top (0) to the hills (1).
    pub fn at(&self, t: f32) -> Color32 {
        colour(self.sky[((t * 4.0) as usize).min(3)])
    }
}

// --- which one it is

static NOW: AtomicU8 = AtomicU8::new(0);

/// The mood the app is in.
pub fn now() -> &'static Mood {
    &MOODS[NOW.load(Relaxed) as usize % MOODS.len()]
}

/// The place of a mood among the six: by the hour, as on the site.
fn by_hour(hour: u32) -> u8 {
    match hour {
        1..5 => 0,
        5..9 => 1,
        9..13 => 2,
        13..17 => 3,
        17..21 => 4,
        _ => 5,
    }
}

/// Takes the mood of the hour (PXS_MOOD names another one, for pictures). True: it is another than before.
pub fn look_at_the_clock() -> bool {
    let named = std::env::var("PXS_MOOD").ok().and_then(|n| MOODS.iter().position(|m| m.name == n)).map(|i| i as u8);
    let new = named.unwrap_or_else(|| by_hour(hour()));
    NOW.swap(new, Relaxed) != new
}

/// Always the same mood for the same thing: a card, or a game that has no picture yet (the site's `skyOf`).
pub fn of(what: &str) -> usize {
    const ORDER: [usize; 6] = [1, 2, 3, 4, 5, 0];
    let h = what.bytes().fold(0x811c9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x01000193));
    ORDER[h as usize % 6]
}

/// The hour on this machine's clock. (Rust's own library knows no time zones; the system's one function for it is
/// asked directly.)
#[cfg(unix)]
fn hour() -> u32 {
    // (what is read of C's `struct tm` stands at its beginning, the same on every Unix; the rest of it is room)
    #[repr(C)]
    struct Tm {
        sec: i32,
        min: i32,
        hour: i32,
        rest: [u64; 16],
    }
    unsafe extern "C" {
        fn localtime_r(time: *const i64, out: *mut Tm) -> *mut Tm;
    }
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let mut tm = Tm { sec: 0, min: 0, hour: 12, rest: [0; 16] };
    // SAFETY: both pointers are to values that live here, and `Tm` is larger than any system's.
    unsafe { localtime_r(&secs, &mut tm) };
    tm.hour.clamp(0, 23) as u32
}

#[cfg(windows)]
fn hour() -> u32 {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(out: *mut [u16; 8]);
    }
    let mut t = [0u16; 8];
    // SAFETY: a SYSTEMTIME is eight u16, and lives here.
    unsafe { GetLocalTime(&mut t) };
    (t[4] as u32).min(23)
}

// --- the drawing

/// The ordered dither's threshold at a pixel, 0 to 63.
fn bayer(x: usize, y: usize) -> u32 {
    let mut v = 0;
    for bit in 0..3 {
        let (a, b) = ((x >> bit & 1) as u32, (y >> bit & 1) as u32);
        v |= (2 * (a ^ b) | b) << (2 * (2 - bit));
    }
    v
}

/// Whether a pixel is already of what comes, `t` from 0 to 1 of the way: for a change that goes pixel by pixel.
pub fn come(x: usize, y: usize, t: f32) -> bool {
    t > (bayer(x % 8, y % 8) as f32 + 0.5) / 64.0
}

/// The colours from the top of `rows` rows down, each dithered into the next; `flat`: how much of each stands pure.
fn fade(out: &mut [u32], rows: std::ops::Range<usize>, cols: &[u32], flat: f64) {
    let high = rows.len() as f64;
    let n = cols.len();
    for (y, at_y) in rows.enumerate() {
        let at = (y as f64 + 0.5) / high * (n - 1) as f64;
        let k = (at as usize).min(n - 2);
        let f = ((at - k as f64 - flat / 2.0) / (1.0 - flat)).clamp(0.0, 1.0);
        for x in 0..WIDE {
            let over = f > (bayer(x % 8, y % 8) as f64 + 0.5) / 64.0;
            out[at_y * WIDE + x] = cols[k + over as usize];
        }
    }
}

/// The height of a hill's edge at x: it comes back to itself after `WIDE`.
fn ridge(x: usize, seed: f64, rough: f64) -> f64 {
    let a = std::f64::consts::TAU * x as f64 / WIDE as f64;
    let v: f64 = [2.0, 3.0, 5.0, 7.0].iter().map(|n: &f64| (a * n + seed * n * 1.7).sin() / n.powf(0.8)).sum();
    v * rough + (a * 23.0 + seed).sin() * 0.6
}

/// A sky `high` pixels tall whose lowest `low` rows are hills, as 0xRRGGBB; its last row is the ground.
pub fn scene(m: &Mood, high: usize, low: usize) -> Vec<u32> {
    let mut out = vec![m.dark; WIDE * high];
    let top = high - low;
    if top > 0 {
        fade(&mut out, 0..top, &m.sky, 0.35);
    }
    let behind: Vec<u32> = std::iter::once(m.sky[3]).chain(m.glow.iter().copied()).collect();
    fade(&mut out, top..high, &behind, 0.1);
    let of = low as f64 / 44.0;
    for (k, c) in m.hills.iter().chain([&m.dark]).enumerate() {
        let (base, rough) = (top as f64 + [16.0, 25.0, 34.0, 40.0][k] * of, (5.5 - 1.1 * k as f64) * of);
        for x in 0..WIDE {
            let edge = (base + ridge(x, 2.3 * k as f64 + 1.0, rough)).round_ties_even().max(0.0) as usize;
            for y in edge.min(high - 1)..high {
                out[y * WIDE + x] = *c;
            }
        }
    }
    out
}

/// How many rows of the sky a page ends in are its edge: the ground becoming the hills' colours.
const EDGE: usize = 24;

/// The sky a page ends in, opening downward from the ground.
fn dawn(m: &Mood, high: usize) -> Vec<u32> {
    let mut out = vec![m.dark; WIDE * high];
    fade(&mut out, 0..EDGE, &[m.dark, m.hills[2], m.hills[0], m.dawn[0]], 0.0);
    fade(&mut out, EDGE..high, &m.dawn, 0.35);
    out
}

/// Paints it into `rect`, `px` points for one of its pixels.
pub fn paint_foot(p: &Painter, rect: Rect, m: &'static Mood, px: f32) {
    let px = whole(p, px);
    laid(p, rect, m, px, ((rect.height() / px).ceil() as usize).max(EDGE + 8), None, 0);
}

/// A size in whole pixels of the screen.
fn whole(p: &Painter, px: f32) -> f32 {
    let ppp = p.ctx().pixels_per_point();
    (px * ppp).round().max(1.0) / ppp
}

/// The skies that are on the graphics card, by mood, height and hills.
type Skies = HashMap<(&'static str, usize, Option<usize>), TextureHandle>;

/// Paints a sky into `rect`: `px` points for one of its pixels (whole pixels of the screen are made of it), the lowest
/// `hills` rows its hills, `shift` pixels moved along so that two beside each other are not the same.
pub fn paint(p: &Painter, rect: Rect, m: &'static Mood, px: f32, hills: usize, shift: usize) {
    let px = whole(p, px);
    // (in steps of eight rows, so that a window being drawn larger does not draw a new sky for each point; what is too
    // much of it lies above the edge)
    laid(p, rect, m, px, ((rect.height() / px / 8.0).ceil() as usize * 8).max(hills + 8), Some(hills), shift);
}

/// Lays a sky of so many rows side by side over `rect`, its last row at the lower edge: one with hills, or without
/// them the one a page ends in (its first row at the upper edge).
fn laid(p: &Painter, rect: Rect, m: &'static Mood, px: f32, rows: usize, hills: Option<usize>, shift: usize) {
    let ctx = p.ctx().clone();
    let id = egui::Id::unique("skies");
    let key = (m.name, rows, hills);
    let skies: Skies = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
    let tex = match skies.get(&key) {
        Some(t) => t.clone(),
        None => {
            let img = egui::ColorImage::new([WIDE, rows], hills.map_or_else(|| dawn(m, rows), |h| scene(m, rows, h)).into_iter().map(colour).collect());
            let t = ctx.load_texture(format!("sky {} {rows} {hills:?}", m.name), img, TextureOptions::NEAREST);
            // (a wall of games needs a dozen; more than that are of a window that was another size)
            let mut skies = if skies.len() > 32 { Skies::default() } else { skies };
            skies.insert(key, t.clone());
            ctx.data_mut(|d| d.insert_temp(id, skies));
            t
        }
    };
    let p = p.with_clip_rect(p.clip_rect().intersect(rect));
    let size = vec2(WIDE as f32, rows as f32) * px;
    let mut at = pos2(rect.min.x - (shift % WIDE) as f32 * px, if hills.is_some() { rect.max.y - size.y } else { rect.min.y });
    while at.x < rect.max.x {
        p.image(tex.id(), Rect::from_min_size(at, size), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        at.x += size.x;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The site's low sky (64 rows, 18 of hills) of every mood, pixel for pixel: its own pictures gave these
    // hashes. PXS_SKY_DIR=<a folder of them> compares with the pictures themselves.
    #[test]
    fn the_sky_is_the_sites() {
        let mut hashes = vec![];
        for m in &MOODS {
            let px = scene(m, 64, 18);
            if let Ok(dir) = std::env::var("PXS_SKY_DIR") {
                let png = std::fs::read(format!("{dir}/{}-low.png", m.name)).unwrap();
                let there = crate::clip::Still::of(&png).unwrap();
                assert_eq!((there.w, there.h), (WIDE, 64));
                let other = px.iter().zip(&there.px).filter(|(a, b)| a != b).count();
                assert_eq!(other, 0, "{}", m.name);
            }
            let foot = dawn(m, 64);
            if let Ok(dir) = std::env::var("PXS_SKY_DIR") {
                let there = crate::clip::Still::of(&std::fs::read(format!("{dir}/{}-dawn-low.png", m.name)).unwrap()).unwrap();
                assert!((there.w, there.h) == (WIDE, 64) && there.px == foot, "{}: the foot", m.name);
            }
            let px = [px, foot].concat();
            let bytes: Vec<u8> = px.iter().flat_map(|c| c.to_le_bytes()).collect();
            hashes.push(pxs_api::store::sha256_hex(&bytes)[..16].to_string());
        }
        assert_eq!(hashes, HASHES);
    }

    const HASHES: [&str; 6] = ["41902880ab026293", "9e70ba2850b2cbe1", "bb48a09c84ecef57", "9671933be1dd617f", "3d747b2a47ed6fe0", "155986f0558d2b8c"];

    // Every word of the app can be read, whatever the hour: on the ground, in a hollow, on a step up, on the sky and
    // on what one presses.
    #[test]
    fn every_word_can_be_read() {
        let light = |c: u32| {
            let part = |v: u32| {
                let f = (v & 255) as f64 / 255.0;
                if f <= 0.04045 { f / 12.92 } else { ((f + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * part(c >> 16) + 0.7152 * part(c >> 8) + 0.0722 * part(c)
        };
        let apart = |a: u32, b: u32| (light(a).max(light(b)) + 0.05) / (light(a).min(light(b)) + 0.05);
        for m in &MOODS {
            let mut pairs = vec![(m.dark, m.press), (m.sky[0], if m.night() { m.press } else { m.ink })];
            for ground in [m.dark, m.well, m.rise] {
                pairs.extend([(DARK_INK, ground), (m.press, ground), (m.mark, ground)]);
            }
            pairs.extend([(m.dark_ink_2, m.dark), (m.dark_ink_2, m.well)]);
            pairs.extend(m.sky.iter().map(|s| (m.ink, *s)));
            for (a, b) in pairs {
                assert!(apart(a, b) >= 4.5, "{}: {a:06x} on {b:06x} is {:.2}", m.name, apart(a, b));
            }
        }
    }

    #[test]
    fn the_hour_has_its_mood() {
        assert!(hour() < 24);
        let names: Vec<&str> = [0, 1, 6, 9, 13, 18, 21, 23].iter().map(|h| MOODS[by_hour(*h) as usize].name).collect();
        assert_eq!(names, ["neonnacht", "polarlicht", "zuckerwatte", "lagune", "vulkan", "abendrot", "neonnacht", "neonnacht"]);
        // (the site's own answers for the same words)
        assert_eq!(MOODS[of("lighthouse")].name, SKY_OF_LIGHTHOUSE);
    }

    const SKY_OF_LIGHTHOUSE: &str = "lagune";
}
