//! The game's Lua: a sandbox (no os, io, debug, loading C or loading code from anywhere but the game's scripts) with
//! the runtime's tables. What a script may take is limited: its turns and calls a frame and its memory (`guard.rs`), and
//! what it makes the runtime keep for it (`State::note`, `State::ask`, the draws, sprites and images).

use crate::game::Source;
use crate::runtime::{Origin, SoundEvent, State, LUA_MEMORY};
use mlua::chunk::ChunkMode;
use mlua::state::{GcIncParams, GcMode};
use mlua::{Lua, LuaOptions, MetaMethod, StdLib, Table, UserData, UserDataFields, UserDataMethods, Value};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};
use std::rc::Rc;

pub(crate) type Shared = Rc<RefCell<State>>;

/// A sprite as Lua holds it: its number in the runtime.
#[derive(Clone, Copy)]
pub struct SpriteRef(pub crate::runtime::SpriteId);

pub(crate) fn state(lua: &Lua) -> Shared {
    lua.app_data_ref::<Shared>().expect("runtime state").clone()
}

fn gone() -> mlua::Error {
    mlua::Error::runtime("this sprite was removed")
}

// (what the Engine's copy of Lua has and Lua has not: lua.h there)
unsafe extern "C-unwind" {
    fn lua_whereabouts(l: *mut mlua::ffi::lua_State, levels: std::ffi::c_int) -> mlua::ffi::lua_Unsigned;
}

/// The places in the scripts the runtime was called from, each looked up once. A game that draws a few thousand shapes
/// a picture draws them from a few dozen lines, and to look one up (`look_up`) takes ten times what the draw does.
#[derive(Default)]
pub(crate) struct Places {
    known: HashMap<u64, Option<Rc<Origin>>, BuildHasherDefault<Itself>>,
    /// the last one asked for: a loop asks for the same one again and again
    last: Option<(u64, Option<Rc<Origin>>)>,
    /// the function the host calls, as a part of the number
    pub(crate) calling: u64,
}

/// The most places kept: a script that calls itself in many ways has a place for each.
const PLACES_MOST: usize = 4096;

impl Places {
    /// A script is loaded: what was known by the old code's numbers may be another place now.
    fn forget(&mut self) {
        self.known.clear();
        self.last = None;
    }
}

/// A number that is mixed well already is its own hash.
#[derive(Default)]
struct Itself(u64);

impl Hasher for Itself {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        self.0 = bytes.iter().fold(self.0, |h, b| h << 8 | *b as u64);
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = n;
    }
}

/// How far up the stack a place is looked for.
const LEVELS: usize = 16;

/// Where the script that calls the runtime is: the innermost Lua line, and the named functions up the stack.
pub(crate) fn origin(lua: &Lua) -> Option<Rc<Origin>> {
    // (it only reads what runs, so it needs no protected call)
    let at = lua.exec_raw_lua(|l| unsafe { lua_whereabouts(l.state(), LEVELS as std::ffi::c_int) }) as u64;
    let st = state(lua);
    {
        let places = &mut st.borrow_mut().places;
        let at = at ^ places.calling;
        if let Some((_, o)) = places.last.as_ref().filter(|l| l.0 == at) {
            return o.clone();
        }
        if let Some(o) = places.known.get(&at) {
            places.last = Some((at, o.clone()));
            return o.clone();
        }
    }
    let o = look_up(lua).map(Rc::new);
    let places = &mut st.borrow_mut().places;
    if places.known.len() >= PLACES_MOST {
        places.forget();
    }
    places.known.insert(at ^ places.calling, o.clone());
    o
}

fn look_up(lua: &Lua) -> Option<Origin> {
    let mut at: Option<(String, usize)> = None;
    let mut funcs: Vec<String> = vec![];
    for level in 0..LEVELS {
        let Some(frame) = lua.inspect_stack(level, |d| {
            let src = d.source().source.map(|s| s.to_string()).unwrap_or_default();
            (src, d.current_line(), d.names().name.map(|n| n.to_string()))
        }) else {
            break;
        };
        let (src, line, name) = frame;
        let Some(file) = src.strip_prefix('@') else { continue }; // (the runtime's own functions)
        if at.is_none() {
            at = Some((file.to_string(), line.unwrap_or(0)));
        }
        if let Some(n) = name {
            if funcs.len() < 3 && !funcs.contains(&n) {
                funcs.push(n);
            }
        }
    }
    funcs.reverse();
    // the outermost is the function the host called, which Lua's stack does not name
    let host = state(lua).borrow().calling.clone();
    if !host.is_empty() && funcs.first() != Some(&host) {
        funcs.insert(0, host);
        funcs.truncate(3);
    }
    at.map(|(file, line)| Origin { file, line, funcs })
}

