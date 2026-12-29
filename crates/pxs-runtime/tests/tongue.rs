//! The language of whoever plays is one for the whole program, so what depends on it is tried in a program of its own.
use pxs_runtime::{Input, MemSource, Runtime};
use std::{collections::BTreeMap, rc::Rc};

/// (one test, since tests run side by side)
#[test]
fn a_game_speaks_the_players_language() {
    the_words_for_a_key();
    a_name_is_written();
}

fn the_words_for_a_key() {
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
    assert_eq!((read("ru").2, read("uk-UA").2), ("Пробел".into(), "Пробіл".into()));
}

/// The field for a name offers the letters of the player's alphabet, and takes them small and large.
fn a_name_is_written() {
    let main = r#"
        local write = require("recipes.write")
        local open = false
        function update(dt)
          if not open then open = true write.open({}, print) print(write.letters()) end
          write.update(dt)
        end
        function draw() write.draw() end"#;
    for (language, letters, typed, is) in [
        ("de", "ABCDEFGHIJKLMNOPQRSTUVWXYZÄÖÜẞ-'", "Jörg", "Jörg"),
        ("ru", "АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ-'", "Семён ঙ", "Семён"),
        ("el", "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩ-'", "Ελένη ς", "Ελένη ς"),
        ("he", "אבגדהוזחטיכךלמםנןסעפףצץקרשת-'", "דנה", "דנה"),
        ("ar", "ابتثجحخدذرزسشصضطظعغفقكلمنهوىيةءآأإؤئ-'", "ليلى", "ليلى"),
        ("ja", "ABCDEFGHIJKLMNOPQRSTUVWXYZ-'", "さくら 花ঙ", "さくら 花"),
        ("hi", "ABCDEFGHIJKLMNOPQRSTUVWXYZ-'", "मीरा", "मीरा"),
        ("uk", "АБВГҐДЕЄЖЗИІЇЙКЛМНОПРСТУФХЦЧШЩЬЮЯ-'", "Мар'яна Ґ.", "Мар'яна Ґ."),
    ] {
        pxs_runtime::tongue::set(language);
        let files = BTreeMap::from([("game.json".to_string(), br#"{"name": "T", "width": 180, "height": 320}"#.to_vec()), ("scripts/main.lua".to_string(), main.as_bytes().to_vec())]);
        let mut rt = Runtime::load(Rc::new(MemSource(files))).unwrap();
        let step = |rt: &mut Runtime, i: &mut Input| {
            rt.step(1.0 / 60.0, i);
            assert_eq!(rt.error, None);
            i.end_frame();
        };
        let mut i = Input::default();
        step(&mut rt, &mut i);
        for c in typed.chars() {
            i.type_text(&c.to_string());
            step(&mut rt, &mut i);
        }
        i.key_down("enter");
        step(&mut rt, &mut i);
        assert_eq!(rt.take_log(), [letters, is], "{language}");
    }
}
