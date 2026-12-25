//! A game's data (`game.data`) and the story recipe, which plays `data/story.json`: what the Engine's Story page
//! writes is what the game says.

use pxs_runtime::{Frame, Input, MemSource, Runtime};
use std::rc::Rc;

const STORY: &str = r#"{
  "characters": [ { "id": "runa", "name": "Runa" }, { "id": "oke", "name": "Öke" } ],
  "quests": [
    { "id": "first-bell", "title": "The first bell" },
    { "id": "third-bell", "title": "The third bell", "after": ["first-bell"] }
  ],
  "dialogues": [
    { "id": "hello", "who": "runa", "lines": [ { "text": "The bell is silent." }, { "by": "oke", "text": "Since when?" } ],
      "answers": [ { "text": "I will look", "to": "thanks", "opens": "first-bell" }, { "text": "Not now" } ] },
    { "id": "thanks", "who": "runa", "when": { "quest": "first-bell", "is": "open" }, "lines": [ { "text": "Take my lamp." } ],
      "answers": [ { "text": "Done already", "finishes": "first-bell" } ] },
    { "id": "after", "who": "runa", "when": { "quest": "first-bell", "is": "done" }, "lines": [ { "text": "It rings again." } ] }
  ]
}"#;

fn game(main: &str, story: Option<&str>) -> Runtime {
    let mut m = MemSource::default();
    m.0.insert("game.json".into(), br#"{"name":"r","width":200,"height":112}"#.to_vec());
    m.0.insert("scripts/main.lua".into(), main.as_bytes().to_vec());
    if let Some(s) = story {
        m.0.insert("data/story.json".into(), s.as_bytes().to_vec());
    }
    Runtime::load(Rc::new(m)).expect("loads")
}

fn steps(rt: &mut Runtime, n: usize) {
    for _ in 0..n {
        rt.step(1.0 / 60.0, &Input::default());
    }
    assert_eq!(rt.error, None);
}

fn press(rt: &mut Runtime, key: &str) {
    let mut i = Input::default();
    i.pressed.insert(key.into());
    i.down.insert(key.into());
    rt.step(1.0 / 60.0, &i);
    steps(rt, 1);
}

/// A file under data/ is a table of the game's own each time, a file that is not there is nil, and one that is no JSON
/// says where.
#[test]
fn a_game_reads_its_data() {
    let mut rt = game(
        r#"
        local d = game.data("story")
        d.characters[1].name = "changed"
        function init()
          assert(game.data("story").characters[1].name == "Runa", "a table of its own each time")
          assert(#game.data("story").dialogues[1].lines == 2)
          assert(game.data("shop") == nil, "no such file")
          for _, bad in ipairs({ "../game", "Story", "a/b", "" }) do
            assert(not pcall(game.data, bad), bad)
          end
        end"#,
        Some(STORY),
    );
    steps(&mut rt, 1);
    let mut rt = game(r#"function init() game.data("story") end"#, Some("{ \"characters\": ["));
    rt.step(1.0 / 60.0, &Input::default());
    assert!(rt.error.as_ref().is_some_and(|e| e.contains("data/story.json")), "{:?}", rt.error);
}

/// A dialogue is played line by line; its answers lead on, open a quest and finish it, and the character then says
/// what fits. Which quests are open and done is in the game's save, and the next start knows it.
#[test]
fn the_story_is_played_from_its_file() {
    const MAIN: &str = r#"
        local story = require("recipes.story")
        function init()
          print(story.state("first-bell") .. " " .. #story.quests("new"))
        end
        function update(dt)
          if story.update(dt) then return end
          if input.pressed("action") then print(tostring(story.with("runa"))) end
          if input.pressed("up") then print(tostring(story.open("third-bell"))) end
          if input.pressed("down") then print(story.state("first-bell")) end
          if input.pressed("back") then story.reset() end
        end
        function draw() gfx.clear("black"); story.draw() end"#;
    let mut rt = game(MAIN, Some(STORY));
    steps(&mut rt, 1);
    assert_eq!(rt.take_log(), ["new 2"]);
    // (the third bell waits for the first)
    press(&mut rt, "up");
    assert_eq!(rt.take_log(), ["false"]);
    let still = |rt: &mut Runtime| {
        let mut f = Frame::new(200, 112);
        rt.render(&mut f);
        f.px
    };
    let empty = still(&mut rt);
    press(&mut rt, "action"); // she speaks
    assert_eq!(rt.take_log(), ["true"]);
    steps(&mut rt, 60);
    assert_ne!(still(&mut rt), empty, "the dialogue is drawn");
    press(&mut rt, "action"); // the second line, of Öke
    steps(&mut rt, 60);
    press(&mut rt, "down"); // "Not now"
    press(&mut rt, "up"); // "I will look"
    press(&mut rt, "action"); // which opens the quest and leads on to her thanks
    steps(&mut rt, 60);
    press(&mut rt, "action"); // "Done already"
    press(&mut rt, "down");
    assert_eq!(rt.take_log(), ["done"]);
    press(&mut rt, "up");
    assert_eq!(rt.take_log(), ["true"], "now the third bell can be opened");
    let kept = rt.take_save().expect("the quests are kept");
    assert_eq!(serde_json::from_str::<serde_json::Value>(&kept).unwrap(), serde_json::json!({"story": {"first-bell": "done", "third-bell": "open"}}));

    // the next start knows them, and she says what fits now; a new game forgets them
    let mut rt = game(MAIN, Some(STORY));
    rt.load_save(&kept);
    steps(&mut rt, 1);
    assert_eq!(rt.take_log(), ["done 0"]);
    press(&mut rt, "action");
    steps(&mut rt, 60);
    press(&mut rt, "action"); // "It rings again." has no answers: it ends
    press(&mut rt, "back");
    press(&mut rt, "down");
    assert_eq!(rt.take_log(), ["true", "new"]);
}

/// A game without a story: the recipe says nothing and breaks nothing.
#[test]
fn a_game_without_a_story_is_fine() {
    let mut rt = game(
        r#"
        local story = require("recipes.story")
        function init() assert(not story.with("runa") and not story.talk("hello") and #story.quests() == 0 and not story.open("x")) end
        function update(dt) assert(not story.update(dt)) end
        function draw() story.draw() end"#,
        None,
    );
    steps(&mut rt, 3);
}