macro_rules! field {
    ($fields:ident, $name:literal, $f:ident, $ty:ty) => {
        $fields.add_field_method_get($name, |lua, this| {
            let st = state(lua);
            let st = st.borrow();
            st.sprite(this.0).map(|s| s.$f.clone()).ok_or_else(gone)
        });
        $fields.add_field_method_set($name, |lua, this, v: $ty| {
            let st = state(lua);
            let mut st = st.borrow_mut();
            st.sprite_mut(this.0).map(|s| s.$f = v).ok_or_else(gone)
        });
    };
    // a field that moves the sprite: the place in the script that moved it last is kept
    ($fields:ident, $name:literal, $f:ident, $ty:ty, moves) => {
        $fields.add_field_method_get($name, |lua, this| {
            let st = state(lua);
            let st = st.borrow();
            st.sprite(this.0).map(|s| s.$f.clone()).ok_or_else(gone)
        });
        $fields.add_field_method_set($name, |lua, this, v: $ty| {
            let at = origin(lua);
            let st = state(lua);
            let mut st = st.borrow_mut();
            st.sprite_mut(this.0)
                .map(|s| {
                    if s.$f != v {
                        s.moved = at;
                    }
                    s.$f = v
                })
                .ok_or_else(gone)
        });
    };
}

