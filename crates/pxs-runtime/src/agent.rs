//! A maker's AI plays the game itself, move by move, and the game waits in between. A picture and keys are enough for a
//! puzzle; for a jump that has to come at the right moment the AI gives itself eyes and hands in the game's own Lua:
//!
//! ```lua
//! game.agent {
//!   see = function() return { me = { hero.x, hero.y }, gap = next_gap() } end,
//!   moves = {
//!     walk_to = function(how, t) if math.abs(hero.x - how.x) > 2 then return hero.x < how.x and "right" or "left" end end,
//!   },
//! }
//! ```
//!
//! `see` answers in words and numbers what a picture tells badly. A move is asked before every step which keys are held in
//! it, until it returns nothing. Neither is ever called for a player: only the host that plays for an AI does, the page a
//! game is made on (`pxs_agent`) and the editor's MCP. docs/lua.md, "An AI plays the game".

use crate::runtime::Runtime;
use mlua::{Function, Lua, Table, Value};
use serde_json::{Map, Value as Json};

/// Where the game's table is kept in its Lua, and beside it the move that is being made: its name and its `how`.
const KEPT: &str = "pxs.agent";
const MAKING: &str = "pxs.agent.making";
/// The moves of a game, and the letters of a name.
const MOVES_MOST: usize = 40;
const NAME_LONG: usize = 40;
/// What `see` tells at most, as JSON: it is read again after every move.
const SEES_MOST: usize = 6000;
/// The letters of what a move says at its end.
const SAID_MOST: usize = 200;

const HOW: &str = "game.agent takes { see = function() … end, moves = { walk_to = function(how, t) … end } }";

/// What a step of a move holds, or that the move is over.
#[derive(Debug, Clone, PartialEq)]
pub enum Hands {
    /// the keys as the host presses them ("right", "z", "mouse:left", "pad1:a"), where the mouse is, and how a stick leans
    Hold { keys: Vec<String>, mouse: Option<(f32, f32)>, stick: Option<(f32, f32)> },
    Over { said: String },
}

/// A text of Lua's; anything else is none.
fn word(v: &Value) -> String {
    if let Value::String(s) = v { s.to_string_lossy() } else { String::new() }
}

