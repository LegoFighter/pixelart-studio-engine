//! A picture that knows how near each of its pixels is (`gfx.depth`): the world of a game seen 2 to 1 from a corner,
//! put together from flat faces, round slices and upright cards in any order, the nearer covering the further. What a
//! game draws into it are inks, numbers it gives colours to when the picture is shown, so the hour, the weather or a
//! season is another table of colours and nothing is drawn again. Lines are laid by rule, where one thing stands before
//! another and where two sides of one piece meet.
//!
//! An ink is a material and a tone: `material * 8 + tone`, the tones 0 lit, 1 its own, 2 shade, 3 deep and 4 the line's;
//! 0 is nothing. A face's `step` moves the first four up or down, so the sun is said once, by the way a face looks.

/// The tones of a material that a step moves within, and the line's.
const DEEP: i32 = 3;
const LINE: u16 = 4;
/// How much nearer something has to stand for a line to be laid on what is behind it.
const JUMP: f64 = 2.5;

/// An ink a few tones further into the shade (or up into the light); nothing and lines stay.
#[inline]
pub fn shifted(ink: u16, step: i32) -> u16 {
    let tone = (ink & 7) as i32;
    if step == 0 || ink == 0 || tone > DEEP { ink } else { (ink & !7) | (tone + step).clamp(0, DEEP) as u16 }
}

/// A flat picture of inks, its first row the lowest, as a wall counts up.
pub struct Inks {
    pub w: i32,
    pub h: i32,
    pub ink: Vec<u16>,
}

impl Inks {
    pub fn new(w: i32, h: i32) -> Inks {
        Inks { w, h, ink: vec![0; w as usize * h as usize] }
    }

    #[inline]
    pub fn get(&self, u: i32, v: i32) -> u16 {
        if u < 0 || v < 0 || u >= self.w || v >= self.h { 0 } else { self.ink[(v * self.w + u) as usize] }
    }

    #[inline]
    pub fn put(&mut self, u: i32, v: i32, ink: u16) {
        if u >= 0 && v >= 0 && u < self.w && v < self.h {
            self.ink[(v * self.w + u) as usize] = ink;
        }
    }

    pub fn fill(&mut self, u: i32, v: i32, w: i32, h: i32, ink: u16) {
        let (u0, u1) = (u.max(0), u.saturating_add(w).min(self.w));
        for y in v.max(0)..v.saturating_add(h).min(self.h) {
            if u0 < u1 {
                self.ink[(y * self.w + u0) as usize..(y * self.w + u1) as usize].fill(ink);
            }
        }
    }

    /// The rows v0 up to v1 of another sheet with its corner at u, v; what is nothing there leaves what is here.
    pub fn paste(&mut self, from: &Inks, u: i32, v: i32, v0: i32, v1: i32) {
        for y in v0.max(0)..v1.min(from.h) {
            for x in 0..from.w {
                let k = from.ink[(y * from.w + x) as usize];
                if k != 0 {
                    self.put(u.saturating_add(x), v.saturating_add(y), k);
                }
            }
        }
    }
}

/// Which lines a piece gets where two of its faces meet: every face is a side of its own, all drawn now are one side,
/// or none that counts.
#[derive(Clone, Copy, PartialEq)]
pub enum Edges {
    All,
    One,
    None,
}

/// A flat face: from `p`, `la` steps along `a` and `lb` steps along `b`, measured from where its thing stands.
pub struct Face {
    pub p: [f64; 3],
    pub a: [f64; 3],
    pub b: [f64; 3],
    pub la: f64,
    pub lb: f64,
    pub step: i32,
    /// only these columns of the picture, the second one no more; from another than column 0 it goes on with the face
    /// drawn before, so a face drawn from left to right in several calls is the face drawn in one
    pub columns: Option<[i32; 2]>,
}

/// A round slice lying flat, its middle at `p`.
pub struct Slice {
    pub p: [f64; 3],
    pub r: f64,
    pub step: i32,
    /// shaded by the side it looks to: lit on the picture's left, a tone down on its right
    pub round: bool,
}

