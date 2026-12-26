//! What a game's scripts drew as sprites (`sprite.sheet`, `sprite.art`), to be taken out of the game: for the packages
//! pixelart.studio makes of it, and for `pxs-player --sprites`. The game's own sheets and models are not among it; whoever
//! gave them to the game has them.
//!
//! Every sprite is told as one size of frame with one anchor, and every animation as a picture: a row for each side, a
//! column for each frame. The numbers below are the most that is handed on; pixelart.studio reads it by the same ones.

use crate::lua_api::{script, state};
use crate::runtime::{Asset, Runtime, State};
use crate::sheet::{Image, Sheet};
use mlua::{Function, Lua};
use serde_json::{json, Value};
use std::rc::Rc;

/// Where a game's sprites belong. The Engine loads it by itself.
pub(crate) const SCRIPT: &str = "scripts/sprites.lua";
/// The game.json of whoever wrote that script and nothing else.
pub(crate) const GAME: &[u8] = br#"{"name":"Sprites"}"#;

/// Whether nothing was written into a main.lua yet: it is all comments, or has the three functions with nothing in them, as a
/// new game of the Engine begins.
pub(crate) fn empty(main: &[u8]) -> bool {
    let code: String = String::from_utf8_lossy(main).lines().map(|l| l.split("--").next().unwrap_or("")).flat_map(str::split_whitespace).collect();
    ["", "functioninit()endfunctionupdate(dt)endfunctiondraw()end"].contains(&code.as_str())
}

/// Whether a scripts/sprites.lua is one that draws sprites. (An older game may have a script of that name which means something
/// else and waits to be asked. It knows no `sprite.sheet`.)
pub(crate) fn draws(own: &[u8]) -> bool {
    String::from_utf8_lossy(own).contains("sprite.sheet")
}

/// Runs scripts/sprites.lua, unless a script of the game did it before with `require("sprites")`: after a game's first script,
/// so that its sprites are there when `init` runs, also where nobody asked for them.
pub(crate) fn require(lua: &Lua) -> mlua::Result<()> {
    lua.globals().get::<Function>("require")?.call("sprites")
}

/// A game that has sprites and no main.lua yet shows them (show.lua).
pub(crate) fn show(lua: &Lua) -> mlua::Result<()> {
    require(lua)?;
    let made = lua.create_function(|lua, ()| {
        let list = lua.create_table()?;
        for m in state(lua).borrow().sprites_made() {
            let t = lua.create_table()?;
            t.set("name", m.name)?;
            (t.set("w", m.cell[0])?, t.set("h", m.cell[1])?);
            (t.set("ax", m.anchor[0])?, t.set("ay", m.anchor[1])?);
            t.set("dirs", m.dirs)?;
            let anims = lua.create_table()?;
            for a in m.anims {
                let an = lua.create_table()?;
                an.set("name", a.name)?;
                an.set("frames", a.frames)?;
                an.set("once", !a.looped)?;
                anims.push(an)?;
            }
            t.set("anims", anims)?;
            list.push(t)?;
        }
        Ok(list)
    })?;
    script(lua, include_bytes!("show.lua"), "engine/show.lua").call(made)
}

/// The most sprites, the most animations of one, the most frames of an animation, and the most pixels a frame has on each
/// side.
pub const SPRITES: usize = 64;
pub const ANIMS: usize = 64;
pub const FRAMES: u32 = 64;
pub const SIDE: u32 = 512;
/// The most letters of a sprite's or an animation's name.
pub const NAME: usize = 60;

/// A sprite the scripts made.
#[derive(Clone, Debug)]
pub struct Made {
    pub name: String,
    pub cell: [u32; 2],
    pub anchor: [i32; 2],
    /// how many sides it has: 1, 2 (right, left), 4 or 8 (from down round by right)
    pub dirs: u32,
    /// the one a new sprite shows comes first, then by name
    pub anims: Vec<Anim>,
}

#[derive(Clone, Debug)]
pub struct Anim {
    pub name: String,
    pub frames: u32,
    pub fps: f32,
    pub looped: bool,
    /// dirs rows of frames cells
    pub image: Rc<Image>,
}

/// Whether a text is a name: 1 to `NAME` letters, one of them no space, none that ends a line.
pub(crate) fn is_name(s: &str) -> bool {
    !s.trim().is_empty() && s.chars().count() <= NAME && !s.chars().any(char::is_control)
}

/// The sheets of an animation laid into cells that hold all of a sprite's: `cell` and `anchor` are the sprite's.
fn laid(s: &Sheet, cell: [u32; 2], anchor: [i32; 2]) -> Rc<Image> {
    if s.cell == cell && s.anchor == anchor && (s.image.w, s.image.h) == (cell[0] * s.frames, cell[1] * s.sides) {
        return s.image.clone();
    }
    let ([cw, ch], [w, h]) = (s.cell, cell);
    let (dx, dy) = ((anchor[0] - s.anchor[0]) as u32, (anchor[1] - s.anchor[1]) as u32);
    let across = (w * s.frames) as usize;
    let mut rgba = vec![0; across * (h * s.sides) as usize * 4];
    for side in 0..s.sides {
        for y in 0..ch {
            for k in 0..s.frames {
                let from = ((side * ch + y) * s.image.w + k * cw) as usize * 4;
                let to = (((side * h + dy + y) as usize * across) + (k * w + dx) as usize) * 4;
                let n = cw as usize * 4;
                rgba[to..to + n].copy_from_slice(&s.image.rgba[from..from + n]);
            }
        }
    }
    Image { w: across as u32, h: h * s.sides, rgba }.into()
}

