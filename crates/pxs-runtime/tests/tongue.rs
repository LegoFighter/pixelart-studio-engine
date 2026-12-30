//! The language of whoever plays is one for the whole program, so what depends on it is tried in a program of its own.
use pxs_runtime::{Frame, Input, MemSource, Runtime};
use std::{collections::BTreeMap, rc::Rc};

/// (one test, since tests run side by side)
#[test]
fn a_game_speaks_the_players_language() {
    the_words_for_a_key();
    a_name_is_written();
    pixelcore_speaks_what_a_game_says_it_does();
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

/// A game on pixelcore's shell is told the player's language when it has it. One that says nothing of languages is told what
/// all were told before: its words may be a table of three. The card of controls is in one language, whole, and the fonts
/// have every letter of it.
fn pixelcore_speaks_what_a_game_says_it_does() {
    let run = |language: &str, says: &str, label: &str| {
        pxs_runtime::tongue::set(language);
        let main = format!(
            r#"
            local pc = require("pixelcore")
            function init()
              pc.shell{{ slug = "t", title = "The Lamp", {says} controls = {{ {{ keys = {{ "A / D" }}, label = {label} }} }},
                onStep = function() end, onDraw = function(s, lang) if lang ~= told then told = lang print(lang) end end }}
            end"#
        );
        let files = BTreeMap::from([("game.json".to_string(), br#"{"name": "T", "width": 384, "height": 216}"#.to_vec()), ("scripts/main.lua".to_string(), main.into_bytes())]);
        let mut rt = Runtime::load(Rc::new(MemSource(files))).unwrap();
        let mut i = Input::default();
        i.key_down("h");
        rt.step(1.0 / 60.0, &i);
        let mut f = Frame::new(384, 216);
        rt.render(&mut f);
        assert_eq!(rt.error, None);
        // (to look at: PICTURES=<folder>)
        if let Ok(to) = std::env::var("PICTURES") {
            let raw: Vec<u8> = f.px.iter().flat_map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8]).collect();
            std::fs::write(format!("{to}/card-{language}.ppm"), [b"P6 384 216 255\n".to_vec(), raw].concat()).unwrap();
        }
        rt.take_log()
    };
    let label = r#"{ en = "Steer", de = "Lenken", fr = "Diriger", ja = "動かす", ar = "توجيه", ru = "Рулить" }"#;
    for (language, says, told) in [
        ("fr", "", "en"),
        ("de", "", "de"),
        ("zh", "", "zh"),
        ("fr", r#"languages = { "en", "fr" },"#, "fr"),
        ("ja", r#"languages = { "en", "fr" },"#, "en"),
        ("ja", "languages = true,", "ja"),
        ("ar", "languages = true,", "ar"),
        ("ru", "languages = true,", "ru"),
    ] {
        assert_eq!(run(language, says, label), [told], "{language} with {says:?}: and nothing else in the log, such as a letter no font has");
    }
}