impl UserData for SpriteRef {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        field!(fields, "x", x, f32, moves);
        field!(fields, "y", y, f32, moves);
        field!(fields, "flip", flip, bool);
        field!(fields, "visible", visible, bool);
        field!(fields, "layer", layer, i32);
        fields.add_field_method_get("dir", |lua, this| state(lua).borrow().sprite(this.0).map(|s| s.dir).ok_or_else(gone));
        fields.add_field_method_set("dir", |lua, this, v: u32| {
            state(lua).borrow_mut().sprite_mut(this.0).map(|s| {
                s.dir = v % 8;
                s.angle = None;
            }).ok_or_else(gone)
        });
        fields.add_field_method_get("angle", |lua, this| state(lua).borrow().sprite(this.0).map(|s| s.angle.unwrap_or(s.dir as f32 * 45.0)).ok_or_else(gone));
        fields.add_field_method_set("angle", |lua, this, v: f32| {
            state(lua).borrow_mut().sprite_mut(this.0).map(|s| s.angle = Some(v.rem_euclid(360.0))).ok_or_else(gone)
        });
        fields.add_field_method_get("spin", |lua, this| state(lua).borrow().sprite(this.0).map(|s| s.spin).ok_or_else(gone));
        fields.add_field_method_set("spin", |lua, this, v: f32| state(lua).borrow_mut().sprite_mut(this.0).map(|s| s.spin = v.rem_euclid(360.0)).ok_or_else(gone));
        fields.add_field_method_get("tint", |lua, this| {
            state(lua).borrow().sprite(this.0).map(|s| s.tint.map(|c| format!("#{c:06x}"))).ok_or_else(gone)
        });
        fields.add_field_method_set("tint", |lua, this, v: Option<String>| {
            let st = state(lua);
            let mut st = st.borrow_mut();
            let c = v.map(|c| st.colour(&c).rgb);
            st.sprite_mut(this.0).map(|s| s.tint = c).ok_or_else(gone)
        });
        fields.add_field_method_get("scale", |lua, this| state(lua).borrow().sprite(this.0).map(|s| s.scale).ok_or_else(gone));
        fields.add_field_method_set("scale", |lua, this, v: u32| {
            state(lua).borrow_mut().sprite_mut(this.0).map(|s| s.scale = v.clamp(1, 16)).ok_or_else(gone)
        });
        fields.add_field_method_get("anim", |lua, this| state(lua).borrow().sprite(this.0).map(|s| s.anim.clone()).ok_or_else(gone));
        fields.add_field_method_set("anim", |lua, this, mut v: String| {
            crate::runtime::cut(&mut v, crate::runtime::NAME_MOST);
            let at = origin(lua);
            let st = state(lua);
            let mut st = st.borrow_mut();
            let s = st.sprite_mut(this.0).ok_or_else(gone)?;
            if s.anim != v {
                s.anim = v;
                s.t = 0.0;
                s.played = at;
            }
            Ok(())
        });
        fields.add_field_method_get("frame", |lua, this| {
            let st = state(lua);
            let st = st.borrow();
            let s = st.sprite(this.0).ok_or_else(gone)?;
            Ok(st.sheet_of(s).map(|sh| sh.frame_at(s.t, s.fps)).unwrap_or(0))
        });
        fields.add_field_method_get("asset", |lua, this| state(lua).borrow().sprite(this.0).map(|s| s.asset.clone()).ok_or_else(gone));
        fields.add_field_method_get("name", |lua, this| state(lua).borrow().sprite(this.0).map(|s| s.name.clone()).ok_or_else(gone));
        fields.add_field_method_get("alive", |lua, this| Ok(state(lua).borrow().sprite(this.0).is_some()));
        // squash and stretch, a fade, upside down and an outline, drawn by the same sampler as every image
        field!(fields, "sx", sx, f32);
        field!(fields, "sy", sy, f32);
        field!(fields, "flipy", flipy, bool);
        fields.add_field_method_get("alpha", |lua, this| state(lua).borrow().sprite(this.0).map(|s| s.alpha).ok_or_else(gone));
        fields.add_field_method_set("alpha", |lua, this, v: f32| state(lua).borrow_mut().sprite_mut(this.0).map(|s| s.alpha = v.clamp(0.0, 1.0)).ok_or_else(gone));
        fields.add_field_method_get("outline", |lua, this| state(lua).borrow().sprite(this.0).map(|s| s.outline.map(|c| c.hex())).ok_or_else(gone));
        fields.add_field_method_set("outline", |lua, this, v: Value| {
            let st = state(lua);
            let mut st = st.borrow_mut();
            let c = match &v {
                Value::Nil | Value::Boolean(false) => None,
                Value::String(s) => Some(st.colour(&s.to_str()?)),
                _ => Some(crate::gfx::Rgba::MAGENTA),
            };
            st.sprite_mut(this.0).map(|s| s.outline = c).ok_or_else(gone)
        });
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("play", |lua, this, (anim, fps): (Option<String>, Option<f32>)| {
            let at = origin(lua);
            let st = state(lua);
            let mut st = st.borrow_mut();
            let s = st.sprite_mut(this.0).ok_or_else(gone)?;
            if let Some(mut a) = anim {
                crate::runtime::cut(&mut a, crate::runtime::NAME_MOST);
                if s.anim != a {
                    s.anim = a;
                    s.t = 0.0;
                    s.played = at;
                }
            }
            s.fps = fps;
            s.playing = true;
            Ok(())
        });
        methods.add_method("stop", |lua, this, ()| {
            state(lua).borrow_mut().sprite_mut(this.0).map(|s| s.playing = false).ok_or_else(gone)
        });
        methods.add_method("remove", |lua, this, ()| {
            state(lua).borrow_mut().remove(this.0);
            Ok(())
        });
        methods.add_method("overlaps", |lua, this, other: mlua::UserDataRef<SpriteRef>| {
            let st = state(lua);
            let st = st.borrow();
            let (Some(a), Some(b)) = (st.bounds(this.0), st.bounds(other.0)) else { return Ok(false) };
            Ok(a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3)
        });
        methods.add_method("move", |lua, this, (dx, dy): (f32, f32)| {
            state(lua).borrow_mut().sprite_mut(this.0).map(|s| {
                s.x += dx;
                s.y += dy;
            }).ok_or_else(gone)
        });
        methods.add_meta_method(MetaMethod::Eq, |_, this, other: mlua::UserDataRef<SpriteRef>| Ok(this.0 == other.0));
        methods.add_meta_method(MetaMethod::ToString, |lua, this, ()| {
            let st = state(lua);
            let st = st.borrow();
            Ok(match st.sprite(this.0) {
                Some(s) => format!("sprite({}, {:.0}, {:.0})", s.asset, s.x, s.y),
                None => "sprite(removed)".into(),
            })
        });
    }
}

