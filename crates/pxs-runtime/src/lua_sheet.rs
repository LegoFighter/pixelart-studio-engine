//! `sprite.sheet(name, def)`: a sprite with its sides and animations, drawn by the game's own Lua. `draw(f)` is called
//! once for every frame, into an empty picture, and what it drew is kept as an asset's sheets: a row for every side, a
//! column for every frame. From then on it is an asset like any other, and it leaves the game as files (made.rs).

use crate::gfx::{Picture, IMAGE_PIXELS};
use crate::guard;
use crate::lua_api::{says, state};
use crate::lua_gfx::{room, runtime};
use crate::made::{is_name, ANIMS, FRAMES, NAME, SIDE, SPRITES};
use crate::runtime::{Asset, DrawState};
use crate::sheet::{Image, Sheet};
use mlua::{Function, Lua, Table, Value};
use std::collections::HashMap;
use std::rc::Rc;

/// How far round a frame is looked for what `draw` drew beside it: a sword cut off at the edge is the mistake that is
/// made most. (A whole number of the 4 × 4 patterns, so that they fall as they would in the frame alone.)
const MARGIN: u32 = 16;

/// The frames of one call into the game's Lua have so many times what that call has itself: each may take as much as a
/// call of `draw()` may, since that is what drawing it afresh in every picture would take.
pub(crate) const TIMES: u64 = 10;

const FORM: &str = "sprite.sheet(\"knight\", { w = 32, h = 40, anims = { walk = { frames = 8, fps = 12 } }, draw = function(f) … end })";

struct Anim {
    name: String,
    frames: u32,
    fps: f32,
    looped: bool,
}

struct Def {
    w: u32,
    h: u32,
    anchor: [i32; 2],
    dirs: u32,
    /// the sides that look left are the mirror images of those that look right, and `draw` is not asked for them
    mirror: bool,
    anims: Vec<Anim>,
    draw: Function,
}

impl Def {
    /// The side this one is the mirror image of, when it is not drawn: of two sides left is right's; of four and eight, which
    /// go round from down, the ones past up are those before it, counted back.
    fn turned_from(&self, dir: u32) -> Option<u32> {
        match self.dirs {
            _ if !self.mirror => None,
            2 => (dir == 1).then_some(0),
            n => (dir > n / 2).then(|| n - dir),
        }
    }

    /// The column a column of the frame lies in when it is mirrored. An anchor in the middle (`w // 2`, where it is when
    /// nobody says) turns the frame as a whole, as a sprite's `flip` does, and nothing of it is lost; an even width has no
    /// column in its middle, so its feet, drawn over the two at the anchor, change places and stay. Any other anchor is the
    /// column that stays, and the rest goes round it: the feet are under the anchor on both sides, and what is further from
    /// it than the frame reaches on the other side falls out.
    fn mirrored(&self, x: i32) -> i32 {
        let (w, at) = (self.w as i32, self.anchor[0]);
        if at == w / 2 { w - 1 - x } else { 2 * at - x }
    }
}

/// A whole number within these, if it is one.
fn whole(v: &Value, least: u32, most: u32) -> Option<u32> {
    let n = match v {
        Value::Integer(n) => *n as f64,
        Value::Number(n) if n.fract() == 0.0 => *n,
        _ => return None,
    };
    (least as f64..=most as f64).contains(&n).then_some(n as u32)
}

/// A value as an error names it: a number as it is, "nothing", else what kind of thing it is.
fn shown(v: &Value) -> String {
    match v {
        Value::Nil => "nothing".into(),
        Value::Integer(n) => n.to_string(),
        Value::Number(n) => n.to_string(),
        Value::Boolean(b) => b.to_string(),
        Value::String(s) => format!("the text \"{}\"", s.to_string_lossy().chars().take(30).collect::<String>()),
        v => format!("a {}", v.type_name()),
    }
}

/// A name of a sprite or an animation: a text of 1 to `NAME` letters.
fn name_of(v: &Value) -> Option<String> {
    let Value::String(s) = v else { return None };
    Some(s.to_str().ok()?.to_string()).filter(|s| is_name(s))
}

/// What stands in a table under a name nobody reads: said once in the log, since it is mostly a slip of the pen.
fn unread(lua: &Lua, t: &Table, known: &[&str], whose: &str) -> mlua::Result<()> {
    for pair in t.pairs::<Value, Value>() {
        let Value::String(k) = pair?.0 else { continue };
        let k = k.to_string_lossy();
        if !known.contains(&k.as_str()) {
            let k: String = k.chars().take(NAME).collect();
            state(lua).borrow_mut().once(format!("sprite.sheet: {whose}: “{k}” is not read; what is read there: {}", known.join(", ")));
        }
    }
    Ok(())
}

