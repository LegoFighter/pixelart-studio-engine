//! The game's save: `save.get`, `save.set`, `save.best`, `save.clear`. What a game keeps between runs, its best score
//! and its progress. The runtime holds the save as JSON values; the host gives it what was kept before
//! (`Runtime::load_save`) and keeps what `Runtime::take_save` gives when it changed: the desktop player in a file, the
//! web player in the browser's storage, the editor in its data folder. Numbers, strings, booleans and tables of them
//! are kept, at most 64 KB a game.

use crate::runtime::{Runtime, State};
use mlua::{Lua, Table, Value};
use serde_json::{Map, Value as Json};
use std::cell::RefCell;
use std::rc::Rc;

/// What one game keeps at most, as JSON.
pub const SAVE_MAX: usize = 64 * 1024;

/// How deep tables in a save may nest (a table that holds itself would never end).
const DEPTH: usize = 32;

#[derive(Default)]
pub(crate) struct Save {
    pub(crate) data: Map<String, Json>,
    /// changed since the host last took it
    pub(crate) changed: bool,
    /// the scripts have loaded: before that the host has not given the save yet
    pub(crate) open: bool,
}

fn shared(lua: &Lua) -> Rc<RefCell<State>> {
    lua.app_data_ref::<Rc<RefCell<State>>>().expect("runtime state").clone()
}

fn fail(what: &str, why: impl std::fmt::Display) -> mlua::Error {
    mlua::Error::runtime(format!("save.{what}: {why}"))
}

/// While the scripts load, the host has not given the save yet: what they read would be the default and what they
/// wrote would be lost, so it says so instead.
fn check_open(lua: &Lua, what: &str) -> mlua::Result<()> {
    if shared(lua).borrow().save.open { Ok(()) } else { Err(fail(what, "the save is there from init() on, not while the scripts load")) }
}

/// Counts what a value takes as JSON, at least, against what is left of twice the largest save: a value that names one
/// long text or one table again and again is small in Lua and would be huge here.
fn take(left: &mut usize, n: usize) -> Result<(), String> {
    *left = left.checked_sub(n).ok_or_else(|| format!("too large; a game keeps at most {} KB", SAVE_MAX / 1024))?;
    Ok(())
}

/// A Lua value as JSON. A table whose keys are 1 to n is a list; any other table is an object whose keys are names or
/// whole numbers (written as their digits, and numbers again when read back).
pub(crate) fn to_json(v: &Value, depth: usize, left: &mut usize) -> Result<Json, String> {
    take(left, 1)?;
    Ok(match v {
        Value::Nil => Json::Null,
        Value::Boolean(b) => Json::Bool(*b),
        Value::Integer(i) => Json::from(*i),
        Value::Number(n) => serde_json::Number::from_f64(*n).map(Json::Number).ok_or_else(|| format!("{n} is not a number that can be kept"))?,
        Value::String(s) => {
            take(left, s.as_bytes().len())?;
            Json::String(s.to_str().map_err(|_| "a string that is not text (UTF-8)".to_string())?.to_string())
        }
        Value::Table(t) => {
            if depth >= DEPTH {
                return Err(format!("tables more than {DEPTH} deep (a table inside itself?)"));
            }
            let mut pairs: Vec<(Value, Value)> = vec![];
            for p in t.pairs::<Value, Value>() {
                take(left, 1)?;
                pairs.push(p.map_err(|e| e.to_string())?);
            }
            let n = pairs.len();
            // (n different keys, each one of 1 to n: exactly 1 to n)
            if n > 0 && pairs.iter().all(|(k, _)| matches!(k, Value::Integer(i) if *i >= 1 && *i as usize <= n)) {
                let mut items = vec![Json::Null; n];
                for (k, v) in &pairs {
                    if let Value::Integer(i) = k {
                        items[*i as usize - 1] = to_json(v, depth + 1, left)?;
                    }
                }
                Json::Array(items)
            } else {
                let mut m = Map::new();
                for (k, v) in &pairs {
                    let key = match k {
                        Value::String(s) if s.as_bytes().len() > SAVE_MAX => return Err("a key longer than a whole save".into()),
                        Value::String(s) => s.to_str().map_err(|_| "a key that is not text (UTF-8)".to_string())?.to_string(),
                        Value::Integer(i) => i.to_string(),
                        other => return Err(format!("a key of type {} (keys are names or whole numbers)", other.type_name())),
                    };
                    m.insert(key, to_json(v, depth + 1, left)?);
                }
                Json::Object(m)
            }
        }
        other => return Err(format!("a {} cannot be kept (numbers, strings, booleans and tables of them can)", other.type_name())),
    })
}

/// A JSON value of the save as Lua (a fresh table each time: changing it changes the save only through `save.set`).
pub(crate) fn to_lua(lua: &Lua, v: &Json) -> mlua::Result<Value> {
    Ok(match v {
        Json::Null => Value::Nil,
        Json::Bool(b) => Value::Boolean(*b),
        Json::Number(n) => match n.as_i64() {
            Some(i) => Value::Integer(i),
            None => Value::Number(n.as_f64().unwrap_or(0.0)),
        },
        Json::String(s) => Value::String(lua.create_string(s)?),
        Json::Array(a) => {
            let t = lua.create_table_with_capacity(a.len(), 0)?;
            for (i, x) in a.iter().enumerate() {
                t.raw_set(i + 1, to_lua(lua, x)?)?;
            }
            Value::Table(t)
        }
        Json::Object(m) => {
            let t = lua.create_table_with_capacity(0, m.len())?;
            for (k, x) in m {
                match whole(k) {
                    Some(i) => t.raw_set(i, to_lua(lua, x)?)?,
                    None => t.raw_set(k.as_str(), to_lua(lua, x)?)?,
                }
            }
            Value::Table(t)
        }
    })
}

