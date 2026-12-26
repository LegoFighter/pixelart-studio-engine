//! `game.agent`: the eyes and hands an AI gives itself in a game, to play it move by move (agent.rs).

use pxs_runtime::agent::{key_of, Hands};
use pxs_runtime::{Input, MemSource, Runtime};
use serde_json::json;
use std::rc::Rc;

fn game(main: &str) -> Result<Runtime, String> {
    let mut m = MemSource::default();
    m.0.insert("game.json".into(), br#"{"name":"Gap","width":64,"height":36}"#.to_vec());
    m.0.insert("scripts/main.lua".into(), main.as_bytes().to_vec());
    Runtime::load(Rc::new(m))
}

const WALKS: &str = r#"
local x = 0
function init()
  game.agent {
    see = function() return { me = { x, 1 / 3 }, goal = 20, seen = input.down("right") } end,
    moves = {
      walk_to = function(how, t)
        if t > 2 then return nil, "it takes too long" end
        if x < how.x then return "right" end
      end,
      both = function() return { "right", "action", mouse = { 3, 4 }, stick = { 2, 0 } } end,
      count = function(how) how.n = (how.n or 0) + 1 if how.n > how.most then return nil, "" .. how.n end return {} end,
      lost = function() return "jmp" end,
      falls = function() local a = nil; return a.b end,
      ever = function() while true do end end,
    },
  }
end
function update() if input.down("right") then x = x + 0.5 end end
function draw() end
"#;

/// As a host does it: before every step the move says what is held.
fn play(rt: &mut Runtime, name: &str, with: serde_json::Value) -> (u32, String) {
    let mut input = Input::default();
    for n in 0..600 {
        match rt.agent_move(name, &with, n as f64 / 60.0).expect("a move") {
            Hands::Over { said } => return (n, said),
            Hands::Hold { keys, .. } => {
                input.release_all();
                keys.iter().for_each(|k| input.key_down(k));
                rt.ahead(&mut input);
            }
        }
    }
    panic!("it never ends");
}

#[test]
fn an_ai_sees_and_moves() {
    let mut rt = game(WALKS).unwrap();
    rt.set_up(&Input::default());
    assert_eq!(rt.agent_moves(), ["both", "count", "ever", "falls", "lost", "walk_to"]);
    assert_eq!(rt.agent_sees(), Ok(Some(json!({ "me": [0, 0.33], "goal": 20, "seen": false }))));
    assert_eq!(play(&mut rt, "walk_to", json!({ "x": 12 })), (24, String::new()));
    assert_eq!(rt.agent_sees().unwrap().unwrap()["me"][0], 12);
    assert_eq!(play(&mut rt, "walk_to", json!({ "x": 9000 })).1, "it takes too long");
    assert_eq!(rt.agent_move("both", &json!(null), 0.0), Ok(Hands::Hold { keys: vec!["right".into(), "z".into()], mouse: Some((3.0, 4.0)), stick: Some((1.0, 0.0)) }));
    // (what a move writes into `how` is there in its next step, and gone when it begins again)
    for _ in 0..2 {
        assert_eq!(play(&mut rt, "count", json!({ "most": 3 })), (3, "4".into()));
    }
    assert_eq!(rt.agent(&json!({ "move": "walk_to", "with": { "x": 0 } })), json!({ "over": true, "said": "" }));
    assert_eq!(rt.agent(&json!({ "see": true }))["moves"][5], "walk_to");
}

#[test]
fn what_goes_wrong_is_said_and_the_game_goes_on() {
    let mut rt = game(WALKS).unwrap();
    rt.set_up(&Input::default());
    for (name, want) in [("lost", "“jmp” is no key"), ("falls", "main.lua:14"), ("fly", "no move “fly”, it has: both, count, ever")] {
        let e = rt.agent_move(name, &json!({}), 0.0).unwrap_err();
        assert!(e.contains(want), "{name}: {e}");
        assert_eq!(rt.error, None);
    }
    // (a move that never ends is stopped as any script is, and that ends the game)
    let e = rt.agent_move("ever", &json!({}), 0.0).unwrap_err();
    assert!(e.contains("ran too long") && e.contains("the move ever"), "{e}");
    assert!(rt.error.is_some());
}

#[test]
fn a_game_without_it_has_none_and_a_wrong_one_is_told() {
    let mut rt = game("function update() end").unwrap();
    assert_eq!((rt.agent_sees(), rt.agent_moves()), (Ok(None), vec![]));
    assert!(rt.agent_move("jump", &json!({}), 0.0).unwrap_err().contains("game.agent has none"));
    for wrong in ["game.agent { sees = function() end }", "game.agent { moves = { jump = 3 } }", "game.agent { moves = { function() end } }"] {
        assert!(game(wrong).err().is_some_and(|e| e.contains("game.agent")), "{wrong}");
    }
    let mut rt = game("game.agent { see = function() return string.rep('x', 9000) end }").unwrap();
    assert!(rt.agent_sees().unwrap_err().contains("only what the next move needs"));
}

#[test]
fn the_moment_can_be_drawn_without_a_step() {
    let mut rt = game("local x = 0 function update() x = x + 1 end function draw() print('at ' .. x) end").unwrap();
    rt.set_up(&Input::default());
    rt.ahead(&mut Input::default());
    rt.take_log();
    rt.agent(&json!({ "draw": true }));
    assert_eq!(rt.take_log(), ["at 1"]);
}

#[test]
fn keys_have_the_names_a_game_uses() {
    let all = ["action", "Right", "key:z", "touch:a", "pad2:rt", "mouse:left"].map(|n| key_of(n).unwrap());
    assert_eq!(all, ["z", "right", "z", "touch:a", "pad2:rt", "mouse:left"]);
    assert_eq!((key_of("jump"), key_of("")), (None, None));
}
