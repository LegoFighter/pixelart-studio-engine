//! `gfx.depth` and `gfx.inks` for Lua: a picture that knows how near each of its pixels is, and the flat sheets of
//! inks its faces are painted with (`depth.rs` says what they are for).

use crate::depth::{Depth, Edges, Face, Inks, Slice};
use crate::gfx::Room;
use crate::lua_api::state;
use crate::lua_gfx::{room, runtime, ImageRef};
use mlua::{Function, Lua, MetaMethod, Table, UserData, UserDataFields, UserDataMethods, UserDataRef, Value};

/// The largest side of either, so a slip in a sum is an error and not all the memory.
const SIDE: f64 = 8192.0;

/// An ink as Lua gives it: a whole number, whatever kind of number it is kept as.
fn ink(n: f64) -> u16 {
    n as u16
}

fn whole(v: f64) -> i32 {
    v.floor() as i32
}

/// What a face is painted with: one ink, a sheet, or a rule asked for every pixel that shows.
enum Fill {
    Ink(u16),
    Sheet(UserDataRef<InksRef>),
    Rule(Function),
}

fn fill(v: Value, what: &str) -> mlua::Result<Fill> {
    match v {
        Value::Integer(n) => Ok(Fill::Ink(ink(n as f64))),
        Value::Number(n) => Ok(Fill::Ink(ink(n))),
        Value::Function(f) => Ok(Fill::Rule(f)),
        Value::UserData(u) if u.is::<InksRef>() => Ok(Fill::Sheet(u.borrow()?)),
        v => Err(runtime(format!("{what}: the fill is an ink, a sheet of gfx.inks or a function, not {}", v.type_name()))),
    }
}

fn point(t: &Table) -> mlua::Result<[f64; 3]> {
    Ok([t.raw_get(1)?, t.raw_get(2)?, t.raw_get(3)?])
}

pub struct InksRef {
    inks: Inks,
    _room: Room,
}

impl UserData for InksRef {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("w", |_, this| Ok(this.inks.w));
        fields.add_field_method_get("h", |_, this| Ok(this.inks.h));
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("get", |_, this, (u, v): (f64, f64)| Ok(this.inks.get(whole(u), whole(v))));
        // (a sheet asked as a rule is)
        methods.add_meta_method(MetaMethod::Call, |_, this, (u, v): (f64, f64)| Ok(this.inks.get(whole(u), whole(v))));
        methods.add_method_mut("put", |_, this, (u, v, k): (f64, f64, f64)| {
            this.inks.put(whole(u), whole(v), ink(k));
            Ok(())
        });
        methods.add_method_mut("fill", |_, this, (u, v, w, h, with): (f64, f64, f64, f64, Value)| {
            let (u, v, w, h) = (whole(u), whole(v), w.ceil() as i32, h.ceil() as i32);
            match fill(with, "inks:fill")? {
                Fill::Ink(k) => this.inks.fill(u, v, w, h, k),
                Fill::Sheet(from) => {
                    for j in 0..h.min(from.inks.h) {
                        for i in 0..w.min(from.inks.w) {
                            this.inks.put(u + i, v + j, from.inks.get(i, j));
                        }
                    }
                }
                Fill::Rule(f) => {
                    for j in 0..h.min(SIDE as i32) {
                        for i in 0..w.min(SIDE as i32) {
                            this.inks.put(u + i, v + j, ink(f.call((i, j))?));
                        }
                    }
                }
            }
            Ok(())
        });
        methods.add_method_mut("paste", |_, this, (from, u, v, v0, v1): (UserDataRef<InksRef>, f64, f64, Option<f64>, Option<f64>)| {
            this.inks.paste(&from.inks, whole(u), whole(v), v0.map_or(0, whole), v1.map_or(from.inks.h, whole));
            Ok(())
        });
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| Ok(format!("inks({}x{})", this.inks.w, this.inks.h)));
    }
}

pub struct DepthRef {
    d: Depth,
    room: Room,
}

/// What a picture of n pixels counts among a game's images, a pixel of which is four bytes.
fn counted(n: usize, bytes: usize) -> usize {
    (n * bytes).div_ceil(4)
}

