//! A small landscape of our own, for a game that has nothing to show yet: a dithered sky, clouds that drift, and hills
//! in layers that pass by, each a little faster than the one behind it. Drawn in code at whole pixels, in the colours
//! and the light of the game where its Art Direction names them, else in the evening of our site.

use pxs_runtime::gfx::{bayer, hash2d, mix, Rgba};

/// What a scene is painted with.
#[derive(Clone, Debug, PartialEq)]
pub struct Paint {
    /// the sky from the top to the horizon
    pub sky: Vec<u32>,
    /// the light at the horizon, round the sun or the moon
    pub glow: u32,
    pub cloud: u32,
    pub under: u32,
    /// the hills from the farthest to the nearest
    pub hills: [u32; 4],
    pub night: bool,
}

/// The evening of our site (its first field's colours).
pub const EVENING: Paint = Paint {
    sky: vec![],
    glow: 0xffe27a,
    cloud: 0xffd9c2,
    under: 0xff8fb0,
    hills: [0xd8569f, 0x8f3a94, 0x51236f, 0x1e0f3c],
    night: false,
};

const EVENING_SKY: [u32; 5] = [0xb06ae0, 0xff8ed2, 0xff97b4, 0xffa78c, 0xffc46a];

fn light(c: u32) -> f64 {
    ((c >> 16 & 255) as f64 * 0.3 + (c >> 8 & 255) as f64 * 0.59 + (c & 255) as f64 * 0.11) / 255.0
}

fn between(a: u32, b: u32, t: f64) -> u32 {
    mix(Rgba::solid(a), Rgba::solid(b), t).rgb
}

impl Paint {
    /// From a game's own colours and its light ("day", "dusk", "night"; anything else is as the colours are). Too few
    /// colours, or all of them much alike: our evening.
    pub fn of(colours: &[u32], light_of_day: &str) -> Paint {
        let night = light_of_day == "night";
        let mut by_light = colours.to_vec();
        by_light.sort_by(|a, b| light(*a).total_cmp(&light(*b)));
        by_light.dedup();
        let evening = Paint { sky: EVENING_SKY.to_vec(), ..EVENING };
        let spread = by_light.first().zip(by_light.last()).map_or(0.0, |(a, b)| light(*b) - light(*a));
        if by_light.len() < 3 || spread < 0.25 {
            return match night {
                true => Paint { sky: vec![0x0f1030, 0x1b1a4a, 0x34286b, 0x5b3a86], glow: 0xf4efff, cloud: 0x5a4a8c, under: 0x3a2f6c, hills: [0x3d2c70, 0x2a1f55, 0x1a143b, 0x0d0a22], night },
                false => evening,
            };
        }
        // (a colour of the game at a place between the darkest and the lightest of some of them; no sky is green while
        // there are others for it, and hills are green where there is enough of it)
        let green = |c: &&u32| (*c >> 8 & 255) > (*c >> 16 & 255) + 12 && (*c >> 8 & 255) > (*c & 255) + 12;
        let some = |own: Vec<u32>, least: usize| if own.len() >= least { own } else { by_light.clone() };
        let above = some(by_light.iter().filter(|c| !green(c)).copied().collect(), 2);
        let below = some(by_light.iter().filter(green).copied().collect(), 3);
        let on = |of: &[u32], t: f64| {
            let x = t * (of.len() - 1) as f64;
            let i = (x as usize).min(of.len() - 2);
            between(of[i], of[i + 1], x - i as f64)
        };
        let at = |t: f64| on(&above, t);
        let (top, horizon) = match light_of_day {
            "night" => (0.06, 0.4),
            "dusk" => (0.35, 0.85),
            // (of two or three colours all are needed)
            _ => (if above.len() < 4 { 0.0 } else { 0.5 }, 0.95),
        };
        let ground = if night { 0.3 } else if below.len() < by_light.len() { 0.9 } else { 0.5 };
        let hill = |t: f64| on(&below, ground * t);
        Paint {
            sky: (0..4).map(|i| at(top + (horizon - top) * i as f64 / 3.0)).collect(),
            glow: at(1.0),
            cloud: at(if night { 0.45 } else { 1.0 }),
            under: at(if night { 0.3 } else { top + (1.0 - top) * 0.4 }),
            hills: [hill(1.0), hill(0.66), hill(0.33), hill(0.0)],
            night,
        }
    }
}

