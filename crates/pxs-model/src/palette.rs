//! The part of the Go engine's `palette` package the side view uses: ramps of 8 inks per material, built from a base
//! colour in one of three ramp modes, looked up by name (here: by the FNV-1a hash of the lowercased name).

use crate::builtin::{BUILTINS, COLOUR_WORDS, DEFAULT_NAMES, MASTER};
use crate::gomath;
use std::collections::HashMap;

pub type Ink = u16;
pub type Rgb = [u8; 3];

/// The tone inks of one material.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ramp {
    pub id: usize,
    pub l: Ink,
    pub m: Ink,
    pub s: Ink,
    pub d: Ink,
    pub k: Ink,
    pub h: Ink,
}

/// FNV-1a, 64 bit: how a compiled model names a material.
pub fn fnv64(s: &str) -> u64 {
    let mut h: u64 = 14695981039346656037;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(1099511628211);
    }
    h
}

/// A material name as the palette reads it: what `Mat` and `Define` need to know about it.
#[derive(Clone, Debug, PartialEq)]
pub struct Sym {
    pub hash: u64,
    /// the colour of a "#rrggbb" name
    pub hex: Option<Rgb>,
    /// a material defined under this name glows
    pub glow: bool,
    /// its master swatch
    pub master: Option<Rgb>,
    /// the built-in swatch the name means (palette.Nearest)
    pub nearest: Option<Box<Sym>>,
}

impl Sym {
    /// The symbol of a name, computed as the Go compiler does (for names a model does not carry: the project palette,
    /// the renderer's own materials).
    pub fn of(name: &str) -> Sym {
        let raw = name.trim();
        let key = raw.to_lowercase();
        if key.starts_with('#') {
            return Sym { hash: fnv64(&key), hex: Some(parse_hex(raw)), glow: false, master: None, nearest: None };
        }
        let master = master_of(&key);
        let nearest = match nearest(&key) {
            Some(n) if n != key => Some(Box::new(Sym::of(&n))),
            _ => None,
        };
        Sym { hash: fnv64(&key), hex: None, glow: name_glows(&key), master, nearest }
    }
}

fn master_of(key: &str) -> Option<Rgb> {
    MASTER.binary_search_by(|(n, _)| n.cmp(&key)).ok().map(|i| MASTER[i].1)
}

fn is_builtin(k: &str) -> bool {
    DEFAULT_NAMES.binary_search(&k).is_ok() || master_of(k).is_some()
}

fn colour_word(k: &str) -> Option<&'static str> {
    COLOUR_WORDS.binary_search_by(|(n, _)| n.cmp(&k)).ok().map(|i| COLOUR_WORDS[i].1)
}

/// palette.Nearest: the built-in swatch an unknown name means.
pub fn nearest(name: &str) -> Option<String> {
    let k = name.trim().to_lowercase();
    if k.is_empty() || k.starts_with('#') {
        return None;
    }
    if is_builtin(&k) {
        return Some(k);
    }
    if let Some(to) = colour_word(&k) {
        return Some(to.to_string());
    }
    let words: Vec<&str> = k.split(['_', '-', ' ']).filter(|w| !w.is_empty()).collect();
    if words.len() < 2 {
        return None;
    }
    for w in words.iter().rev() {
        let w = w.trim_end_matches(|c: char| c.is_ascii_digit());
        if is_builtin(w) {
            return Some(w.to_string());
        }
        if let Some(to) = colour_word(w) {
            return Some(to.to_string());
        }
    }
    None
}

/// palette.Define's rule: a name that says glow, lamp, neon, plasma or flame glows.
pub fn name_glows(name: &str) -> bool {
    if ["glow", "lamp", "neon", "plasma", "flame"].iter().any(|p| name.starts_with(p)) {
        return true;
    }
    name.split(['_', '-']).any(|w| matches!(w, "glow" | "neon" | "plasma" | "flame"))
}

