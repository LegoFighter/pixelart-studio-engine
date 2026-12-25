//! Reading a compiled model (.pxm). The layout is described in FORMAT.md.

use crate::palette::{Rgb, Sym};
use std::fmt;

pub(crate) const MAGIC: &[u8; 4] = b"PXSM";
/// The versions this reader knows: 1, and 2, which adds sky, stars and halo. A writer writes the lowest that holds
/// its model.
pub(crate) const VERSIONS: std::ops::RangeInclusive<u64> = 1..=2;

/// Why a compiled model could not be read.
#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// It does not start with the magic bytes "PXSM".
    NotAModel,
    /// It was written in a format version this reader does not know.
    Version(u64),
    /// The compressed body does not inflate.
    Inflate,
    /// The body ends early or holds something it may not.
    Corrupt(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotAModel => write!(f, "not a compiled model"),
            Error::Version(v) => write!(f, "compiled model version {v} is not supported"),
            Error::Inflate => write!(f, "compiled model does not inflate"),
            Error::Corrupt(what) => write!(f, "compiled model is corrupt: {what}"),
        }
    }
}

impl std::error::Error for Error {}

// Op codes.
pub(crate) const OP_RECT: u8 = 1;
pub(crate) const OP_ROUND: u8 = 2;
pub(crate) const OP_ELLIPSE: u8 = 3;
pub(crate) const OP_TRI: u8 = 4;
pub(crate) const OP_POLY: u8 = 5;
pub(crate) const OP_LINE: u8 = 6;
pub(crate) const OP_ARCH: u8 = 7;
pub(crate) const OP_PLATFORM: u8 = 8;
pub(crate) const OP_HERO: u8 = 9;
pub(crate) const OP_PARALLAX: u8 = 10;
pub(crate) const OP_LIGHT: u8 = 11;
pub(crate) const OP_PARTICLES: u8 = 12;
pub(crate) const OP_LAYER: u8 = 13;
pub(crate) const OP_WHEN: u8 = 14;
pub(crate) const OP_PLACE: u8 = 15;
pub(crate) const OP_USE: u8 = 16;
pub(crate) const OP_GROUP: u8 = 17;
pub(crate) const OP_BURST: u8 = 18;
pub(crate) const OP_RING: u8 = 19;
pub(crate) const OP_FLASH: u8 = 20;
pub(crate) const OP_TRAIL: u8 = 21;
pub(crate) const OP_SHARDS: u8 = 22;
pub(crate) const OP_BALL: u8 = 23;
pub(crate) const OP_SKY: u8 = 24;
pub(crate) const OP_STARS: u8 = 25;
pub(crate) const OP_HALO: u8 = 26;

