//! `gfx.many`, `gfx.lines` and `gfx.polys` for Lua: many small pictures, lines or polygons out of one flat list of
//! numbers. A thing drawn by a call of its own costs the call, its options table and a draw to sort; here all of them are
//! one draw, and Lua's table is read in one go (`lua_listnumbers`). The pixels are those of the single calls: the
//! pen draws each as `gfx.draw`, `gfx.line` and `gfx.poly` do (`Pen::many`).
//!
//! A number that is none is an error with its line; a picture or a colour there is none of is left out, with one line
//! in the log.

use crate::gfx::{Op, Own, Rgba, Thing};
use crate::lua_api::state;
use crate::lua_gfx::{col, look_of, put, px, runtime, ImageRef};
use crate::lua_sound::{a, say};
use mlua::{ffi, Lua, Table, UserDataRef, Value};
use std::ffi::{c_int, c_void};

unsafe extern "C-unwind" {
    fn lua_listnumbers(list: *const c_void, from: ffi::lua_Integer, n: usize, out: *mut f64, kinds: *mut c_int, whole: *mut u8) -> usize;
}

/// The numbers a picture may have in the list, in any order; "_" is one of the game's own.
const FIELDS: [&str; 10] = ["x", "y", "frame", "flip", "sx", "sy", "angle", "alpha", "row", "_"];
/// The most numbers one thing has, and the most corners a polygon.
const STRIDE_MOST: usize = 64;
const CORNERS_MOST: usize = 16;

/// How many things are drawn, and from which on.
struct Range {
    from: usize,
    n: usize,
    stride: usize,
}

impl Range {
    /// `n` of them from the `from`th on; without an `n` all the list has.
    fn of(list: &Table, from: usize, n: Option<f64>, stride: usize) -> Range {
        let n = match n {
            Some(n) => n.max(0.0) as usize,
            None => (list.raw_len() / stride).saturating_sub(from),
        };
        Range { from, n, stride }
    }

    /// Hands out the numbers of each, one after the other.
    fn each(&self, lua: &Lua, list: &Table, what: &str, mut f: impl FnMut(&[f64])) -> mlua::Result<()> {
        // (the list has them, or this ends in an error before anything grows with n)
        let has = list.raw_len();
        if self.n > has.saturating_sub(self.from * self.stride) / self.stride && self.n > 0 {
            return Err(runtime(format!("{what}: the list has {has} numbers, too few for {} things of {} numbers{}", self.n, self.stride, if self.from > 0 { format!(" from the {}th on", self.from + 1) } else { String::new() })));
        }
        crate::guard::spend(lua, self.n);
        let mut some = [0.0f64; 1024];
        let at_once = some.len() / self.stride;
        let mut done = 0;
        while done < self.n {
            let k = (self.n - done).min(at_once);
            let first = (self.from + done) * self.stride + 1;
            // (the table is held by `list`, and reading it neither raises nor changes it)
            let got = unsafe { lua_listnumbers(list.to_pointer(), first as ffi::lua_Integer, k * self.stride, some.as_mut_ptr(), &mut 0, std::ptr::null_mut()) };
            if got < k * self.stride {
                let at = first + got;
                return Err(runtime(format!("{what}: number {at} of the list is {}, not a number", a(&list.raw_get::<Value>(at)?))));
            }
            some[..k * self.stride].chunks_exact(self.stride).for_each(&mut f);
            done += k;
        }
        Ok(())
    }

    /// Room for something of each, unless the list is too short for them.
    fn room<T>(&self, list: &Table) -> Vec<T> {
        Vec::with_capacity(self.n.min(list.raw_len() / self.stride))
    }
}

/// The place in a list of `len` a number of the script's names, counted from 1. None: 0 (nothing is drawn), or one there
/// is not, which `wrong` keeps.
fn pick(k: f64, len: usize, wrong: &mut Option<f64>) -> Option<u16> {
    let k = k.floor();
    if k >= 1.0 && k <= len as f64 {
        return Some((k - 1.0) as u16);
    }
    if k != 0.0 {
        *wrong = Some(k);
    }
    None
}