/// A strip that passes by: its pixels, as wide as it takes to come round, and the steps it needs for one of them.
struct Strip {
    w: usize,
    /// none: the sky shows
    px: Vec<Option<u32>>,
    steps: u32,
}

pub struct Scene {
    pub w: usize,
    pub h: usize,
    sky: Vec<u32>,
    strips: Vec<Strip>,
    /// the stars of a night, and which of them blinks when
    stars: Vec<(usize, u32)>,
    step: u32,
}

impl Scene {
    /// A scene of this size (that of the game's picture; a very small or very large one is brought to a usual one).
    pub fn new(w: u32, h: u32, p: &Paint) -> Scene {
        let (w, h) = if (96..=640).contains(&w) && (96..=640).contains(&h) { (w as usize, h as usize) } else { (384, 216) };
        let (fw, fh) = (w as f64, h as f64);
        let ground = fh * 0.62;
        let sun = (fw * 0.68, if p.night { fh * 0.24 } else { fh * 0.5 }, (fh * 0.085).max(7.0));
        let mut sky = vec![0u32; w * h];
        let mut stars = vec![];
        for y in 0..h {
            for x in 0..w {
                // the bands of the sky, one dithered into the next; round the light they come earlier
                let (dx, dy) = (x as f64 + 0.5 - sun.0, y as f64 + 0.5 - sun.1);
                let far = (dx * dx * 0.55 + dy * dy).sqrt() / fh;
                let halo = (1.0 - far * if p.night { 3.2 } else { 1.7 }).max(0.0);
                let t = ((y as f64 / ground).min(1.0).powf(1.15) + halo * 0.22).min(1.0) * (p.sky.len() - 1) as f64;
                let i = (t as usize).min(p.sky.len() - 2);
                let mut c = if t - i as f64 > bayer(x as i32, y as i32) { p.sky[i + 1] } else { p.sky[i] };
                if halo * halo * 0.9 > bayer(x as i32 + 1, y as i32 + 2) && !p.night {
                    c = between(c, p.glow, 0.45);
                }
                let r = (dx * dx + dy * dy).sqrt();
                if r < sun.2 {
                    // (the moon: a bite out of it; the sun: whole)
                    let bite = p.night && ((dx + sun.2 * 0.5).powi(2) + (dy + sun.2 * 0.25).powi(2)).sqrt() < sun.2 * 0.95;
                    if !bite {
                        c = p.glow;
                    }
                } else if p.night && (y as f64) < ground * 0.8 && hash2d(x as i32, y as i32, 7) > 0.9965 {
                    stars.push((y * w + x, (hash2d(x as i32, y as i32, 9) * 240.0) as u32));
                    c = between(c, p.glow, 0.7);
                }
                sky[y * w + x] = c;
            }
        }
        let mut strips = vec![
            clouds(w, h, p, fh * 0.30, 0.55, 26, 11),
            clouds(w, h, p, fh * 0.17, 1.0, 13, 5),
        ];
        for (i, (level, rise, steps)) in [(0.60, 0.13, 40), (0.70, 0.12, 20), (0.80, 0.10, 10), (0.91, 0.07, 5)].into_iter().enumerate() {
            strips.push(hills(w, h, p, i, fh * level, fh * rise, steps));
        }
        Scene { w, h, sky, strips, stars, step: 0 }
    }