/// The order of a sprite's animations: "default" and "idle" first, since the first one is what a new sprite shows, then
/// by name. (A table of Lua's has no order of its own.)
fn rank(name: &str) -> u8 {
    ["default", "idle"].iter().position(|n| *n == name).unwrap_or(2) as u8
}

fn read(lua: &Lua, name: &str, d: &Table) -> mlua::Result<Def> {
    let bad = |what: String| Err(runtime(format!("sprite.sheet: “{name}”{what}")));
    let mut size = [0; 2];
    for (n, k) in size.iter_mut().zip(["w", "h"]) {
        let v: Value = d.get(k)?;
        if v.is_nil() {
            return bad(format!(" has no {k}: w and h are the pixels of one frame, as in w = 32, h = 40"));
        }
        *n = match whole(&v, 1, SIDE) {
            Some(n) => n,
            None => return bad(format!(": {k} is a whole number from 1 to {SIDE}, the pixels of one frame, and not {}", shown(&v))),
        };
    }
    let [w, h] = size;
    let anchor = match d.get::<Value>("anchor")? {
        Value::Nil => [w as i32 / 2, h as i32 - 1],
        Value::Table(t) => match (whole(&t.get(1)?, 0, w), whole(&t.get(2)?, 0, h)) {
            (Some(x), Some(y)) => [x as i32, y as i32],
            _ => return bad(format!(": anchor is the place in the frame it stands on, {{ x, y }} in whole pixels from 0, 0 to {w}, {h}, as in anchor = {{ {}, {} }}", w / 2, h - 1)),
        },
        v => return bad(format!(": anchor is the place in the frame it stands on, anchor = {{ {}, {} }}, and not {}", w / 2, h - 1, shown(&v))),
    };
    let dirs = match d.get::<Value>("dirs")? {
        Value::Nil => 1,
        v => match whole(&v, 1, 8).filter(|n| [1, 2, 4, 8].contains(n)) {
            Some(n) => n,
            None => return bad(format!(": dirs is how many sides it has, 1, 2 (right, left), 4 (down, right, up, left) or 8, and not {}", shown(&v))),
        },
    };
    let mirror = match d.get::<Value>("mirror")? {
        Value::Nil => false,
        Value::Boolean(true) if dirs == 1 => return bad(": mirror = true makes the sides that look left out of those that look right, and this one has a single side: give it dirs = 2 (right, left), 4 or 8".into()),
        Value::Boolean(b) => b,
        v => return bad(format!(": mirror is true or false, whether the sides that look left are the mirror images of those that look right, and not {}", shown(&v))),
    };
    let draw = match d.get::<Value>("draw")? {
        Value::Function(f) => f,
        Value::Nil => return bad(" has no draw: give it draw = function(f) … end, which draws one frame with gfx (f.anim, f.t from 0 to just under 1, f.dir)".into()),
        v => return bad(format!(": draw is a function that draws one frame, draw = function(f) … end, and not {}", shown(&v))),
    };
    let mut anims = vec![];
    match d.get::<Value>("anims")? {
        // (a tree that stands still)
        Value::Nil => anims.push(Anim { name: "default".into(), frames: 1, fps: 8.0, looped: true }),
        Value::Table(t) => {
            for pair in t.pairs::<Value, Value>() {
                let (k, v) = pair?;
                let Some(anim) = name_of(&k) else {
                    return bad(format!(": its animations go by their names (1 to {NAME} letters), anims = {{ walk = {{ frames = 8, fps = 12 }} }}, and not by {}", shown(&k)));
                };
                let Value::Table(a) = v else {
                    return bad(format!(": “{anim}” is a table that says how it runs, {{ frames = 8, fps = 12 }}, and not {}", shown(&v)));
                };
                let v: Value = a.get("frames")?;
                let Some(frames) = whole(&v, 1, FRAMES) else {
                    return bad(format!(", “{anim}”: frames is a whole number from 1 to {FRAMES}, and not {}", shown(&v)));
                };
                let fps = match a.get::<Value>("fps")? {
                    Value::Nil => 8.0,
                    Value::Integer(n) if (1..=60).contains(&n) => n as f32,
                    Value::Number(n) if (0.1..=60.0).contains(&n) => n as f32,
                    v => return bad(format!(", “{anim}”: fps is how many frames are shown in a second, a number up to 60 (6 for breathing, 12 for a walk), and not {}", shown(&v))),
                };
                let looped = match a.get::<Value>("loop")? {
                    Value::Nil => true,
                    Value::Boolean(b) => b,
                    v => return bad(format!(", “{anim}”: loop is true, or false for what plays once and stays on its last frame, and not {}", shown(&v))),
                };
                unread(lua, &a, &["frames", "fps", "loop"], &format!("“{name}”, “{anim}”"))?;
                anims.push(Anim { name: anim, frames, fps, looped });
                if anims.len() > ANIMS {
                    return bad(format!(" has more than {ANIMS} animations, the most one sprite has: make two sprites of it"));
                }
            }
            if anims.is_empty() {
                return bad(": anims is empty; name at least one, anims = { idle = { frames = 4, fps = 5 } }, or leave anims out for a picture that stands still".into());
            }
        }
        v => return bad(format!(": anims is a table of its animations by name, anims = {{ walk = {{ frames = 8, fps = 12 }} }}, and not {}", shown(&v))),
    }
    anims.sort_by(|a, b| (rank(&a.name), &a.name).cmp(&(rank(&b.name), &b.name)));
    unread(lua, d, &["w", "h", "anchor", "dirs", "mirror", "anims", "draw"], &format!("“{name}”"))?;
    Ok(Def { w, h, anchor, dirs, mirror, anims, draw })
}