fn plain(name: &str) -> bool {
    !name.is_empty() && name.len() <= NAME_LONG && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub(crate) fn install(lua: &Lua, game: &Table) -> mlua::Result<()> {
    game.set("agent", lua.create_function(|lua, t: Table| {
        for p in t.pairs::<Value, Value>() {
            let (k, v) = p?;
            match (word(&k).as_str(), &v) {
                ("see", Value::Function(_)) => {}
                ("moves", Value::Table(moves)) => {
                    let mut n = 0;
                    for m in moves.pairs::<Value, Value>() {
                        let (k, v) = m?;
                        n += 1;
                        if !plain(&word(&k)) || !matches!(v, Value::Function(_)) || n > MOVES_MOST {
                            return Err(mlua::Error::runtime(format!("{HOW}: a move is a function under a plain name, and there are {MOVES_MOST} at most")));
                        }
                    }
                }
                _ => return Err(mlua::Error::runtime(HOW)),
            }
        }
        lua.set_named_registry_value(KEPT, t)
    })?)
}

/// The key a name stands for, as a host presses it; None: there is no such key.
pub fn key_of(name: &str) -> Option<String> {
    let n = name.trim().to_ascii_lowercase();
    let n = n.strip_prefix("key:").unwrap_or(&n);
    Some(match n {
        "action" => "z".into(),
        "back" => "x".into(),
        "start" => "enter".into(),
        n if n.contains(':') && crate::input::is_name(n) || crate::input::is_name(&format!("key:{n}")) => n.into(),
        _ => return None,
    })
}

/// Two numbers of a table, `{ x, y }`.
fn pair(t: &Table, name: &str) -> Result<Option<(f32, f32)>, String> {
    let at: Option<Table> = t.get(name).map_err(|_| format!("{name} is {{ x, y }}"))?;
    let Some(at) = at else { return Ok(None) };
    match (at.get::<f32>(1), at.get::<f32>(2)) {
        (Ok(x), Ok(y)) if x.is_finite() && y.is_finite() => Ok(Some((x, y))),
        _ => Err(format!("{name} is {{ x, y }}")),
    }
}

/// Numbers with two places behind the point: more of them say nothing and are read all the same.
fn short(v: Json) -> Json {
    match v {
        Json::Number(n) if n.is_f64() => {
            let r = (n.as_f64().unwrap_or(0.0) * 100.0).round() / 100.0;
            if r.fract() == 0.0 && r.abs() < 1e15 { Json::from(r as i64) } else { Json::from(r) }
        }
        Json::Array(a) => Json::Array(a.into_iter().map(short).collect()),
        Json::Object(m) => Json::Object(m.into_iter().map(|(k, v)| (k, short(v))).collect::<Map<_, _>>()),
        v => v,
    }
}

impl Runtime {
    fn agent_table(&self) -> Option<Table> {
        self.lua().named_registry_value(KEPT).ok()
    }

    /// The names of the moves the game has for an AI, in the order of the alphabet.
    pub fn agent_moves(&self) -> Vec<String> {
        let moves: Option<Table> = self.agent_table().and_then(|t| t.get("moves").ok());
        let mut names: Vec<String> = moves.into_iter().flat_map(|m| m.pairs::<String, Value>().flatten().map(|(k, _)| k).collect::<Vec<_>>()).collect();
        names.sort();
        names
    }

    /// What the game tells an AI of itself now. None: it has nothing to tell it with.
    pub fn agent_sees(&mut self) -> Result<Option<Json>, String> {
        let Some(see) = self.agent_table().and_then(|t| t.get::<Function>("see").ok()) else { return Ok(None) };
        let v: Value = self.ask("game.agent see", &see, ())?;
        let long = || format!("see tells more than {SEES_MOST} letters: only what the next move needs");
        let json = crate::lua_save::to_json(&v, 0, &mut (4 * SEES_MOST)).map_err(|e| if e.starts_with("too large") { long() } else { format!("see: {e}") })?;
        let json = short(json);
        if json.to_string().len() > SEES_MOST { Err(long()) } else { Ok(Some(json)) }
    }

    /// Asks a move what is held in the step that comes, `t` seconds after it began. `with` is what it was asked to do.
    pub fn agent_move(&mut self, name: &str, with: &Json, t: f64) -> Result<Hands, String> {
        let f = self.agent_table().and_then(|t| t.get::<Table>("moves").ok()).and_then(|m| m.get::<Function>(name).ok());
        let Some(f) = f else {
            let have = self.agent_moves().join(", ");
            return Err(format!("the game has no move “{name}”{}", if have.is_empty() { ": game.agent has none".into() } else { format!(", it has: {have}") }));
        };
        // (one table from the first step to the last: what a move writes into it, it finds again)
        let making: Option<Table> = self.lua().named_registry_value(MAKING).ok();
        let how = match making.filter(|m| t > 0.0 && m.get::<String>(1).is_ok_and(|n| n == name)) {
            Some(m) => m.get::<Value>(2).map_err(crate::lua_api::says)?,
            None => {
                let how = if with.is_object() { with.clone() } else { Json::Object(Map::new()) };
                let how = crate::lua_save::to_lua(self.lua(), &how).map_err(crate::lua_api::says)?;
                let kept = self.lua().create_sequence_from([Value::String(self.lua().create_string(name).map_err(crate::lua_api::says)?), how.clone()]);
                kept.and_then(|m| self.lua().set_named_registry_value(MAKING, m)).map_err(crate::lua_api::says)?;
                how
            }
        };
        let (held, said): (Value, Value) = self.ask(&format!("the move {name}"), &f, (how, t))?;
        let mut names = vec![];
        let (mut mouse, mut stick) = (None, None);
        let wrong = |e: String| format!("the move {name}: {e}");
        match &held {
            Value::Nil | Value::Boolean(false) => {
                let said: String = word(&said).chars().filter(|c| !c.is_control()).take(SAID_MOST).collect();
                return Ok(Hands::Over { said });
            }
            Value::String(s) => names.push(s.to_string_lossy()),
            Value::Table(t) => {
                for v in t.sequence_values::<String>() {
                    names.push(v.map_err(|_| wrong("it returns the names of keys, { \"right\", \"z\" }".into()))?);
                }
                mouse = pair(t, "mouse").map_err(wrong)?;
                stick = pair(t, "stick").map_err(wrong)?;
            }
            v => return Err(wrong(format!("it returns the keys held in this step, {{ \"right\", \"z\" }}, and nothing when it is over, not a {}", v.type_name()))),
        }
        // (`return "right", "z"` holds both)
        if let (Value::String(_), Value::String(s)) = (&held, &said) {
            names.push(s.to_string_lossy());
        }
        let mut keys = vec![];
        for n in names.iter().filter(|n| !n.trim().is_empty()) {
            let k = key_of(n).ok_or_else(|| wrong(format!("“{n}” is no key")))?;
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
        Ok(Hands::Hold { keys, mouse, stick: stick.map(|(x, y)| (x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0))) })
    }

    /// The same two as one question in JSON, for a host that is not written in Rust (the web player):
    /// `{"see": true}` is answered with `{"sees", "moves"}`, `{"move", "with", "t"}` with `{"keys", "mouse", "stick"}` or
    /// `{"over": true, "said"}`; either with `{"error"}`. `{"draw": true}` only draws the moment (`redraw`).
    pub fn agent(&mut self, ask: &Json) -> Json {
        if ask.get("draw").is_some() {
            self.redraw();
            return Json::Null;
        }
        let Some(name) = ask.get("move").and_then(Json::as_str) else {
            let moves = self.agent_moves();
            return match self.agent_sees() {
                Ok(sees) => serde_json::json!({ "sees": sees, "moves": moves }),
                Err(e) => serde_json::json!({ "error": e, "moves": moves }),
            };
        };
        match self.agent_move(name, ask.get("with").unwrap_or(&Json::Null), ask.get("t").and_then(Json::as_f64).unwrap_or(0.0)) {
            Ok(Hands::Hold { keys, mouse, stick }) => serde_json::json!({ "keys": keys, "mouse": mouse, "stick": stick }),
            Ok(Hands::Over { said }) => serde_json::json!({ "over": true, "said": said }),
            Err(e) => serde_json::json!({ "error": e }),
        }
    }
}