/// palette.parseHex, rounded to bytes: "#rgb", "#rrggbb"; anything else is a neutral grey.
pub fn parse_hex(s: &str) -> Rgb {
    let s = s.trim();
    let s = s.strip_prefix('#').unwrap_or(s);
    let b = s.as_bytes();
    let owned;
    let b: &[u8] = if b.len() == 3 {
        owned = [b[0], b[0], b[1], b[1], b[2], b[2]];
        &owned
    } else {
        b
    };
    // (fmt.Sscanf with %02x three times: up to two hex digits each, at least one)
    let mut out = [0u8; 3];
    let mut i = 0;
    for o in out.iter_mut() {
        let mut v: u32 = 0;
        let mut n = 0;
        while n < 2 && i < b.len() && (b[i] as char).is_ascii_hexdigit() {
            v = v * 16 + (b[i] as char).to_digit(16).unwrap();
            i += 1;
            n += 1;
        }
        if n == 0 {
            return [180, 174, 162];
        }
        *o = v as u8;
    }
    out
}

/// The ramp modes of palette.New.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Cozy,
    Lit,
    Hsv,
}

impl Mode {
    pub fn of(name: &str) -> Mode {
        match name.trim().to_lowercase().as_str() {
            "hsv" => Mode::Hsv,
            "lit" => Mode::Lit,
            _ => Mode::Cozy,
        }
    }
}

#[derive(Default, Clone, Copy)]
struct Override {
    base: [f64; 3],
    l: Option<Rgb>,
    s: Option<Rgb>,
    d: Option<Rgb>,
    k: Option<Rgb>,
    glow: bool,
}

/// A palette value: a colour or another name.
pub enum Value<'a> {
    Hex(Rgb),
    Name(&'a Sym),
}

pub struct Palette {
    mode: Mode,
    ramps: HashMap<u64, Ramp>,
    aliases: HashMap<u64, Sym>,
    by_id: Vec<Ramp>,
    rgb: Vec<Rgb>,
    glow: Vec<bool>,
}

const WARM_LIGHT: [f64; 3] = [251.0, 238.0, 230.0];
const COOL_SHADE: [f64; 3] = [81.0, 46.0, 95.0];
const WARM_DARK: [f64; 3] = [74.0, 66.0, 56.0];

fn f3(c: Rgb) -> [f64; 3] {
    [c[0] as f64, c[1] as f64, c[2] as f64]
}