/// How many pixels past each edge of the frame (left, right, top, bottom) something was drawn that shows.
fn beside(page: &Image, w: u32, h: u32) -> [u32; 4] {
    let mut out = [0; 4];
    for (i, p) in page.rgba.chunks_exact(4).enumerate() {
        if p[3] < 128 {
            continue;
        }
        let (x, y) = (i as u32 % page.w, i as u32 / page.w);
        let past = [MARGIN.saturating_sub(x), (x + 1).saturating_sub(MARGIN + w), MARGIN.saturating_sub(y), (y + 1).saturating_sub(MARGIN + h)];
        for (o, n) in out.iter_mut().zip(past) {
            *o = (*o).max(n);
        }
    }
    out
}

/// Lays the mirror image of a side's row of cells into another's; how far past the left and the right edge what shows of it
/// reaches.
fn mirror(d: &Def, image: &mut Image, from: u32, to: u32) -> [u32; 2] {
    let mut past = [0; 2];
    let cell = d.w as i32;
    for y in 0..d.h {
        for x in 0..image.w {
            let at = ((from * d.h + y) * image.w + x) as usize * 4;
            let p: [u8; 4] = image.rgba[at..at + 4].try_into().unwrap();
            let (k, x) = (x as i32 / cell, d.mirrored(x as i32 % cell));
            if (0..cell).contains(&x) {
                let at = ((to * d.h + y) * image.w) as usize + (k * cell + x) as usize;
                image.rgba[at * 4..at * 4 + 4].copy_from_slice(&p);
            } else if p[3] >= 128 {
                past = [past[0].max(-x), past[1].max(x - cell + 1)];
            }
        }
    }
    past.map(|n| n as u32)
}

/// Whether the right side and the left one came out as the same picture, where both were drawn and there is something on
/// them: `draw` did not look at `f.dir`.
fn same_sides(d: &Def, sheets: &HashMap<String, Sheet>) -> bool {
    let (right, left) = match d.dirs {
        2 => (0, 1),
        4 => (1, 3),
        8 => (2, 6),
        _ => return false,
    };
    !d.mirror && {
        let row = |s: &Sheet, n: u32| {
            let size = (s.image.w * d.h) as usize * 4;
            n as usize * size..(n as usize + 1) * size
        };
        sheets.values().all(|s| s.image.rgba[row(s, right)] == s.image.rgba[row(s, left)]) && sheets.values().any(|s| s.image.rgba[row(s, right)].iter().any(|b| *b != 0))
    }
}