impl UserData for DepthRef {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("w", |_, this| Ok(this.d.w));
        fields.add_field_method_get("h", |_, this| Ok(this.d.h));
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method_mut("origin", |_, this, (x, y, scale): (f64, f64, Option<f64>)| {
            let scale = scale.unwrap_or(1.0);
            if !(scale > 0.0 && scale <= 8.0) {
                return Err(runtime(format!("depth:origin: a scale of {scale} (it is over 0 and at most 8)")));
            }
            (this.d.ox, this.d.oy, this.d.scale) = (x, y, scale);
            Ok(())
        });
        methods.add_method("place", |_, this, (x, y, z): (f64, f64, f64)| Ok(this.d.place(x, y, z)));
        methods.add_method_mut("clear", |_, this, ()| {
            if this.d.settled() {
                return Err(runtime("depth:clear: this picture is settled; make a new one with gfx.depth"));
            }
            this.d.clear();
            Ok(())
        });
        methods.add_method_mut("begin", |_, this, (thing, x, y, z): (f64, Option<f64>, Option<f64>, Option<f64>)| {
            this.d.begin(ink(thing), [x.unwrap_or(0.0), y.unwrap_or(0.0), z.unwrap_or(0.0)]);
            Ok(())
        });
        methods.add_method_mut("piece", |_, this, ()| {
            this.d.piece();
            Ok(())
        });
        methods.add_method_mut("edges", |_, this, how: String| {
            let how = match how.as_str() {
                "all" => Edges::All,
                "one" => Edges::One,
                "none" => Edges::None,
                _ => return Err(runtime(format!("depth:edges: “{how}” is none of \"all\", \"one\" and \"none\""))),
            };
            Ok(match this.d.set_edges(how) {
                Edges::All => "all",
                Edges::One => "one",
                Edges::None => "none",
            })
        });
        methods.add_method_mut("ceiling", |_, this, y: Option<f64>| {
            this.d.ceiling = y.unwrap_or(f64::INFINITY);
            Ok(())
        });
        methods.add_method_mut("ahead", |_, this, near: Option<f64>| {
            this.d.ahead = near;
            Ok(())
        });
        methods.add_method_mut("face", |_, this, (p, a, b, la, lb, with, step, x0, x1): (Table, Table, Table, f64, f64, Value, Option<f64>, Option<f64>, Option<f64>)| {
            let columns = x0.map(|x| [whole(x), x1.map_or(i32::MAX, whole)]);
            let f = Face { p: point(&p)?, a: point(&a)?, b: point(&b)?, la, lb, step: step.map_or(0, whole), columns };
            match fill(with, "depth:face")? {
                Fill::Ink(0) => Ok(()),
                Fill::Ink(k) => this.d.face(&f, |_, _| Ok(k)),
                Fill::Sheet(s) => this.d.face(&f, |u, v| Ok(s.inks.get(u, v))),
                Fill::Rule(rule) => this.d.face(&f, |u, v| rule.call::<f64>((u, v)).map(ink)),
            }
        });
        methods.add_method_mut("slice", |_, this, (x, y, z, r, with, step, round): (f64, f64, f64, f64, Value, Option<f64>, Option<bool>)| {
            let s = Slice { p: [x, y, z], r, step: step.map_or(0, whole), round: round.unwrap_or(false) };
            match fill(with, "depth:slice")? {
                Fill::Ink(0) => Ok(()),
                Fill::Ink(k) => this.d.slice(&s, |_, _| Ok(k)),
                Fill::Sheet(_) => Err(runtime("depth:slice: a round slice is one ink or a rule asked with how far from its middle a pixel lies (-1 to 1), not a sheet")),
                Fill::Rule(rule) => this.d.slice(&s, |nx, ny| rule.call::<f64>((nx, ny)).map(ink)),
            }
        });
        methods.add_method_mut("lines", |_, this, grounds: Option<f64>| {
            this.d.lines(grounds.map_or(0, ink));
            Ok(())
        });
        methods.add_method_mut("settle", |_, this, ()| {
            this.d.settle();
            this.room.shrink(counted(this.d.ink.len(), Depth::SETTLED));
            Ok(())
        });
        methods.add_method_mut("paste", |_, this, (from, x, y): (UserDataRef<DepthRef>, f64, f64)| {
            this.d.paste(&from.d, whole(x), whole(y), None);
            Ok(())
        });
        methods.add_method_mut("set", |_, this, (from, x, y, add): (UserDataRef<DepthRef>, f64, f64, Option<f64>)| {
            this.d.paste(&from.d, whole(x), whole(y), Some(add.unwrap_or(0.0) as f32));
            Ok(())
        });
        methods.add_method_mut("through", |_, this, (from, dx, dy, x, y, r, sum, rim): (UserDataRef<DepthRef>, f64, f64, f64, f64, f64, f64, Option<f64>)| {
            this.d.through(&from.d, whole(dx), whole(dy), whole(x), whole(y), r, sum, rim.unwrap_or(0.0));
            Ok(())
        });
        // a pixel: its ink, how near it is, its thing; nothing outside the picture
        methods.add_method("get", |_, this, (x, y): (f64, f64)| {
            let (d, x, y) = (&this.d, whole(x), whole(y));
            if x < 0 || y < 0 || x >= d.w || y >= d.h {
                return Ok((0, f64::NEG_INFINITY, 0));
            }
            let i = (y * d.w + x) as usize;
            Ok((d.ink[i], d.near[i] as f64, d.thing[i]))
        });
        methods.add_method_mut("put", |_, this, (x, y, k): (f64, f64, f64)| {
            let (d, x, y) = (&mut this.d, whole(x), whole(y));
            if x >= 0 && y >= 0 && x < d.w && y < d.h {
                let i = (y * d.w + x) as usize;
                d.ink[i] = ink(k);
            }
            Ok(())
        });
        // its inks in their colours, into an image: a list of 0xRRGGBB, the ink k at k + 1
        methods.add_method("show", |_, this, (img, colours, x, y): (UserDataRef<ImageRef>, Vec<u32>, Option<f64>, Option<f64>)| {
            into(&img, "depth:show")?;
            let (d, x, y) = (&this.d, x.map_or(0, whole), y.map_or(0, whole));
            let colours: Vec<[u8; 4]> = colours.iter().map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8, 255]).collect();
            img.0.edit(|to| {
                let (w, h) = (to.w as i32, to.h as i32);
                for py in 0.max(-y)..d.h.min(h.saturating_sub(y)) {
                    let (x0, x1) = (0.max(-x), d.w.min(w.saturating_sub(x)));
                    if x0 >= x1 {
                        break;
                    }
                    let row = &d.ink[(py * d.w + x0) as usize..(py * d.w + x1) as usize];
                    let at = ((py + y) * w + x + x0) as usize * 4;
                    for (k, px) in row.iter().zip(to.rgba[at..].chunks_exact_mut(4)) {
                        px.copy_from_slice(match *k {
                            0 => &[0; 4],
                            k => colours.get(k as usize).unwrap_or(&[255, 0, 255, 255]),
                        });
                    }
                }
            });
            Ok(())
        });
        // an upright picture set into the shown one where nothing nearer stands before it
        methods.add_method("stand", |_, this, (img, what, x, y, near, o): (UserDataRef<ImageRef>, UserDataRef<ImageRef>, f64, f64, f64, Option<Table>)| {
            into(&img, "depth:stand")?;
            let d = &this.d;
            let of = what.0.pixels();
            let (w, h) = (of.w as i32, of.h as i32);
            let (mut flip, mut foot, mut x0, mut x1) = (false, h - 1, 0, d.w);
            if let Some(o) = o {
                flip = o.get::<Option<bool>>("flip")?.unwrap_or(false);
                foot = o.get::<Option<f64>>("foot")?.map_or(foot, whole);
                x0 = o.get::<Option<f64>>("x0")?.map_or(x0, whole).max(0);
                x1 = o.get::<Option<f64>>("x1")?.map_or(x1, whole).min(d.w);
            }
            let (x, y) = (whole(x), whole(y));
            img.0.edit(|to| {
                for j in 0..h {
                    let qy = y.saturating_add(j);
                    if qy < 0 || qy >= d.h || qy >= to.h as i32 {
                        continue;
                    }
                    let close = near + (foot - j).max(0) as f64;
                    for i in 0..w {
                        let qx = x.saturating_add(i);
                        let from = ((j * w + if flip { w - 1 - i } else { i }) * 4) as usize;
                        if qx < x0 || qx >= x1 || qx >= to.w as i32 || of.rgba[from + 3] == 0 || close < d.near[(qy * d.w + qx) as usize] as f64 {
                            continue;
                        }
                        let at = (qy * to.w as i32 + qx) as usize * 4;
                        to.rgba[at..at + 3].copy_from_slice(&of.rgba[from..from + 3]);
                        to.rgba[at + 3] = 255;
                    }
                }
            });
            Ok(())
        });
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| Ok(format!("depth({}x{})", this.d.w, this.d.h)));
    }
}