// Field keys.
pub(crate) const F_ARGS: u8 = 1;
pub(crate) const F_CHILDREN: u8 = 2;
pub(crate) const F_ANIMS: u8 = 3;
pub(crate) const F_DEF: u8 = 4;
pub(crate) const F_SLUG: u8 = 5;
pub(crate) const F_X: u8 = 10;
pub(crate) const F_Y: u8 = 11;
pub(crate) const F_W: u8 = 12;
pub(crate) const F_H: u8 = 13;
pub(crate) const F_R: u8 = 14;
pub(crate) const F_RX: u8 = 15;
pub(crate) const F_RY: u8 = 16;
pub(crate) const F_SCALE: u8 = 17;
pub(crate) const F_SPEED: u8 = 18;
pub(crate) const F_PHASE: u8 = 19;
pub(crate) const F_LAYER: u8 = 20;
pub(crate) const F_SPAN: u8 = 21;
pub(crate) const F_COUNT: u8 = 22;
pub(crate) const F_TWINKLE: u8 = 23;
pub(crate) const F_CROSS: u8 = 24;
pub(crate) const F_GLOW: u8 = 25;
pub(crate) const F_MAT: u8 = 30;
pub(crate) const F_TRIM: u8 = 31;
pub(crate) const F_TOP_MAT: u8 = 32;
pub(crate) const F_SKIN: u8 = 33;
pub(crate) const F_HAIR: u8 = 34;
pub(crate) const F_CLOTH: u8 = 35;
pub(crate) const F_CLOTH2: u8 = 36;
pub(crate) const F_BOOT: u8 = 37;
pub(crate) const F_ACCENT: u8 = 38;
pub(crate) const F_TEX: u8 = 40;
pub(crate) const F_NO_BEVEL: u8 = 41;
pub(crate) const F_FLIP: u8 = 42;
pub(crate) const F_LEFT: u8 = 43;
pub(crate) const F_POSE: u8 = 44;
pub(crate) const F_WEAPON: u8 = 45;
pub(crate) const F_HAT: u8 = 46;
pub(crate) const F_KIND: u8 = 47;
pub(crate) const F_SEED: u8 = 48;
pub(crate) const F_LIGHT_ANIM: u8 = 49;
pub(crate) const F_SUB_ANIM: u8 = 50;
pub(crate) const F_PTS: u8 = 51;
pub(crate) const F_STOPS: u8 = 52;
pub(crate) const FX_ARGS: u8 = 60;
pub(crate) const FX_X: u8 = 61;
pub(crate) const FX_Y: u8 = 62;
pub(crate) const FX_X2: u8 = 63;
pub(crate) const FX_Y2: u8 = 64;
pub(crate) const FX_N: u8 = 65;
pub(crate) const FX_SPEED: u8 = 66;
pub(crate) const FX_SPREAD: u8 = 67;
pub(crate) const FX_DIR: u8 = 68;
pub(crate) const FX_GRAVITY: u8 = 69;
pub(crate) const FX_SIZE: u8 = 70;
pub(crate) const FX_R: u8 = 71;
pub(crate) const FX_W: u8 = 72;
pub(crate) const FX_SQUASH: u8 = 73;
pub(crate) const FX_POWER: u8 = 74;
pub(crate) const FX_ERODE: u8 = 75;
pub(crate) const FX_RISE: u8 = 76;
pub(crate) const FX_SPIN: u8 = 77;
pub(crate) const FX_AT: u8 = 78;
pub(crate) const FX_CURVE: u8 = 79;
pub(crate) const FX_CORE: u8 = 80;
pub(crate) const FX_STREAK: u8 = 81;
pub(crate) const FX_RIM: u8 = 82;

/// One step of an expression's stack code.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum X {
    Const(f64),
    T,
    Add,
    Sub,
    Mul,
    Div,
    Neg,
    Sin,
    Cos,
    Abs,
    Frac,
    Floor,
    Min,
    Max,
}

/// A number of a node: absent (the default), a constant, or code over t.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Expr {
    None,
    Const(f64),
    Code(Vec<X>),
}

/// A number of an effect block: absent, one expression, or a span "a..b" over the block's life.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Fx {
    None,
    Plain(Expr),
    Span(Expr, Expr),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Field {
    Flag,
    Uint(u64),
    Int(i64),
    Expr(Expr),
    Exprs(Vec<Expr>),
    Pair(Expr, Expr),
    Pts(Vec<(Expr, Expr)>),
    Fx(Fx),
    Fxs(Vec<Fx>),
    Strs(Vec<usize>),
    Syms(Vec<usize>),
    Nodes(Vec<Node>),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Node {
    pub op: u8,
    pub fields: Vec<(u8, Field)>,
}

impl Node {
    pub fn get(&self, key: u8) -> Option<&Field> {
        self.fields.iter().find(|(k, _)| *k == key).map(|(_, f)| f)
    }
    pub fn has(&self, key: u8) -> bool {
        self.get(key).is_some()
    }
    pub fn uint(&self, key: u8) -> Option<u64> {
        match self.get(key) {
            Some(Field::Uint(v)) => Some(*v),
            _ => None,
        }
    }
    pub fn int(&self, key: u8) -> i64 {
        match self.get(key) {
            Some(Field::Int(v)) => *v,
            _ => 0,
        }
    }
    pub fn expr(&self, key: u8) -> Option<&Expr> {
        match self.get(key) {
            Some(Field::Expr(e)) => Some(e),
            _ => None,
        }
    }
    pub fn args(&self) -> &[Expr] {
        match self.get(F_ARGS) {
            Some(Field::Exprs(v)) => v,
            _ => &[],
        }
    }
    pub fn fx(&self, key: u8) -> &Fx {
        match self.get(key) {
            Some(Field::Fx(v)) => v,
            _ => &Fx::None,
        }
    }
    pub fn fx_args(&self) -> &[Fx] {
        match self.get(FX_ARGS) {
            Some(Field::Fxs(v)) => v,
            _ => &[],
        }
    }
    pub fn children(&self) -> &[Node] {
        match self.get(F_CHILDREN) {
            Some(Field::Nodes(v)) => v,
            _ => &[],
        }
    }
    pub fn syms(&self, key: u8) -> &[usize] {
        match self.get(key) {
            Some(Field::Syms(v)) => v,
            _ => &[],
        }
    }
}

/// A value of the model's own palette.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PalValue {
    Hex(Rgb),
    Sym(usize),
}