/// A Lua error as a person reads it: the message and the line, without Rust's wrapping.
pub fn says(e: mlua::Error) -> String {
    match e {
        mlua::Error::CallbackError { cause, traceback } => {
            let inner = says((*cause).clone());
            let line = traceback.lines().find(|l| l.contains(".lua:")).map(|l| l.trim().to_string());
            match line {
                Some(l) if !inner.contains(".lua:") => format!("{inner} ({l})"),
                _ => inner,
            }
        }
        mlua::Error::RuntimeError(m) | mlua::Error::SyntaxError { message: m, .. } => m,
        mlua::Error::MemoryError(_) => crate::guard::full(),
        other => other.to_string(),
    }
}

/// A game asks for a button by its name: one that no key, mouse, finger or gamepad ever sends is named in the log, once.
fn known(st: &RefCell<State>, name: &str) {
    if st.borrow().asked.contains(name) {
        return;
    }
    // (only what is a name is remembered: a script can make up any number of others)
    if !crate::input::is_name(name) {
        let mut shown = name.to_string();
        crate::runtime::cut(&mut shown, 60);
        let name = shown;
        st.borrow_mut().once(format!("input: no key or button is called “{name}”, so it is never down (names: \"left\", \"action\", \"key:q\", \"mouse:right\", \"pad2:a\"; see “Input” in the reference)"));
        return;
    }
    let mut st = st.borrow_mut();
    st.asked.insert(name.to_string());
    st.pads_apart |= name.strip_prefix("pad").is_some_and(|pad| !pad.starts_with('1'));
}

/// A table whose fields `get` reads and `set` writes through the runtime state, of any type (camera.x, game.light).
/// A field `set` does not take (false) becomes the table's own; an error from `set` is the script's.
fn live_fields(
    lua: &Lua,
    t: &Table,
    get: impl Fn(&Lua, &State, &str) -> mlua::Result<Value> + 'static,
    set: impl Fn(&mut State, &str, &Value) -> mlua::Result<bool> + 'static,
) -> mlua::Result<()> {
    let meta = lua.create_table()?;
    meta.set(
        "__index",
        lua.create_function(move |lua, (_t, k): (Table, String)| get(lua, &state(lua).borrow(), &k))?,
    )?;
    meta.set(
        "__newindex",
        lua.create_function(move |lua, (t, k, v): (Table, String, Value)| {
            if set(&mut state(lua).borrow_mut(), &k, &v)? {
                return Ok(());
            }
            t.raw_set(k, v)
        })?,
    )?;
    t.set_metatable(Some(meta))?;
    Ok(())
}

/// What Lua's base library offers that neither a game nor a plugin gets: `load` and its kind run code from texts and
/// files, compiled code too, which Lua does not check. The one list: the plugins' sandbox (`pxs-export`) reads it.
pub const TAKEN_OUT: [&str; 4] = ["load", "loadstring", "loadfile", "dofile"];

/// How much of its memory Lua looks through for every bit a game asks for, in hundredths. Lua's own 100 looks through all
/// of it within two or three pictures, and a game that holds much (65 MB) then has a picture of 30 ms every few seconds;
/// with this it takes some twenty, and the memory grows by a tenth meanwhile.
const TIDY: i32 = 12;

/// A Lua with the libraries a game has and nothing in it yet. Every Lua the runtime makes comes from here, with the
/// same libraries: the one that is left out (os, with its clock and calendar) then stays out of the web player too.
pub(crate) fn bare_lua() -> mlua::Result<Lua> {
    let lua = Lua::new_with(StdLib::TABLE | StdLib::STRING | StdLib::MATH | StdLib::UTF8 | StdLib::COROUTINE, LuaOptions::default())?;
    lua.gc_set_mode(GcMode::Incremental(GcIncParams::default().step_multiplier(TIDY)));
    for name in TAKEN_OUT {
        lua.globals().set(name, Value::Nil)?;
    }
    Ok(lua)
}