fn said(lua: &Lua, wrong: Option<f64>, what: &str, of: &str, len: usize) {
    if let Some(k) = wrong {
        say(&mut state(lua).borrow_mut(), format!("{what}: there is no {of} {k} (there are {len}, and 0 draws nothing); what asks for it is left out"));
    }
}

/// What the numbers of a picture are: `{ "x", "y", "frame", "flip" }`, or how many of these four; without either the
/// first three.
fn fields(o: &Value) -> mlua::Result<(Vec<usize>, usize)> {
    let what = "gfx.many";
    let first = |n: usize| (0..n).collect::<Vec<_>>();
    Ok(match o {
        Value::Nil => (first(3), 0),
        Value::Integer(n) if (2..=4).contains(n) => (first(*n as usize), 0),
        Value::Table(t) => {
            let names: Vec<String> = t.sequence_values::<String>().collect::<mlua::Result<_>>().map_err(|_| runtime(format!("{what}: what the numbers are is a list of names, {{ \"x\", \"y\", \"frame\" }}")))?;
            if names.len() > STRIDE_MOST {
                return Err(runtime(format!("{what}: a picture has {STRIDE_MOST} numbers at most")));
            }
            let mut own = vec![];
            for n in &names {
                let k = FIELDS.iter().position(|f| f == n).ok_or_else(|| runtime(format!("{what}: a picture has no “{n}” (it may have {})", FIELDS.join(", "))))?;
                if n != "_" && own.contains(&k) {
                    return Err(runtime(format!("{what}: “{n}” stands twice in what the numbers are")));
                }
                own.push(k);
            }
            if own.is_empty() {
                own = first(3);
            }
            if !own.contains(&0) || !own.contains(&1) {
                return Err(runtime(format!("{what}: a picture needs its x and its y")));
            }
            (own, t.get::<Option<f64>>("from")?.map_or(0, |f| (f.max(1.0) - 1.0) as usize))
        }
        other => return Err(runtime(format!("{what}: what follows is {{ \"x\", \"y\", \"frame\", … }} (what the numbers are) or how many a picture has, 2 to 4, not {}", if other.is_number() { "another number".into() } else { a(other) }))),
    })
}

fn many(lua: &Lua, (images, list, n, o): (Value, Table, Option<f64>, Value)) -> mlua::Result<()> {
    let what = "gfx.many";
    let (own, from) = fields(&o)?;
    let (look, anchor) = look_of(lua, o.as_table())?;
    let held = |i: &ImageRef| {
        let p = i.0.pixels();
        let pivot = anchor.pivot(p.w, p.h);
        (p, pivot)
    };
    let imgs = match &images {
        Value::UserData(u) if u.is::<ImageRef>() => vec![held(&*u.borrow::<ImageRef>()?)],
        Value::Table(t) => (1..=t.raw_len().min(u16::MAX as usize))
            .map(|i| t.raw_get::<UserDataRef<ImageRef>>(i).map(|i| held(&i)).map_err(|_| runtime(format!("{what}: number {i} of the images is no image"))))
            .collect::<mlua::Result<Vec<_>>>()?,
        other => return Err(runtime(format!("{what}: the first is an image or a list of images, not {}", a(other)))),
    };
    let range = Range::of(&list, from, n, own.len());
    // (where in a picture's numbers each of its fields is)
    let at = |f: &str| own.iter().position(|k| FIELDS[*k] == f);
    let (x, y, frame, flip) = (at("x").unwrap(), at("y").unwrap(), at("frame"), at("flip"));
    let more = [at("sx"), at("sy"), at("angle"), at("alpha"), at("row")];
    let mut things = range.room(&list);
    let mut owns = if more.iter().any(|m| m.is_some()) { range.room(&list) } else { vec![] };
    let mut wrong = None;
    range.each(lua, &list, what, |v| {
        let Some(img) = pick(frame.map_or(1.0, |f| v[f]), imgs.len(), &mut wrong) else { return };
        let turned = flip.map_or(0, |f| v[f] as i32);
        things.push(Thing { x: px(v[x]), y: px(v[y]), img, flip: turned & 1 != 0, flipy: turned & 2 != 0 });
        if more.iter().any(|m| m.is_some()) {
            let [sx, sy, angle, alpha, row] = more.map(|m| m.map(|m| v[m]));
            owns.push(Own {
                sx: sx.map_or(1.0, |s| s as f32),
                sy: sy.map_or(1.0, |s| s as f32),
                spin: angle.map_or(0.0, |s| s as f32),
                alpha: alpha.map_or(1.0, |s| s.clamp(0.0, 1.0)),
                // (a row above the picture is none of it, as one below is)
                row: row.map(|r| if r >= 0.0 { r as u32 } else { u32::MAX }),
            });
        }
    })?;
    said(lua, wrong, what, "image", imgs.len());
    if things.is_empty() {
        return Ok(());
    }
    put(lua, Op::Many { imgs, things, own: owns, look })
}