/// A compiled side-view model: what the Go engine's `side.Document` holds for drawing, and nothing of its source.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub(crate) scene: bool,
    pub(crate) outline: u8,
    pub(crate) outline_ink: Option<usize>,
    pub(crate) ramps: u8,
    pub(crate) ground: u8,
    pub(crate) time: u8,
    pub(crate) season: u8,
    pub(crate) lights: Option<bool>,
    pub(crate) canvas: (u32, u32),
    pub(crate) origin: (i32, i32),
    pub(crate) frames: u32,
    pub(crate) fps: u32,
    pub(crate) seed: i64,
    pub(crate) anims: Vec<String>,
    pub(crate) once: Vec<String>,
    pub(crate) loops: Vec<String>,
    pub(crate) strs: Vec<String>,
    pub(crate) syms: Vec<Sym>,
    pub(crate) palette: Vec<(usize, PalValue)>,
    pub(crate) defs: Vec<Vec<Node>>,
    pub(crate) nodes: Vec<Node>,
}

impl Model {
    /// Reads a compiled model.
    pub fn read(bytes: &[u8]) -> Result<Model, Error> {
        if bytes.len() < 4 || &bytes[..4] != MAGIC {
            return Err(Error::NotAModel);
        }
        let mut head = Reader { b: &bytes[4..], i: 0 };
        let version = head.uvarint()?;
        if !VERSIONS.contains(&version) {
            return Err(Error::Version(version));
        }
        let body = miniz_oxide::inflate::decompress_to_vec(&head.b[head.i..]).map_err(|_| Error::Inflate)?;
        let mut r = Reader { b: &body, i: 0 };
        let m = r.model()?;
        if r.i != body.len() {
            return Err(Error::Corrupt("trailing bytes"));
        }
        Ok(m)
    }

    /// The animations, the first being the default.
    pub fn anims(&self) -> &[String] {
        &self.anims
    }
    /// The animations that play once instead of looping.
    pub fn once(&self) -> &[String] {
        &self.once
    }
    /// The animations declared as loops.
    pub fn loops(&self) -> &[String] {
        &self.loops
    }
    /// Whether an animation plays once.
    pub fn is_once(&self, anim: &str) -> bool {
        self.once.iter().any(|a| a.eq_ignore_ascii_case(anim))
    }
    /// The canvas in pixels.
    pub fn canvas(&self) -> (u32, u32) {
        self.canvas
    }
    /// The origin: the canvas pixel of x=0, y=0 (y counts up from there).
    pub fn origin(&self) -> (i32, i32) {
        self.origin
    }
    /// The frames of a loop (0: not given).
    pub fn frames(&self) -> u32 {
        self.frames
    }
    pub fn fps(&self) -> u32 {
        self.fps
    }
    pub fn seed(&self) -> i64 {
        self.seed
    }
    /// Whether it is a scene (a level), which is never cropped.
    pub fn is_scene(&self) -> bool {
        self.scene
    }
}

struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}

