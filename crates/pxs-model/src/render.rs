//! The side-view rasteriser: a port of the Go engine's `side.Eval` (render.go, fx.go), statement for statement, so
//! that it draws the same pixels.

use crate::gomath::{self as gm, hypot};
use crate::model::*;
use crate::palette::{self, Ink, Mode, Palette, Ramp, Rgb, Sym, Value, hash, shift};
use std::sync::Arc;

/// Finds a model a scene uses by its slug (`use <slug>`), as `EvalOpts.Model` in Go.
pub type Resolver<'a> = &'a dyn Fn(&str) -> Option<Arc<Model>>;

/// How to draw a model: `side.EvalOpts`. Empty strings mean "as the model says".
#[derive(Default, Clone)]
pub struct RenderOpts<'a> {
    /// The animation (empty: the model's first).
    pub anim: String,
    /// Loop time 0..1.
    pub t: f64,
    /// Mirror horizontally (facing left).
    pub flip: bool,
    /// day | dusk | night
    pub time: String,
    /// spring | summer | autumn | winter
    pub season: String,
    /// lit | selout | ink | material | none
    pub outline: String,
    /// cozy | lit | hsv
    pub ramps: String,
    /// none | grass | stone | dirt | asphalt | space | nebula | deep_sea | underwater
    pub ground: String,
    pub lights: Option<bool>,
    /// Cut the picture to what is drawn (never a scene or a backdrop), with `pad` pixels around (default 2).
    pub crop: bool,
    pub pad: i32,
    /// The project palette: name to "#rrggbb" or another name, defined in this order before the model's own.
    pub palette: Vec<(String, String)>,
    /// Finds the models a scene uses.
    pub resolve: Option<Resolver<'a>>,
}

/// An RGBA picture, 4 bytes a pixel, rows from the top, not premultiplied.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

/// What `render` gives: `dsl.RenderResult` without its PNG.
#[derive(Clone, Debug, PartialEq)]
pub struct Render {
    pub image: Image,
    /// The picture's pixel of the model's origin (where y=0 meets x=0).
    pub anchor_x: i32,
    pub anchor_y: i32,
    /// The canvas before cropping.
    pub full_w: u32,
    pub full_h: u32,
    pub full_ox: i32,
    pub full_oy: i32,
    /// How many lights the model set.
    pub lights: usize,
}

#[derive(Clone, Copy)]
struct Light {
    px: f64,
    py: f64,
    r: f64,
    ink: Ink,
    anim: u64,
    power: f64,
    always: bool,
}

struct Canvas {
    w: i64,
    h: i64,
    ox: i64,
    oy: i64,
    ink: Vec<Ink>,
    depth: Vec<i16>,
    part: Vec<u16>,
    part_id: u16,
    lights: Vec<Light>,
    skies: Vec<Sky>,
    halos: Vec<Halo>,
    /// The ground draws a floor strip: skies and stars end above it.
    floor: bool,
}

/// A band of rows a sky fills (canvas rows from `top`, `rows` of them) and the inks of its stops, top first.
struct Sky {
    top: i64,
    rows: i64,
    stops: Vec<Ink>,
}

/// The glow of an emitter, added to what is drawn, and its rim light: `sideHalo` (fx.go).
#[derive(Clone, Copy)]
struct Halo {
    px: f64,
    py: f64,
    r: f64,
    power: f64,
    rim: f64,
    ink: Ink,
    /// When not 0, it shines only while the pixel at its centre has this ink (a star's glow).
    on: Ink,
}

const BAYER4: [[f64; 4]; 4] = [[0.0, 8.0, 2.0, 10.0], [12.0, 4.0, 14.0, 6.0], [3.0, 11.0, 1.0, 9.0], [15.0, 7.0, 13.0, 5.0]];

fn round(v: f64) -> i64 {
    v.round() as i64
}

/// Go's conversion of a float to int16.
fn i16_of(v: f64) -> i16 {
    v as i64 as i16
}

/// `whole` (backdrop.go): v rounded, kept to ±2^20, 0 for NaN.
fn whole(v: f64) -> i64 {
    if v.is_nan() {
        0
    } else if v > (1 << 20) as f64 {
        1 << 20
    } else if v < -((1 << 20) as f64) {
        -(1 << 20)
    } else {
        v.round() as i64
    }
}

impl Canvas {
    fn next_part(&mut self) -> u16 {
        self.part_id = self.part_id.wrapping_add(1);
        self.part_id
    }