/// One frame: `draw(f)` with everything as at the beginning of a picture and `page` for its screen. Whatever it sets (the
/// target, the layer, the blend, the camera) is as before afterwards, whether it ran through or not.
fn frame(lua: &Lua, d: &Def, a: &Anim, page: &Rc<Picture>, dir: u32, k: u32, chance: &Chance) -> mlua::Result<()> {
    let f = lua.create_table()?;
    f.raw_set("anim", a.name.as_str())?;
    f.raw_set("frame", k + 1)?;
    f.raw_set("frames", a.frames)?;
    f.raw_set("t", k as f64 / a.frames as f64)?;
    f.raw_set("dir", dir)?;
    page.edit(|i| i.rgba.fill(0));
    chance.begin()?;
    let st = state(lua);
    let (now, camera, most) = {
        let mut st = st.borrow_mut();
        st.draws.page = Some(page.clone());
        let now = std::mem::replace(&mut st.draws.now, DrawState { target: Some(page.clone()), ..DrawState::default() });
        (now, st.camera.clone(), st.most.min(st.sheets_left))
    };
    guard::grant(lua, most)?;
    let ran = d.draw.call::<()>(f);
    let used = guard::used(lua, most);
    let mut st = st.borrow_mut();
    st.draws.now = now;
    st.draws.page = None;
    st.camera = camera;
    st.sheets_left = st.sheets_left.saturating_sub(used);
    ran
}

/// `math.random` begins the same for every frame of a sprite, so that what is strewn by it (stones, freckles) stays where it
/// is from frame to frame and the sprite is the same one in every run; the game's own chance goes on where it was.
struct Chance {
    random: Function,
    seed: Function,
    of: i64,
}

impl Chance {
    fn begin(&self) -> mlua::Result<()> {
        self.seed.call(self.of)
    }

    /// Runs `f`, which begins chance anew as often as it likes.
    fn aside<T>(&self, f: impl FnOnce() -> mlua::Result<T>) -> mlua::Result<T> {
        let next: i64 = self.random.call(0)?;
        let out = f();
        let back = self.seed.call::<()>(next);
        out.and_then(|v| back.map(|_| v))
    }
}

