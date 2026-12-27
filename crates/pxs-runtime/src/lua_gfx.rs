//! The game's drawing from Lua: the `gfx` table (shapes, light, gradients, text, images; layers, world or screen,
//! blending, drawing into images), the game's `palette`, `sprite.art` and `math.rng` (`sprite.sheet`: lua_sheet.rs). Screen draws are recorded and
//! composed with the sprites by `Runtime::render`; draws into an image happen at once.

use crate::font::Font;
use crate::gfx::{self, Align, Blend, Look, Op, Picture, Rgba, TextStyle, IMAGES_MOST, IMAGE_PIXELS};
use crate::lua_api::{origin, state};
use crate::runtime::{Asset, Draw, DRAWS_MOST};
use crate::sheet::{Image, Sheet};
use mlua::{ffi, FromLua, Function, Lua, MetaMethod, Table, UserData, UserDataFields, UserDataMethods, UserDataRef, Value};
use std::collections::HashMap;
use std::rc::Rc;

/// An image as Lua holds it (gfx.art, gfx.canvas), with `w` and `h` to read.
#[derive(Clone)]
pub struct ImageRef(pub Rc<Picture>);

impl UserData for ImageRef {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("w", |_, this| Ok(this.0.w()));
        fields.add_field_method_get("h", |_, this| Ok(this.0.h()));
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::Eq, |_, this, other: Value| {
            Ok(other.as_userdata().and_then(|u| u.borrow::<ImageRef>().ok()).is_some_and(|o| Rc::ptr_eq(&this.0, &o.0)))
        });
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| Ok(format!("image({}x{})", this.0.w(), this.0.h())));
    }
}

/// A generator of math.rng: pixel-core's makeRng (Mulberry32).
pub struct LuaRng(gfx::Rng);

impl UserData for LuaRng {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method_mut("next", |_, this, ()| Ok(this.0.next()));
        // range(a, b): a..b; range(b): 0..b
        methods.add_method_mut("range", |_, this, (a, b): (f64, Option<f64>)| {
            let (a, b) = b.map_or((0.0, a), |b| (a, b));
            Ok(a + (b - a) * this.0.next())
        });
        // int(a, b): a whole number from a to b, both included; int(b): 1..b, as math.random
        methods.add_method_mut("int", |_, this, (a, b): (f64, Option<f64>)| {
            let (a, b) = b.map_or((1.0, a.floor()), |b| (a.floor(), b.floor()));
            let (lo, hi) = (a.min(b), a.max(b));
            Ok((lo + (this.0.next() * (hi - lo + 1.0)).floor()) as i64)
        });
        methods.add_method_mut("pick", |_, this, list: Table| {
            let n = list.raw_len();
            if n == 0 {
                return Ok(Value::Nil);
            }
            list.raw_get(1 + ((this.0.next() * n as f64) as usize).min(n - 1))
        });
        methods.add_method_mut("chance", |_, this, p: f64| Ok(this.0.next() < p));
        methods.add_meta_method(MetaMethod::ToString, |_, _, ()| Ok("rng"));
    }
}

pub(crate) fn runtime(msg: impl std::fmt::Display) -> mlua::Error {
    mlua::Error::runtime(msg)
}

/// A position or size as whole pixels: floored, so what moves smoothly steps a pixel at a time and never jumps at a
/// half, and a shape at a sprite's place meets the sprite.
pub(crate) fn px(v: f64) -> i32 {
    v.floor() as i32
}

/// The centre of a circle, a ring or a glow: as given, fractions too (pixel-core measures from wherever the centre
/// lies, and a whole number is the middle of its pixel, so whole numbers draw as they always did). What is no number
/// at all (NaN) is 0, as a floored position is.
fn centre(v: f64) -> f64 {
    if v.is_nan() { 0.0 } else { v }
}

/// How much of a pixel's colour (gfx.pixel's fourth argument): the fraction as given, all of it when left out.
/// Nothing below 0 or for what is no number; beyond 255 times a colour there is only white.
fn part(a: Option<f64>) -> f64 {
    match a {
        None => 1.0,
        Some(a) if a.is_nan() => 0.0,
        Some(a) => a.clamp(0.0, 255.0),
    }
}

/// A colour argument: a name of the palette, "#rgb", "#rrggbb" or "#rrggbbaa"; `or` when left out (nil, false),
/// magenta when it cannot be read, so a mistake shows.
pub(crate) fn col(lua: &Lua, v: &Value, or: Rgba) -> Rgba {
    match v {
        Value::Nil | Value::Boolean(false) => or,
        Value::String(s) => s.to_str().map_or(Rgba::MAGENTA, |s| {
            let st = state(lua);
            let known = st.borrow().palette.get(&s).or_else(|| gfx::parse_hex(&s));
            known.unwrap_or_else(|| st.borrow_mut().colour(&s))
        }),
        _ => {
            state(lua).borrow_mut().once(format!("a colour is a text, \"#f4a261\" or a name of the palette, and not a {}: drawn magenta", v.type_name()));
            Rgba::MAGENTA
        }
    }
}