pub struct Depth {
    pub w: i32,
    pub h: i32,
    /// where the world's 0, 0, 0 lies in the picture, and how many of its pixels one of the world's is
    pub ox: f64,
    pub oy: f64,
    pub scale: f64,
    pub ink: Vec<u16>,
    /// how near each pixel is: x + y + z of the place it shows
    pub near: Vec<f32>,
    /// the thing each belongs to, 0 the ground
    pub thing: Vec<u16>,
    /// the piece of its thing (0: settled, no line is laid on it any more), the side of the piece, and how that side is
    /// turned from the sun; empty once the picture is settled
    part: Vec<u16>,
    facet: Vec<u16>,
    turn: Vec<i8>,
    /// what is drawn now
    pub now: u16,
    pub at: [f64; 3],
    pub edges: Edges,
    /// nothing is drawn higher over the thing's own foot than this
    pub ceiling: f64,
    /// round things count at least as near as an upright card standing here
    pub ahead: Option<f64>,
    parts: u16,
    facets: u16,
    /// a box for each thing drawn since the picture was cleared or copied into
    touched: Vec<[i32; 4]>,
}

impl Depth {
    pub fn new(w: i32, h: i32) -> Depth {
        let n = w as usize * h as usize;
        Depth {
            w,
            h,
            ox: 0.0,
            oy: 0.0,
            scale: 1.0,
            ink: vec![0; n],
            near: vec![f32::NEG_INFINITY; n],
            thing: vec![0; n],
            part: vec![0; n],
            facet: vec![0; n],
            turn: vec![0; n],
            now: 0,
            at: [0.0; 3],
            edges: Edges::All,
            ceiling: f64::INFINITY,
            ahead: None,
            parts: 0,
            facets: 0,
            touched: vec![],
        }
    }

    /// How many bytes a pixel of a picture takes, with its pieces and settled.
    pub const BYTES: usize = 13;
    pub const SETTLED: usize = 8;

    pub fn settled(&self) -> bool {
        self.part.is_empty()
    }

    /// Nothing everywhere, ready to be drawn into.
    pub fn clear(&mut self) {
        let n = self.ink.len();
        self.ink.fill(0);
        self.near.fill(f32::NEG_INFINITY);
        self.thing.fill(0);
        self.part.clear();
        self.part.resize(n, 0);
        self.facet.clear();
        self.facet.resize(n, 0);
        self.turn.clear();
        self.turn.resize(n, 0);
        self.start();
    }

    fn start(&mut self) {
        (self.parts, self.facets, self.now, self.at) = (0, 0, 0, [0.0; 3]);
        (self.edges, self.ceiling, self.ahead) = (Edges::All, f64::INFINITY, None);
        self.touched.clear();
    }

    /// What is drawn from here on belongs to a thing standing at a place.
    pub fn begin(&mut self, thing: u16, at: [f64; 3]) {
        (self.now, self.at) = (thing, at);
        self.piece();
        self.touched.push([self.w, self.h, -1, -1]);
    }

    /// A new piece of the thing. (Past the last number the pieces go on from the first: two that far apart never meet.)
    pub fn piece(&mut self) {
        self.parts = self.parts.checked_add(1).unwrap_or(1);
    }

    /// Whether what is drawn from here on is one side; returns how it was.
    pub fn set_edges(&mut self, e: Edges) -> Edges {
        if self.edges == Edges::All && e == Edges::One {
            self.facets = self.facets.checked_add(1).unwrap_or(1);
        }
        std::mem::replace(&mut self.edges, e)
    }

    fn facet(&mut self) -> u16 {
        match self.edges {
            Edges::None => 0,
            Edges::One => self.facets,
            Edges::All => {
                self.facets = self.facets.checked_add(1).unwrap_or(1);
                self.facets
            }
        }
    }

    fn touch(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        if let Some(b) = self.touched.last_mut() {
            *b = [b[0].min(x0), b[1].min(y0), b[2].max(x1), b[3].max(y1)];
        }
    }

    /// Where a place of the world is in the picture.
    pub fn place(&self, x: f64, y: f64, z: f64) -> (f64, f64) {
        ((x - z) * self.scale + self.ox, ((x + z) / 2.0 - y + 0.5) * self.scale + self.oy)
    }

    #[inline]
    fn set(&mut self, i: usize, ink: u16, near: f64, facet: u16, turn: i32) {
        self.ink[i] = ink;
        self.near[i] = near as f32;
        self.thing[i] = self.now;
        self.part[i] = self.parts;
        self.facet[i] = facet;
        self.turn[i] = turn as i8;
    }