    /// One step (1/60 s) on, and its picture.
    pub fn go(&mut self, out: &mut Vec<u32>) {
        out.clone_from(&self.sky);
        for (at, phase) in &self.stars {
            if self.step.wrapping_add(phase * 3) % 720 < 40 {
                out[*at] = 0xffffff;
            }
        }
        for s in &self.strips {
            let by = (self.step / s.steps) as usize % s.w;
            for (y, row) in out.chunks_exact_mut(self.w).enumerate() {
                let line = &s.px[y * s.w..(y + 1) * s.w];
                for (x, o) in row.iter_mut().enumerate() {
                    let at = x + by;
                    if let Some(c) = line[if at >= s.w { at - s.w } else { at }] {
                        *o = c;
                    }
                }
            }
        }
        self.step = self.step.wrapping_add(1);
    }
}

/// Clouds with a flat foot, made of puffs, lit from above and dithered into their shade.
fn clouds(w: usize, h: usize, p: &Paint, foot: f64, size: f64, steps: u32, seed: i32) -> Strip {
    let wide = w * 2;
    let mut px = vec![None; wide * h];
    let r = |i: i32, k: i32| hash2d(i, k, seed);
    let n = (wide as f64 / (h as f64 * 0.85 * size + 40.0)).ceil() as i32;
    for i in 0..n {
        let middle = (i as f64 + 0.25 + r(i, 1) * 0.5) * wide as f64 / n as f64;
        let half = h as f64 * (0.13 + r(i, 3) * 0.12) * size;
        // (whole clouds: none is cut off by the upper edge)
        let base = (foot + (r(i, 2) - 0.5) * h as f64 * 0.22).max(half * 0.92 + 4.0);
        let puffs: Vec<(f64, f64, f64)> = (0..6)
            .map(|k| {
                let t = (k as f64 + 0.5) / 6.0 * 2.0 - 1.0;
                let rad = half * (0.30 + 0.24 * r(i * 7 + k, 4)) * (1.0 - t * t * 0.55);
                (t * half * 0.95, -rad * (0.35 + 0.3 * r(i * 5 + k, 6)), rad)
            })
            .collect();
        for y in (base - half * 1.2).max(0.0) as usize..(base as usize).min(h) {
            for dx in -(half * 1.6) as i64..=(half * 1.6) as i64 {
                let (fx, fy) = (dx as f64 + 0.5, y as f64 + 0.5 - base);
                // (how deep inside the puffs this pixel lies, and how far up it looks)
                let deep = puffs.iter().map(|q| 1.0 - ((fx - q.0).powi(2) + (fy - q.1).powi(2)).sqrt() / q.2).fold(f64::MIN, f64::max);
                if deep <= 0.0 {
                    continue;
                }
                let x = (middle as i64 + dx).rem_euclid(wide as i64) as usize;
                let shade = (fy / (half * 0.75) + 1.0).clamp(0.0, 1.0) * 1.15 - (1.0 - deep) * 0.25;
                px[y * wide + x] = Some(if shade > 0.35 + bayer(x as i32, y as i32) * 0.6 { p.under } else { p.cloud });
            }
        }
    }
    Strip { w: wide, px, steps }
}