fn mix3(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn scale3(a: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn to_u8(a: [f64; 3]) -> Rgb {
    let c = |v: f64| -> u8 {
        let v = v.round();
        if v < 0.0 {
            0
        } else if v > 255.0 {
            255
        } else {
            v as u8
        }
    };
    [c(a[0]), c(a[1]), c(a[2])]
}

fn rgb_to_hsv(c: [f64; 3]) -> (f64, f64, f64) {
    let (r, g, b) = (c[0] / 255.0, c[1] / 255.0, c[2] / 255.0);
    let hi = gomath::max(gomath::max(r, g), b);
    let lo = gomath::min(gomath::min(r, g), b);
    let d = hi - lo;
    let v = hi;
    let mut s = 0.0;
    if hi > 1e-6 {
        s = d / hi;
    }
    if d < 1e-6 {
        return (0.0, s, v);
    }
    let h = if hi == r {
        60.0 * gomath::fmod((g - b) / d + 6.0, 6.0)
    } else if hi == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, s, v)
}

fn hsv_to_rgb(h: f64, s: f64, v: f64) -> [f64; 3] {
    let h = gomath::fmod(gomath::fmod(h, 360.0) + 360.0, 360.0) / 60.0;
    let i = h.floor();
    let f = h - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let (r, g, b) = match i as i64 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    [r * 255.0, g * 255.0, b * 255.0]
}

fn hsv_ramp(base: [f64; 3]) -> [[f64; 3]; 4] {
    let (h, sat, val) = rgb_to_hsv(base);
    let turn = |cur: f64, target: f64, step: f64| -> f64 {
        let diff = gomath::fmod(target - cur + 540.0, 360.0) - 180.0;
        if diff.abs() < step {
            return target;
        }
        if diff > 0.0 {
            return gomath::fmod(cur + step + 360.0, 360.0);
        }
        gomath::fmod(cur - step + 360.0, 360.0)
    };
    if sat < 0.08 {
        return [
            hsv_to_rgb(55.0, gomath::min(0.06, sat), gomath::min(0.99, val + 0.14)),
            hsv_to_rgb(240.0, gomath::min(0.14, sat + 0.05), gomath::max(0.12, val * 0.80)),
            hsv_to_rgb(245.0, gomath::min(0.20, sat + 0.09), gomath::max(0.08, val * 0.58)),
            hsv_to_rgb(250.0, gomath::min(0.24, sat + 0.11), gomath::max(0.06, val * 0.36)),
        ];
    }
    let hl = turn(h, 60.0, 14.0);
    let vl = gomath::min(0.98, val + (1.0 - val) * 0.38);
    let mut sl = gomath::max(0.10, sat * 0.80);
    if vl > 0.88 && sl > 0.65 {
        sl = 0.65;
    }
    let l = hsv_to_rgb(hl, sl, vl);
    let s = hsv_to_rgb(turn(h, 250.0, 14.0), gomath::min(0.90, sat * 1.06), gomath::max(0.14, val * 0.76));
    let d = hsv_to_rgb(turn(h, 250.0, 24.0), gomath::min(0.86, sat * 0.96), gomath::max(0.10, val * 0.54));
    let k = hsv_to_rgb(turn(h, 255.0, 30.0), gomath::min(0.75, sat * 0.78), gomath::max(0.08, val * 0.32));
    [l, s, d, k]
}

fn lit_ramp(base: [f64; 3]) -> [[f64; 3]; 4] {
    let (h, sat, val) = rgb_to_hsv(base);
    let dark = |turn: f64, chroma: f64, v: f64| -> [f64; 3] {
        let mut sv = sat;
        if sat < 0.12 {
            sv = sat + 0.12 * chroma;
        } else if sat < 0.6 {
            sv = sat + (0.6 - sat) * chroma;
        }
        let diff = gomath::fmod(255.0 - h + 540.0, 360.0) - 180.0;
        let mut hue = h + gomath::min(diff.abs(), turn).copysign(diff);
        if sat < 0.04 {
            hue = 245.0;
        }
        hsv_to_rgb(gomath::fmod(hue + 360.0, 360.0), sv, val * v)
    };
    let s = dark(4.0, 0.3, 0.86);
    let d = dark(9.0, 0.55, 0.69);
    let k = dark(15.0, 0.5, 0.48);
    let l = hsv_to_rgb(h, sat * (0.6 + 0.4 * gomath::min(1.0, sat * 1.3)), gomath::min(0.97, val + 0.08));
    [l, s, d, k]
}

fn edge_light(l: [f64; 3]) -> [f64; 3] {
    let (h, sat, val) = rgb_to_hsv(l);
    hsv_to_rgb(h, sat * (0.5 + 0.25 * sat), gomath::min(0.99, val + 0.09))
}

impl Palette {
    pub fn new(mode: Mode) -> Palette {
        let mut p = Palette {
            mode,
            ramps: HashMap::new(),
            aliases: HashMap::new(),
            by_id: vec![Ramp::default()],
            rgb: vec![[0; 3]; 8],
            glow: vec![false],
        };
        for (name, base, l, s, d, k, glow) in BUILTINS {
            let ov = Override { base: f3(*base), l: *l, s: *s, d: *d, k: *k, glow: *glow };
            p.define_override(fnv64(name), ov);
        }
        p
    }

    fn define_override(&mut self, name: u64, ov: Override) -> Ramp {
        let base = ov.base;
        let [mut l, mut s, mut d, mut k] = match self.mode {
            Mode::Lit => lit_ramp(base),
            Mode::Hsv => hsv_ramp(base),
            Mode::Cozy => [
                mix3(base, WARM_LIGHT, 0.34),
                mix3(scale3(base, 0.85), COOL_SHADE, 0.10),
                mix3(scale3(base, 0.68), WARM_DARK, 0.24),
                mix3(scale3(base, 0.50), WARM_DARK, 0.50),
            ],
        };
        if let Some(c) = ov.l {
            l = f3(c);
        }
        if let Some(c) = ov.s {
            s = f3(c);
        }
        if let Some(c) = ov.d {
            d = f3(c);
        }
        if let Some(c) = ov.k {
            k = f3(c);
        }
        let kk = to_u8(k);
        let tones = [to_u8(l), to_u8(base), to_u8(s), to_u8(d), kk, to_u8(edge_light(l)), kk, kk];
        if let Some(existing) = self.ramps.get(&name).copied() {
            let id = existing.id;
            self.rgb[id * 8..id * 8 + 8].copy_from_slice(&tones);
            self.glow[id] = ov.glow;
            return existing;
        }
        if self.rgb.len() + 8 > 1 << 16 {
            let r = self.nearest_ramp(tones[1]);
            self.ramps.insert(name, r);
            return r;
        }
        let id = self.by_id.len();
        self.rgb.extend_from_slice(&tones);
        let b = (id * 8) as Ink;
        let r = Ramp { id, l: b, m: b + 1, s: b + 2, d: b + 3, k: b + 4, h: b + 5 };
        self.ramps.insert(name, r);
        self.by_id.push(r);
        self.glow.push(ov.glow);
        r
    }

    fn nearest_ramp(&self, c: Rgb) -> Ramp {
        let mut best = f64::INFINITY;
        let mut at = self.by_id[0];
        for r in &self.by_id {
            let m = self.rgb[r.m as usize];
            let sq = |a: u8, b: u8| (a as f64 - b as f64) * (a as f64 - b as f64);
            let d = sq(m[0], c[0]) + sq(m[1], c[1]) + sq(m[2], c[2]);
            if d < best {
                best = d;
                at = *r;
            }
        }
        at
    }

    /// palette.Define.
    pub fn define(&mut self, name: &Sym, value: Value) -> Ramp {
        let base = match value {
            Value::Hex(c) => c,
            Value::Name(v) => {
                if let Some(r) = self.ramps.get(&v.hash).copied() {
                    self.aliases.insert(name.hash, v.clone());
                    return r;
                }
                if let Some(c) = v.master {
                    c
                } else if let Some(near) = &v.nearest {
                    let near = (**near).clone();
                    return self.define(name, Value::Name(&near));
                } else {
                    [0xDC, 0xD7, 0xC9]
                }
            }
        };
        self.aliases.remove(&name.hash);
        self.define_override(name.hash, Override { base: f3(base), glow: name.glow, ..Default::default() })
    }

    /// palette.Mat.
    pub fn mat(&mut self, name: &Sym) -> Ramp {
        if let Some(c) = name.hex {
            return self.define(name, Value::Hex(c));
        }
        if let Some(target) = self.aliases.get(&name.hash).cloned() {
            return self.mat_named(&target);
        }
        self.mat_named(name)
    }

    fn mat_named(&mut self, low: &Sym) -> Ramp {
        if let Some(r) = self.ramps.get(&low.hash) {
            return *r;
        }
        if let Some(c) = low.master {
            return self.define(low, Value::Hex(c));
        }
        if let Some(near) = &low.nearest {
            let near = (**near).clone();
            self.aliases.insert(low.hash, near.clone());
            return self.mat(&near);
        }
        self.ramps[&fnv64("stone")]
    }

    /// The daytime colour of an ink (transparent for 0).
    pub fn color(&self, ink: Ink) -> Option<Rgb> {
        let i = ink as usize;
        if i == 0 || i >= self.rgb.len() {
            return None;
        }
        Some(self.rgb[i])
    }

    pub fn is_glow(&self, ink: Ink) -> bool {
        let id = (ink >> 3) as usize;
        id > 0 && id < self.glow.len() && self.glow[id]
    }
}

/// palette.Shift: an ink moved along its four surface tones.
pub fn shift(ink: Ink, delta: i32) -> Ink {
    if ink == 0 || delta == 0 {
        return ink;
    }
    let tone = (ink & 7) as i32;
    if tone >= 4 {
        return ink;
    }
    let nt = (tone + delta).clamp(0, 3);
    (ink & !7) | nt as Ink
}

/// palette.Hash: a deterministic hash of three ints to [0, 1).
pub fn hash(a: i64, b: i64, c: i64) -> f64 {
    let u = |v: i64| v as i32 as u32;
    let mut h = u(a).wrapping_mul(2654435761) ^ u(b).wrapping_mul(2246822507) ^ u(c).wrapping_mul(3266489909);
    h = (h ^ (h >> 15)).wrapping_mul(h | 1);
    h ^= h.wrapping_add((h ^ (h >> 7)).wrapping_mul(h | 61));
    (h ^ (h >> 14)) as f64 / 4294967296.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_reads_words_from_the_end() {
        assert_eq!(nearest("berry_red").as_deref(), Some("red"));
        assert_eq!(nearest("ice_blue").as_deref(), Some("blue"));
        assert_eq!(nearest("dark-green").as_deref(), Some("leaf"));
        assert_eq!(nearest("leather").as_deref(), Some("chestnut"));
        assert_eq!(nearest("dark"), None);
        assert_eq!(parse_hex("#abc"), [0xaa, 0xbb, 0xcc]);
        assert_eq!(parse_hex("zz"), [180, 174, 162]);
    }
}