/// A draw: at once into the image gfx.target chose; else onto the screen's list with its layer, world and blend,
/// and for the game's own screen where in the scripts it was asked for (a marked place names its code; the world's
/// draws need none, which keeps a backdrop of many shapes cheap).
pub(crate) fn put(lua: &Lua, op: Op) -> mlua::Result<()> {
    let st = state(lua);
    let now = st.borrow().draws.now.clone();
    let many = || runtime(format!("gfx: the draws of one picture would take more than {} MB; draw what stays the same into a gfx.canvas once and show that", DRAWS_MOST >> 20));
    if let Some(p) = &now.target {
        // (a draw of this picture that shows the image keeps it as it was: the image is copied)
        if p.shown() && !st.borrow_mut().draws.hold(p.w() as usize * p.h() as usize * 4) {
            return Err(many());
        }
        p.draw(now.blend, |pen| op.run(pen));
        return Ok(());
    }
    let at = if now.layer.is_none() && !now.world { origin(lua) } else { None };
    let mut st = st.borrow_mut();
    if !st.draws.hold(size_of::<Draw>() + size_of_val(&at) + op.beside()) {
        return Err(many());
    }
    match now.layer {
        None if now.blend == Blend::Normal && matches!(op, Op::Clear(c) if c.a == 255) => st.draws.wiped = Some(st.draws.len()),
        Some(z) => {
            // (the trap everybody falls into once: the background wiped on the top layer, the world drawn under it)
            if let Some(i) = st.draws.wiped.take() {
                let at = st.draw_at.get(i).cloned().flatten().map_or(String::new(), |o| format!("{}:{}: ", o.file, o.line));
                st.once(format!("{at}gfx.clear is on the top layer and hides what is drawn after it on layer {z}: write gfx.layer(-100) before gfx.clear and gfx.layer() after it"));
            }
        }
        None => {}
    }
    st.draws.push(Draw { layer: now.layer, world: now.world, blend: now.blend, op });
    st.draw_at.push(at);
    Ok(())
}

/// gfx.text's options: a number (the size alone) or {size = 1, shadow = colour or true (black),
/// align = "left"|"center"|"right", font = "tiny"|"book"}. The size is rounded, as pixel-core's scale, 1 to 8.
fn text_style(lua: &Lua, o: &Value) -> mlua::Result<TextStyle> {
    let mut s = TextStyle::default();
    let size = |n: f64| (n + 0.5).floor().clamp(1.0, 8.0) as i32;
    match o {
        Value::Integer(n) => s.size = (*n).clamp(1, 8) as i32,
        Value::Number(n) => s.size = size(*n),
        Value::Table(t) => {
            if let Some(n) = t.get::<Option<f64>>("size")? {
                s.size = size(n);
            }
            s.shadow = match t.get::<Value>("shadow")? {
                Value::Boolean(true) => Some(Rgba::BLACK),
                Value::Nil | Value::Boolean(false) => None,
                v => Some(col(lua, &v, Rgba::BLACK)),
            };
            s.align = match t.get::<Option<String>>("align")?.as_deref() {
                Some("center" | "centre" | "middle") => Align::Center,
                Some("right") => Align::Right,
                _ => Align::Left,
            };
            s.font = match t.get::<Option<String>>("font")?.as_deref() {
                Some("tiny") => Font::Tiny,
                Some("book") => Font::Book,
                _ => Font::Big,
            };
        }
        _ => {}
    }
    Ok(s)
}

/// What gfx.draw may be told of a picture.
const LOOK: [&str; 10] = ["flip", "flipy", "scale", "sx", "sy", "angle", "alpha", "tint", "outline", "anchor"];

/// Which of these fields a table has. An options table has one or two, and to ask it for each of ten took longer than
/// all the rest of a draw. A table that is more than that (a metatable, many fields) is asked for every one.
fn given<const N: usize>(lua: &Lua, t: &Table, names: &[&str; N]) -> mlua::Result<[bool; N]> {
    let mut has = [false; N];
    let mut fields = 0;
    // (nothing in there raises: `next` starts at the beginning, and the table stays as it is)
    unsafe {
        lua.exec_raw::<()>(t, |l| {
            if ffi::lua_getmetatable(l, 1) != 0 {
                fields = usize::MAX;
                return ffi::lua_settop(l, 0);
            }
            ffi::lua_pushnil(l);
            while fields < 16 && ffi::lua_next(l, 1) != 0 {
                fields += 1;
                if ffi::lua_type(l, -2) == ffi::LUA_TSTRING {
                    let mut n = 0;
                    let s = ffi::lua_tolstring(l, -2, &mut n);
                    let s = std::slice::from_raw_parts(s as *const u8, n);
                    if let Some(i) = names.iter().position(|w| w.as_bytes() == s) {
                        has[i] = true;
                    }
                }
                ffi::lua_settop(l, 2);
            }
            ffi::lua_settop(l, 0);
        })
    }?;
    Ok(if fields < 16 { has } else { [true; N] })
}