fn into(img: &ImageRef, what: &str) -> mlua::Result<()> {
    if img.0.art {
        return Err(runtime(format!("{what}: an image of gfx.art is one image for every call with the same art and is not drawn into; use a gfx.canvas")));
    }
    Ok(())
}

fn sides(w: f64, h: f64, what: &str) -> mlua::Result<(i32, i32)> {
    if !(1.0..=SIDE).contains(&w) || !(1.0..=SIDE).contains(&h) {
        return Err(runtime(format!("{what}: {w} × {h} is no size (1 × 1 to {SIDE} × {SIDE})")));
    }
    Ok((whole(w), whole(h)))
}

pub(crate) fn install(lua: &Lua, gfx_t: &Table) -> mlua::Result<()> {
    gfx_t.set(
        "depth",
        lua.create_function(|lua, (w, h): (f64, f64)| {
            let (w, h) = sides(w, h, "gfx.depth")?;
            let size = counted(w as usize * h as usize, Depth::BYTES);
            room(lua, size, "gfx.depth")?;
            let room = state(lua).borrow_mut().images.room(size);
            Ok(DepthRef { d: Depth::new(w, h), room })
        })?,
    )?;
    gfx_t.set(
        "inks",
        lua.create_function(|lua, (w, h, list): (f64, f64, Option<Table>)| {
            let (w, h) = sides(w, h, "gfx.inks")?;
            let size = counted(w as usize * h as usize, 2);
            room(lua, size, "gfx.inks")?;
            let room = state(lua).borrow_mut().images.room(size);
            let mut inks = Inks::new(w, h);
            if let Some(list) = list {
                for (i, k) in inks.ink.iter_mut().enumerate() {
                    *k = list.raw_get::<Option<f64>>(i + 1)?.map_or(0, ink);
                }
            }
            Ok(InksRef { inks, _room: room })
        })?,
    )?;
    Ok(())
}
