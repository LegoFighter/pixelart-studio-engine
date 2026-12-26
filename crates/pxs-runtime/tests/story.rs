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
        function draw() gfx.clear(); story.draw() end"#;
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

/// The mouse and a finger play it as well: a click on the box goes on, one on an answer takes it, one beside the box does
/// nothing, the answer under the mouse is the one the keys would take; and under fingers the answers stand further apart.
#[test]
fn the_story_is_played_with_the_mouse_and_a_finger() {
    const MAIN: &str = r#"
        local story = require("recipes.story")
        function update(dt)
          if story.update(dt) then return end
          if input.pressed("up") then story.with("runa") end
        end
        function draw() gfx.clear(); story.draw() end"#;
    let click = |rt: &mut Runtime, x: f32, y: f32, finger: bool| {
        let mut i = Input { mouse: (x, y), ..Input::default() };
        i.button("mouse:left", true);
        if finger {
            i.finger(1, Some((x, y)));
        }
        rt.step(1.0 / 60.0, &i);
        rt.render(&mut Frame::new(200, 112));
        rt.step(1.0 / 60.0, &Input { mouse: (x, y), ..Input::default() });
        rt.render(&mut Frame::new(200, 112));
        assert_eq!(rt.error, None);
    };
    // where the golden mark before the answer stands, that is which one is taken
    let mark = |rt: &mut Runtime| {
        let mut f = Frame::new(200, 112);
        rt.render(&mut f);
        (0..112).find(|y| f.px[(y * 200 + 17) as usize] == 0xffd452 && f.px[((y + 1) * 200 + 18) as usize] == 0xffd452)
    };
    let kept = |rt: &mut Runtime| rt.take_save().unwrap_or_default();

    for finger in [false, true] {
        let mut rt = game(MAIN, Some(STORY));
        steps(&mut rt, 1);
        press(&mut rt, "up"); // she speaks
        rt.render(&mut Frame::new(200, 112));
        click(&mut rt, 100.0, 10.0, finger); // beside the box
        click(&mut rt, 100.0, 90.0, finger); // the whole line at once
        click(&mut rt, 100.0, 90.0, finger); // the second line
        steps(&mut rt, 60);
        let first = mark(&mut rt).expect("the answers are there, the first one marked");
        // the mouse over the second one, then the keys, then the mouse again
        let over = |rt: &mut Runtime, y: u32| {
            rt.step(1.0 / 60.0, &Input { mouse: (100.0, y as f32), ..Input::default() });
            mark(rt).unwrap()
        };
        let apart = if finger { 24 } else { 11 };
        assert_eq!(over(&mut rt, first + apart), first + apart);
        let mut up = Input { mouse: (100.0, (first + apart) as f32), ..Input::default() };
        up.pressed.insert("up".into());
        rt.step(1.0 / 60.0, &up);
        assert_eq!(mark(&mut rt), Some(first), "a mouse that lies still leaves the keys alone");
        assert_eq!(over(&mut rt, first + apart + 1), first + apart);
        // on the line above the answers nothing is chosen
        click(&mut rt, 100.0, (first - 9) as f32, finger);
        assert!(mark(&mut rt).is_some() && kept(&mut rt).is_empty());
        click(&mut rt, 100.0, first as f32, finger); // "I will look" opens the quest and leads on to her thanks
        assert_eq!(kept(&mut rt), r#"{"story":{"first-bell":"open"}}"#);
    }
}

/// A game that set the box's place and height for the old font: the box is at least that high, and never too small for
/// what it holds; a long answer goes on in a second row.
#[test]
fn the_box_of_the_story_holds_its_text() {
    const LONG: &str = r#"{"dialogues":[{"id":"a","lines":[{"text":"One two three four five six seven eight nine ten eleven twelve thirteen."}],
      "answers":[{"text":"Yes"},{"text":"No, and I will tell you why as soon as the last of the lamps is out"},{"text":"Perhaps"}]}]}"#;
    let box_of = |opts: &str| {
        let mut rt = game(&format!(r#"
            local story = require("recipes.story")
            function init() story.talk("a") end
            function update(dt) story.update(dt) end
            function draw() gfx.clear(); story.draw({opts}) end"#), Some(LONG));
        steps(&mut rt, 130);
        let mut f = Frame::new(200, 112);
        rt.render(&mut f);
        let lit: Vec<usize> = (0..112).filter(|y| f.px[y * 200 + 6] == 0x3a3673).collect();
        // (no letter lies on the border or under it: the row before the last is empty)
        let bottom = *lit.last().unwrap();
        assert!((8..192).all(|x| f.px[(bottom - 1) * 200 + x] == f.px[(bottom - 1) * 200 + 8]), "{opts}: something reaches the border");
        (lit[0], bottom + 1)
    };
    // two rows of the line, four of the answers: 18 + 6 × 11
    assert_eq!(box_of(""), (22, 106));
    assert_eq!(box_of("{ y = 10, h = 100 }"), (10, 110), "the game's own box stays");
    assert_eq!(box_of("{ y = 10, h = 80 }"), (10, 90), "closer rows where it is just large enough for them");
    assert_eq!(box_of("{ y = 60, h = 40 }"), (34, 112), "and larger where it is not");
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
