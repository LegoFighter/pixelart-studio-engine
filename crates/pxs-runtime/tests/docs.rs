//! docs/lua.md is the one reference for makers: the editor's Help shows it and the local MCP hands it to the
//! maker's coding agent, so it matches the code exactly. This keeps the two in step: every function the
//! runtime gives a game is in it, and every function it names is the runtime's.

use pxs_runtime::{Input, MemSource, Runtime};
use std::collections::BTreeSet;
use std::rc::Rc;

const TABLES: [&str; 8] = ["sprite", "input", "camera", "gfx", "sound", "music", "save", "game"];

fn reference() -> String {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/lua.md")).expect("docs/lua.md")
}

/// Every function of the runtime's tables, as "gfx.rect", and math.rng.
fn functions() -> BTreeSet<String> {
    let mut m = MemSource::default();
    m.0.insert("game.json".into(), br#"{"name":"Docs","width":16,"height":16}"#.to_vec());
    let list = TABLES.map(|t| format!("\"{t}\"")).join(", ");
    let main = format!(
        r#"
        function init()
          for _, t in ipairs({{ {list} }}) do
            for k, v in pairs(_G[t]) do
              if type(v) == "function" then print(t .. "." .. k) end
            end
          end
          if type(math.rng) == "function" then print("math.rng") end
        end
        "#
    );
    m.0.insert("scripts/main.lua".into(), main.into_bytes());
    let mut rt = Runtime::load(Rc::new(m)).expect("loads");
    rt.step(1.0 / 60.0, &Input::default());
    assert_eq!(rt.error, None);
    rt.take_log().into_iter().collect()
}

/// The calls the reference shows: `gfx.rect(`, `math.rng(` …
fn named(md: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for t in TABLES.iter().copied().chain(["math"]) {
        let mut rest = md;
        let at = format!("{t}.");
        while let Some(i) = rest.find(&at) {
            let before = rest[..i].chars().next_back();
            let after = &rest[i + at.len()..];
            let name: String = after.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
            let call = after[name.len()..].starts_with('(') || after[name.len()..].trim_start_matches(' ').starts_with('{');
            if !before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.') && call && !name.is_empty() {
                out.insert(format!("{t}.{name}"));
            }
            rest = &after[name.len()..];
        }
    }
    out
}

#[test]
fn the_reference_names_every_function_and_no_other() {
    let md = reference();
    let have = functions();
    assert!(have.contains("gfx.rect") && have.contains("save.best") && have.contains("math.rng"), "{have:?}");
    for f in &have {
        assert!(["(", " {"].iter().any(|b| md.contains(&format!("{f}{b}"))), "docs/lua.md does not show {f}(…)");
    }
    for f in named(&md) {
        // (math's own functions are Lua's; only math.rng is the runtime's)
        if f.starts_with("math.") && f != "math.rng" {
            continue;
        }
        assert!(have.contains(&f), "docs/lua.md shows {f}, which the runtime does not have");
    }
}

/// The recipes are in the reference too: each built-in
/// recipe has its row in the table, every `recipes.<name>` the reference names is built in, and every function of a
/// recipe is shown as it is called. The camera recipe is shown as `cam`, so the engine's `camera` stays itself.
#[test]
fn the_reference_shows_every_recipe() {
    let md = reference();
    let built: BTreeSet<&str> = pxs_runtime::recipes::ALL.iter().map(|(n, _, _)| *n).collect();
    for name in &built {
        assert!(md.contains(&format!("| `recipes.{name}` |")), "docs/lua.md has no row for recipes.{name}");
    }
    let mut rest = md.as_str();
    while let Some(i) = rest.find("recipes.") {
        let after = &rest[i + "recipes.".len()..];
        let name: String = after.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        let path = rest[..i].ends_with("scripts/");
        if !name.is_empty() && !path && name != "lua" {
            assert!(built.contains(name.as_str()), "docs/lua.md names recipes.{name}, which is not built in");
        }
        rest = after;
    }
    // every function of each recipe, from the recipe itself
    let mut m = MemSource::default();
    m.0.insert("game.json".into(), br#"{"name":"Docs","width":16,"height":16}"#.to_vec());
    let names = built.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(", ");
    let main = format!(
        r#"
        function init()
          for _, n in ipairs({{ {names} }}) do
            for k, v in pairs(require("recipes." .. n)) do
              if type(v) == "function" then print(n .. "." .. k) end
            end
          end
        end
        "#
    );
    m.0.insert("scripts/main.lua".into(), main.into_bytes());
    let mut rt = Runtime::load(Rc::new(m)).expect("loads");
    rt.step(1.0 / 60.0, &Input::default());
    assert_eq!(rt.error, None);
    let fns = rt.take_log();
    assert!(fns.iter().any(|f| f == "backdrop.make") && fns.iter().any(|f| f == "hud.boss"), "{fns:?}");
    for f in fns {
        let shown = f.replacen("camera.", "cam.", 1);
        assert!(md.contains(&format!("{shown}(")) || md.contains(&format!("{shown}{{")), "docs/lua.md does not show {shown}(…)");
    }
}

/// game.json is described once, in the reference: the parts it lists are the ones the runtime reads (the server holds its
/// own copy of the reference against what it takes along with a posted game), and any other part is kept and named.
#[test]
fn the_reference_lists_the_parts_of_game_json() {
    let md = reference();
    let list = md.split("Its parts are: ").nth(1).and_then(|r| r.split(". The Engine keeps").next()).expect("the list of parts");
    let told: BTreeSet<&str> = list.split('`').skip(1).step_by(2).collect();
    let raw = r##"{"name":"A","palette":{"a":"#000000"},"controls":{"action":"Jump"},"card":{},"idea":{},"touch":"thumbs","glow":3}"##;
    let def: pxs_runtime::GameDef = serde_json::from_str(raw).unwrap();
    let back = serde_json::to_value(&def).unwrap();
    let read: BTreeSet<&str> = back.as_object().unwrap().keys().map(String::as_str).filter(|k| *k != "glow").collect();
    assert_eq!(told, read);
    assert_eq!((back["glow"].as_i64(), back["touch"].as_str()), (Some(3), Some("thumbs")));

    let mut m = MemSource::default();
    m.0.insert("game.json".into(), raw.as_bytes().to_vec());
    m.0.insert("scripts/main.lua".into(), b"function update() gfx.hologram(1) end".to_vec());
    let mut rt = Runtime::load(Rc::new(m)).expect("loads");
    rt.step(1.0 / 60.0, &Input::default());
    let log = rt.take_log().join("\n");
    assert!(rt.error.is_some() && log.contains("does not read \"glow\"") && log.contains("its part Changes"), "{log}");
}
