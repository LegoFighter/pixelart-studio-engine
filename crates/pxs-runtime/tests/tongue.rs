//! The language of whoever plays is one for the whole program, so what depends on it is tried in a program of its own.
use pxs_runtime::{Input, MemSource, Runtime};
use std::{collections::BTreeMap, rc::Rc};

#[test]
fn the_words_for_a_key_are_in_the_players_language() {
    let def = r#"{"name": "T", "controls": {"action": {"en": "Jump", "de": "Springen"}, "back": "Let go"}}"#;
    let lua = "function update() if input.pressed('action') then x = 1 end end";
    let files = BTreeMap::from([("game.json".to_string(), def.as_bytes().to_vec()), ("scripts/main.lua".to_string(), lua.as_bytes().to_vec())]);
    let mut rt = Runtime::load(Rc::new(MemSource(files))).unwrap();
    rt.step(1.0 / 60.0, &Input::default());
    assert_eq!(rt.error, None);
    let game: pxs_runtime::GameDef = serde_json::from_str(def).unwrap();
    let read = |language: &str| {
        pxs_runtime::tongue::set(language);
        let key: String = rt.lua().load("return input.name('action')").eval().unwrap();
        (game.controls["action"].now().to_string(), game.controls["back"].now().to_string(), key)
    };
    let of = |a: &str, b: &str, c: &str| (a.to_string(), b.to_string(), c.to_string());
    assert_eq!(read("de-AT"), of("Springen", "Let go", "Leertaste"));
    assert_eq!(read("en"), of("Jump", "Let go", "Space"));
    assert_eq!(read("ja"), of("Jump", "Let go", "Space"), "a language the game does not have reads English");
}