fn sheet(lua: &Lua, name: Value, def: Value, random: &Function, seed: &Function) -> mlua::Result<()> {
    let Some(name) = name_of(&name) else {
        return Err(runtime(format!("sprite.sheet: first comes the sprite's name, a text of 1 to {NAME} letters, and not {}: {FORM}", shown(&name))));
    };
    let Value::Table(t) = &def else {
        return Err(runtime(format!("sprite.sheet: after the name “{name}” comes a table that says how large it is and how it is drawn, and not {}: {FORM}", shown(&def))));
    };
    let st = state(lua);
    if st.borrow().draws.page.is_some() {
        return Err(runtime(format!("sprite.sheet: “{name}” is asked for while a frame of another sprite is drawn: write one after the other")));
    }
    let d = read(lua, &name, t)?;
    let frames: u64 = d.anims.iter().map(|a| a.frames as u64).sum();
    let size = d.w as u64 * d.h as u64 * d.dirs as u64 * frames;
    let old = {
        let st = st.borrow();
        let old = st.images.assets.get(&name);
        if st.images.assets.iter().filter(|(n, a)| a.0.is_empty() && **n != name).count() >= SPRITES {
            return Err(runtime(format!("sprite.sheet: “{name}” would be sprite number {}, and {SPRITES} are the most a game makes with sprite.sheet", SPRITES + 1)));
        }
        old.map_or(0, |o| o.1)
    };
    let large = || {
        let said = if size > 9_999_999 { format!("{} million", size / 1_000_000) } else { size.to_string() };
        runtime(format!(
            "sprite.sheet: “{name}” is too large: frames of {} × {} pixels, {frames} of them, {} side{}, are {said} pixels, and all pictures a game makes have {} million together. Take a smaller frame, fewer frames or fewer sides",
            d.w, d.h, d.dirs, if d.dirs == 1 { "" } else { "s" }, IMAGE_PIXELS >> 20
        ))
    };
    if size > IMAGE_PIXELS as u64 {
        return Err(large());
    }
    room(lua, (size as usize).saturating_sub(old), "sprite.sheet").map_err(|_| large())?;

    // (FNV-1a of the name)
    let of = name.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |n, b| (n ^ b as u64).wrapping_mul(0x100_0000_01b3)) as i64;
    let chance = Chance { random: random.clone(), seed: seed.clone(), of };
    let (own, calling) = (guard::left(lua), st.borrow().calling.clone());
    let page = Rc::new(Picture::page(d.w, d.h, MARGIN));
    let mut sheets = HashMap::new();
    // what is cut off most: by how much, past which edge, in which animation, and whether only its mirror image is
    let mut cut: Option<(u32, usize, &str, bool)> = None;
    let ran = chance.aside(|| {
        for a in &d.anims {
            let across = (d.w * a.frames) as usize * 4;
            let mut image = Image { w: d.w * a.frames, h: d.h * d.dirs, rgba: vec![0; across * (d.h * d.dirs) as usize] };
            let mut drawn = false;
            for dir in 0..d.dirs {
                // (the side it is the mirror image of comes before it)
                if let Some(from) = d.turned_from(dir) {
                    for (edge, n) in mirror(&d, &mut image, from, dir).into_iter().enumerate() {
                        if n > cut.map_or(0, |c| c.0) {
                            cut = Some((n, edge, &a.name, true));
                        }
                    }
                    continue;
                }
                for k in 0..a.frames {
                    let at = format!("“{name}”, “{}”, frame {}{}", a.name, k + 1, if d.dirs > 1 { format!(", dir {dir}") } else { String::new() });
                    // (a frame that runs too long is named by this)
                    st.borrow_mut().calling = at.clone();
                    if let Err(e) = frame(lua, &d, a, &page, dir, k, &chance) {
                        return Err(match guard::stopped(lua, &Value::Error(Box::new(e.clone()))) {
                            Some(why) => runtime(why),
                            None => runtime(format!("{} (while sprite.sheet drew {at})", says(e))),
                        });
                    }
                    let px = page.pixels();
                    let row = d.w as usize * 4;
                    for y in 0..d.h as usize {
                        let from = ((y as u32 + MARGIN) * px.w + MARGIN) as usize * 4;
                        let to = (dir as usize * d.h as usize + y) * across + k as usize * row;
                        let line = &px.rgba[from..from + row];
                        drawn |= line.iter().any(|b| *b != 0);
                        image.rgba[to..to + row].copy_from_slice(line);
                    }
                    let past = beside(&px, d.w, d.h);
                    // (what covers everything round it is a ground, and is meant to end at the edge)
                    if past != [MARGIN; 4] {
                        for (edge, n) in past.into_iter().enumerate() {
                            if n > cut.map_or(0, |c| c.0) {
                                cut = Some((n, edge, &a.name, false));
                            }
                        }
                    }
                }
            }
            if !drawn {
                let what = format!("sprite.sheet: “{name}”, “{}” is empty: draw(f) drew nothing in its frame, which reaches from 0, 0 to {}, {}", a.name, d.w - 1, d.h - 1);
                st.borrow_mut().once(what);
            }
            sheets.insert(a.name.clone(), Sheet { image: image.into(), cell: [d.w, d.h], anchor: d.anchor, sides: d.dirs, frames: a.frames, fps: a.fps, looped: a.looped });
        }
        Ok(())
    });
    st.borrow_mut().calling = calling;
    // (a script that was stopped has nothing left, and gets nothing back)
    if st.borrow().stopped.is_none() {
        guard::grant(lua, own.saturating_sub(frames * d.dirs as u64))?;
    }
    ran?;
    let same = same_sides(&d, &sheets);
    let mut st = st.borrow_mut();
    if let Some((n, edge, anim, turned)) = cut {
        let edge = ["left", "right", "top", "bottom"][edge];
        let much = if n == 1 { "1 pixel".into() } else { format!("{n} pixels{}", if n == MARGIN && !turned { " or more" } else { "" }) };
        st.once(if turned {
            format!("sprite.sheet: “{name}” is cut off where it looks left: mirrored about its anchor (x = {}), “{anim}” reaches {much} past the {edge} edge of its frame of {} × {}. Put the anchor in the middle ({}) and the figure over it, or make w larger", d.anchor[0], d.w, d.h, d.w / 2)
        } else {
            format!("sprite.sheet: “{name}” is cut off: “{anim}” reaches {much} past the {edge} edge of its frame of {} × {}. Make w or h larger and move the anchor along, or draw it nearer the middle (an outline takes 1 pixel more on every side)", d.w, d.h)
        });
    }
    if same {
        st.once(format!("sprite.sheet: “{name}” looks to the left exactly as it looks to the right, since its draw does not look at f.dir: mirror = true turns it round for the left (or leave dirs out, if it looks the same from every side)"));
    }
    let first = d.anims[0].name.clone();
    st.models.remove(&name);
    st.assets.insert(name.clone(), Asset { anims: sheets, first });
    // (no text it was made from, as sprite.art keeps one: it is drawn anew each time it is asked for)
    st.images.assets.insert(name.clone(), (String::new(), size as usize));
    st.keep_made(name);
    Ok(())
}

pub(crate) fn install(lua: &Lua, sprite: &Table, math: &Table) -> mlua::Result<()> {
    let (random, seed): (Function, Function) = (math.get("random")?, math.get("randomseed")?);
    sprite.set("sheet", lua.create_function(move |lua, (name, def): (Value, Value)| sheet(lua, name, def, &random, &seed))?)
}