/// One colour, or a list of them: then the last number of each thing says which.
fn colours(lua: &Lua, c: &Value) -> mlua::Result<(Vec<Rgba>, bool)> {
    Ok(match c {
        Value::Table(t) => (t.sequence_values::<Value>().take(u16::MAX as usize).map(|c| Ok(col(lua, &c?, Rgba::WHITE))).collect::<mlua::Result<_>>()?, true),
        c => (vec![col(lua, c, Rgba::WHITE)], false),
    })
}

fn lines(lua: &Lua, (list, n, c, w): (Table, Option<f64>, Value, Option<f64>)) -> mlua::Result<()> {
    let what = "gfx.lines";
    let (colours, each) = colours(lua, &c)?;
    let range = Range::of(&list, 0, n, 4 + each as usize);
    let (mut lines, mut wrong) = (range.room(&list), None);
    range.each(lua, &list, what, |v| {
        if let Some(c) = pick(if each { v[4] } else { 1.0 }, colours.len(), &mut wrong) {
            lines.push(([px(v[0]), px(v[1]), px(v[2]), px(v[3])], c));
        }
    })?;
    said(lua, wrong, what, "colour", colours.len());
    if lines.is_empty() {
        return Ok(());
    }
    put(lua, Op::Lines(lines, colours, w.map_or(1, px).clamp(1, 64)))
}

fn polys(lua: &Lua, (list, n, c, corners): (Table, Option<f64>, Value, Option<f64>)) -> mlua::Result<()> {
    let what = "gfx.polys";
    let corners = corners.unwrap_or(3.0);
    if !(2.0..=CORNERS_MOST as f64).contains(&corners) {
        return Err(runtime(format!("{what}: a polygon has 3 to {CORNERS_MOST} corners here, not {corners}")));
    }
    let corners = corners as usize;
    let (colours, each) = colours(lua, &c)?;
    let range = Range::of(&list, 0, n, 2 * corners + each as usize);
    let (mut pts, mut which, mut wrong) = (Vec::with_capacity(range.room::<u8>(&list).capacity() * corners), range.room(&list), None);
    range.each(lua, &list, what, |v| {
        if let Some(c) = pick(if each { v[2 * corners] } else { 1.0 }, colours.len(), &mut wrong) {
            pts.extend(v[..2 * corners].chunks_exact(2).map(|p| (px(p[0]), px(p[1]))));
            which.push(c);
        }
    })?;
    said(lua, wrong, what, "colour", colours.len());
    if which.is_empty() {
        return Ok(());
    }
    put(lua, Op::Polys { pts, corners, which, colours })
}

pub(crate) fn install(lua: &Lua, gfx_t: &Table) -> mlua::Result<()> {
    gfx_t.set("many", lua.create_function(many)?)?;
    gfx_t.set("lines", lua.create_function(lines)?)?;
    gfx_t.set("polys", lua.create_function(polys)?)
}