/// An asset as it leaves the game; none, where it is more than is handed on.
fn made(name: &str, a: &Asset) -> Option<Made> {
    let mut anims: Vec<(&String, &Sheet)> = a.anims.iter().collect();
    anims.sort_by_key(|(n, _)| (**n != a.first, *n));
    if !is_name(name) || anims.is_empty() || anims.len() > ANIMS || anims.iter().any(|(n, s)| !is_name(n) || s.frames > FRAMES) {
        return None;
    }
    // (sprite.art gives each animation a cell of its own: the one that holds them all where they stand on one place)
    let least = |i: usize| anims.iter().map(|(_, s)| -s.anchor[i] as i64).min().unwrap_or(0);
    let most = |i: usize| anims.iter().map(|(_, s)| s.cell[i] as i64 - s.anchor[i] as i64).max().unwrap_or(0);
    let (from, to) = ([least(0), least(1)], [most(0), most(1)]);
    if (0..2).any(|i| !(1..=SIDE as i64).contains(&(to[i] - from[i]))) {
        return None;
    }
    let cell = [(to[0] - from[0]) as u32, (to[1] - from[1]) as u32];
    let anchor = [-from[0] as i32, -from[1] as i32];
    let dirs = anims[0].1.sides;
    let anims = anims.into_iter().map(|(n, s)| Anim { name: n.clone(), frames: s.frames, fps: s.fps.min(60.0), looped: s.looped, image: laid(s, cell, anchor) }).collect();
    Some(Made { name: name.to_string(), cell, anchor, dirs, anims })
}

impl State {
    /// The sprites the scripts made (`Runtime::sprites`).
    pub(crate) fn sprites_made(&self) -> Vec<Made> {
        // (where there are too many, those that were made to be sprites go before every little thing of ASCII art)
        let sheet = |name: &str| self.images.assets.get(name).is_some_and(|a| a.0.is_empty());
        let mut art = SPRITES.saturating_sub(self.made.iter().filter(|n| sheet(n)).count());
        let mut out = vec![];
        for name in &self.made {
            if !sheet(name) && art == 0 {
                continue;
            }
            if let Some(m) = self.assets.get(name).and_then(|a| made(name, a)) {
                art -= !sheet(name) as usize;
                out.push(m);
            }
        }
        out
    }
}

impl Runtime {
    /// The sprites the scripts made with `sprite.sheet` and `sprite.art`, in the order in which each was made first. What is
    /// larger than the numbers above is left out, and so is what comes after the first `SPRITES`.
    pub fn sprites(&self) -> Vec<Made> {
        self.state.borrow().sprites_made()
    }
}

/// A number as JSON has it: 12, and not 12.0.
fn number(n: f32) -> Value {
    if n.fract() == 0.0 { json!(n as u32) } else { json!((n as f64 * 100.0).round() / 100.0) }
}

/// What is told of the sprites; `lies` says where the picture of an animation is.
fn told(all: &[Made], mut lies: impl FnMut(&Made, &Anim) -> Value) -> Value {
    let sprites: Vec<Value> = all
        .iter()
        .map(|m| {
            let anims: Vec<Value> = m
                .anims
                .iter()
                .map(|a| {
                    let mut v = json!({ "name": a.name, "frames": a.frames, "fps": number(a.fps), "loop": a.looped });
                    if let (Value::Object(v), Value::Object(more)) = (&mut v, lies(m, a)) {
                        v.extend(more);
                    }
                    v
                })
                .collect();
            json!({ "name": m.name, "cell": m.cell, "anchor": m.anchor, "dirs": m.dirs, "anims": anims })
        })
        .collect();
    json!({ "sprites": sprites })
}

/// The sprites in one piece, as a page hands them on: the length of all that follows and the length of the JSON (four bytes
/// each, the lowest first), the JSON, and the animations' PNGs one after the other, each `size` long from `at` on.
pub fn block(all: &[Made]) -> Vec<u8> {
    let mut pngs: Vec<u8> = vec![];
    let told = told(all, |_, a| {
        let at = pngs.len();
        pngs.extend(a.image.to_png());
        json!({ "at": at, "size": pngs.len() - at })
    })
    .to_string();
    let mut out = Vec::with_capacity(8 + told.len() + pngs.len());
    out.extend((4 + told.len() as u32 + pngs.len() as u32).to_le_bytes());
    out.extend((told.len() as u32).to_le_bytes());
    out.extend(told.as_bytes());
    out.extend(pngs);
    out
}

/// The same as files: `sprites.json`, which names the `file` of every animation, and `<sprite>.<animation>.png`. A name goes
/// into a file's with nothing but letters, digits, "-" and "_", and no two files have one.
pub fn files(all: &[Made]) -> Vec<(String, Vec<u8>)> {
    let clean = |s: &str| -> String { s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect() };
    let mut out: Vec<(String, Vec<u8>)> = vec![];
    let told = told(all, |m, a| {
        let plain = format!("{}.{}", clean(&m.name), clean(&a.name));
        // (a file system may not tell large letters from small ones)
        let taken = |f: &str| out.iter().any(|(o, _)| o.eq_ignore_ascii_case(f));
        let file = std::iter::once(format!("{plain}.png")).chain((2..).map(|n| format!("{plain}-{n}.png"))).find(|f| !taken(f)).unwrap();
        out.push((file.clone(), a.image.to_png()));
        json!({ "file": file })
    });
    out.insert(0, ("sprites.json".into(), format!("{told:#}\n").into_bytes()));
    out
}