/// A key written as a whole number's digits ("12", "-3"; not "012" or "+1"), as that number.
fn whole(k: &str) -> Option<i64> {
    k.parse::<i64>().ok().filter(|i| i.to_string() == k)
}

/// Keeps `v` under `key` if the save stays within 64 KB (or the change makes it smaller); the same value again
/// changes nothing, so a game that sets its best every frame writes nothing.
fn put(lua: &Lua, what: &str, key: String, v: Json) -> mlua::Result<()> {
    let st = shared(lua);
    let mut st = st.borrow_mut();
    if [crate::controls::KEPT, crate::lua_sound::KEPT].contains(&key.as_str()) {
        st.once(format!("save.{what}: “{key}” is where the Engine keeps something of the player's: take another name, or it is written over"));
    }
    let s = &mut st.save;
    if s.data.get(&key) == Some(&v) {
        return Ok(());
    }
    let grows = serde_json::to_vec(&v).map(|b| b.len()).unwrap_or(0) > s.data.get(&key).and_then(|o| serde_json::to_vec(o).ok()).map(|b| b.len()).unwrap_or(0);
    let old = s.data.insert(key.clone(), v);
    // (the keys and the volume the player chose lie in the same file and are not the game's to pay for)
    let theirs: usize = [crate::controls::KEPT, crate::lua_sound::KEPT].iter().filter_map(|k| Some(s.data.get(*k)?.to_string().len() + k.len() + 4)).sum();
    let size = serde_json::to_vec(&s.data).map(|b| b.len().saturating_sub(theirs)).unwrap_or(usize::MAX);
    if size > SAVE_MAX && grows {
        match old {
            Some(o) => s.data.insert(key.clone(), o),
            None => s.data.remove(&key),
        };
        return Err(fail(what, format!("“{key}” would make the save {} KB; a game keeps at most {} KB", size.div_ceil(1024), SAVE_MAX / 1024)));
    }
    s.changed = true;
    Ok(())
}

fn remove(lua: &Lua, key: Option<&str>) {
    let st = shared(lua);
    let mut st = st.borrow_mut();
    let s = &mut st.save;
    let gone = match key {
        Some(k) => s.data.remove(k).is_some(),
        None => !std::mem::take(&mut s.data).is_empty(),
    };
    s.changed |= gone;
    if key.is_none() {
        // (the volume and the mute the game set with sound.volume and sound.mute stay: lua_sound.rs)
        crate::lua_sound::after_clear(&mut st);
        crate::controls::keep(&mut st);
    }
}

pub(crate) fn install(lua: &Lua, g: &Table) -> mlua::Result<()> {
    let save = lua.create_table()?;
    save.set(
        "get",
        lua.create_function(|lua, (key, default): (String, Value)| {
            check_open(lua, "get")?;
            let v = shared(lua).borrow().save.data.get(&key).cloned();
            match v {
                Some(v) => to_lua(lua, &v),
                None => Ok(default),
            }
        })?,
    )?;
    save.set(
        "set",
        lua.create_function(|lua, (key, value): (String, Value)| {
            check_open(lua, "set")?;
            if value.is_nil() {
                remove(lua, Some(&key));
                return Ok(());
            }
            let v = to_json(&value, 0, &mut (2 * SAVE_MAX)).map_err(|e| fail("set", format!("“{key}”: {e}")))?;
            put(lua, "set", key, v)
        })?,
    )?;
    save.set(
        "best",
        lua.create_function(|lua, (key, value): (String, Value)| {
            check_open(lua, "best")?;
            let n = match value {
                Value::Integer(i) => i as f64,
                Value::Number(n) if n.is_finite() => n,
                _ => return Err(fail("best", format!("“{key}” takes a number, not {}", value.type_name()))),
            };
            let kept = shared(lua).borrow().save.data.get(&key).cloned();
            if let Some(k) = kept.filter(|k| k.as_f64().is_some_and(|b| b >= n)) {
                return to_lua(lua, &k);
            }
            let v = to_json(&value, 0, &mut (2 * SAVE_MAX)).map_err(|e| fail("best", e))?;
            put(lua, "best", key, v)?;
            Ok(value)
        })?,
    )?;
    save.set(
        "clear",
        lua.create_function(|lua, key: Option<String>| {
            check_open(lua, "clear")?;
            remove(lua, key.as_deref());
            Ok(())
        })?,
    )?;
    g.set("save", save)?;
    Ok(())
}

impl Runtime {
    /// Gives the game what it kept before (the JSON `take_save` gave), before its first frame. Text that is no save
    /// is set aside with a line in the log, and the game starts without one.
    pub fn load_save(&self, json: &str) {
        let mut st = self.state.borrow_mut();
        st.save.data = if json.trim().is_empty() {
            Map::new()
        } else {
            match serde_json::from_str::<Map<String, Json>>(json) {
                Ok(m) => m,
                Err(e) => {
                    st.note(format!("The save could not be read ({e}); the game starts without it."));
                    Map::new()
                }
            }
        };
        st.save.changed = false;
        // (the volume and the mute kept with it are the game's again: lua_sound.rs)
        crate::lua_sound::restore(&mut st);
        crate::controls::restore(&mut st);
    }

    /// What the game keeps, as JSON, when it changed since the last call (the host keeps it then); None when not.
    pub fn take_save(&self) -> Option<String> {
        let mut st = self.state.borrow_mut();
        if !st.save.changed {
            return None;
        }
        st.save.changed = false;
        Some(serde_json::to_string(&st.save.data).unwrap_or_else(|_| "{}".into()))
    }
}