    /// Draws a face; the rule is asked for every pixel of it that shows, with the whole steps along a and b, and 0
    /// leaves the pixel as it is.
    pub fn face<E>(&mut self, f: &Face, mut ask: impl FnMut(i32, i32) -> Result<u16, E>) -> Result<(), E> {
        let (x0, ly, z0) = (f.p[0] + self.at[0], f.p[1], f.p[2] + self.at[2]);
        let y0 = ly + self.at[1];
        let (a, b, la, lb, k) = (f.a, f.b, f.la, f.lb, self.scale);
        let (ox, oy) = ((x0 - z0) * k + self.ox, ((x0 + z0) / 2.0 - y0 + 0.5) * k + self.oy);
        let (ax, ay) = ((a[0] - a[2]) * k, ((a[0] + a[2]) / 2.0 - a[1]) * k);
        let (bx, by) = ((b[0] - b[2]) * k, ((b[0] + b[2]) / 2.0 - b[1]) * k);
        let det = ax * by - ay * bx;
        if self.settled() || !(det.abs() >= 1e-6) || !(la > 0.0) || !(lb > 0.0) {
            return Ok(());
        }
        let low = |p: f64, q: f64| 0f64.min(p).min(q).min(p + q);
        let high = |p: f64, q: f64| 0f64.max(p).max(q).max(p + q);
        let min_x = (ox + low(ax * la, bx * lb)).floor().max(0.0) as i32;
        let max_x = (ox + high(ax * la, bx * lb)).ceil().min((self.w - 1) as f64) as i32;
        let min_y = (oy + low(ay * la, by * lb)).floor().max(0.0) as i32;
        let max_y = (oy + high(ay * la, by * lb)).ceil().min((self.h - 1) as f64) as i32;
        if min_x > max_x || min_y > max_y {
            return Ok(());
        }
        let [first, end] = f.columns.unwrap_or([0, self.w]);
        self.touch(min_x, min_y, max_x, max_y);
        let (c0, ca, cb) = (x0 + y0 + z0, a[0] + a[1] + a[2], b[0] + b[1] + b[2]);
        let facet = if first > 0 && self.edges == Edges::All { self.facets } else { self.facet() };
        let top = self.ceiling;
        if ly + low(a[1] * la, b[1] * lb) > top {
            return Ok(());
        }
        for py in min_y..=max_y {
            let dy = py as f64 + 0.5 - oy;
            // (only the stretch of the row the face can lie in: where u and v each cross their two ends, a pixel to spare)
            let (mut from, mut to) = (min_x as f64, max_x as f64);
            for (per, at0, end) in [(by / det, (-dy * bx) / det, la), (-ay / det, (ax * dy) / det, lb)] {
                if per.abs() > 1e-9 {
                    let (p, q) = (-at0 / per + ox - 0.5, (end - at0) / per + ox - 0.5);
                    from = from.max(p.min(q).floor() - 1.0);
                    to = to.min(p.max(q).ceil() + 1.0);
                } else if at0 < -1e-6 || at0 >= end + 1e-6 {
                    to = -1.0;
                }
            }
            for px in (from as i32).max(first)..=(to as i32).min(end - 1) {
                let dx = px as f64 + 0.5 - ox;
                let (u, v) = ((dx * by - dy * bx) / det, (ax * dy - ay * dx) / det);
                if u < 0.0 || u >= la || v < 0.0 || v >= lb {
                    continue;
                }
                let c = c0 + u * ca + v * cb;
                let i = (py * self.w + px) as usize;
                if c < self.near[i] as f64 - 0.001 || ly + u * a[1] + v * b[1] > top {
                    continue;
                }
                let ink = ask(u as i32, v as i32)?;
                if ink != 0 {
                    self.set(i, shifted(ink, f.step), c, facet, f.step);
                }
            }
        }
        Ok(())
    }