/// gfx.draw's options: {flip, flipy, scale = 1, sx = 1, sy = 1, angle = 0 (degrees clockwise), anchor = {ax, ay}
/// (default {0, 0}) or "center", outline, tint, alpha = 1}, and where they hold the image.
pub(crate) fn look_of(lua: &Lua, o: Option<&Table>) -> mlua::Result<(Look, Anchor)> {
    let mut look = Look::default();
    let Some(o) = o else { return Ok((look, Anchor::At(0.5, 0.5))) };
    let has = given(lua, o, &LOOK)?;
    let ask = |k: &str| -> mlua::Result<Value> { if has[LOOK.iter().position(|l| *l == k).unwrap()] { o.get(k) } else { Ok(Value::Nil) } };
    let num = |k: &str, d: f32| -> mlua::Result<f32> { Ok(Option::<f32>::from_lua(ask(k)?, lua)?.unwrap_or(d)) };
    look.flip = Option::<bool>::from_lua(ask("flip")?, lua)?.unwrap_or(false);
    look.flipy = Option::<bool>::from_lua(ask("flipy")?, lua)?.unwrap_or(false);
    look.scale = num("scale", 1.0)?;
    look.sx = num("sx", 1.0)?;
    look.sy = num("sy", 1.0)?;
    look.spin = num("angle", 0.0)?;
    look.alpha = Option::<f64>::from_lua(ask("alpha")?, lua)?.unwrap_or(1.0).clamp(0.0, 1.0);
    look.tint = match ask("tint")? {
        Value::Nil | Value::Boolean(false) => None,
        v => Some(col(lua, &v, Rgba::MAGENTA).rgb),
    };
    look.outline = match ask("outline")? {
        Value::Nil | Value::Boolean(false) => None,
        v => Some(col(lua, &v, Rgba::MAGENTA)),
    };
    let anchor = match ask("anchor")? {
        Value::String(s) if matches!(&*s.to_str()?, "center" | "centre" | "middle") => Anchor::Middle,
        Value::Table(t) => Anchor::At(t.get::<Option<f64>>(1)?.unwrap_or(0.0).floor() + 0.5, t.get::<Option<f64>>(2)?.unwrap_or(0.0).floor() + 0.5),
        _ => Anchor::At(0.5, 0.5),
    };
    Ok((look, anchor))
}

/// Where an image is held: at its true middle, or in the middle of a pixel.
#[derive(Clone, Copy)]
pub(crate) enum Anchor {
    Middle,
    At(f64, f64),
}

impl Anchor {
    pub(crate) fn pivot(self, w: u32, h: u32) -> (f64, f64) {
        match self {
            Anchor::Middle => (w as f64 / 2.0, h as f64 / 2.0),
            Anchor::At(x, y) => (x, y),
        }
    }
}

/// gfx.gradient's stops: colours (spread evenly, pixel-core's ditherGradV exactly), or {at, colour} pairs (at 0..1;
/// `{at = …, colour = …}` too), or both in one list (a colour without a place gets the place even spacing gives it).
fn stops_of(lua: &Lua, t: &Table) -> mlua::Result<(Vec<Rgba>, Option<Vec<f64>>)> {
    let vals: Vec<Value> = t.sequence_values::<Value>().collect::<mlua::Result<_>>()?;
    let n = vals.len();
    let even = |k: usize| if n > 1 { k as f64 / (n - 1) as f64 } else { 0.0 };
    let mut placed = false;
    let mut list: Vec<(f64, Rgba)> = Vec::with_capacity(n);
    for (k, v) in vals.iter().enumerate() {
        match v {
            Value::Table(p) => {
                placed = true;
                let at = p.get::<Option<f64>>(1)?.or(p.get::<Option<f64>>("at")?).unwrap_or_else(|| even(k));
                let mut c: Value = p.get(2)?;
                for name in ["colour", "color"] {
                    if c.is_nil() {
                        c = p.get(name)?;
                    }
                }
                list.push((at.clamp(0.0, 1.0), col(lua, &c, Rgba::MAGENTA)));
            }
            v => list.push((even(k), col(lua, v, Rgba::MAGENTA))),
        }
    }
    if !placed {
        return Ok((list.into_iter().map(|s| s.1).collect(), None));
    }
    list.sort_by(|a, b| a.0.total_cmp(&b.0));
    let at = list.iter().map(|s| s.0).collect();
    Ok((list.into_iter().map(|s| s.1).collect(), Some(at)))
}