    fn plot(&mut self, wx: i64, wy: i64, z: i16, ink: Ink, part: u16) {
        if ink == 0 {
            return;
        }
        let px = self.ox + wx;
        let py = self.oy - wy;
        if px < 0 || px >= self.w || py < 0 || py >= self.h {
            return;
        }
        let idx = (py * self.w + px) as usize;
        if z >= self.depth[idx] {
            self.ink[idx] = ink;
            self.depth[idx] = z;
            self.part[idx] = part;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn shade_tex(x: i64, y: i64, x0: i64, y0: i64, x1: i64, y1: i64, mat: Ramp, tex: u64, bevel: bool) -> Ink {
        let mut ink = mat.m;
        match tex {
            1 => {
                let row = (y + 4096) / 4;
                let col = (x + 4096 + (row & 1) * 4) / 8;
                if (y + 4096) % 4 == 0 || (x + 4096 + (row & 1) * 4) % 8 == 0 {
                    return mat.s;
                }
                let h = hash(col, row, 19);
                if h < 0.25 {
                    ink = mat.l;
                } else if h > 0.78 {
                    ink = mat.s;
                }
            }
            2 => {
                let row = (y + 4096) / 6;
                let col = (x + 4096 + (row & 1) * 5) / 10;
                if (y + 4096) % 6 == 0 || (x + 4096 + (row & 1) * 5) % 10 == 0 {
                    return mat.s;
                }
                let h = hash(col, row, 29);
                if h < 0.24 {
                    ink = mat.l;
                } else if h > 0.76 {
                    ink = mat.s;
                }
            }
            3 => {
                if (y + 4096) % 4 == 0 {
                    return mat.s;
                }
                if hash((x + 4096) / 7, (y + 4096) / 4, 37) < 0.22 {
                    ink = mat.l;
                }
            }
            4 => {
                if y == y1 - 1 || y == y1 - 2 {
                    return mat.l;
                }
                if (x + y + 4096) % 9 == 0 {
                    ink = mat.l;
                } else if y <= y0 + 1 {
                    ink = mat.s;
                }
            }
            5 => {
                if y >= y1 - 2 {
                    return mat.l;
                }
                if hash(x / 3, y / 3, 41) < 0.25 {
                    ink = mat.s;
                }
            }
            6 => {
                if (x - x0) + (y1 - y) <= 4 || (x - x0 + y - y0) % 7 == 1 {
                    return mat.l;
                }
                ink = mat.m;
            }
            _ => {}
        }
        if bevel {
            if y == y1 - 1 || (x == x0 && y > y0) {
                return mat.l;
            }
            if y == y0 || x == x1 - 1 {
                return mat.s;
            }
        }
        ink
    }

    #[allow(clippy::too_many_arguments)]
    fn fill_rect(&mut self, x0: i64, y0: i64, w: i64, h: i64, z: i16, mat: Ramp, tex: u64, bevel: bool) {
        if w <= 0 || h <= 0 {
            return;
        }
        let part = self.next_part();
        let (x1, y1) = (x0 + w, y0 + h);
        for y in y0..y1 {
            for x in x0..x1 {
                self.plot(x, y, z, Self::shade_tex(x, y, x0, y0, x1, y1, mat, tex, bevel), part);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn fill_round(&mut self, x0: i64, y0: i64, w: i64, h: i64, r: i64, z: i16, mat: Ramp, tex: u64, bevel: bool) {
        if w <= 0 || h <= 0 {
            return;
        }
        let mut r = r;
        if r > w / 2 {
            r = w / 2;
        }
        if r > h / 2 {
            r = h / 2;
        }
        let part = self.next_part();
        let (x1, y1) = (x0 + w, y0 + h);
        for y in y0..y1 {
            for x in x0..x1 {
                let (mut dx, mut dy) = (0, 0);
                if x < x0 + r {
                    dx = (x0 + r) - x;
                } else if x >= x1 - r {
                    dx = x - (x1 - r - 1);
                }
                if y < y0 + r {
                    dy = (y0 + r) - y;
                } else if y >= y1 - r {
                    dy = y - (y1 - r - 1);
                }
                if dx > 0 && dy > 0 && dx * dx + dy * dy > r * r {
                    continue;
                }
                self.plot(x, y, z, Self::shade_tex(x, y, x0, y0, x1, y1, mat, tex, bevel), part);
            }
        }
    }

    fn fill_ellipse(&mut self, cx: f64, cy: f64, rx: f64, ry: f64, z: i16, mat: Ramp, tex: u64) {
        if rx <= 0.0 || ry <= 0.0 {
            return;
        }
        let part = self.next_part();
        let (x0, x1) = ((cx - rx).floor() as i64, (cx + rx).ceil() as i64);
        let (y0, y1) = ((cy - ry).floor() as i64, (cy + ry).ceil() as i64);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let nx = (x as f64 - cx) / rx;
                let ny = (y as f64 - cy) / ry;
                let d2 = nx * nx + ny * ny;
                if d2 > 1.0 {
                    continue;
                }
                let mut ink = Self::shade_tex(x, y, x0, y0, x1 + 1, y1 + 1, mat, tex, false);
                let dot = -nx * 0.45 + ny * 0.85;
                if dot > 0.42 && d2 > 0.35 {
                    ink = mat.l;
                } else if dot < -0.45 && d2 > 0.35 {
                    ink = mat.s;
                }
                self.plot(x, y, z, ink, part);
            }
        }
    }

    fn fill_poly(&mut self, pts: &[[f64; 2]], z: i16, mat: Ramp, tex: u64) {
        if pts.len() < 3 {
            return;
        }
        let (mut min_x, mut max_x) = (pts[0][0], pts[0][0]);
        let (mut min_y, mut max_y) = (pts[0][1], pts[0][1]);
        for p in &pts[1..] {
            min_x = gm::min(min_x, p[0]);
            max_x = gm::max(max_x, p[0]);
            min_y = gm::min(min_y, p[1]);
            max_y = gm::max(max_y, p[1]);
        }
        let part = self.next_part();
        let (x0, x1) = (min_x.floor() as i64, max_x.ceil() as i64);
        let (y0, y1) = (min_y.floor() as i64, max_y.ceil() as i64);
        for y in y0..=y1 {
            let fy = y as f64 + 0.5;
            for x in x0..=x1 {
                let fx = x as f64 + 0.5;
                if point_in_poly(fx, fy, pts) {
                    self.plot(x, y, z, Self::shade_tex(x, y, x0, y0, x1 + 1, y1 + 1, mat, tex, false), part);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, w: f64, z: i16, mat: Ramp) {
        let w = if w <= 0.0 { 1.0 } else { w };
        let part = self.next_part();
        let r = w * 0.5;
        let (dx, dy) = (x2 - x1, y2 - y1);
        let mut steps = hypot(dx, dy).ceil() as i64 * 2;
        if steps < 1 {
            steps = 1;
        }
        let ri = r.ceil() as i64;
        for i in 0..=steps {
            let f = i as f64 / steps as f64;
            let (cx, cy) = (x1 + dx * f, y1 + dy * f);
            let (ix, iy) = (round(cx), round(cy));
            for oy in -ri..=ri {
                for ox in -ri..=ri {
                    if ((ox * ox + oy * oy) as f64) <= r * r + 0.25 {
                        let mut ink = mat.m;
                        if oy > 0 && r >= 1.5 {
                            ink = mat.l;
                        } else if oy < 0 && r >= 1.5 {
                            ink = mat.s;
                        }
                        self.plot(ix + ox, iy + oy, z, ink, part);
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_platform(&mut self, x0: i64, y0: i64, w: i64, h: i64, z: i16, mat: Ramp, top: Ramp, tex: u64) {
        if w <= 0 || h <= 0 {
            return;
        }
        let cap_h = 3.max(5.min(h / 3));
        self.fill_rect(x0, y0, w, h - cap_h, z, mat, tex, true);
        let part = self.next_part();
        let top_y = y0 + h - cap_h;
        for x in (x0 - 1)..=(x0 + w) {
            let drip = if hash(x / 2, y0, 67) < 0.35 { 1 } else { 0 };
            for y in (top_y - drip)..(y0 + h) {
                let mut ink = top.m;
                if y == y0 + h - 1 {
                    ink = top.l;
                } else if y == top_y - drip {
                    ink = top.s;
                }
                self.plot(x, y, z.wrapping_add(1), ink, part);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_arch(&mut self, x0: i64, y0: i64, w: i64, h: i64, span: i64, z: i16, mat: Ramp, trim: Ramp, tex: u64) {
        if w <= 4 || h <= 4 {
            return;
        }
        let span = if span <= 0 || span >= w - 2 { w / 2 } else { span };
        let open_h = 4.max((h * 65) / 100);
        let cx = x0 as f64 + w as f64 * 0.5;
        let rx = span as f64 * 0.5;
        let mut base_y = y0 as f64 + open_h as f64 - rx;
        if base_y < y0 as f64 + 2.0 {
            base_y = y0 as f64 + 2.0;
        }
        let part = self.next_part();
        for y in y0..y0 + h {
            for x in x0..x0 + w {
                let dx = x as f64 + 0.5 - cx;
                let mut open = false;
                if dx.abs() < rx {
                    if (y as f64) < base_y {
                        open = true;
                    } else {
                        let dy = y as f64 - base_y;
                        if (dx * dx) / (rx * rx) + (dy * dy) / (rx * rx) < 1.0 {
                            open = true;
                        }
                    }
                }
                if open {
                    continue;
                }
                let mut ink = Self::shade_tex(x, y, x0, y0, x0 + w, y0 + h, mat, tex, true);
                if dx.abs() < rx + 2.2 {
                    let dy = gm::max(0.0, y as f64 - base_y);
                    let dist = hypot(dx, dy);
                    if (y as f64) < base_y && dx.abs() >= rx && dx.abs() <= rx + 2.0 {
                        ink = trim.l;
                    } else if y as f64 >= base_y && dist >= rx && dist <= rx + 2.2 {
                        ink = trim.l;
                    }
                }
                self.plot(x, y, z, ink, part);
            }
        }
    }
}

fn point_in_poly(px: f64, py: f64, pts: &[[f64; 2]]) -> bool {
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let (xi, yi) = (pts[i][0], pts[i][1]);
        let (xj, yj) = (pts[j][0], pts[j][1]);
        if ((yi > py) != (yj > py)) && (px < (xj - xi) * (py - yi) / (yj - yi + 1e-12) + xi) {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn blend(a: [u8; 4], b: Rgb, f: f64) -> [u8; 4] {
    let c = |v: f64| -> u8 {
        if v < 0.0 {
            0
        } else if v > 255.0 {
            255
        } else {
            (v + 0.5) as u8
        }
    };
    let m = |x: u8, y: u8| c(x as f64 * (1.0 - f) + y as f64 * f);
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2]), a[3]]
}

fn first_non_empty<'s>(vals: &[&'s str]) -> &'s str {
    for v in vals {
        if !v.trim().is_empty() {
            return v.trim();
        }
    }
    ""
}

fn ease(curve: u64, u: f64) -> f64 {
    let u = gm::max(0.0, gm::min(1.0, u));
    match curve {
        1 => u * u,
        2 => u * u * (3.0 - 2.0 * u),
        3 => gm::sin(std::f64::consts::PI * u),
        4 => u,
        _ => 1.0 - (1.0 - u) * (1.0 - u),
    }
}

/// fxTone: the ramp's tone for an age 0..1, edge light first, then light, base, shade, dark.
fn fx_tone(m: Ramp, age: f64) -> Ink {
    let mut tones = vec![m.l, m.m, m.s, m.d];
    if m.h != 0 {
        tones.insert(0, m.h);
    }
    let i = (gm::max(0.0, gm::min(0.999, age)) * tones.len() as f64).floor() as usize;
    if tones[i] == 0 {
        return m.m;
    }
    tones[i]
}

fn fx_noise(x: f64, y: f64, seed: i64) -> f64 {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (fx, fy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let h = |i: f64, j: f64| hash(i as i64 + 4096, j as i64 + 4096, seed + 77);
    let a = h(x0, y0) + (h(x0 + 1.0, y0) - h(x0, y0)) * fx;
    let b = h(x0, y0 + 1.0) + (h(x0 + 1.0, y0 + 1.0) - h(x0, y0 + 1.0)) * fx;
    a + (b - a) * fy
}

const FX_BAYER: [f64; 16] = [0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0];

fn fx_light(lt: &Light, px: i64, py: i64) -> f64 {
    let d = hypot(px as f64 - lt.px, py as f64 - lt.py) / gm::max(1.0, lt.r);
    if d >= 1.0 {
        return 0.0;
    }
    let th = (FX_BAYER[((py & 3) * 4 + (px & 3)) as usize] + 0.5) / 16.0;
    let edge = 0.12;
    if d < 0.5 - edge {
        0.55 * lt.power
    } else if d < 0.5 + edge {
        if (d - (0.5 - edge)) / (2.0 * edge) < th { 0.55 * lt.power } else { 0.28 * lt.power }
    } else if d < 1.0 - edge {
        0.28 * lt.power
    } else if (d - (1.0 - edge)) / edge < th {
        0.28 * lt.power
    } else {
        0.0
    }
}

#[derive(Clone)]
struct State {
    off_x: f64,
    off_y: f64,
    base_z: i16,
    flip: bool,
    scale: f64,
    anim: String,
    t: f64,
}

impl State {
    fn tx(&self, lx: f64) -> f64 {
        if self.flip { self.off_x - lx * self.scale } else { self.off_x + lx * self.scale }
    }
    fn ty(&self, ly: f64) -> f64 {
        self.off_y + ly * self.scale
    }
}

struct Ctx<'a> {
    c: Canvas,
    pal: Palette,
    seed: i64,
    resolve: Option<Resolver<'a>>,
}

impl Ctx<'_> {
    fn named(&mut self, name: &str) -> Ramp {
        self.pal.mat(&Sym::of(name))
    }

    fn define_palette(&mut self, m: &Model) {
        for (name, v) in &m.palette {
            let name = &m.syms[*name];
            match v {
                PalValue::Hex(c) => self.pal.define(name, Value::Hex(*c)),
                PalValue::Sym(i) => self.pal.define(name, Value::Name(&m.syms[*i])),
            };
        }
    }

    fn exec(&mut self, m: &Model, nodes: &[Node], st: &State, depth: usize) {
        if depth > 6 {
            return;
        }
        let mut cur_z = st.base_z;
        let t = st.t;
        let num = |e: Option<&Expr>, def: f64| e.and_then(|e| eval(e, t)).unwrap_or(def);
        let arg = |n: &Node, i: usize, def: f64| match n.args().get(i) {
            Some(e) => eval(e, t).unwrap_or(def),
            None => def,
        };
        for n in nodes {
            let layer = |cur_z: i16| match n.expr(F_LAYER) {
                Some(e) => st.base_z.wrapping_add(i16_of(eval(e, t).unwrap_or(0.0))),
                None => if n.has(F_LAYER) { st.base_z } else { cur_z },
            };
            let mat = |ctx: &mut Self, key: u8| -> Ramp {
                let i = n.uint(key).unwrap_or(0) as usize;
                ctx.pal.mat(&m.syms[i])
            };
            let tex = n.uint(F_TEX).unwrap_or(0);
            let flip = st.flip != n.has(F_FLIP);
            let scaled = |sc: f64| {
                let sc = st.scale * sc;
                if sc <= 0.0 { st.scale } else { sc }
            };
            match n.op {
                OP_LAYER => cur_z = st.base_z.wrapping_add(i16_of(arg(n, 0, 0.0))),
                OP_WHEN => {
                    let hit = match n.get(F_ANIMS) {
                        Some(Field::Strs(v)) => v.iter().any(|&i| m.strs[i] == st.anim),
                        _ => false,
                    };
                    if hit {
                        let sub = State { base_z: cur_z, ..st.clone() };
                        self.exec(m, n.children(), &sub, depth + 1);
                    }
                }
                OP_PLACE => {
                    let Some(d) = n.uint(F_DEF) else { continue };
                    let (px, py) = (arg(n, 1, 0.0), arg(n, 2, 0.0));
                    let sub = State {
                        off_x: st.tx(px),
                        off_y: st.ty(py),
                        base_z: layer(cur_z),
                        flip,
                        scale: scaled(num(n.expr(F_SCALE), 1.0)),
                        anim: st.anim.clone(),
                        t,
                    };
                    self.exec(m, &m.defs[d as usize], &sub, depth + 1);
                }
                OP_USE => {
                    let Some(resolve) = self.resolve else { continue };
                    let slug = &m.strs[n.uint(F_SLUG).unwrap_or(0) as usize];
                    let Some(sub) = resolve(slug) else { continue };
                    let (px, py) = (arg(n, 1, 0.0), arg(n, 2, 0.0));
                    let sc = scaled(num(n.expr(F_SCALE), 1.0));
                    let anim = match n.uint(F_SUB_ANIM) {
                        Some(i) => m.strs[i as usize].clone(),
                        None => sub.anims.first().cloned().unwrap_or_default(),
                    };
                    let mut sub_t = gm::fmod(t * num(n.expr(F_SPEED), 1.0) + num(n.expr(F_PHASE), 0.0), 1.0);
                    if sub_t < 0.0 {
                        sub_t += 1.0;
                    }
                    self.define_palette(&sub);
                    let s = State { off_x: st.tx(px), off_y: st.ty(py), base_z: layer(cur_z), flip, scale: sc, anim, t: sub_t };
                    self.exec(&sub, &sub.nodes, &s, depth + 1);
                }
                OP_GROUP => {
                    let gx = arg(n, 0, num(n.expr(F_X), 0.0));
                    let gy = arg(n, 1, num(n.expr(F_Y), 0.0));
                    let sub = State {
                        off_x: st.tx(gx),
                        off_y: st.ty(gy),
                        base_z: layer(cur_z),
                        flip,
                        scale: scaled(num(n.expr(F_SCALE), 1.0)),
                        anim: st.anim.clone(),
                        t,
                    };
                    self.exec(m, n.children(), &sub, depth + 1);
                }
                OP_RECT | OP_ROUND => {
                    let rx = arg(n, 0, num(n.expr(F_X), 0.0));
                    let ry = arg(n, 1, num(n.expr(F_Y), 0.0));
                    let rw = arg(n, 2, num(n.expr(F_W), 12.0)) * st.scale;
                    let rh = arg(n, 3, num(n.expr(F_H), 12.0)) * st.scale;
                    let rr = round(num(n.expr(F_R), 3.0) * st.scale);
                    let cx = st.tx(rx);
                    let bevel = !n.has(F_NO_BEVEL);
                    let (x0, y0) = (round(cx - rw * 0.5), round(st.ty(ry)));
                    let (w, h) = (1.max(round(rw)), 1.max(round(rh)));
                    let z = layer(cur_z);
                    let r = mat(self, F_MAT);
                    if n.op == OP_RECT {
                        self.c.fill_rect(x0, y0, w, h, z, r, tex, bevel);
                    } else {
                        self.c.fill_round(x0, y0, w, h, rr, z, r, tex, bevel);
                    }
                }
                OP_ELLIPSE => {
                    let ex = arg(n, 0, num(n.expr(F_X), 0.0));
                    let ey = arg(n, 1, num(n.expr(F_Y), 0.0));
                    let def_r = num(n.expr(F_R), 6.0);
                    let erx = arg(n, 2, num(n.expr(F_RX), def_r)) * st.scale;
                    let ery = arg(n, 3, num(n.expr(F_RY), erx / gm::max(1e-6, st.scale))) * st.scale;
                    let z = layer(cur_z);
                    let r = mat(self, F_MAT);
                    self.c.fill_ellipse(st.tx(ex), st.ty(ey), erx, ery, z, r, tex);
                }
                OP_TRI => {
                    let pts = [
                        [st.tx(arg(n, 0, -6.0)), st.ty(arg(n, 1, 0.0))],
                        [st.tx(arg(n, 2, 6.0)), st.ty(arg(n, 3, 0.0))],
                        [st.tx(arg(n, 4, 0.0)), st.ty(arg(n, 5, 10.0))],
                    ];
                    let z = layer(cur_z);
                    let r = mat(self, F_MAT);
                    self.c.fill_poly(&pts, z, r, tex);
                }
                OP_POLY => {
                    let mut pts = vec![];
                    if let Some(Field::Pts(v)) = n.get(F_PTS) {
                        for (a, b) in v {
                            pts.push([st.tx(num(Some(a), 0.0)), st.ty(num(Some(b), 0.0))]);
                        }
                    } else {
                        let a = n.args();
                        let mut i = 0;
                        while i + 1 < a.len() {
                            pts.push([st.tx(num(Some(&a[i]), 0.0)), st.ty(num(Some(&a[i + 1]), 0.0))]);
                            i += 2;
                        }
                    }
                    let z = layer(cur_z);
                    let r = mat(self, F_MAT);
                    self.c.fill_poly(&pts, z, r, tex);
                }
                OP_LINE => {
                    let (x1, y1) = (st.tx(arg(n, 0, 0.0)), st.ty(arg(n, 1, 0.0)));
                    let (x2, y2) = (st.tx(arg(n, 2, 8.0)), st.ty(arg(n, 3, 8.0)));
                    let w = num(n.expr(F_W), 2.0) * st.scale;
                    let z = layer(cur_z);
                    let r = mat(self, F_MAT);
                    self.c.draw_line(x1, y1, x2, y2, w, z, r);
                }
                OP_ARCH => {
                    let (ax, ay) = (arg(n, 0, 0.0), arg(n, 1, 0.0));
                    let aw = arg(n, 2, num(n.expr(F_W), 24.0)) * st.scale;
                    let ah = arg(n, 3, num(n.expr(F_H), 24.0)) * st.scale;
                    let sp = round(num(n.expr(F_SPAN), aw * 0.52));
                    let z = layer(cur_z);
                    let (r, trim) = (mat(self, F_MAT), mat(self, F_TRIM));
                    self.c.draw_arch(
                        round(st.tx(ax) - aw * 0.5),
                        round(st.ty(ay)),
                        4.max(round(aw)),
                        4.max(round(ah)),
                        sp,
                        z,
                        r,
                        trim,
                        tex,
                    );
                }
                OP_PLATFORM => {
                    let (px, py) = (arg(n, 0, 0.0), arg(n, 1, 0.0));
                    let pw = arg(n, 2, num(n.expr(F_W), 48.0)) * st.scale;
                    let ph = arg(n, 3, num(n.expr(F_H), 14.0)) * st.scale;
                    let z = layer(cur_z);
                    let (r, top) = (mat(self, F_MAT), mat(self, F_TOP_MAT));
                    self.c.draw_platform(
                        round(st.tx(px) - pw * 0.5),
                        round(st.ty(py)),
                        4.max(round(pw)),
                        4.max(round(ph)),
                        z,
                        r,
                        top,
                        tex,
                    );
                }
                OP_HERO => {
                    let (hx, hy) = (arg(n, 0, 0.0), arg(n, 1, 0.0));
                    let hh = num(n.expr(F_H), 24.0) * st.scale;
                    let pose = match n.uint(F_POSE) {
                        Some(p) => p,
                        None => match first_non_empty(&[&st.anim, "idle"]).to_lowercase().as_str() {
                            "walk" => 1,
                            "run" => 2,
                            "jump" => 3,
                            "attack" => 4,
                            _ => 0,
                        },
                    };
                    let fl = st.flip != n.has(F_LEFT);
                    let z = layer(cur_z);
                    let mats = [
                        mat(self, F_SKIN),
                        mat(self, F_HAIR),
                        mat(self, F_CLOTH),
                        mat(self, F_CLOTH2),
                        mat(self, F_BOOT),
                    ];
                    let hero = Hero {
                        pose,
                        weapon: n.uint(F_WEAPON).unwrap_or(0),
                        hat: n.uint(F_HAT).unwrap_or(0),
                        flip: fl,
                        t,
                    };
                    self.draw_hero(st.tx(hx), st.ty(hy), hh, z, mats, hero);
                }
                OP_PARALLAX => {
                    let py = round(num(n.expr(F_Y), 0.0));
                    let ph = round(num(n.expr(F_H), 60.0));
                    let kind = n.uint(F_KIND).unwrap_or(0);
                    let def_speed = if matches!(kind, 1 | 2 | 4) { 1.0 } else { 0.0 };
                    let spd = num(n.expr(F_SPEED), def_speed);
                    let z = layer(cur_z).wrapping_sub(20);
                    let r = mat(self, F_MAT);
                    let seed = n.int(F_SEED) + self.seed;
                    self.draw_parallax(kind, py, ph, z, r, seed, spd, t);
                }
                OP_LIGHT => {
                    let lx = st.tx(arg(n, 0, num(n.expr(F_X), 0.0)));
                    let ly = st.ty(arg(n, 1, num(n.expr(F_Y), 0.0)));
                    let r = num(n.expr(F_R), 26.0) * st.scale;
                    let ramp = mat(self, F_MAT);
                    self.c.lights.push(Light {
                        px: self.c.ox as f64 + lx,
                        py: self.c.oy as f64 - ly,
                        r,
                        ink: ramp.l,
                        anim: n.uint(F_LIGHT_ANIM).unwrap_or(0),
                        power: 0.0,
                        always: false,
                    });
                }
                OP_BURST..=OP_BALL | OP_HALO => {
                    let z = layer(cur_z).wrapping_add(4);
                    self.fx_block(m, n, st, z);
                }
                OP_SKY => {
                    let (top, rows) = self.band(n, st);
                    let stops = n.syms(F_STOPS).iter().map(|&i| self.pal.mat(&m.syms[i]).m).collect();
                    self.c.skies.push(Sky { top, rows, stops });
                }
                OP_STARS => {
                    let (top, rows) = self.band(n, st);
                    let def = ((self.c.w * 0.max(rows)) as f64 / 250.0).round();
                    let count = 0.max(4000.min(whole(num(n.expr(F_COUNT), def))));
                    let z = layer(cur_z).wrapping_sub(20);
                    let (star, accent) = (mat(self, F_MAT), mat(self, F_ACCENT));
                    let look = Twinkle {
                        twinkle: num(n.expr(F_TWINKLE), 1.0),
                        cross: num(n.expr(F_CROSS), 0.5),
                        glow: num(n.expr(F_GLOW), 0.35),
                        speed: num(n.expr(F_SPEED), 0.0),
                    };
                    let seed = n.int(F_SEED) + self.seed;
                    self.c.draw_stars(top, rows, count, z, star, accent, look, seed, t);
                }
                OP_PARTICLES => {
                    let px = arg(n, 0, num(n.expr(F_X), 0.0));
                    let py = arg(n, 1, num(n.expr(F_Y), 0.0));
                    let cnt = 1.max(8.min(num(n.expr(F_COUNT), 4.0) as i64));
                    let ramp = mat(self, F_MAT);
                    let part = self.c.next_part();
                    let z = layer(cur_z).wrapping_add(2);
                    for i in 0..cnt {
                        let ph = gm::fmod(t + i as f64 / cnt as f64, 1.0);
                        let ox = (hash(i, 1, self.seed + 17) - 0.5) * 14.0 * st.scale;
                        let oy = ph * 14.0 * st.scale;
                        self.c.plot(round(st.tx(px) + ox), round(st.ty(py) + oy), z, ramp.l, part);
                    }
                }
                _ => {}
            }
        }
    }
}

struct Hero {
    pose: u64,
    weapon: u64,
    hat: u64,
    flip: bool,
    t: f64,
}

impl Ctx<'_> {
    fn draw_hero(&mut self, x: f64, y: f64, h: f64, z: i16, mats: [Ramp; 5], o: Hero) {
        let [skin, hair, cloth, cloth2, boot] = mats;
        let h = if h < 12.0 { 12.0 } else { h };
        let dir = if o.flip { -1.0 } else { 1.0 };
        let s = h / 24.0;
        let ang = o.t * 2.0 * std::f64::consts::PI;
        let (bob, leg, arm, wang) = match o.pose {
            1 => (gm::sin(ang).abs() * 1.2 * s, gm::sin(ang) * 4.5 * s, -gm::sin(ang) * 3.8 * s, 0.0),
            2 => (gm::sin(ang).abs() * 2.0 * s, gm::sin(ang) * 6.5 * s, -gm::sin(ang) * 5.2 * s, 0.0),
            3 => (2.0 * s, 3.5 * s, -4.0 * s, 0.0),
            4 => (gm::sin(ang) * 0.8 * s, 0.0, 4.0 * s, gm::sin(ang) * 1.1),
            _ => (gm::sin(ang) * 0.6 * s, 0.0, gm::sin(ang) * 0.8 * s, 0.0),
        };
        let hip_y = y + 8.5 * s + bob;
        let shld_y = y + 15.5 * s + bob;
        let head_y = y + 19.5 * s + bob;
        let c = &mut self.c;
        let zz = |d: i16| z.wrapping_add(d);

        c.draw_line(x - dir * 1.0 * s, shld_y, x - dir * (1.0 * s + arm), shld_y - 4.8 * s, gm::max(1.6, 2.1 * s), zz(-2), cloth2);
        c.draw_line(x - dir * 0.8 * s, hip_y, x - dir * (0.8 * s + leg), y + 1.5 * s, gm::max(2.0, 2.5 * s), zz(-2), cloth2);
        c.fill_rect(
            round(x - dir * (0.8 * s + leg) - 1.4 * s),
            round(y),
            2.max(round(3.4 * s)),
            2.max(round(2.5 * s)),
            zz(-2),
            boot,
            0,
            false,
        );

        let tw = 4.max(round(6.5 * s));
        let th = 5.max(round(8.2 * s));
        c.fill_round(round(x - tw as f64 * 0.5), round(hip_y - 0.5 * s), tw, th, 1.max(round(1.5 * s)), z, cloth, 0, true);
        c.fill_rect(round(x - tw as f64 * 0.5), round(hip_y + 1.2 * s), tw, 1.max(round(1.6 * s)), zz(1), boot, 0, false);

        c.draw_line(x + dir * 0.8 * s, hip_y, x + dir * (0.8 * s + leg), y + 1.5 * s, gm::max(2.0, 2.6 * s), zz(1), cloth2);
        c.fill_rect(
            round(x + dir * (0.8 * s + leg) - 1.2 * s),
            round(y),
            2.max(round(3.8 * s)),
            2.max(round(2.6 * s)),
            zz(1),
            boot,
            0,
            false,
        );

        let hr = gm::max(2.6, 3.6 * s);
        c.fill_ellipse(x + dir * 0.4 * s, head_y, hr, hr * 1.05, zz(2), skin, 0);
        c.fill_ellipse(x - dir * 0.9 * s, head_y + 1.1 * s, hr * 0.95, hr * 0.85, zz(3), hair, 0);
        let eye_x = round(x + dir * (hr * 0.62));
        let eye_y = round(head_y + 0.3 * s);
        let dark = self.named("dark").d;
        let part = self.c.next_part();
        self.c.plot(eye_x, eye_y, zz(4), dark, part);

        match o.hat {
            1 => {
                let metal = self.named("metal");
                self.c.fill_ellipse(x, head_y + 1.2 * s, hr * 1.12, hr * 0.95, zz(4), metal, 4);
            }
            2 => self.c.fill_ellipse(x - dir * 0.8 * s, head_y + 0.8 * s, hr * 1.15, hr * 1.1, zz(4), cloth, 0),
            3 => {
                self.c.fill_rect(
                    round(x - hr),
                    round(head_y + hr * 0.45),
                    round(hr * 2.3),
                    2.max(round(2.0 * s)),
                    zz(4),
                    cloth,
                    0,
                    false,
                );
                self.c.fill_rect(
                    round(x + dir * hr * 0.4),
                    round(head_y + hr * 0.35),
                    2.max(round(3.0 * s)),
                    1.max(round(1.2 * s)),
                    zz(4),
                    cloth,
                    0,
                    false,
                );
            }
            _ => {}
        }

        let hand_x = x + dir * (1.8 * s + arm);
        let hand_y = shld_y - 4.2 * s;
        self.c.draw_line(x + dir * 0.5 * s, shld_y, hand_x, hand_y, gm::max(1.6, 2.2 * s), zz(3), cloth);
        self.c.fill_ellipse(hand_x, hand_y, gm::max(1.0, 1.3 * s), gm::max(1.0, 1.3 * s), zz(4), skin, 0);

        match o.weapon {
            1 => {
                let tip_x = hand_x + dir * gm::cos(wang - 0.25) * 9.5 * s;
                let tip_y = hand_y + gm::sin(wang - 0.25) * 9.5 * s + 3.0 * s;
                let metal = self.named("metal");
                self.c.draw_line(hand_x, hand_y, tip_x, tip_y, gm::max(1.5, 1.8 * s), zz(5), metal);
            }
            2 => {
                let tip_x = hand_x + dir * 2.0 * s;
                let wood = self.named("wood");
                self.c.draw_line(
                    tip_x,
                    y + 1.0 * s,
                    tip_x + dir * gm::sin(wang) * 3.0 * s,
                    head_y + 6.0 * s,
                    gm::max(1.4, 1.6 * s),
                    zz(5),
                    wood,
                );
                let neon = self.named("neon_cyan");
                self.c.fill_ellipse(tip_x + dir * gm::sin(wang) * 3.0 * s, head_y + 6.5 * s, 1.8 * s, 1.8 * s, zz(6), neon, 0);
            }
            3 => {
                let dark = self.named("dark");
                self.c.fill_rect(
                    round(hand_x),
                    round(hand_y - 0.5 * s),
                    round(6.5 * s * dir),
                    2.max(round(2.2 * s)),
                    zz(5),
                    dark,
                    4,
                    false,
                );
            }
            _ => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_parallax(&mut self, kind: u64, base_y: i64, h: i64, z: i16, mat: Ramp, seed: i64, speed: f64, t: f64) {
        let part = self.c.next_part();
        let w = self.c.w;
        let ox = self.c.ox;
        let scroll = (t * speed * w as f64).floor() as i64;
        let wm = 1.max(w);
        match kind {
            1 => {
                let star = self.named("ice");
                let gold = self.named("butter");
                let (y0, y1) = (base_y, base_y + 24.max(h));
                for wy in y0..y1 {
                    for px in 0..w {
                        let sx = ((px + scroll) % wm + w) % w;
                        let hv = hash(sx, wy + 4096, 137 + seed * 19);
                        if hv > 0.9965 {
                            self.c.plot(px - ox, wy, z, star.l, part);
                        } else if hv > 0.9942 {
                            self.c.plot(px - ox, wy, z, gold.l, part);
                        } else if hv > 0.9915 && ((px + wy) & 1) == 0 {
                            self.c.plot(px - ox, wy, z, mat.l, part);
                        }
                    }
                }
                return;
            }
            2 => {
                let band_h = 24.max(h);
                for dy in 0..band_h {
                    let wy = base_y + dy;
                    let fy = dy as f64 / band_h as f64;
                    let env = gm::sin(fy * std::f64::consts::PI);
                    for px in 0..w {
                        let sx = (((px + scroll) % wm + w) % w) as f64;
                        let wave = 0.5 + 0.32 * gm::sin(sx * 0.024 + seed as f64 * 1.7) + 0.18 * gm::cos(sx * 0.061 + fy * 4.2);
                        let v = env * wave;
                        let dith = (BAYER4[(dy & 3) as usize][(px & 3) as usize] / 16.0 - 0.5) * 0.28;
                        if v + dith > 0.68 {
                            self.c.plot(px - ox, wy, z, mat.l, part);
                        } else if v + dith > 0.46 {
                            self.c.plot(px - ox, wy, z, mat.m, part);
                        } else if v + dith > 0.28 {
                            self.c.plot(px - ox, wy, z, mat.d, part);
                        }
                    }
                }
                return;
            }
            3 => {
                let ring = self.named("butter");
                for i in 0..3 {
                    let r = (10 + (hash(i, seed, 211) * 8.max(h / 4) as f64) as i64) as f64;
                    let px = (hash(i, seed, 223) * (w - (r * 2.0) as i64) as f64) as i64 + r as i64;
                    let wx = ((px - scroll / 2) % wm + w) % w - ox;
                    let wy = base_y + (24.max(h) as f64 * (0.25 + 0.55 * hash(i, seed, 229))) as i64;
                    let pm = match i {
                        1 => self.named("coral"),
                        2 => self.named("ice"),
                        _ => mat,
                    };
                    self.c.fill_ellipse(wx as f64, wy as f64, r, r, z, pm, 0);
                    if i == 0 && r >= 12.0 {
                        let mut a = -180;
                        while a <= 180 {
                            let rad = a as f64 * std::f64::consts::PI / 180.0;
                            let rx = gm::cos(rad) * r * 1.75;
                            let ry = gm::sin(rad) * r * 0.35;
                            let tx = rx * 0.94 - ry * 0.34;
                            let ty = rx * 0.34 + ry * 0.94;
                            let rz = if gm::sin(rad) < 0.0 { z.wrapping_add(1) } else { z.wrapping_sub(1) };
                            self.c.plot(wx + round(tx), wy + round(ty), rz, ring.l, part);
                            a += 4;
                        }
                    }
                }
                return;
            }
            4 => {
                for px in 0..w {
                    let sx = px + scroll + seed * 31;
                    let wx = px - ox;
                    let f = 0.42 + 0.28 * gm::sin(sx as f64 * 0.045) + 0.18 * gm::cos(sx as f64 * 0.11) + 0.12 * gm::sin(sx as f64 * 0.23);
                    let col_h = (h as f64 * gm::max(0.0, f)) as i64;
                    for dy in 0..col_h {
                        let wy = base_y + dy;
                        let mut ink = mat.m;
                        if dy >= col_h - 2 {
                            ink = mat.l;
                        } else if hash(sx / 5, wy / 5, 79) < 0.22 {
                            ink = mat.s;
                        }
                        self.c.plot(wx, wy, z, ink, part);
                    }
                }
                return;
            }
            5 => {
                for px in 0..w {
                    let sx = px + scroll + seed * 29;
                    let wx = px - ox;
                    let f = 0.35
                        + 0.35 * gm::sin(sx as f64 * 0.035).abs()
                        + 0.25 * gm::pow_int(gm::max(0.0, gm::sin(sx as f64 * 0.09 + 1.1)), 3.0);
                    let col_h = (h as f64 * f) as i64;
                    self.column(wx, base_y, col_h, z, mat, part);
                }
                return;
            }
            _ => {}
        }
        for px in 0..w {
            let wx = px - ox;
            let sx = wx + scroll;
            let mut col_h = 0;
            match kind {
                6 => {
                    let f = (sx + seed * 37) as f64 / 48.0;
                    let tri = 1.0 - (gm::fmod(f.abs(), 2.0) - 1.0).abs();
                    col_h = (h as f64 * (0.35 + 0.65 * tri)) as i64;
                }
                7 => {
                    let blk = (sx + 4096 + seed * 13) / 22;
                    let bh = hash(blk, seed, 53);
                    col_h = (h as f64 * (0.35 + 0.65 * bh)) as i64;
                }
                8 => {
                    let f = gm::sin((sx + seed * 19) as f64 * 0.05) * gm::cos(sx as f64 * 0.023);
                    if f > 0.1 {
                        col_h = (h as f64 * f) as i64;
                    }
                }
                _ => {
                    let f = 0.5 + 0.35 * gm::sin((sx + seed * 23) as f64 * 0.025) + 0.15 * gm::cos(sx as f64 * 0.07);
                    col_h = (h as f64 * f) as i64;
                }
            }
            self.column(wx, base_y, col_h, z, mat, part);
        }
    }

    fn column(&mut self, wx: i64, base_y: i64, col_h: i64, z: i16, mat: Ramp, part: u16) {
        for dy in 0..col_h {
            let wy = base_y + dy;
            let mut ink = mat.m;
            if dy >= col_h - 2 {
                ink = mat.l;
            } else if dy < col_h / 3 {
                ink = mat.s;
            }
            self.c.plot(wx, wy, z, ink, part);
        }
    }

    fn define_hex(&mut self, name: &str, hex: &str) -> Ramp {
        self.pal.define(&Sym::of(name), Value::Hex(palette::parse_hex(hex)))
    }

    fn ground(&mut self, ground: &str, t: f64) {
        let ground = ground.trim().to_lowercase();
        if ground.is_empty() || ground == "none" {
            return;
        }
        let (w, h) = (self.c.w, self.c.h);
        if ground == "space" || ground == "nebula" {
            let bg = self.define_hex("_side_space_bg", "#0E0D1F");
            let bg2 = self.define_hex("_side_space_deep", "#171535");
            let neb = self.named("nebula");
            let mut accent = self.define_hex("_side_neb_acc", "#286C8C");
            if ground == "space" {
                accent = self.define_hex("_side_neb_pink", "#8A357A");
            }
            let star = self.named("ice");
            let gold = self.named("butter");
            let slow = (t * w as f64 * 0.25).floor() as i64;
            let mid = (t * w as f64 * 0.5).floor() as i64;
            let fast = (t * w as f64).floor() as i64;
            let wm = 1.max(w);
            for py in 0..h {
                let fy = py as f64 / 1.max(h) as f64;
                for px in 0..w {
                    let idx = (py * w + px) as usize;
                    if self.c.ink[idx] != 0 {
                        continue;
                    }
                    let fx = px as f64 / wm as f64;
                    let diag = (fy - 0.52) + (fx - 0.5) * 0.32;
                    let wave = 0.5 + 0.35 * gm::sin(px as f64 * 0.02 + py as f64 * 0.015) + 0.15 * gm::cos(px as f64 * 0.055);
                    let nval = gm::exp(-(diag * diag * 9.5)) * 0.85 + (wave - 0.5) * 0.42;
                    let dith = (BAYER4[(py & 3) as usize][(px & 3) as usize] / 16.0 - 0.5) * 0.22;
                    let v = nval + dith;
                    let mut ink = if v > 0.80 {
                        accent.m
                    } else if v > 0.54 {
                        neb.m
                    } else if v > 0.34 {
                        neb.d
                    } else if v > 0.20 {
                        bg2.m
                    } else {
                        bg.m
                    };
                    let h1 = hash((px + slow) % wm, py, 107);
                    if h1 > 0.9962 {
                        ink = star.l;
                    } else if h1 > 0.9928 && ((px + py) & 1) == 0 {
                        ink = star.s;
                    }
                    let h2 = hash((px + mid) % wm, py, 211);
                    if h2 > 0.9974 {
                        ink = gold.l;
                    } else if h2 > 0.9948 {
                        ink = star.m;
                    }
                    if hash((px + fast) % wm, py, 307) > 0.9983 {
                        ink = star.l;
                    }
                    self.c.ink[idx] = ink;
                    self.c.depth[idx] = -25000;
                }
            }
            return;
        }
        if ground == "deep_sea" || ground == "underwater" {
            let shallow = self.define_hex("_side_sea_sh", "#268CA6");
            let mid = self.define_hex("_side_sea_md", "#175E7D");
            let deep = self.define_hex("_side_sea_dp", "#0E3654");
            let abyss = self.define_hex("_side_sea_ab", "#092138");
            let ray = self.define_hex("_side_sea_ray", "#5CC2CE");
            let bubble = self.named("ice");
            let sway = gm::sin(t * 2.0 * std::f64::consts::PI) * 12.0;
            for py in 0..h {
                let fy = py as f64 / 1.max(h) as f64;
                for px in 0..w {
                    let idx = (py * w + px) as usize;
                    if self.c.ink[idx] != 0 {
                        continue;
                    }
                    let dith = (BAYER4[(py & 3) as usize][(px & 3) as usize] / 16.0 - 0.5) * 0.14;
                    let dv = fy + dith;
                    let mut ink = if dv < 0.24 {
                        shallow.m
                    } else if dv < 0.52 {
                        mid.m
                    } else if dv < 0.78 {
                        deep.m
                    } else {
                        abyss.m
                    };
                    let beam = gm::sin((px as f64 - py as f64 * 0.32 + sway) * 0.036) * gm::max(0.0, 1.0 - fy * 1.2);
                    if beam > 0.52 && ((px + py) & 1) == 0 {
                        ink = ray.m;
                    }
                    self.c.ink[idx] = ink;
                    self.c.depth[idx] = -25000;
                }
            }
            for i in 0..20 {
                let bx = (hash(i, 1, 823) * w as f64) as i64 % 1.max(w);
                let by = gm::fmod(hash(i, 2, 823) * h as f64 - t * h as f64 + h as f64 * 2.0, h as f64) as i64;
                if bx >= 0 && bx < w && by >= 0 && by < h && self.c.part[(by * w + bx) as usize] == 0 {
                    self.c.ink[(by * w + bx) as usize] = bubble.l;
                }
            }
            return;
        }
        let (mut mat, mut top, mut tex) = (self.named("earth"), self.named("rpg_green"), 0);
        match ground.as_str() {
            "stone" => {
                mat = self.named("stone");
                top = self.named("paving");
                tex = 2;
            }
            "dirt" => {
                mat = self.named("earth");
                top = self.named("earth");
            }
            "asphalt" => {
                mat = self.named("asphalt");
                top = self.named("stone");
            }
            _ => {}
        }
        let (ox, oy) = (self.c.ox, self.c.oy);
        for py in oy.max(0)..h {
            let wy = oy - py;
            for px in 0..w {
                let idx = (py * w + px) as usize;
                if self.c.ink[idx] != 0 {
                    continue;
                }
                let wx = px - ox;
                self.c.ink[idx] = if wy >= -2 {
                    if wy == 0 { top.l } else { top.m }
                } else {
                    Canvas::shade_tex(wx, wy, -4000, -4000, 4000, 0, mat, tex, false)
                };
                self.c.depth[idx] = -20000;
            }
        }
    }

    fn outline(&mut self, mode: &str, ink_sym: Option<&Sym>) {
        let mode = mode.trim().to_lowercase();
        if mode.is_empty() || mode == "none" {
            return;
        }
        let src_ink = self.c.ink.clone();
        let src_part = self.c.part.clone();
        let src_depth = self.c.depth.clone();
        let dark = match ink_sym {
            Some(s) => self.pal.mat(s).d,
            None => self.named("dark").d,
        };
        let (w, h) = (self.c.w, self.c.h);
        const DIRS: [(i64, i64); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
        for py in 0..h {
            for px in 0..w {
                let idx = (py * w + px) as usize;
                if src_ink[idx] != 0 {
                    continue;
                }
                let mut neigh: Ink = 0;
                let mut best: i16 = -32000;
                for (dx, dy) in DIRS {
                    let (nx, ny) = (px + dx, py + dy);
                    if nx < 0 || nx >= w || ny < 0 || ny >= h {
                        continue;
                    }
                    let n = (ny * w + nx) as usize;
                    if src_ink[n] != 0 && src_part[n] != 0 && src_depth[n] > -10000 && src_depth[n] > best {
                        best = src_depth[n];
                        neigh = src_ink[n];
                    }
                }
                if neigh == 0 {
                    continue;
                }
                match mode.as_str() {
                    "ink" => self.c.ink[idx] = dark,
                    "lit" | "selout" | "material" => self.c.ink[idx] = shift(neigh, 2),
                    _ => {}
                }
            }
        }
    }

    fn rgba(&self, time: &str, season: &str, lights_on: bool, t: f64) -> Vec<u8> {
        let time = {
            let s = time.trim().to_lowercase();
            if s.is_empty() { "day".to_string() } else { s }
        };
        let season = season.trim().to_lowercase();
        let (w, h) = (self.c.w, self.c.h);
        let mut out = vec![0u8; (w * h * 4) as usize];
        for py in 0..h {
            for px in 0..w {
                let idx = (py * w + px) as usize;
                let ink = self.c.ink[idx];
                if ink == 0 {
                    continue;
                }
                let Some(rgb) = self.pal.color(ink) else { continue };
                let mut col = [rgb[0], rgb[1], rgb[2], 255];
                col = match season.as_str() {
                    "autumn" => blend(col, [210, 130, 62], 0.14),
                    "winter" => blend(col, [195, 222, 248], 0.18),
                    "spring" => blend(col, [190, 242, 185], 0.08),
                    _ => col,
                };
                if !self.pal.is_glow(ink) {
                    col = match time.as_str() {
                        "dusk" => blend(col, [88, 54, 112], 0.28),
                        "night" => blend(col, [20, 28, 62], 0.56),
                        _ => col,
                    };
                }
                for lt in &self.c.lights {
                    if lt.always {
                        let f = fx_light(lt, px, py);
                        if f > 0.0 {
                            col = blend(col, self.pal.color(lt.ink).unwrap_or([0; 3]), f);
                        }
                    }
                }
                if lights_on && (time == "night" || time == "dusk") && !self.c.lights.is_empty() {
                    for lt in &self.c.lights {
                        if lt.always {
                            continue;
                        }
                        let mut r = lt.r;
                        if lt.anim == 1 {
                            r *= 0.90 + 0.14 * gm::sin(t * 6.0 * std::f64::consts::PI);
                        } else if lt.anim == 2 {
                            r *= 0.82 + 0.24 * gm::sin(t * 2.0 * std::f64::consts::PI);
                        }
                        let dist = hypot(px as f64 - lt.px, py as f64 - lt.py);
                        if dist < r {
                            let f = (1.0 - dist / r) * 0.45;
                            col = blend(col, self.pal.color(lt.ink).unwrap_or([0; 3]), f);
                        }
                    }
                }
                out[idx * 4..idx * 4 + 4].copy_from_slice(&col);
            }
        }
        self.add_halos(&mut out);
        out
    }

    fn fx_block(&mut self, m: &Model, n: &Node, st: &State, z: i16) {
        let t = st.t;
        let ev = |e: &Expr, def: f64| eval(e, t).unwrap_or(def);
        let (u, alive) = {
            let (mut a, mut b) = (0.0, 1.0);
            if let Some(Field::Pair(lo, hi)) = n.get(FX_AT) {
                a = ev(lo, 0.0);
                b = ev(hi, 1.0);
            }
            if b <= a || t < a || t > b { (0.0, false) } else { ((t - a) / (b - a), true) }
        };
        if !alive {
            return;
        }
        let curve = n.uint(FX_CURVE).unwrap_or(0);
        let fxv = |v: &Fx, u: f64, curve: u64, def: f64| -> f64 {
            match v {
                Fx::None => def,
                Fx::Plain(e) => ev(e, def),
                Fx::Span(lo, hi) => {
                    let (a, b) = (ev(lo, def), ev(hi, def));
                    a + (b - a) * ease(curve, u)
                }
            }
        };
        let arg = |i: usize, key: u8, def: f64| match n.fx_args().get(i) {
            Some(v) => fxv(v, u, curve, def),
            None => fxv(n.fx(key), u, curve, def),
        };
        let val = |key: u8, def: f64| fxv(n.fx(key), u, curve, def);
        let sd = self.seed + n.int(F_SEED);
        let part = self.c.next_part();
        let x = arg(0, FX_X, 0.0);
        let y = arg(1, FX_Y, 0.0);
        let scale = st.scale;
        let mat = |ctx: &mut Self, key: u8| -> Ramp { ctx.pal.mat(&m.syms[n.uint(key).unwrap_or(0) as usize]) };
        let dot = |c: &mut Canvas, x: f64, y: f64, size: i64, ink: Ink| {
            let (x0, y0) = (round(x) - size / 2, round(y) - size / 2);
            let mid = (size - 1) as f64 / 2.0;
            for dy in 0..size {
                for dx in 0..size {
                    if size >= 3 && hypot(dx as f64 - mid, dy as f64 - mid) > mid + 0.35 {
                        continue;
                    }
                    c.plot(x0 + dx, y0 + dy, z, ink, part);
                }
            }
        };
        match n.op {
            OP_BURST => {
                let ramp = mat(self, F_MAT);
                let core = if n.has(FX_CORE) { mat(self, FX_CORE) } else { ramp };
                let count = 1.max(256.min(val(FX_N, 16.0) as i64));
                let (speed, spread, dir) = (val(FX_SPEED, 40.0), val(FX_SPREAD, 360.0), val(FX_DIR, 0.0));
                let grav = val(FX_GRAVITY, 0.0);
                let streak = n.has(FX_STREAK);
                let sign = if st.tx(1.0) - st.tx(0.0) < 0.0 { -1.0 } else { 1.0 };
                for i in 0..count {
                    let (h1, h2, h3) = (hash(i, 1, sd), hash(i, 2, sd), hash(i, 3, sd));
                    let life = 0.6 + 0.4 * h3;
                    let pu = u / life;
                    if pu > 1.0 {
                        continue;
                    }
                    let ang = (dir + (h1 - 0.5) * spread) * std::f64::consts::PI / 180.0;
                    let dist = speed * (0.45 + 0.55 * h2) * ease(curve, pu);
                    let px = x + gm::cos(ang) * dist;
                    let py = y + gm::sin(ang) * dist - grav * pu * pu;
                    let size = 1.max(round(fxv(n.fx(FX_SIZE), pu, curve, 2.0) * scale));
                    let ramp = if i % 3 == 0 { core } else { ramp };
                    let ink = fx_tone(ramp, pu);
                    let (bx, by) = (st.tx(px), st.ty(py));
                    if streak {
                        let back = gm::min(dist, 5.0) * scale;
                        let mut k = 0.0;
                        while k <= back {
                            let sx = bx - gm::cos(ang) * k * sign;
                            let sy = by - gm::sin(ang) * k;
                            dot(&mut self.c, sx, sy, 1, fx_tone(ramp, pu + k / (back + 1.0) * 0.5));
                            k += 1.0;
                        }
                    }
                    dot(&mut self.c, bx, by, size, ink);
                }
            }
            OP_RING => {
                let ramp = mat(self, F_MAT);
                let r = val(FX_R, 12.0) * scale;
                let w = gm::max(1.0, val(FX_W, 2.0) * scale);
                let sq = val(FX_SQUASH, 1.0);
                let (cx, cy) = (st.tx(x), st.ty(y));
                let ink = fx_tone(ramp, u);
                let reach = (r + w).ceil() as i64;
                for dy in -reach..=reach {
                    for dx in -reach..=reach {
                        let d = hypot(dx as f64, dy as f64 / gm::max(0.1, sq));
                        if (d - r).abs() <= w / 2.0 {
                            self.c.plot(round(cx) + dx, round(cy) + dy, z, ink, part);
                        }
                    }
                }
            }
            OP_FLASH => {
                let ramp = mat(self, F_MAT);
                let r = val(FX_R, 30.0) * scale;
                let power = gm::max(0.0, gm::min(1.0, val(FX_POWER, 1.0)));
                self.c.lights.push(Light {
                    px: self.c.ox as f64 + st.tx(x),
                    py: self.c.oy as f64 - st.ty(y),
                    r,
                    ink: ramp.l,
                    anim: 0,
                    power,
                    always: true,
                });
            }
            OP_HALO => {
                let ramp = mat(self, F_MAT);
                self.c.halos.push(Halo {
                    px: self.c.ox as f64 + st.tx(x),
                    py: self.c.oy as f64 - st.ty(y),
                    r: val(FX_R, 12.0) * scale,
                    power: gm::max(0.0, gm::min(1.0, val(FX_POWER, 0.45))),
                    rim: gm::max(0.0, gm::min(1.0, val(FX_RIM, 0.0))),
                    ink: ramp.m,
                    on: 0,
                });
            }
            OP_TRAIL => {
                let ramp = mat(self, F_MAT);
                let (x2, y2) = (arg(2, FX_X2, 8.0), arg(3, FX_Y2, 0.0));
                let w = gm::max(1.0, val(FX_W, 2.0) * scale);
                let (ax, ay, bx, by) = (st.tx(x), st.ty(y), st.tx(x2), st.ty(y2));
                let steps = gm::max(1.0, hypot(bx - ax, by - ay).ceil());
                let mut k = 0.0;
                while k <= steps {
                    let f = k / steps;
                    let size = 1.max(round(w * (0.35 + 0.65 * f)));
                    dot(&mut self.c, ax + (bx - ax) * f, ay + (by - ay) * f, size, fx_tone(ramp, (1.0 - f) * 0.95));
                    k += 1.0;
                }
            }
            OP_BALL => {
                let ramp = mat(self, F_MAT);
                let core = if n.has(FX_CORE) { mat(self, FX_CORE) } else { ramp };
                let r = gm::max(1.0, val(FX_R, 10.0) * scale);
                let erode = fxv(n.fx(FX_ERODE), u, 1, gm::max(0.0, u - 0.35) / 0.65);
                let rise = val(FX_RISE, 0.0) * scale * u;
                let (cx, cy) = (st.tx(x), st.ty(y) + rise);
                let cell = gm::max(2.0, r / 3.0);
                let reach = (r * 1.35).ceil() as i64;
                for dy in -reach..=reach {
                    for dx in -reach..=reach {
                        let d = hypot(dx as f64, dy as f64) / r;
                        if d > 1.35 {
                            continue;
                        }
                        let nz = 0.65 * fx_noise(dx as f64 / cell, dy as f64 / cell - u * 1.5, sd)
                            + 0.35 * fx_noise(dx as f64 / cell * 2.3 + 7.0, dy as f64 / cell * 2.3 - u * 3.0, sd + 1);
                        let dens = 1.0 - d + (nz - 0.5) * (0.8 + erode * 0.8);
                        if dens <= erode * 1.45 {
                            continue;
                        }
                        let heat = (dens - erode * 1.45) / gm::max(0.05, 1.0 - erode * 0.7);
                        let ink = if heat > 0.62 && u < 0.6 {
                            fx_tone(core, 0.0)
                        } else if heat > 0.62 {
                            fx_tone(ramp, 0.25)
                        } else if heat > 0.3 {
                            fx_tone(ramp, 0.25 + u * 0.4)
                        } else {
                            fx_tone(ramp, 0.55 + u * 0.45)
                        };
                        self.c.plot(round(cx) + dx, round(cy) + dy, z, ink, part);
                    }
                }
            }
            OP_SHARDS => {
                let ramp = mat(self, F_MAT);
                let count = 1.max(64.min(val(FX_N, 8.0) as i64));
                let (speed, grav, spin) = (val(FX_SPEED, 40.0), val(FX_GRAVITY, 30.0), val(FX_SPIN, 2.0));
                for i in 0..count {
                    let (h1, h2, h3) = (hash(i, 4, sd), hash(i, 5, sd), hash(i, 6, sd));
                    let ang = h1 * 2.0 * std::f64::consts::PI;
                    let dist = speed * (0.4 + 0.6 * h2) * ease(curve, u);
                    let px = x + gm::cos(ang) * dist;
                    let py = y + gm::sin(ang) * dist - grav * u * u;
                    let sz = gm::max(1.5, fxv(n.fx(FX_SIZE), u, curve, 3.0) * (0.6 + 0.6 * h3));
                    let rot = (h3 * 2.0 + spin * u) * 2.0 * std::f64::consts::PI;
                    let mut pts = [[0.0; 2]; 3];
                    for (k, p) in pts.iter_mut().enumerate() {
                        let a = rot + k as f64 * 2.2 + h2 * 0.6;
                        *p = [st.tx(px + gm::cos(a) * sz), st.ty(py + gm::sin(a) * sz * 0.8)];
                    }
                    self.c.fill_poly(&pts, z, ramp, 0);
                }
            }
            _ => {}
        }
    }
}

// Backdrops and halos: backdrop.go and the end of fx.go.

/// What a star field does besides where it is: `twinkle`, `cross`, `glow` and `speed` of `drawStars`.
struct Twinkle {
    twinkle: f64,
    cross: f64,
    glow: f64,
    speed: f64,
}

/// `starDepth`: each depth's share of the brightness and how fast it drifts.
const STAR_DEPTH: [(f64, f64); 3] = [(0.55, 0.25), (0.8, 0.5), (1.0, 1.0)];

/// `floorGround`: whether a ground draws a floor strip below y=0, not nothing or a backdrop over the whole canvas.
fn floor_ground(ground: &str) -> bool {
    !matches!(ground.trim().to_lowercase().as_str(), "" | "none" | "space" | "nebula" | "deep_sea" | "underwater")
}

/// `haloSteps`.
const HALO_STEPS: f64 = 4.0;

/// `addLight`: a + b·s for one channel, no more than 255.
fn add_light(a: u8, b: u8, s: f64) -> u8 {
    let v = a as f64 + b as f64 * s;
    if v > 255.0 { 255 } else { (v + 0.5) as u8 }
}

impl Canvas {
    /// `drawStars`.
    #[allow(clippy::too_many_arguments)]
    fn draw_stars(&mut self, top: i64, rows: i64, n: i64, z: i16, mat: Ramp, accent: Ramp, o: Twinkle, seed: i64, t: f64) {
        let w = self.w;
        if rows <= 0 || w <= 0 {
            return;
        }
        for i in 0..n {
            let (hx, hy, hl) = (hash(i, 11, seed), hash(i, 12, seed), hash(i, 13, seed));
            let (hc, hp, hk, hs) = (hash(i, 14, seed), hash(i, 15, seed), hash(i, 16, seed), hash(i, 17, seed));
            let d = if hl > 0.82 {
                2
            } else if hl > 0.5 {
                1
            } else {
                0
            };
            let scroll = whole((t * o.speed * w as f64 * STAR_DEPTH[d].1).floor());
            let px = (((hx * w as f64) as i64 - scroll) % w + w) % w;
            let py = top + (hy * rows as f64) as i64;
            let beat = 1.0 + (hk * 3.0).floor();
            let tw = 1.0 - o.twinkle * 0.45 * (1.0 - gm::sin(2.0 * std::f64::consts::PI * (beat * t + hp)));
            let b = tw * STAR_DEPTH[d].0;
            if !(b >= 0.22) {
                continue;
            }
            let ramp = if d > 0 && hc > 0.75 { accent } else { mat };
            let (wx, wy) = (px - self.ox, self.oy - py);
            self.plot(wx, wy, z, fx_tone(ramp, 1.0 - b), 0);
            if d == 2 && hs < o.cross && tw > 0.7 {
                let arm = fx_tone(ramp, 1.4 - b);
                self.plot(wx - 1, wy, z, arm, 0);
                self.plot(wx + 1, wy, z, arm, 0);
                self.plot(wx, wy - 1, z, arm, 0);
                self.plot(wx, wy + 1, z, arm, 0);
                if tw > 0.92 {
                    let tip = fx_tone(ramp, 1.6 - b);
                    self.plot(wx - 2, wy, z, tip, 0);
                    self.plot(wx + 2, wy, z, tip, 0);
                    self.plot(wx, wy - 2, z, tip, 0);
                    self.plot(wx, wy + 2, z, tip, 0);
                }
            }
            if d > 0 && tw > 0.88 && o.glow > 0.0 {
                let (power, on) = (gm::min(1.0, o.glow), fx_tone(ramp, 1.0 - b));
                self.halos.push(Halo { px: px as f64, py: py as f64, r: 2.0, power, rim: 0.0, ink: ramp.m, on });
            }
        }
    }
}

impl Canvas {
    /// `facing`: whether the drawn pixel px,py is an edge that faces the point lx,ly.
    fn facing(&self, px: i64, py: i64, lx: f64, ly: f64) -> bool {
        let (dx, dy) = (lx - px as f64, ly - py as f64);
        let (adx, ady) = (dx.abs(), dy.abs());
        let z = self.depth[(py * self.w + px) as usize];
        let open = |x: i64, y: i64| {
            if x < 0 || y < 0 || x >= self.w || y >= self.h {
                return false;
            }
            let q = (y * self.w + x) as usize;
            self.part[q] == 0 || self.depth[q] < z
        };
        let sign = |v: f64| if v < 0.0 { -1 } else { 1 };
        if adx > 0.0 && adx >= ady * 0.25 && open(px + sign(dx), py) {
            return true;
        }
        ady > 0.0 && ady >= adx * 0.25 && open(px, py + sign(dy))
    }
}

impl Ctx<'_> {
    /// `band`: the rows of a sky or a star field.
    fn band(&self, n: &Node, st: &State) -> (i64, i64) {
        let mut y0 = self.c.oy - (self.c.h - 1);
        if self.c.floor {
            y0 = y0.max(1);
        }
        if let Some(e) = n.expr(F_Y) {
            y0 = whole(st.ty(eval(e, st.t).unwrap_or(0.0)));
        }
        let mut rows = self.c.oy - y0 + 1;
        if let Some(e) = n.expr(F_H) {
            rows = whole(eval(e, st.t).unwrap_or(0.0) * st.scale);
        }
        (self.c.oy - (y0 + rows - 1), rows)
    }

    /// `applySkies`: each sky on the pixels nothing covers, a row's place between two stops decided per pixel by
    /// the ordered dither.
    fn apply_skies(&mut self) {
        let (w, h) = (self.c.w, self.c.h);
        let skies = std::mem::take(&mut self.c.skies);
        for s in &skies {
            if s.stops.is_empty() || s.rows <= 0 {
                continue;
            }
            let segs = s.stops.len() - 1;
            for py in 0.max(s.top)..h.min(s.top + s.rows) {
                let (mut a, mut b, mut frac) = (s.stops[0], s.stops[0], 0.0);
                if segs > 0 {
                    let u = (py - s.top) as f64 / 1.max(s.rows - 1) as f64 * segs as f64;
                    let i = (segs - 1).min(u.floor() as usize);
                    (a, b, frac) = (s.stops[i], s.stops[i + 1], u - i as f64);
                }
                for px in 0..w {
                    let idx = (py * w + px) as usize;
                    if self.c.ink[idx] != 0 {
                        continue;
                    }
                    let th = (FX_BAYER[((py & 3) * 4 + (px & 3)) as usize] + 0.5) / 16.0;
                    self.c.ink[idx] = if frac > th { b } else { a };
                    self.c.depth[idx] = -25000;
                }
            }
        }
        self.c.skies = skies;
    }

    /// `addHalos`: the light of the halos added to the picture, in the order they were set.
    fn add_halos(&self, out: &mut [u8]) {
        let (w, h) = (self.c.w, self.c.h);
        for hl in &self.c.halos {
            if !(hl.r > 0.0 && (hl.power > 0.0 || hl.rim > 0.0)) || !hl.px.is_finite() || !hl.py.is_finite() {
                continue;
            }
            if hl.on != 0 {
                let (cx, cy) = (hl.px as i64, hl.py as i64);
                if cx < 0 || cy < 0 || cx >= w || cy >= h || self.c.ink[(cy * w + cx) as usize] != hl.on {
                    continue;
                }
            }
            let lc = self.pal.color(hl.ink).unwrap_or([0; 3]);
            let x0 = gm::min(w as f64, gm::max(0.0, (hl.px - hl.r).floor())) as i64;
            let x1 = gm::max(-1.0, gm::min((w - 1) as f64, (hl.px + hl.r).ceil())) as i64;
            let y0 = gm::min(h as f64, gm::max(0.0, (hl.py - hl.r).floor())) as i64;
            let y1 = gm::max(-1.0, gm::min((h - 1) as f64, (hl.py + hl.r).ceil())) as i64;
            for py in y0..=y1 {
                for px in x0..=x1 {
                    let idx = (py * w + px) as usize;
                    if self.c.ink[idx] == 0 {
                        continue;
                    }
                    let d = hypot(px as f64 - hl.px, py as f64 - hl.py) / hl.r;
                    if d >= 1.0 {
                        continue;
                    }
                    let th = (FX_BAYER[((py & 3) * 4 + (px & 3)) as usize] + 0.5) / 16.0;
                    let mut s = 0.0;
                    if hl.power > 0.0 {
                        let f = 1.0 - d;
                        let step = (f * f * HALO_STEPS + (0.25 + th * 0.5)).floor();
                        if step > 0.0 {
                            s = hl.power * step / HALO_STEPS;
                        }
                    }
                    if hl.rim > 0.0
                        && self.c.part[idx] != 0
                        && (d < 0.7 || (d - 0.7) / 0.3 < th)
                        && self.c.facing(px, py, hl.px, hl.py)
                    {
                        s += hl.rim;
                    }
                    if s <= 0.0 {
                        continue;
                    }
                    for (ch, &l) in lc.iter().enumerate() {
                        out[idx * 4 + ch] = add_light(out[idx * 4 + ch], l, s);
                    }
                }
            }
        }
    }
}

fn opaque_bounds(rgba: &[u8], w: i64, h: i64, pad: i64) -> (i64, i64, i64, i64) {
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if rgba[((y * w + x) * 4 + 3) as usize] > 0 {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x + 1);
                max_y = max_y.max(y + 1);
            }
        }
    }
    if max_x <= min_x || max_y <= min_y {
        return (0, 0, w, h);
    }
    (0.max(min_x - pad), 0.max(min_y - pad), w.min(max_x + pad), h.min(max_y + pad))
}

const OUTLINES: [&str; 5] = ["lit", "selout", "ink", "material", "none"];
const GROUNDS: [&str; 9] = ["none", "grass", "stone", "dirt", "asphalt", "space", "nebula", "deep_sea", "underwater"];
const TIMES: [&str; 3] = ["day", "dusk", "night"];
const SEASONS: [&str; 4] = ["summer", "spring", "autumn", "winter"];

fn named(list: &[&'static str], code: u8) -> &'static str {
    list.get(code as usize).copied().unwrap_or(list[0])
}

impl Model {
    /// Draws the model: `side.Eval` in Go.
    pub fn render(&self, opts: &RenderOpts) -> Render {
        let doc_ramps = match self.ramps {
            0 => "",
            2 => "lit",
            3 => "hsv",
            _ => "cozy",
        };
        let mut ramps = first_non_empty(&[&opts.ramps, doc_ramps, "cozy"]);
        let outline = first_non_empty(&[&opts.outline, named(&OUTLINES, self.outline), "lit"]);
        if outline == "lit" && opts.ramps.is_empty() && doc_ramps.is_empty() {
            ramps = "lit";
        }
        let mut pal = Palette::new(Mode::of(ramps));
        for (k, v) in &opts.palette {
            let name = Sym::of(k);
            let v = v.trim();
            if v.starts_with('#') {
                pal.define(&name, Value::Hex(palette::parse_hex(v)));
            } else {
                pal.define(&name, Value::Name(&Sym::of(v)));
            }
        }
        let (w, h) = (self.canvas.0 as i64, self.canvas.1 as i64);
        let n = (w * h) as usize;
        let c = Canvas {
            w,
            h,
            ox: self.origin.0 as i64,
            oy: self.origin.1 as i64,
            ink: vec![0; n],
            depth: vec![-32000; n],
            part: vec![0; n],
            part_id: 0,
            lights: vec![],
            skies: vec![],
            halos: vec![],
            floor: false,
        };
        let mut ctx = Ctx { c, pal, seed: self.seed, resolve: opts.resolve };
        ctx.define_palette(self);
        let mut anim = opts.anim.trim().to_lowercase();
        if anim.is_empty() {
            if let Some(a) = self.anims.first() {
                anim = a.clone();
            }
        }
        let st = State { off_x: 0.0, off_y: 0.0, base_z: 0, flip: false, scale: 1.0, anim, t: opts.t };
        let ground = first_non_empty(&[&opts.ground, named(&GROUNDS, self.ground), "none"]);
        ctx.c.floor = floor_ground(ground);
        ctx.exec(self, &self.nodes, &st, 0);

        ctx.outline(outline, self.outline_ink.map(|i| &self.syms[i]));
        ctx.ground(ground, opts.t);
        ctx.apply_skies();
        let time = first_non_empty(&[&opts.time, named(&TIMES, self.time), "day"]);
        let season = first_non_empty(&[&opts.season, named(&SEASONS, self.season), "summer"]);
        let lights_on = opts.lights.or(self.lights).unwrap_or(true);
        let mut rgba = ctx.rgba(time, season, lights_on, opts.t);
        let (mut ax, mut ay) = (ctx.c.ox, ctx.c.oy);
        let (mut iw, mut ih) = (w, h);
        if opts.flip {
            let mut out = vec![0u8; rgba.len()];
            for y in 0..h {
                for x in 0..w {
                    let s = ((y * w + x) * 4) as usize;
                    let d = ((y * w + (w - 1 - x)) * 4) as usize;
                    out[d..d + 4].copy_from_slice(&rgba[s..s + 4]);
                }
            }
            rgba = out;
            ax = w - 1 - ax;
        }
        let backdrop = matches!(ground, "space" | "nebula" | "deep_sea" | "underwater");
        if opts.crop && !backdrop && !self.scene {
            let pad = if opts.pad <= 0 { 2 } else { opts.pad as i64 };
            let (x0, y0, x1, y1) = opaque_bounds(&rgba, w, h, pad);
            if x1 > x0 && y1 > y0 {
                let (cw, ch) = (x1 - x0, y1 - y0);
                let mut out = vec![0u8; (cw * ch * 4) as usize];
                for y in 0..ch {
                    let s = (((y0 + y) * w + x0) * 4) as usize;
                    let d = ((y * cw) * 4) as usize;
                    out[d..d + (cw * 4) as usize].copy_from_slice(&rgba[s..s + (cw * 4) as usize]);
                }
                rgba = out;
                iw = cw;
                ih = ch;
                ax -= x0;
                ay -= y0;
            }
        }
        Render {
            image: Image { w: iw as u32, h: ih as u32, rgba },
            anchor_x: ax as i32,
            anchor_y: ay as i32,
            full_w: w as u32,
            full_h: h as u32,
            full_ox: ctx.c.ox as i32,
            full_oy: ctx.c.oy as i32,
            lights: ctx.c.lights.len(),
        }
    }
}