const MAX_DEPTH: usize = 64;

impl Reader<'_> {
    fn byte(&mut self) -> Result<u8, Error> {
        let v = *self.b.get(self.i).ok_or(Error::Corrupt("ends early"))?;
        self.i += 1;
        Ok(v)
    }
    fn bytes(&mut self, n: usize) -> Result<&[u8], Error> {
        if self.b.len() - self.i < n {
            return Err(Error::Corrupt("ends early"));
        }
        let s = &self.b[self.i..self.i + n];
        self.i += n;
        Ok(s)
    }
    fn uvarint(&mut self) -> Result<u64, Error> {
        let mut x: u64 = 0;
        let mut s = 0;
        loop {
            let b = self.byte()?;
            if s >= 64 || (s == 63 && b > 1) {
                return Err(Error::Corrupt("varint overflows"));
            }
            x |= ((b & 0x7f) as u64) << s;
            if b < 0x80 {
                return Ok(x);
            }
            s += 7;
        }
    }
    fn varint(&mut self) -> Result<i64, Error> {
        let ux = self.uvarint()?;
        let mut x = (ux >> 1) as i64;
        if ux & 1 != 0 {
            x = !x;
        }
        Ok(x)
    }
    fn len(&mut self) -> Result<usize, Error> {
        let n = self.uvarint()?;
        if n > (self.b.len() - self.i) as u64 * 8 + 8 {
            return Err(Error::Corrupt("length too long"));
        }
        Ok(n as usize)
    }
    fn index(&mut self, below: usize) -> Result<usize, Error> {
        let v = self.uvarint()?;
        if v >= below as u64 {
            return Err(Error::Corrupt("index out of range"));
        }
        Ok(v as usize)
    }
    fn f64(&mut self) -> Result<f64, Error> {
        let b = self.bytes(8)?;
        Ok(f64::from_le_bytes(b.try_into().unwrap()))
    }
    fn rgb(&mut self) -> Result<Rgb, Error> {
        let b = self.bytes(3)?;
        Ok([b[0], b[1], b[2]])
    }
    fn small(&mut self) -> Result<u8, Error> {
        let v = self.uvarint()?;
        u8::try_from(v).map_err(|_| Error::Corrupt("code out of range"))
    }

    fn model(&mut self) -> Result<Model, Error> {
        let scene = self.uvarint()? == 1;
        let outline = self.small()?;
        let ink = self.uvarint()?;
        let ramps = self.small()?;
        let ground = self.small()?;
        let time = self.small()?;
        let season = self.small()?;
        let lights = match self.uvarint()? {
            1 => Some(false),
            2 => Some(true),
            _ => None,
        };
        let w = self.uvarint()?;
        let h = self.uvarint()?;
        if w == 0 || h == 0 || w > 4096 || h > 4096 {
            return Err(Error::Corrupt("canvas size"));
        }
        let ox = self.varint()?;
        let oy = self.varint()?;
        let frames = self.uvarint()? as u32;
        let fps = self.uvarint()? as u32;
        let seed = self.varint()?;
        let mut lists = [vec![], vec![], vec![]];
        for l in lists.iter_mut() {
            let n = self.len()?;
            for _ in 0..n {
                l.push(self.uvarint()?);
            }
        }
        let n = self.len()?;
        let mut strs = Vec::with_capacity(n);
        for _ in 0..n {
            let l = self.len()?;
            let s = std::str::from_utf8(self.bytes(l)?).map_err(|_| Error::Corrupt("string"))?;
            strs.push(s.to_string());
        }
        let names = |l: &[u64]| -> Result<Vec<String>, Error> {
            l.iter()
                .map(|&i| strs.get(i as usize).cloned().ok_or(Error::Corrupt("string index")))
                .collect()
        };
        let (anims, once, loops) = (names(&lists[0])?, names(&lists[1])?, names(&lists[2])?);
        let n = self.len()?;
        let mut raw = Vec::with_capacity(n);
        for _ in 0..n {
            let hash = u64::from_le_bytes(self.bytes(8)?.try_into().unwrap());
            let fl = self.byte()?;
            let hex = if fl & 2 != 0 { Some(self.rgb()?) } else { None };
            let master = if fl & 4 != 0 { Some(self.rgb()?) } else { None };
            let near = if fl & 8 != 0 { Some(self.index(n)?) } else { None };
            raw.push((Sym { hash, hex, glow: fl & 1 != 0, master, nearest: None }, near));
        }
        // (a nearest swatch is a built-in name, which has no nearest of its own)
        let syms: Vec<Sym> = raw
            .iter()
            .map(|(s, near)| {
                let mut s = s.clone();
                s.nearest = near.map(|i| Box::new(raw[i].0.clone()));
                s
            })
            .collect();
        let outline_ink = match ink {
            0 => None,
            i if (i as usize) <= syms.len() => Some(i as usize - 1),
            _ => return Err(Error::Corrupt("outline ink")),
        };
        let n = self.len()?;
        let mut palette = Vec::with_capacity(n);
        for _ in 0..n {
            let name = self.index(syms.len())?;
            let v = match self.byte()? {
                0 => PalValue::Hex(self.rgb()?),
                1 => PalValue::Sym(self.index(syms.len())?),
                _ => return Err(Error::Corrupt("palette value")),
            };
            palette.push((name, v));
        }
        let ctx = Ctx { strs: strs.len(), syms: syms.len(), defs: 0 };
        let n = self.len()?;
        let ctx = Ctx { defs: n, ..ctx };
        let mut defs = Vec::with_capacity(n);
        for _ in 0..n {
            defs.push(self.nodes(&ctx, 0)?);
        }
        let nodes = self.nodes(&ctx, 0)?;
        Ok(Model {
            scene,
            outline,
            outline_ink,
            ramps,
            ground,
            time,
            season,
            lights,
            canvas: (w as u32, h as u32),
            origin: (ox as i32, oy as i32),
            frames,
            fps,
            seed,
            anims,
            once,
            loops,
            strs,
            syms,
            palette,
            defs,
            nodes,
        })
    }

    fn nodes(&mut self, ctx: &Ctx, depth: usize) -> Result<Vec<Node>, Error> {
        if depth > MAX_DEPTH {
            return Err(Error::Corrupt("nested too deep"));
        }
        let n = self.len()?;
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            let op = self.small()?;
            if !(OP_RECT..=OP_HALO).contains(&op) {
                return Err(Error::Corrupt("unknown op"));
            }
            let nf = self.len()?;
            let mut fields = Vec::with_capacity(nf);
            for _ in 0..nf {
                let key = self.small()?;
                let f = match key {
                    F_ARGS => {
                        let n = self.len()?;
                        Field::Exprs((0..n).map(|_| self.expr()).collect::<Result<_, _>>()?)
                    }
                    F_CHILDREN => Field::Nodes(self.nodes(ctx, depth + 1)?),
                    F_ANIMS => {
                        let n = self.len()?;
                        Field::Strs((0..n).map(|_| self.index(ctx.strs)).collect::<Result<_, _>>()?)
                    }
                    F_DEF => Field::Uint(self.index(ctx.defs)? as u64),
                    F_SLUG | F_SUB_ANIM => Field::Uint(self.index(ctx.strs)? as u64),
                    F_X..=F_GLOW => Field::Expr(self.expr()?),
                    F_MAT..=F_ACCENT | FX_CORE => Field::Uint(self.index(ctx.syms)? as u64),
                    F_TEX | F_POSE | F_WEAPON | F_HAT | F_KIND | F_LIGHT_ANIM | FX_CURVE => {
                        Field::Uint(self.uvarint()?)
                    }
                    F_NO_BEVEL | F_FLIP | F_LEFT | FX_STREAK => Field::Flag,
                    F_SEED => Field::Int(self.varint()?),
                    F_PTS => {
                        let n = self.len()?;
                        let mut v = Vec::with_capacity(n);
                        for _ in 0..n {
                            v.push((self.expr()?, self.expr()?));
                        }
                        Field::Pts(v)
                    }
                    F_STOPS => {
                        let n = self.len()?;
                        Field::Syms((0..n).map(|_| self.index(ctx.syms)).collect::<Result<_, _>>()?)
                    }
                    FX_ARGS => {
                        let n = self.len()?;
                        Field::Fxs((0..n).map(|_| self.fx()).collect::<Result<_, _>>()?)
                    }
                    FX_X..=FX_SPIN | FX_RIM => Field::Fx(self.fx()?),
                    FX_AT => Field::Pair(self.expr()?, self.expr()?),
                    _ => return Err(Error::Corrupt("unknown field")),
                };
                fields.push((key, f));
            }
            out.push(Node { op, fields });
        }
        Ok(out)
    }

    fn fx(&mut self) -> Result<Fx, Error> {
        Ok(match self.byte()? {
            0 => Fx::None,
            1 => Fx::Plain(self.expr()?),
            2 => Fx::Span(self.expr()?, self.expr()?),
            _ => return Err(Error::Corrupt("effect value")),
        })
    }

    fn expr(&mut self) -> Result<Expr, Error> {
        Ok(match self.byte()? {
            0 => Expr::None,
            1 => Expr::Const(self.f64()?),
            2 => {
                let n = self.len()?;
                let code = self.bytes(n)?;
                let mut r = Reader { b: code, i: 0 };
                let mut out = Vec::new();
                let mut depth: i64 = 0;
                while r.i < code.len() {
                    let op = match r.byte()? {
                        0 => X::Const(r.f64()?),
                        1 => X::T,
                        2 => X::Add,
                        3 => X::Sub,
                        4 => X::Mul,
                        5 => X::Div,
                        6 => X::Neg,
                        7 => X::Sin,
                        8 => X::Cos,
                        9 => X::Abs,
                        10 => X::Frac,
                        11 => X::Floor,
                        12 => X::Min,
                        13 => X::Max,
                        _ => return Err(Error::Corrupt("expression op")),
                    };
                    depth += match op {
                        X::Const(_) | X::T => 1,
                        X::Add | X::Sub | X::Mul | X::Div | X::Min | X::Max => -1,
                        _ => 0,
                    };
                    if depth < 1 {
                        return Err(Error::Corrupt("expression stack"));
                    }
                    out.push(op);
                }
                if depth != 1 {
                    return Err(Error::Corrupt("expression stack"));
                }
                Expr::Code(out)
            }
            _ => return Err(Error::Corrupt("expression tag")),
        })
    }
}