/// Makes room for n more pixels among the game's images (16 M together): first by letting Lua free the images the
/// game let go of, then by forgetting the art nothing holds any more; else a Lua error that says so.
pub(crate) fn room(lua: &Lua, n: usize, what: &str) -> mlua::Result<()> {
    let st = state(lua);
    if st.borrow().images.fits(n) {
        return Ok(());
    }
    // (often the collector has come by already, and what it freed is only held by the cache)
    st.borrow_mut().images.forget_unused_art();
    if st.borrow().images.fits(n) {
        return Ok(());
    }
    // (in this order: art the collector frees is still held by the cache, and only then held by nothing else)
    lua.gc_collect()?;
    st.borrow_mut().images.forget_unused_art();
    if st.borrow().images.fits(n) {
        return Ok(());
    }
    if st.borrow().images.many() {
        return Err(runtime(format!("{what}: the game keeps as many images as the engine has room for ({IMAGES_MOST}); make them once and use them again")));
    }
    let used = st.borrow().images.used();
    Err(runtime(format!(
        "{what}: the game's images would hold {} pixels together, more than the engine's 16 M ({IMAGE_PIXELS}); make fewer or smaller canvases, or draw into one again",
        used.saturating_add(n)
    )))
}

/// The colour of a character of ASCII art. One the colours do not name is magenta, so the mistake shows.
fn colour_of(lua: &Lua, colours: &Table, ch: char) -> mlua::Result<Rgba> {
    let v: Value = colours.get(ch.to_string())?;
    Ok(if v.is_nil() { Rgba::MAGENTA } else { col(lua, &v, Rgba::MAGENTA) })
}

/// The characters some ASCII art uses ("." and " " are see-through) with their colours, in the order they come.
fn used_colours<'a>(lua: &Lua, colours: &Table, rows: impl Iterator<Item = &'a String>) -> mlua::Result<Vec<(char, Rgba)>> {
    let mut seen = [false; 128];
    let mut others = std::collections::HashSet::new();
    let mut used: Vec<(char, Rgba)> = vec![];
    for ch in rows.flat_map(|r| r.chars()) {
        if ch == '.' || ch == ' ' {
            continue;
        }
        if (ch as usize) < 128 {
            if seen[ch as usize] {
                continue;
            }
            seen[ch as usize] = true;
        } else if !others.insert(ch) {
            continue;
        }
        used.push((ch, colour_of(lua, colours, ch)?));
    }
    Ok(used)
}

/// The rows of some ASCII art. One long row named again and again is small in Lua and would be huge here, so the texts
/// count against `left`, which begins at the bytes the engine's 16 M pixels take at most as text.
fn rows_of(t: &Table, left: &mut usize, what: &str) -> mlua::Result<Vec<String>> {
    let mut rows = vec![];
    for r in t.sequence_values::<mlua::LuaString>() {
        let r = r?;
        *left = left.checked_sub(r.as_bytes().len() + 1).ok_or_else(|| runtime(format!("{what}: the art is larger than the engine's 16 M pixels ({IMAGE_PIXELS})")))?;
        rows.push(r.to_str()?.to_string());
    }
    Ok(rows)
}

/// What some art is made of, as one string: the rows, and the colour of each character they use.
fn art_key(key: &mut String, used: &[(char, Rgba)]) {
    key.push('\0');
    for (ch, c) in used {
        key.push_str(&format!("{ch}{:06x}{:02x}", c.rgb, c.a));
    }
}

/// gfx.art: pixel-core's ASCII art as an image, one for each content (the rows and the colour of each character
/// they use), so asking for it again in draw() costs a look-up.
fn art(lua: &Lua, rows: &[String], colours: &Table) -> mlua::Result<Rc<Picture>> {
    let used = used_colours(lua, colours, rows.iter())?;
    let mut key = rows.join("\n");
    art_key(&mut key, &used);
    if let Some(p) = state(lua).borrow().images.art(&key) {
        return Ok(p);
    }
    let (w, h) = gfx::ascii_size(rows);
    room(lua, w.saturating_mul(h), "gfx.art")?;
    // (looked up once a pixel: a table for the plain characters, which nearly all art is made of)
    let mut plain = [Rgba::MAGENTA; 128];
    let mut others = HashMap::new();
    for &(ch, c) in &used {
        if (ch as usize) < 128 { plain[ch as usize] = c } else { others.insert(ch, c); }
    }
    let img = gfx::ascii(rows, |ch| if (ch as usize) < 128 { plain[ch as usize] } else { others.get(&ch).copied().unwrap_or(Rgba::MAGENTA) });
    let st = state(lua);
    let mut st = st.borrow_mut();
    let p = st.images.picture(img, true);
    st.images.keep_art(key, p.clone());
    Ok(p)
}