/// A script of the game, ready to run: read as source text only, never as a compiled chunk.
pub(crate) fn script<'a>(lua: &Lua, code: &'a [u8], path: &str) -> mlua::chunk::Chunk<'a> {
    let st = state(lua);
    st.borrow_mut().places.forget();
    st.borrow_mut().written.extend(crate::controls::asks(&String::from_utf8_lossy(code)));
    lua.load(code).set_mode(ChunkMode::Text).set_name(format!("@{path}"))
}

/// Whether Lua can read a text as a script, without running any of it: else its words, with the line.
pub fn parses(path: &str, code: &str) -> Result<(), String> {
    let lua = bare_lua().map_err(says)?;
    lua.load(code).set_mode(ChunkMode::Text).set_name(format!("@{path}")).into_function().map(|_| ()).map_err(says)
}

pub fn new_lua(st: Shared, src: Rc<dyn Source>) -> mlua::Result<Lua> {
    let lua = bare_lua()?;
    lua.set_app_data(st.clone());
    let g = lua.globals();

    // a frame that runs too long is stopped, and stays stopped (guard.rs)
    crate::guard::install(&lua, &st)?;

    g.set(
        "print",
        lua.create_function(|lua, args: mlua::Variadic<Value>| {
            let mut line = String::new();
            for (i, v) in args.iter().enumerate() {
                if i > 0 {
                    line.push('\t');
                }
                match v.to_string() {
                    Ok(w) => line.push_str(&w),
                    // (a __tostring of the game's own ran)
                    Err(e) => match crate::guard::stopped(lua, &Value::Error(Box::new(e))) {
                        Some(why) => return Err(mlua::Error::runtime(why)),
                        None => line.push('?'),
                    },
                }
                if line.len() > crate::runtime::LOG_LINE {
                    break;
                }
            }
            state(lua).borrow_mut().note(line);
            Ok(())
        })?,
    )?;

    // require loads scripts/<name>.lua once
    let loaded = lua.create_table()?;
    let src2 = src.clone();
    g.set(
        "require",
        lua.create_function(move |lua, name: String| {
            if let Ok(v) = loaded.get::<Value>(name.as_str()) {
                if !v.is_nil() {
                    return Ok(v);
                }
            }
            if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.') {
                return Err(mlua::Error::runtime(format!("require: “{name}” is not a script name")));
            }
            let path = format!("scripts/{}.lua", name.replace('.', "/"));
            // (the game's own file first; a recipe built into the engine when it has none)
            let code = match src2.read(&path) {
                Ok(c) => c,
                Err(_) if name == "pixelcore" => {
                    let v = crate::pixelcore::open(lua)?;
                    loaded.set(name.as_str(), v.clone())?;
                    return Ok(v);
                }
                Err(e) => crate::recipes::get(&name).map(|c| c.as_bytes().to_vec()).ok_or_else(|| mlua::Error::runtime(e))?,
            };
            let v: Value = script(lua, &code, &path).call(())?;
            let v = if v.is_nil() { Value::Boolean(true) } else { v };
            loaded.set(name.as_str(), v.clone())?;
            Ok(v)
        })?,
    )?;

    // sprite
    let sprite = lua.create_table()?;
    sprite.set(
        "new",
        lua.create_function(|lua, (asset, x, y): (String, Option<f32>, Option<f32>)| {
            let at = origin(lua);
            let st = state(lua);
            let mut st = st.borrow_mut();
            let id = st.spawn(&asset, x.unwrap_or(0.0), y.unwrap_or(0.0)).map_err(mlua::Error::runtime)?;
            if let Some(s) = st.sprite_mut(id) {
                s.made = at;
            }
            Ok(SpriteRef(id))
        })?,
    )?;
    sprite.set(
        "find",
        lua.create_function(|lua, name: String| {
            let st = state(lua);
            let st = st.borrow();
            Ok(st.sprites.iter().position(|s| s.as_ref().is_some_and(|s| s.name.as_deref() == Some(&name))).map(|i| SpriteRef(st.id_of(i))))
        })?,
    )?;
    sprite.set(
        "all",
        lua.create_function(|lua, asset: Option<String>| {
            let st = state(lua);
            let st = st.borrow();
            let ids: Vec<SpriteRef> = st
                .sprites
                .iter()
                .enumerate()
                .filter(|(_, s)| s.as_ref().is_some_and(|s| asset.as_ref().is_none_or(|a| &s.asset == a)))
                .map(|(i, _)| SpriteRef(st.id_of(i)))
                .collect();
            Ok(ids)
        })?,
    )?;
    sprite.set(
        "assets",
        lua.create_function(|lua, ()| {
            let st = state(lua);
            let st = st.borrow();
            Ok(st.def.assets.iter().map(|a| a.name.clone()).collect::<Vec<_>>())
        })?,
    )?;
    g.set("sprite", sprite)?;

    // input
    let input = lua.create_table()?;
    for (name, of) in [("down", (|i| &i.down) as fn(&crate::Input) -> &HashSet<String>), ("pressed", |i| &i.pressed), ("released", |i| &i.released)] {
        input.set(
            name,
            lua.create_function(move |lua, k: String| {
                let st = state(lua);
                known(&st, &k);
                let st = st.borrow();
                Ok(of(&st.input).contains(&k) || k == "any" && !of(&st.input).is_empty())
            })?,
        )?;
    }
    // a press of the last `secs` seconds of game time (0.12 by default) that no earlier call took, once: a jump
    // pressed during a hit-stop, or a few frames before landing, still happens (Glass Parry buffers its parry so)
    input.set(
        "buffered",
        lua.create_function(|lua, (k, secs): (String, Option<f64>)| {
            let st = state(lua);
            known(&st, &k);
            let mut st = st.borrow_mut();
            let within = secs.unwrap_or(0.12).max(0.0);
            let now = st.time;
            match st.presses.get(&k) {
                Some(&t) if now - t <= within + 1e-9 => {
                    st.presses.remove(&k);
                    Ok(true)
                }
                _ => Ok(false),
            }
        })?,
    )?;
    input.set(
        "mouse",
        lua.create_function(|lua, ()| {
            let st = state(lua);
            let st = st.borrow();
            Ok((st.input.mouse.0, st.input.mouse.1, st.input.mouse_down))
        })?,
    )?;
    input.set("wheel", lua.create_function(|lua, ()| {
        let st = state(lua);
        let mut st = st.borrow_mut();
        st.wheel_asked = true;
        Ok((st.input.wheel as f64 * 1000.0).round() / 1000.0) // (1.2, and not 1.2000000477)
    })?)?;
    input.set("typed", lua.create_function(|lua, ()| lua.create_string(&state(lua).borrow().input.typed))?)?;
    // (of one gamepad when it is named, else of whatever there is)
    input.set("stick", lua.create_function(|lua, pad: Value| {
        let st = state(lua);
        let n = match pad {
            Value::Nil => return Ok(st.borrow().input.lean()),
            Value::Integer(n) => usize::try_from(n).ok(),
            Value::Number(n) if n.fract() == 0.0 => Some(n as usize),
            _ => None,
        };
        let mut st = st.borrow_mut();
        let Some(n) = n.filter(|n| (1..=crate::input::PADS).contains(n)) else {
            st.once(format!("input.stick: a gamepad is a number from 1 to {}; anything else is left out", crate::input::PADS));
            return Ok(st.input.lean());
        };
        st.pads_apart |= n > 1;
        Ok(st.input.pad_lean(n))
    })?)?;
    // the window in which the player assigns keys and buttons, for a game that has it in its own menu; and what the player
    // presses for a name, as it is assigned now: "Space", or "A" on a gamepad
    input.set("controls", lua.create_function(|lua, ()| {
        state(lua).borrow_mut().assign = true;
        Ok(())
    })?)?;
    input.set("name", lua.create_function(|lua, k: String| {
        let st = state(lua);
        known(&st, &k);
        let st = st.borrow();
        Ok(crate::controls::name_of(&st, &k))
    })?)?;
    input.set("pads", lua.create_function(|lua, ()| Ok(state(lua).borrow().input.pads.iter().filter(|p| p.is_some()).count()))?)?;
    input.set(
        "touches",
        lua.create_function(|lua, ()| {
            let fingers = state(lua).borrow().input.touches.clone();
            let list = lua.create_table()?;
            for (id, x, y) in fingers {
                let t = lua.create_table()?;
                t.set("id", id)?;
                t.set("x", x)?;
                t.set("y", y)?;
                list.push(t)?;
            }
            Ok(list)
        })?,
    )?;
    g.set("input", input)?;

    // camera
    let camera = lua.create_table()?;
    camera.set(
        "follow",
        lua.create_function(|lua, s: Option<mlua::UserDataRef<SpriteRef>>| {
            state(lua).borrow_mut().camera.follow = s.map(|s| s.0);
            Ok(())
        })?,
    )?;
    camera.set(
        "shake",
        lua.create_function(|lua, (amount, secs): (f32, Option<f32>)| {
            let st = state(lua);
            let mut st = st.borrow_mut();
            st.camera.shake = amount;
            st.camera.shake_left = secs.unwrap_or(0.3);
            Ok(())
        })?,
    )?;
    camera.set("to_world", lua.create_function(|lua, (x, y): (f32, f32)| Ok(state(lua).borrow().world_at(x, y)))?)?;
    camera.set("to_screen", lua.create_function(|lua, (x, y): (f32, f32)| Ok(state(lua).borrow().screen_at(x, y)))?)?;
    live_fields(
        &lua,
        &camera,
        |_, st, k| {
            Ok(match k {
                "x" => Value::Number(st.camera.x as f64),
                "y" => Value::Number(st.camera.y as f64),
                "glide" => Value::Boolean(st.camera.glide),
                "zoom" => Value::Number(st.camera.zoom as f64),
                _ => Value::Nil,
            })
        },
        |st, k, v| {
            let n = match v {
                Value::Integer(i) => Some(*i as f32),
                Value::Number(n) => Some(*n as f32),
                _ => None,
            };
            match (k, n) {
                ("x", Some(n)) => (st.camera.x, st.camera.follow) = (n, None),
                ("y", Some(n)) => (st.camera.y, st.camera.follow) = (n, None),
                ("zoom", Some(n)) if n > 0.0 => st.camera.zoom = n.clamp(crate::zoom::LEAST, crate::zoom::MOST),
                ("zoom", None) if v.is_nil() => st.camera.zoom = 1.0,
                // (a game of before may keep something of its own there: it goes on, and the log says what the name is now)
                ("zoom", _) => st.once("camera.zoom is a number above 0 (1 as it is drawn, 2 twice as large, 0.5 half as large): what was set is left out".into()),
                ("glide", _) => st.camera.glide = !matches!(v, Value::Nil | Value::Boolean(false)),
                _ => return Ok(false),
            }
            Ok(true)
        },
    )?;
    g.set("camera", camera)?;

    // gfx, the palette, sprite.art and math.rng (lua_gfx.rs)
    crate::lua_gfx::install(&lua, &g)?;

    // sound: the host plays it. `sound.play(name, vol, opts)`: opts `{pitch = 1, jitter = 0}` or the pitch alone. A
    // jitter of 0.06 plays each time up to 6 % higher or lower, so a hit heard twenty times a minute never sounds the
    // same twice (pixel-core pitches its sounds per hit); the offset is chosen here, the hosts only play the pitch.
    // `side` is where it comes from, -1 left to 1 right.
    fn pitched(st: &mut State, pitch: f32, jitter: f32) -> f32 {
        let mut p = if pitch.is_finite() { pitch } else { 1.0 };
        let j = if jitter.is_finite() { jitter.clamp(0.0, 1.0) } else { 0.0 };
        if j > 0.0 {
            // (xorshift64*, the top 24 bits as 0..1)
            let r = crate::lua_sound::roll(&mut st.jitter_seed);
            p *= 1.0 + j * (2.0 * r - 1.0);
        }
        p.clamp(0.25, 4.0)
    }
    let sound = lua.create_table()?;
    sound.set(
        "play",
        lua.create_function(|lua, (name, vol, opts): (String, Option<f32>, Value)| {
            let (pitch, jitter, side) = match &opts {
                Value::Table(o) => (o.get::<Option<f32>>("pitch")?.unwrap_or(1.0), o.get::<Option<f32>>("jitter")?.unwrap_or(0.0), o.get::<Option<f64>>("side")?.unwrap_or(0.0)),
                Value::Nil => (1.0, 0.0, 0.0),
                Value::Integer(i) => (*i as f32, 0.0, 0.0),
                Value::Number(n) => (*n as f32, 0.0, 0.0),
                _ => return Err(mlua::Error::runtime("sound.play: opts is {pitch = …, jitter = …, side = …} or a pitch")),
            };
            let st = state(lua);
            let mut st = st.borrow_mut();
            let pitch = pitched(&mut st, pitch, jitter);
            let file = st.def.sounds.get(&name).cloned();
            st.ask(SoundEvent::Play { name, file, volume: vol.unwrap_or(1.0), pitch, side: crate::lua_sound::side_of(side) });
            Ok(())
        })?,
    )?;
    sound.set(
        "loop",
        lua.create_function(|lua, name: String| {
            let st = state(lua);
            let mut st = st.borrow_mut();
            let file = st.def.sounds.get(&name).cloned();
            st.ask(SoundEvent::Loop { name, file });
            Ok(())
        })?,
    )?;
    sound.set(
        "stop",
        lua.create_function(|lua, name: String| {
            state(lua).borrow_mut().ask(SoundEvent::Stop { name });
            Ok(())
        })?,
    )?;
    // sound.synth, sound.define, sound.sfx, sound.hold, sound.volume, sound.mute: the synthesizer (lua_sound.rs)
    crate::lua_sound::install(&lua, &sound)?;
    g.set("sound", sound)?;
    crate::lua_music::install(&lua, &g)?;
    crate::lua_save::install(&lua, &g)?;

    // game
    let game = lua.create_table()?;
    {
        let st = state(&lua);
        let st = st.borrow();
        game.raw_set("width", st.def.width)?;
        game.raw_set("height", st.def.height)?;
        game.raw_set("name", st.def.name.clone())?;
    }
    game.set("quit", lua.create_function(|lua, ()| {
        let st = state(lua);
        let mut st = st.borrow_mut();
        st.quit = true;
        crate::lua_sound::end_held(&mut st);
        Ok(())
    })?)?;
    // what the round came to, for whoever wants to tell it: one plain line; nil takes it back
    game.set("share", lua.create_function(|lua, text: Option<String>| {
        let text = text.unwrap_or_default();
        let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
        state(lua).borrow_mut().share = Some(line.chars().filter(|c| !c.is_control()).take(crate::runtime::SHARE_MOST).collect());
        Ok(())
    })?)?;
    // the state the game is in now, held against logic/game.machine.json (rules.rs)
    game.set("enter", lua.create_function(|lua, mut name: String| {
        crate::runtime::cut(&mut name, crate::runtime::NAME_MOST);
        let st = state(lua);
        let mut st = st.borrow_mut();
        if let Some(what) = st.rules.enter(&name) {
            st.note(format!("rules: {what}"));
        }
        Ok(())
    })?)?;
    live_fields(
        &lua,
        &game,
        |lua, st, k| match k {
            "time" => Ok(Value::Number(st.time)),
            "language" => Ok(Value::String(lua.create_string(crate::tongue::now())?)),
            "date" => Ok(Value::String(lua.create_string(crate::day::today())?)),
            "hour" => Ok(Value::Number(crate::day::hour())),
            // the light the models are drawn in (models.rs): "day", "dusk", "night"
            "light" => Ok(Value::String(lua.create_string(st.models.light())?)),
            _ => Ok(Value::Nil),
        },
        |st, k, v| match (k, v) {
            ("light", Value::String(w)) => {
                st.models.set_light(&w.to_str()?).map(|_| true).map_err(mlua::Error::runtime)
            }
            ("light", _) => Err(mlua::Error::runtime("game.light is “day”, “dusk” or “night”")),
            _ => Ok(false),
        },
    )?;
    crate::agent::install(&lua, &game)?;
    crate::lua_data::install(&lua, &game, src)?;
    g.set("game", game)?;

    // (from here on: what the engine's own tables take is not the game's)
    lua.set_memory_limit(lua.used_memory() + LUA_MEMORY)?;
    Ok(lua)
}