struct Ctx {
    strs: usize,
    syms: usize,
    defs: usize,
}

/// Evaluates an expression at t; None means the default.
pub(crate) fn eval(e: &Expr, t: f64) -> Option<f64> {
    match e {
        Expr::None => None,
        Expr::Const(v) => Some(*v),
        Expr::Code(code) => {
            let mut st: Vec<f64> = Vec::with_capacity(8);
            for op in code {
                match *op {
                    X::Const(v) => st.push(v),
                    X::T => st.push(t),
                    X::Neg | X::Sin | X::Cos | X::Abs | X::Frac | X::Floor => {
                        let a = st.pop()?;
                        st.push(match *op {
                            X::Neg => -a,
                            X::Sin => crate::gomath::sin(a),
                            X::Cos => crate::gomath::cos(a),
                            X::Abs => a.abs(),
                            X::Frac => a - a.floor(),
                            _ => a.floor(),
                        });
                    }
                    _ => {
                        let b = st.pop()?;
                        let a = st.pop()?;
                        st.push(match *op {
                            X::Add => a + b,
                            X::Sub => a - b,
                            X::Mul => a * b,
                            X::Div => {
                                if b.abs() > 1e-9 {
                                    a / b
                                } else {
                                    a
                                }
                            }
                            X::Min => crate::gomath::min(a, b),
                            _ => crate::gomath::max(a, b),
                        });
                    }
                }
            }
            let v = st.pop()?;
            if v.is_nan() || v.is_infinite() { None } else { Some(v) }
        }
    }
}
