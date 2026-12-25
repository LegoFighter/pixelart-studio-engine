//! What a game keeps in files of its own beside its code: `game.data("story")` reads `data/story.json` as a Lua table.
//! The Engine's Story page keeps who is in a game, its quests and its dialogues in `data/story.json`, and the game plays
//! them from there.

use crate::game::Source;
use mlua::{Lua, Table, Value};
use std::rc::Rc;

/// How large one file of data may be.
pub const DATA_MAX: usize = 512 * 1024;

/// A file's name as a game gives it: small letters, digits, - and _ (no folder, no ending).
fn plain(name: &str) -> bool {
    !name.is_empty() && name.len() <= 60 && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// `game.data(name)`: a fresh table each time, nil when the game has no such file; a file that is no JSON is an error
/// that says where.
pub(crate) fn install(lua: &Lua, game: &Table, src: Rc<dyn Source>) -> mlua::Result<()> {
    game.raw_set(
        "data",
        lua.create_function(move |lua, name: String| {
            if !plain(&name) {
                return Err(mlua::Error::runtime("game.data takes the name of a file under data/: game.data(\"story\") reads data/story.json"));
            }
            let path = format!("data/{name}.json");
            let Ok(bytes) = src.read(&path) else { return Ok(Value::Nil) };
            if bytes.len() > DATA_MAX {
                return Err(mlua::Error::runtime(format!("{path} is larger than {} KB", DATA_MAX / 1024)));
            }
            let v = serde_json::from_slice(&bytes).map_err(|e| mlua::Error::runtime(format!("{path}: {e}")))?;
            crate::lua_save::to_lua(lua, &v)
        })?,
    )
}