/// One layer of hills: a line of a few waves that comes round, an edge the light catches, and trees on the near ones.
fn hills(w: usize, h: usize, p: &Paint, layer: usize, level: f64, rise: f64, steps: u32) -> Strip {
    let wide = w * 2;
    let mut px = vec![None; wide * h];
    let (body, turn) = (p.hills[layer], std::f64::consts::TAU / wide as f64);
    let behind = if layer == 0 { *p.sky.last().unwrap_or(&body) } else { p.hills[layer - 1] };
    // (the farthest catches the light itself, the others what comes over the hill behind them)
    let edge = if layer == 0 && !p.night { between(body, p.glow, 0.28) } else { between(body, behind, if p.night { 0.35 } else { 0.5 }) };
    let phase = |k: i32| hash2d(layer as i32, k, 21) * std::f64::consts::TAU;
    let top = |x: usize| {
        let a = x as f64 * turn;
        let wave = (a * 3.0 + phase(1)).sin() * 0.55 + (a * 7.0 + phase(2)).sin() * 0.3 + (a * 17.0 + phase(3)).sin() * 0.12;
        level - wave * rise
    };
    for x in 0..wide {
        let y0 = top(x).round().max(0.0) as usize;
        for y in y0..h {
            let deep = (y - y0) as f64;
            // (a lit rim, then the layer's own colour, and mist from behind that thins out downwards)
            let lit = deep < 1.0 || deep < 7.0 && 0.75 - deep * 0.11 > bayer(x as i32, y as i32);
            px[y * wide + x] = Some(if lit { edge } else { body });
        }
    }
    // the trees stand in groups, and none in the far layers
    if layer >= 1 {
        let tall = h as f64 * [0.0, 0.035, 0.07, 0.12][layer];
        let mut x = 0;
        let mut i = 0;
        while x < wide {
            i += 1;
            let r = hash2d(i, layer as i32, 33);
            let wood = ((x as f64 * turn * 5.0 + phase(5)).sin() + (x as f64 * turn * 2.0 + phase(6)).sin()) > if layer == 3 { 0.35 } else { 0.0 };
            if wood {
                tree(&mut px, wide, h, x, top(x) + 2.0, tall * (0.6 + r * 0.7), body, edge);
            }
            x += ((tall * 0.35).max(2.0) * (0.7 + r)) as usize + 1;
        }
    }
    Strip { w: wide, px, steps }
}

/// A fir in steps, lit on the side of the light.
#[allow(clippy::too_many_arguments)]
fn tree(px: &mut [Option<u32>], wide: usize, h: usize, x: usize, foot: f64, tall: f64, body: u32, edge: u32) {
    let (n, foot) = (tall.round() as i64, foot.round() as i64);
    for up in 0..n {
        // (three skirts, each wider at its foot)
        let t = up as f64 / n as f64;
        let skirt = 1.0 - (t * 3.0).fract();
        let half = ((1.0 - t) * 0.26 + 0.05 * skirt) * tall * (0.65 + 0.35 * skirt);
        let half = half.round() as i64;
        let y = foot - up;
        if y < 0 || y >= h as i64 {
            continue;
        }
        for dx in -half..=half {
            let at = (x as i64 + dx).rem_euclid(wide as i64) as usize;
            let lit = dx == half && half > 1 && (up + 1) % 3 != 0;
            px[y as usize * wide + at] = Some(if lit { edge } else { body });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scene_moves_and_never_ends() {
        for (colours, light) in [(vec![], ""), (vec![], "night"), (vec![0x101020, 0x406080, 0x90c0d0, 0xf0f0e0], "day"), (vec![0x223322], "dusk")] {
            let p = Paint::of(&colours, light);
            assert!(p.sky.len() >= 3);
            let mut s = Scene::new(160, 90, &p);
            assert_eq!((s.w, s.h), (384, 216), "too small for a landscape");
            s = Scene::new(200, 120, &p);
            let (mut one, mut two) = (vec![], vec![]);
            s.go(&mut one);
            assert_eq!(one.len(), 200 * 120);
            (0..60).for_each(|_| s.go(&mut two));
            assert_ne!(one, two);
            s.step = u32::MAX - 1;
            (0..4).for_each(|_| s.go(&mut two));
        }
        // (a night is darker than a day in the same colours)
        let sum = |p: &Paint| p.sky.iter().map(|c| super::light(*c)).sum::<f64>();
        let c = [0x101020, 0x406080, 0x90c0d0, 0xf0f0e0];
        assert!(sum(&Paint::of(&c, "night")) < sum(&Paint::of(&c, "day")));
    }
}