/// sprite.art's frames: rows (one frame), a list of frames (each a list of rows), or a table of animations, name →
/// either of those two; sorted by name.
fn frames_of(v: &Value) -> mlua::Result<Vec<(String, Vec<Vec<String>>)>> {
    let mut left = 4 * IMAGE_PIXELS;
    let bad = || runtime("sprite.art: frames are a list of rows (one frame), a list of frames (each a list of rows), or a table of animations (name → frames)");
    let Value::Table(t) = v else { return Err(bad()) };
    let mut frames = |t: &Table| -> mlua::Result<Vec<Vec<String>>> {
        match t.raw_get::<Value>(1)? {
            Value::String(_) => Ok(vec![rows_of(t, &mut left, "sprite.art")?]),
            Value::Table(_) => t.sequence_values::<Table>().map(|f| rows_of(&f?, &mut left, "sprite.art")).collect(),
            _ => Err(bad()),
        }
    };
    if !t.raw_get::<Value>(1)?.is_nil() {
        return Ok(vec![("default".into(), frames(t)?)]);
    }
    let mut out = vec![];
    for pair in t.pairs::<String, Table>() {
        let (name, f) = pair?;
        out.push((name, frames(&f)?));
    }
    if out.is_empty() {
        return Err(bad());
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

/// sprite.art(name, frames, colours, opts): an asset made of ASCII art, so sprite.new(name, x, y) works as with any
/// asset (layers, overlaps, tint, animation). opts {fps = 8, anchor = {ax, ay}} (default: the middle of the cell).
/// Again with the same name, the asset is replaced (and left as it is when nothing changed).
fn sprite_art(lua: &Lua, name: String, frames: Value, colours: Table, o: Option<Table>) -> mlua::Result<()> {
    let anims = frames_of(&frames)?;
    if let Some((anim, _)) = anims.iter().find(|a| a.1.is_empty()) {
        return Err(runtime(format!("sprite.art: the animation “{anim}” of “{name}” has no frames")));
    }
    let fps = match &o {
        Some(o) => o.get::<Option<f32>>("fps")?.unwrap_or(8.0),
        None => 8.0,
    }
    .max(0.01);
    let anchor: Option<[i32; 2]> = match o.as_ref().map(|o| o.get::<Value>("anchor")).transpose()? {
        Some(Value::Table(t)) => Some([px(t.get::<Option<f64>>(1)?.unwrap_or(0.0)), px(t.get::<Option<f64>>(2)?.unwrap_or(0.0))]),
        _ => None,
    };
    let used = used_colours(lua, &colours, anims.iter().flat_map(|a| a.1.iter()).flatten())?;
    let mut key = format!("{fps}|{anchor:?}");
    for (anim, frames) in &anims {
        key.push('\u{1}');
        key.push_str(anim);
        for f in frames {
            key.push('\u{2}');
            key.push_str(&f.join("\n"));
        }
    }
    art_key(&mut key, &used);
    let st = state(lua);
    let old = st.borrow().images.assets.get(&name).cloned();
    if old.as_ref().is_some_and(|o| o.0 == key) && st.borrow().assets.contains_key(&name) {
        return Ok(());
    }
    // each animation one row of cells, each cell as big as its biggest frame
    let sizes: Vec<(usize, usize, usize)> = anims
        .iter()
        .map(|(_, frames)| {
            let (w, h) = frames.iter().map(|f| gfx::ascii_size(f)).fold((1, 1), |a, b| (a.0.max(b.0), a.1.max(b.1)));
            (w, h, frames.len())
        })
        .collect();
    let size = sizes.iter().fold(0usize, |a, (w, h, n)| a.saturating_add(w.saturating_mul(*h).saturating_mul(*n)));
    room(lua, size.saturating_sub(old.map_or(0, |o| o.1)), "sprite.art")?;
    let colour = |ch: char| used.iter().find(|u| u.0 == ch).map_or(Rgba::MAGENTA, |u| u.1);
    let mut sheets = HashMap::new();
    for ((anim, frames), &(cw, ch, n)) in anims.iter().zip(&sizes) {
        let mut image = Image { w: (cw * n) as u32, h: ch as u32, rgba: vec![0; cw * n * ch * 4] };
        for (k, rows) in frames.iter().enumerate() {
            let f = gfx::ascii(rows, colour);
            let fw = f.w as usize * 4;
            for y in 0..f.h as usize {
                let at = (y * cw * n + k * cw) * 4;
                image.rgba[at..at + fw].copy_from_slice(&f.rgba[y * fw..(y + 1) * fw]);
            }
        }
        let anchor = anchor.unwrap_or([cw as i32 / 2, ch as i32 / 2]);
        sheets.insert(anim.clone(), Sheet { image: image.into(), cell: [cw as u32, ch as u32], anchor, sides: 1, frames: n as u32, fps, looped: true });
    }
    let first = if sheets.contains_key("default") { "default".to_string() } else { anims[0].0.clone() };
    let mut st = st.borrow_mut();
    // (an asset drawn from its compiled model is replaced too: from now on the art shows, not the model)
    st.models.remove(&name);
    st.assets.insert(name.clone(), Asset { anims: sheets, first });
    st.images.assets.insert(name.clone(), (key, size));
    st.keep_made(name);
    Ok(())
}

/// `palette`: the game's palette, name → "#rrggbb", read only (its colours come from game.json "palette"); a name is
/// found as the drawing finds it, as written or in any case.
fn palette(lua: &Lua, g: &Table) -> mlua::Result<()> {
    let names = lua.create_table()?;
    for (name, c) in state(lua).borrow().palette.entries() {
        names.raw_set(name, c.hex())?;
    }
    let meta = lua.create_table()?;
    meta.raw_set(
        "__index",
        lua.create_function(|lua, (_, k): (Value, Value)| match k {
            Value::String(k) => Ok(state(lua).borrow().palette.get(&k.to_str()?).map(|c| c.hex())),
            _ => Ok(None),
        })?,
    )?;
    meta.raw_set(
        "__newindex",
        lua.create_function(|_, (_, k): (Value, Value)| -> mlua::Result<()> {
            Err(runtime(format!("palette is read only (“{}”): its colours come from game.json's \"palette\"", k.to_string().unwrap_or_default())))
        })?,
    )?;
    let next: Function = g.get("next")?;
    meta.raw_set("__pairs", lua.create_function(move |_, _: Value| Ok((next.clone(), names.clone(), Value::Nil)))?)?;
    meta.raw_set("__metatable", "palette")?;
    let t = lua.create_table()?;
    t.set_metatable(Some(meta))?;
    g.set("palette", t)
}

pub(crate) fn install(lua: &Lua, g: &Table) -> mlua::Result<()> {
    let gfx_t = lua.create_table()?;

    // where the following draws go (every frame begins at the defaults); each returns what it was before, so a helper
    // can put it back
    gfx_t.set(
        "layer",
        lua.create_function(|lua, z: Option<f64>| {
            let st = state(lua);
            let was = std::mem::replace(&mut st.borrow_mut().draws.now.layer, z.map(px));
            Ok(was)
        })?,
    )?;
    gfx_t.set(
        "world",
        lua.create_function(|lua, on: Option<bool>| {
            let st = state(lua);
            let was = std::mem::replace(&mut st.borrow_mut().draws.now.world, on.unwrap_or(false));
            Ok(was)
        })?,
    )?;
    gfx_t.set(
        "blend",
        lua.create_function(|lua, mode: Option<String>| {
            let b = match mode.as_deref() {
                None => Blend::Normal,
                Some(m) => Blend::named(m).ok_or_else(|| runtime(format!("gfx.blend: “{m}” is not a way to blend (\"normal\", \"add\", \"multiply\" or \"erase\")")))?,
            };
            let st = state(lua);
            let was = std::mem::replace(&mut st.borrow_mut().draws.now.blend, b);
            Ok(was.name())
        })?,
    )?;
    gfx_t.set(
        "target",
        lua.create_function(|lua, img: Option<UserDataRef<ImageRef>>| {
            if img.as_ref().is_some_and(|i| i.0.art) {
                return Err(runtime("gfx.target: an image of gfx.art is one image for every call with the same art and is not drawn into; draw it into a gfx.canvas and draw into that"));
            }
            let st = state(lua);
            let draws = &mut st.borrow_mut().draws;
            // (while a frame of sprite.sheet is drawn, its picture is what the screen is otherwise)
            let page = draws.page.clone();
            let was = std::mem::replace(&mut draws.now.target, img.map(|i| i.0.clone()).or_else(|| page.clone()));
            Ok(was.filter(|w| page.is_none_or(|p| !Rc::ptr_eq(w, &p))).map(ImageRef))
        })?,
    )?;

    // shapes: positions and sizes floored; radii, strengths and ratios as given, and the centres of circle, ring and
    // glow too
    // (pixel's fourth argument is pixel-core's blendPx alpha, and addPx's strength under "add": a fraction, used as
    // it is; left out, all of the colour)
    gfx_t.set(
        "pixel",
        lua.create_function(|lua, (x, y, c, a): (f64, f64, Value, Option<f64>)| put(lua, Op::Pixel(px(x), px(y), col(lua, &c, Rgba::WHITE), part(a))))?,
    )?;
    gfx_t.set(
        "rect",
        lua.create_function(|lua, (x, y, w, h, c): (f64, f64, f64, f64, Value)| put(lua, Op::Rect(px(x), px(y), px(w), px(h), col(lua, &c, Rgba::WHITE))))?,
    )?;
    gfx_t.set(
        "frame",
        lua.create_function(|lua, (x, y, w, h, c): (f64, f64, f64, f64, Value)| put(lua, Op::Frame(px(x), px(y), px(w), px(h), col(lua, &c, Rgba::WHITE))))?,
    )?;
    gfx_t.set(
        "line",
        lua.create_function(|lua, (x1, y1, x2, y2, c, w): (f64, f64, f64, f64, Value, Option<f64>)| {
            put(lua, Op::Line(px(x1), px(y1), px(x2), px(y2), col(lua, &c, Rgba::WHITE), w.map_or(1, px).clamp(1, 64)))
        })?,
    )?;
    gfx_t.set("circle", lua.create_function(|lua, (x, y, r, c): (f64, f64, f64, Value)| put(lua, Op::Circle(centre(x), centre(y), r, col(lua, &c, Rgba::WHITE))))?)?;
    gfx_t.set(
        "ring",
        lua.create_function(|lua, (x, y, r, c, o): (f64, f64, f64, Value, Option<Table>)| {
            let get = |k: &str, d: f64| -> mlua::Result<f64> {
                Ok(match &o {
                    Some(o) => o.get::<Option<f64>>(k)?.unwrap_or(d),
                    None => d,
                })
            };
            let op = Op::Ring { x: centre(x), y: centre(y), r, c: col(lua, &c, Rgba::WHITE), w: get("w", 1.0)?.min(64.0), dash: get("dash", 0.0)?, phase: get("phase", 0.0)? };
            put(lua, op)
        })?,
    )?;
    gfx_t.set(
        "tri",
        lua.create_function(|lua, (x1, y1, x2, y2, x3, y3, c): (f64, f64, f64, f64, f64, f64, Value)| {
            put(lua, Op::Poly(vec![(px(x1), px(y1)), (px(x2), px(y2)), (px(x3), px(y3))], col(lua, &c, Rgba::WHITE)))
        })?,
    )?;
    gfx_t.set(
        "poly",
        lua.create_function(|lua, (pts, c): (Table, Value)| {
            // {x1, y1, x2, y2, ...}, or {{x1, y1}, {x2, y2}, ...}
            let mut flat: Vec<f64> = vec![];
            for v in pts.sequence_values::<Value>() {
                match v? {
                    Value::Table(p) => flat.extend([p.get::<f64>(1)?, p.get::<f64>(2)?]),
                    v => flat.push(f64::from_lua(v, lua)?),
                }
            }
            put(lua, Op::Poly(flat.chunks_exact(2).map(|p| (px(p[0]), px(p[1]))).collect(), col(lua, &c, Rgba::WHITE)))
        })?,
    )?;
    gfx_t.set(
        "glow",
        lua.create_function(|lua, (x, y, r, c, power): (f64, f64, f64, Value, Option<f64>)| {
            put(lua, Op::Glow(centre(x), centre(y), r, col(lua, &c, Rgba::WHITE), power.unwrap_or(0.45)))
        })?,
    )?;
    gfx_t.set(
        "gradient",
        lua.create_function(|lua, (x, y, w, h, stops, dir): (f64, f64, f64, f64, Table, Option<String>)| {
            let (stops, at) = stops_of(lua, &stops)?;
            put(lua, Op::Gradient { x: px(x), y: px(y), w: px(w), h: px(h), stops, at, horizontal: dir.as_deref() == Some("h") })
        })?,
    )?;
    gfx_t.set(
        "dither",
        lua.create_function(|lua, (x, y, w, h, c1, c2, ratio): (f64, f64, f64, f64, Value, Value, Option<f64>)| {
            put(lua, Op::Dither(px(x), px(y), px(w), px(h), col(lua, &c1, Rgba::BLACK), col(lua, &c2, Rgba::WHITE), ratio.unwrap_or(0.5)))
        })?,
    )?;
    gfx_t.set(
        "panel",
        lua.create_function(|lua, (x, y, w, h, fill, border, light): (f64, f64, f64, f64, Value, Value, Value)| {
            // pixel-core's panel, in Glass Parry's HUD colours unless told; light = false: no light line
            let light = match light {
                Value::Boolean(false) => None,
                v => Some(col(lua, &v, Rgba::solid(0x6d68ba))),
            };
            put(lua, Op::Panel(px(x), px(y), px(w), px(h), col(lua, &fill, Rgba::solid(0x0d0c24)), col(lua, &border, Rgba::solid(0x3a3673)), light))
        })?,
    )?;
    gfx_t.set("clear", lua.create_function(|lua, c: Value| put(lua, Op::Clear(col(lua, &c, Rgba::BLACK))))?)?;

    // text: pixel-core's 5 × 7 font, or font = "tiny" or "book"; returns the width
    gfx_t.set(
        "text",
        lua.create_function(|lua, (x, y, t, c, o): (f64, f64, Value, Value, Value)| {
            let (text, style) = (t.to_string()?, text_style(lua, &o)?);
            let w = gfx::measure(&text, style.font, style.size).0;
            put(lua, Op::Text { x: px(x), y: px(y), text, c: col(lua, &c, Rgba::WHITE), style })?;
            Ok(w)
        })?,
    )?;
    gfx_t.set(
        "measure",
        lua.create_function(|lua, (t, o): (Value, Value)| {
            let (text, style) = (t.to_string()?, text_style(lua, &o)?);
            Ok(gfx::measure(&text, style.font, style.size))
        })?,
    )?;
    // a text in lines no wider than this, with the options it is drawn with
    gfx_t.set(
        "wrap",
        lua.create_function(|lua, (t, width, o): (Value, f64, Value)| {
            let (text, style) = (t.to_string()?, text_style(lua, &o)?);
            let lines = lua.create_table()?;
            crate::font::wrap(style.font, &text, px(width) / style.size, |line| lines.raw_push(line))?;
            Ok(lines)
        })?,
    )?;

    // images
    gfx_t.set("art", lua.create_function(|lua, (rows, colours): (Table, Table)| art(lua, &rows_of(&rows, &mut (4 * IMAGE_PIXELS), "gfx.art")?, &colours).map(ImageRef))?)?;
    gfx_t.set(
        "canvas",
        lua.create_function(|lua, (w, h): (f64, f64)| {
            let (w, h) = (px(w), px(h));
            if w < 1 || h < 1 {
                return Err(runtime(format!("gfx.canvas: {w} × {h} is no size (at least 1 × 1)")));
            }
            let n = (w as usize).saturating_mul(h as usize); // (no wrap on 32 bits: the web player)
            room(lua, n, "gfx.canvas")?;
            let img = Image { w: w as u32, h: h as u32, rgba: vec![0; n * 4] };
            Ok(ImageRef(state(lua).borrow_mut().images.picture(img, false)))
        })?,
    )?;
    // (only what nothing but the cache holds: an image a script still has in its hands, or a draw shows, is held)
    gfx_t.set(
        "forget",
        lua.create_function(|lua, ()| {
            let st = state(lua);
            let mut st = st.borrow_mut();
            st.images.forget_unused_art();
            Ok(st.images.used())
        })?,
    )?;
    gfx_t.set(
        "draw",
        lua.create_function(|lua, (img, x, y, o): (UserDataRef<ImageRef>, f64, f64, Option<Table>)| {
            let pixels = img.0.pixels();
            let (look, anchor) = look_of(lua, o.as_ref())?;
            put(lua, Op::Image { pivot: anchor.pivot(pixels.w, pixels.h), img: pixels, x: px(x), y: px(y), look })
        })?,
    )?;

    // pixel-core's helpers, the same numbers as there
    gfx_t.set(
        "mix",
        lua.create_function(|lua, (a, b, t): (Value, Value, f64)| Ok(gfx::mix(col(lua, &a, Rgba::BLACK), col(lua, &b, Rgba::BLACK), t).hex()))?,
    )?;
    gfx_t.set(
        "hash",
        lua.create_function(|_, (x, y, seed): (f64, f64, Option<f64>)| Ok(gfx::hash2d(gfx::js_i32(x), gfx::js_i32(y), gfx::js_i32(seed.unwrap_or(0.0)))))?,
    )?;
    gfx_t.set("bayer", lua.create_function(|_, (x, y): (f64, f64)| Ok(gfx::bayer(px(x), px(y))))?)?;
    crate::lua_many::install(lua, &gfx_t)?;
    crate::lua_depth::install(lua, &gfx_t)?;
    g.set("gfx", gfx_t)?;

    palette(lua, g)?;

    // math.rng(seed): pixel-core's makeRng; without a seed, one from math.random (math.randomseed fixes it)
    let math: Table = g.get("math")?;
    let random: Function = math.get("random")?;
    math.set(
        "rng",
        lua.create_function(move |lua, seed: Value| {
            let seed = match &seed {
                Value::Nil => random.call::<i64>((0, i32::MAX))? as i32,
                // (a text that is no number: the day, a word, a player's name; FNV-1a of its bytes)
                Value::String(s) if lua.coerce_number(seed.clone())?.is_none() => s.as_bytes().iter().fold(0x811c_9dc5_u32, |n, b| (n ^ *b as u32).wrapping_mul(0x0100_0193)) as i32,
                _ => gfx::js_i32(f64::from_lua(seed, lua)?),
            };
            Ok(LuaRng(gfx::Rng::new(seed)))
        })?,
    )?;

    let sprite: Table = g.get("sprite")?;
    crate::lua_sheet::install(lua, &sprite, &math)?;
    sprite.set(
        "art",
        lua.create_function(|lua, (name, frames, colours, o): (String, Value, Table, Option<Table>)| sprite_art(lua, name, frames, colours, o))?,
    )?;
    Ok(())
}