    /// Draws a round slice; the rule is asked with where a pixel lies from its middle, -1 to 1 across the picture.
    pub fn slice<E>(&mut self, s: &Slice, mut ask: impl FnMut(f64, f64) -> Result<u16, E>) -> Result<(), E> {
        let (x, z, y) = (s.p[0] + self.at[0], s.p[2] + self.at[2], s.p[1] + self.at[1]);
        let a = s.r * std::f64::consts::SQRT_2 * self.scale;
        let (cx, cy) = self.place(x, y, z);
        let min_x = (cx - a).floor().max(0.0) as i32;
        let max_x = (cx + a).ceil().min((self.w - 1) as f64) as i32;
        let min_y = (cy - a / 2.0).floor().max(0.0) as i32;
        let max_y = (cy + a / 2.0).ceil().min((self.h - 1) as f64) as i32;
        let facet = self.facet();
        if self.settled() || !(a > 0.0) || min_x > max_x || min_y > max_y || s.p[1] > self.ceiling {
            return Ok(());
        }
        self.touch(min_x, min_y, max_x, max_y);
        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let (nx, ny) = ((px as f64 + 0.5 - cx) / a, (py as f64 + 0.5 - cy) / (a / 2.0));
                let far = nx * nx + ny * ny;
                if far > 1.0 {
                    continue;
                }
                let mut c = x + z + y + 2.0 * (py as f64 + 0.5 - cy) / self.scale;
                if let Some(ahead) = self.ahead {
                    c = c.max(ahead + 0.5 - (py as f64 + 0.5 - self.oy) / self.scale);
                }
                let i = (py * self.w + px) as usize;
                if c < self.near[i] as f64 - 0.001 {
                    continue;
                }
                let ink = ask(nx, ny)?;
                if ink == 0 {
                    continue;
                }
                let side = if s.round { nx / if far > 0.0 { far.sqrt() } else { 1.0 } } else { 0.0 };
                let step = s.step + if side < -0.45 { -1 } else { (side > 0.5) as i32 };
                self.set(i, shifted(ink, step), c, facet, if s.round { 0 } else { s.step });
            }
        }
        Ok(())
    }

    /// Lays the lines into everything that is not settled: on the further pixel where one thing stands before another or
    /// on the ground, in the line of the nearer; where one piece of a thing stands before another, in the nearer's deep
    /// tone; and where two sides of a piece meet, on the one turned further from the sun. `grounds`: things up to this
    /// number are ground, with no line between them.
    pub fn lines(&mut self, grounds: u16) {
        if self.settled() {
            return;
        }
        let (w, h) = (self.w, self.h);
        let kind = |t: u16| if t <= grounds { 0 } else { t };
        let mut laid: Vec<(usize, u16, f32)> = vec![];
        for b in &self.touched {
            for y in (b[1] - 1).max(0)..=(b[3] + 1).min(h - 1) {
                for x in (b[0] - 1).max(0)..=(b[2] + 1).min(w - 1) {
                    let i = (y * w + x) as usize;
                    if self.ink[i] == 0 {
                        continue;
                    }
                    let (p, t) = (self.part[i], kind(self.thing[i]));
                    for n in 0..4 {
                        let q = match n {
                            0 if y + 1 < h => i + w as usize,
                            1 if y > 0 => i - w as usize,
                            2 if x > 0 => i - 1,
                            3 if x + 1 < w => i + 1,
                            _ => continue,
                        };
                        let pq = self.part[q];
                        if self.ink[q] == 0 || (p == 0 && pq == 0) {
                            continue;
                        }
                        if pq == p {
                            let (f, g) = (self.facet[i], self.facet[q]);
                            if f != 0 && g != 0 && f != g && self.turn[i] > self.turn[q] {
                                laid.push((i, (self.ink[i] & !7) | DEEP as u16, self.near[i]));
                                break;
                            }
                            continue;
                        }
                        let tq = kind(self.thing[q]);
                        if tq == 0 || !(t == 0 || self.near[q] as f64 > self.near[i] as f64 + JUMP) {
                            continue;
                        }
                        laid.push(if tq != t { (i, (self.ink[q] & !7) | LINE, self.near[i].max(self.near[q])) } else { (i, (self.ink[q] & !7) | DEEP as u16, self.near[q]) });
                        break;
                    }
                }
            }
        }
        for (i, ink, near) in laid {
            (self.ink[i], self.near[i]) = (ink, near);
        }
    }

    /// The picture is done with: its pieces are forgotten (it takes less room), and no line is laid on it any more.
    pub fn settle(&mut self) {
        (self.part, self.facet, self.turn, self.touched) = (vec![], vec![], vec![], vec![]);
    }

    /// Another picture with its corner at x, y here. `over`: only where it is as near as what is here, its pieces
    /// staying pieces (a thing drawn once and set into many pictures, `add` nearer than it was drawn, as the thing
    /// `now`); else all of it takes the place of what is here, as something settled.
    pub fn paste(&mut self, from: &Depth, x: i32, y: i32, over: Option<f32>) {
        let (x0, x1) = (x.max(0), x.saturating_add(from.w).min(self.w));
        let (y0, y1) = (y.max(0), y.saturating_add(from.h).min(self.h));
        if x0 >= x1 || y0 >= y1 || (over.is_some() && self.settled()) {
            return;
        }
        let n = (x1 - x0) as usize;
        let Some(add) = over else {
            let pieces = !self.settled();
            for qy in y0..y1 {
                let (to, at) = ((qy * self.w + x0) as usize, ((qy - y) * from.w + x0 - x) as usize);
                self.ink[to..to + n].copy_from_slice(&from.ink[at..at + n]);
                self.near[to..to + n].copy_from_slice(&from.near[at..at + n]);
                self.thing[to..to + n].copy_from_slice(&from.thing[at..at + n]);
                if pieces {
                    self.part[to..to + n].fill(0);
                    self.facet[to..to + n].fill(0);
                }
            }
            return;
        };
        self.touch(x0, y0, x1 - 1, y1 - 1);
        let (parts, facets) = (self.parts, self.facets);
        for qy in y0..y1 {
            let (to, at) = ((qy * self.w + x0) as usize, ((qy - y) * from.w + x0 - x) as usize);
            for j in 0..n {
                let (i, k) = (to + j, at + j);
                let c = from.near[k] + add;
                if from.ink[k] == 0 || (c as f64) < self.near[i] as f64 - 0.001 {
                    continue;
                }
                (self.ink[i], self.near[i], self.thing[i]) = (from.ink[k], c, self.now);
                let (part, facet, turn) = if from.settled() { (0, 0, 0) } else { (from.part[k], from.facet[k], from.turn[k]) };
                self.part[i] = parts.wrapping_add(part).max(1);
                self.facet[i] = if facet == 0 { 0 } else { facets.wrapping_add(facet).max(1) };
                self.turn[i] = turn;
            }
        }
        self.parts = parts.checked_add(from.parts).unwrap_or(1);
        self.facets = facets.checked_add(from.facets).unwrap_or(1);
    }

    /// Looks through what stands in front: in a round about x, y of the picture, what stands nearer than a place whose
    /// x + z is `sum` gives way to another picture of the same window (the same world cut open), its rim a checker of
    /// `rim` pixels that stays on the world's.
    pub fn through(&mut self, from: &Depth, dx: i32, dy: i32, x: i32, y: i32, r: f64, sum: f64, rim: f64) {
        for py in ((y as f64 - r).floor().max(0.0) as i32)..((y as f64 + r).ceil().min(self.h as f64) as i32) {
            for px in ((x as f64 - r).floor().max(0.0) as i32)..((x as f64 + r).ceil().min(self.w as f64) as i32) {
                let far = ((px - x) as f64).powi(2) + ((py - y) as f64).powi(2);
                let i = (py * self.w + px) as usize;
                let checker = (px as f64 - self.ox + py as f64 - self.oy).rem_euclid(2.0) >= 1.0;
                if far > r * r || self.ink[i] == 0 || (far > (r - rim).powi(2) && checker) {
                    continue;
                }
                let down = (py as f64 + 0.5 - self.oy) / self.scale - 0.5;
                let (qx, qy) = (px - dx, py - dy);
                if (down + self.near[i] as f64) / 1.5 > sum && qx >= 0 && qy >= 0 && qx < from.w && qy < from.h {
                    let k = (qy * from.w + qx) as usize;
                    if from.ink[k] != 0 {
                        (self.ink[i], self.near[i], self.thing[i]) = (from.ink[k], from.near[k], from.thing[k]);
                        if !self.settled() {
                            (self.part[i], self.facet[i]) = (0, 0);
                        }
                    }
                }
            }
        }
    }
}
