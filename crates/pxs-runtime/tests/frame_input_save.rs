//! The time, input, saves and sound pitch a game gets (as in pixel-core: a fixed 60 Hz step, presses kept
//! until a step ran, buffered presses, the best score kept between runs, sounds pitched with a jitter).

use pxs_runtime::saves::{self, safe_name, SaveFile};
use pxs_runtime::{Frame, Input, MemSource, Runtime, SoundEvent};
use std::rc::Rc;

fn game(main: &str) -> Runtime {
    let mut m = MemSource::default();
    m.0.insert("game.json".into(), br##"{"name":"T","width":64,"height":32,"background":"#000000","sounds":{"hit":"sounds/hit.wav"}}"##.to_vec());
    m.0.insert("scripts/main.lua".into(), main.as_bytes().to_vec());
    Runtime::load(Rc::new(m)).expect("the game loads")
}

/// Each draw prints how many updates ran before it and which draw it is.
const COUNTS: &str = r#"
steps, draws = 0, 0
function update(dt)
  assert(math.abs(dt - 1 / 60) < 1e-6, "dt is always a sixtieth")
  steps = steps + 1
end
function draw()
  draws = draws + 1
  print(steps .. " " .. draws)
end
"#;

#[test]
fn frames_run_whole_steps_of_a_sixtieth() {
    let mut rt = game(COUNTS);
    let mut input = Input::default();
    assert_eq!(rt.frame(0.0, &mut input), 1);
    assert_eq!(rt.take_log(), vec!["1 1"], "the very first picture comes after init and one step, whatever the clock says");
    assert_eq!(rt.frame(0.010, &mut input), 0);
    assert!(rt.take_log().is_empty(), "no step, no draw");
    assert_eq!(rt.frame(0.010, &mut input), 1, "0.02 s hold one step");
    assert_eq!(rt.take_log(), vec!["2 2"]);
    assert_eq!(rt.frame(0.040, &mut input), 2, "0.0033 left and 0.04 more hold two");
    assert_eq!(rt.take_log(), vec!["4 3"], "one draw after the two steps");
    // a second at 144 Hz is sixty steps
    let mut rt = game(COUNTS);
    let n: u32 = (0..144).map(|_| rt.frame(1.0 / 144.0, &mut input)).sum();
    assert!((60..=61).contains(&n), "{n} steps in a second at 144 Hz, the first one before its time");
    // and at exactly 60 Hz one step a frame, every frame
    let mut rt = game(COUNTS);
    assert!((0..120).all(|_| rt.frame(1.0 / 60.0, &mut input) == 1));
}

/// draw() never sees a game that was set up and not yet updated: not on a fast screen, not after steps without a picture.
/// What is pressed in the very first frame is there for the step the clock asks for, once.
#[test]
fn a_step_comes_before_the_first_picture() {
    let main = r#"
        function init() print("init") end
        function update(dt) place = 7 if input.pressed("key:a") then print("pressed") end end
        function draw() print("draw at " .. place) end"#;
    let mut input = Input::default();
    let mut rt = game(main);
    input.key_down("a");
    assert_eq!(rt.frame(1.0 / 144.0, &mut input), 1);
    assert_eq!(rt.error, None);
    assert_eq!(rt.take_log(), ["init", "draw at 7"]);
    assert!(input.pressed.contains("key:a"));
    assert_eq!(rt.frame(1.0 / 60.0, &mut input), 1);
    assert_eq!(rt.take_log(), ["pressed", "draw at 7"]);

    let mut rt = game(main);
    rt.ahead(&mut Input::default());
    assert_eq!(rt.frame(0.0, &mut Input::default()), 0, "it had its step");
    assert_eq!(rt.take_log(), ["init", "draw at 7"]);

    // (a tool can still have the picture init leaves)
    let mut rt = game(COUNTS);
    rt.set_up(&Input::default());
    rt.frame(1.0 / 60.0, &mut Input::default());
    assert_eq!(rt.take_log(), ["0 1", "1 2"]);
}

/// A screen of 60 pictures a second whose clock says 16 ms now and 17 then, or that is a little late: one step a picture,
/// so what moves does not stutter. The time stays right all the same, on it and on screens that are nearly as fast.
#[test]
fn a_screen_of_sixty_gets_one_step_a_picture() {
    let mut input = Input::default();
    let mut rt = game(COUNTS);
    let mut before = 0;
    for i in 1..6000 {
        // (the clock in whole milliseconds, the picture up to 2 ms early or late)
        let now = (i as f64 * 1000.0 / 60.0).round() as i64 + [0, 1, -1, 2, 0, -2, 1][i % 7];
        assert_eq!(rt.frame((now - before) as f32 / 1000.0, &mut input), 1, "picture {i}, after {} ms", now - before);
        before = now;
    }
    for hz in [55.0, 59.94, 62.0, 72.0, 75.0, 90.0, 120.0, 144.0] {
        let mut rt = game(COUNTS);
        let n: u32 = (0..(hz * 20.0) as u32).map(|_| rt.frame(1.0 / hz, &mut input)).sum();
        assert!((1198..=1201).contains(&n), "{n} steps in 20 seconds at {hz} Hz");
    }
}

#[test]
fn a_stall_counts_a_tenth_of_a_second_and_never_more_than_six_steps() {
    let mut rt = game("function update(dt) end function draw() print(string.format('%.4f', game.time)) end");
    let mut input = Input::default();
    assert_eq!(rt.frame(5.0, &mut input), 6, "five seconds of stall count as 0.1 s: six steps");
    assert_eq!(rt.take_log(), vec!["0.1000"]);
    assert_eq!(rt.frame(0.0, &mut input), 0);
    // just under a step waits, then a long frame on top still runs six, and what is left over stays
    assert_eq!(rt.frame(0.012, &mut input), 0);
    assert_eq!(rt.frame(3.0, &mut input), 6);
    assert_eq!(rt.frame(0.005, &mut input), 1, "the 0.012 left over and 0.005 hold a step");
    assert!(rt.due() > 0.0 && rt.due() <= 1.0 / 60.0);
}

#[test]
fn a_press_waits_for_the_next_step() {
    let mut rt = game(
        r#"
        function update(dt)
          if input.pressed("action") then print("pressed") end
          if input.released("action") then print("released") end
          if input.pressed("back") then print("back") end
        end
        "#,
    );
    let mut input = Input::default();
    rt.frame(0.0, &mut input);
    input.key_down("z");
    assert_eq!(rt.frame(0.005, &mut input), 0);
    assert_eq!(rt.frame(0.005, &mut input), 0);
    assert!(input.pressed.contains("action"), "no step ran: the press stays");
    assert_eq!(rt.frame(0.010, &mut input), 1);
    assert_eq!(rt.take_log(), vec!["pressed"]);
    assert!(input.pressed.is_empty(), "the step took it");
    input.key_up("z");
    assert_eq!(rt.frame(0.004, &mut input), 0);
    assert!(input.released.contains("action"));
    assert_eq!(rt.frame(0.020, &mut input), 1);
    assert_eq!(rt.take_log(), vec!["released"]);
    assert!(input.released.is_empty());
    // three steps in one frame: the press counts in the first only
    input.key_down("x");
    assert_eq!(rt.frame(0.05, &mut input), 3);
    assert_eq!(rt.take_log(), vec!["back"]);
}

#[test]
fn a_buffered_press_is_taken_once_within_its_window() {
    let mut rt = game(
        r#"
        t = 0
        function update(dt)
          t = t + 1
          -- (the first four steps are a hit-stop: the game does not look)
          if t == 5 or t == 6 or t == 20 then print(t, input.buffered("action")) end
          if t == 21 then print(t, input.buffered("action", 0.5)) end
          if t == 22 then print(t, input.buffered("action", 0.5)) end
        end
        "#,
    );
    let mut input = Input::default();
    for step in 1..=22 {
        match step {
            1 | 11 => input.key_down("z"),
            3 => input.key_up("z"),
            _ => {}
        }
        assert_eq!(rt.frame(1.0 / 60.0, &mut input), 1);
    }
    assert_eq!(rt.error, None);
    assert_eq!(
        rt.take_log(),
        vec![
            "5\ttrue",   // pressed at step 1, four steps (0.067 s) before: within 0.12 s
            "6\tfalse",  // taken already
            "20\tfalse", // pressed again at step 11: nine steps (0.15 s) is too old
            "21\ttrue",  // within half a second it is still there
            "22\tfalse",
        ]
    );
}

#[test]
fn keys_go_up_one_by_one_and_all_at_once() {
    let mut input = Input::default();
    input.key_down("z");
    input.key_down("space");
    input.key_up("z");
    assert!(input.released.contains("key:z") && !input.released.contains("action"), "space still holds action");
    input.key_up("space");
    assert!(input.released.contains("action"));
    input.end_frame();
    input.key_down("left");
    input.key_down("enter");
    input.mouse_down = true;
    input.release_all();
    assert!(input.down.is_empty() && !input.mouse_down);
    for n in ["left", "key:left", "action", "start", "key:enter"] {
        assert!(input.released.contains(n), "{n} is released");
    }
}

#[test]
fn a_paused_game_stands_under_a_veil() {
    let mut rt = game(r##"x = 0 function update(dt) x = x + 1 end function draw() gfx.rect(0, 0, 64, 32, "#ffffff"); print(x) end"##);
    let mut input = Input::default();
    rt.frame(0.02, &mut input);
    rt.take_log();
    rt.set_paused(true);
    assert!(rt.paused());
    assert_eq!(rt.frame(0.1, &mut input), 0, "nothing runs while paused");
    assert!(rt.take_log().is_empty());
    let mut f = Frame::new(64, 32);
    rt.render(&mut f);
    let lit = f.px.iter().filter(|&&p| p == 0xf4f7ff).count();
    assert!(lit > 20, "PAUSED is written ({lit} pixels)");
    assert!(f.px[0] != 0xffffff && f.px[0] != 0, "the picture is dimmed: {:06x}", f.px[0]);
    rt.set_paused(false);
    assert_eq!(rt.frame(0.02, &mut input), 1);
    rt.render(&mut f);
    assert_eq!(f.px[0], 0xffffff, "no veil once it goes on");
}

#[test]
fn sounds_are_pitched_with_a_jitter() {
    let mut rt = game(
        r#"
        function init()
          sound.play("hit", 0.5, { pitch = 2 })
          sound.play("hit", 1, 1.5)
          sound.play("hit", 1, { pitch = 10 })
          sound.play("hit")
          sound.play("hit", 1, 2)
          for i = 1, 40 do sound.play("hit", 1, { jitter = 0.06 }) end
        end
        "#,
    );
    rt.frame(0.0, &mut Input::default());
    assert_eq!(rt.error, None);
    let pitches: Vec<f32> = rt.take_sounds().iter().map(|s| match s {
        SoundEvent::Play { pitch, .. } => *pitch,
        _ => panic!("only plays"),
    }).collect();
    assert_eq!(&pitches[..5], &[2.0, 1.5, 4.0, 1.0, 2.0], "a pitch, a pitch alone, kept within 4, none, a whole one");
    let j = &pitches[5..];
    assert!(j.iter().all(|p| (0.94..=1.06).contains(p)), "{j:?}");
    assert!(j.iter().any(|p| *p < 0.99) && j.iter().any(|p| *p > 1.01), "they differ: {j:?}");
}

#[test]
fn the_save_keeps_values_tables_and_the_best() {
    let mut rt = game(
        r#"
        function init()
          print(save.get("best", 0), save.get("name", "none"))
          save.set("name", "Ada")
          save.set("levels", { true, false, true })
          save.set("stats", { kills = 3, time = 12.5, [7] = "seven" })
          print(save.best("best", 120), save.best("best", 80), save.best("best", 200))
          save.set("gone", 1)
          save.set("gone", nil)
        end
        "#,
    );
    rt.frame(0.0, &mut Input::default());
    assert_eq!(rt.error, None);
    assert_eq!(rt.take_log(), vec!["0\tnone", "120\t120\t200"]);
    let kept = rt.take_save().expect("it changed");
    let v: serde_json::Value = serde_json::from_str(&kept).unwrap();
    assert_eq!(v, serde_json::json!({"best": 200, "name": "Ada", "levels": [true, false, true], "stats": {"kills": 3, "time": 12.5, "7": "seven"}}));
    assert_eq!(rt.take_save(), None, "taken: nothing new");

    // the next run reads it back, whole numbers as keys again
    let mut rt = game(
        r#"
        function init()
          local s = save.get("stats")
          print(save.get("best"), save.get("name"), s.kills, s[7], s.time, #save.get("levels"), math.type(save.get("best")))
          save.set("name", "Ada")
          save.best("best", 150)
        end
        function update(dt)
          if input.pressed("action") then save.clear("name") end
          if input.pressed("back") then save.clear() end
        end
        "#,
    );
    rt.load_save(&kept);
    let mut input = Input::default();
    rt.frame(0.0, &mut input);
    assert_eq!(rt.error, None);
    assert_eq!(rt.take_log(), vec!["200\tAda\t3\tseven\t12.5\t3\tinteger"]);
    assert_eq!(rt.take_save(), None, "the same name and a lower score change nothing");
    input.key_down("z");
    rt.frame(1.0 / 60.0, &mut input);
    let v: serde_json::Value = serde_json::from_str(&rt.take_save().expect("a name went")).unwrap();
    assert!(v.get("name").is_none() && v.get("best").is_some());
    input.key_down("x");
    rt.frame(1.0 / 60.0, &mut input);
    assert_eq!(rt.take_save().as_deref(), Some("{}"));
}

#[test]
fn the_save_holds_64_kb_and_plain_values() {
    let mut rt = game(
        r#"
        function init()
          print(pcall(save.set, "big", string.rep("x", 70000)))
          save.set("small", string.rep("y", 1000))
          print(pcall(save.set, "f", function() end))
          print(pcall(save.best, "best", "lots"))
        end
        "#,
    );
    rt.frame(0.0, &mut Input::default());
    assert_eq!(rt.error, None);
    let log = rt.take_log();
    assert!(log[0].starts_with("false") && log[0].contains("64 KB"), "{}", log[0]);
    assert!(log[1].starts_with("false") && log[1].contains("function cannot be kept"), "{}", log[1]);
    assert!(log[2].starts_with("false") && log[2].contains("takes a number"), "{}", log[2]);
    let v: serde_json::Value = serde_json::from_str(&rt.take_save().unwrap()).unwrap();
    assert!(v.get("big").is_none() && v["small"].as_str().unwrap().len() == 1000);
}

#[test]
fn the_save_is_there_from_init_on() {
    let mut m = MemSource::default();
    m.0.insert("game.json".into(), br#"{"name":"T"}"#.to_vec());
    m.0.insert("scripts/main.lua".into(), b"local best = save.get(\"best\", 0)".to_vec());
    let e = Runtime::load(Rc::new(m)).err().expect("it says so");
    assert!(e.contains("from init()"), "{e}");
    // and a save that is no JSON object is set aside with a word in the log
    let rt = game("function init() print(save.get('best', 0)) end");
    rt.load_save("this is not a save");
    assert!(rt.take_log()[0].contains("could not be read"));
}

// Two games of one title have a save each. A save from before, kept under the title alone, is still found by the game,
// and stays as it is: it does not say which of them it is of.
#[test]
fn games_of_one_title_have_a_save_each() {
    let dir = std::env::temp_dir().join(format!("pxs-save-title-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (mine, theirs) = (saves::id("0123456789ab"), saves::id("ba9876543210"));
    assert!(mine != theirs && mine.len() == 8 && mine == saves::id("0123456789ab"));
    assert_eq!(saves::read_id(format!("{mine}\n").as_bytes()), Some(mine.clone()));
    for bad in ["", "../../x", "0123456", "ABCDEF01", "012345678"] {
        assert_eq!(saves::read_id(bad.as_bytes()), None, "{bad}");
    }
    let (mut a, start) = saves::of_game(&dir, "Moon Garden", &mine);
    assert!(start.is_none() && a.path() == dir.join(format!("moon-garden-{mine}.json")));
    a.offer(Some("{\"best\":1}".into())).unwrap();
    assert_eq!(saves::of_game(&dir, "Moon Garden", &theirs).1, None, "another game of that title reads this one's save");
    assert_eq!(saves::of_game(&dir, "Moon Garden", &mine).1.as_deref(), Some("{\"best\":1}"));

    // (the save of a player of before)
    std::fs::write(dir.join("old-game.json"), "{\"best\":7}").unwrap();
    let (mut b, start) = saves::of_game(&dir, "Old Game", &mine);
    assert_eq!(start.as_deref(), Some("{\"best\":7}"), "the save of before is not found");
    b.offer(Some("{\"best\":8}".into())).unwrap();
    assert_eq!(saves::of_game(&dir, "Old Game", &mine).1.as_deref(), Some("{\"best\":8}"), "its own save counts from then on");
    assert_eq!(std::fs::read_to_string(dir.join("old-game.json")).unwrap(), "{\"best\":7}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn save_files_are_written_whole_and_named_safely() {
    assert_eq!(safe_name("Gem Miner 2!"), "gem-miner-2");
    assert_eq!(safe_name("  Höhle / Ärger  "), "höhle-ärger");
    assert_eq!(safe_name("../.."), "game");
    assert_eq!(safe_name(&"a".repeat(100)).len(), 64);
    let dir = std::env::temp_dir().join(format!("pxs-save-test-{}", std::process::id()));
    let path = dir.join("saves").join("t.json");
    let mut f = SaveFile::new(path.clone());
    assert!(!f.kept() && f.read().is_none());
    f.offer(Some("{\"a\":1}".into())).unwrap();
    assert_eq!(f.read().as_deref(), Some("{\"a\":1}"), "the first save is written at once");
    f.offer(Some("{\"a\":2}".into())).unwrap();
    assert_eq!(f.read().as_deref(), Some("{\"a\":1}"), "the next waits for the second to pass");
    assert!(f.kept());
    f.flush().unwrap();
    assert_eq!(f.read().as_deref(), Some("{\"a\":2}"));
    assert!(!path.with_extension("json.tmp").exists(), "no half save is left");
    f.clear().unwrap();
    assert!(!path.exists() && !f.kept());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A disk that is full or gone for a moment loses nothing: what waits is tried again, without the game saving anew.
#[test]
fn a_save_the_disk_did_not_take_is_written_later() {
    let dir = std::env::temp_dir().join(format!("pxs-save-later-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // (a file lies where the folder of the saves belongs)
    std::fs::write(dir.join("saves"), b"in the way").unwrap();
    let path = dir.join("saves/t.json");
    let mut f = SaveFile::new(path.clone());
    assert!(f.offer(Some("{\"a\":1}".into())).unwrap_err().contains("could not be written"));
    assert!(f.unsaved() && f.kept());
    assert!(f.flush().is_err(), "whoever closes the game hears it again");
    // while it fails the game goes on and saves more; the log has it once
    std::thread::sleep(std::time::Duration::from_millis(1050));
    assert_eq!(f.offer(Some("{\"a\":2}".into())), Ok(()));
    assert!(f.unsaved(), "it was tried and failed again");
    std::fs::remove_file(dir.join("saves")).unwrap();
    assert_eq!(f.offer(None), Ok(()));
    assert!(!path.exists(), "not at every picture: a second lies between two tries");
    std::thread::sleep(std::time::Duration::from_millis(1050));
    assert_eq!(f.offer(None), Ok(()));
    assert_eq!(f.read().as_deref(), Some("{\"a\":2}"), "the newest, and the game did not have to save again");
    assert!(!f.unsaved());
    // and at the end at once
    f.offer(Some("{\"a\":3}".into())).unwrap();
    f.flush().unwrap();
    assert_eq!(f.read().as_deref(), Some("{\"a\":3}"));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The wheel and what is typed hold for one step, like a press; a picture without a step loses neither.
#[test]
fn the_wheel_and_what_is_typed_reach_one_step() {
    let mut rt = game(r#"
        name = ""
        function update(dt)
          name = name .. input.typed()
          local w = input.wheel()
          if w ~= 0 or input.typed() ~= "" then print(name .. " " .. w) end
        end"#);
    let mut input = Input::default();
    rt.frame(1.0 / 60.0, &mut input);
    assert!(rt.take_log().is_empty() && rt.wheels(), "it asked for the wheel: a page leaves it to the game");
    input.type_text("Zo");
    input.type_text("ë\u{8}\r");
    input.turn(2.0);
    input.turn(-0.5);
    assert_eq!(rt.frame(0.001, &mut input), 0);
    rt.frame(1.0 / 60.0, &mut input);
    assert_eq!(rt.take_log(), vec!["Zoë 1.5"], "as it was written, and no sign for Backspace or Enter");
    rt.frame(1.0 / 20.0, &mut input);
    assert!(rt.take_log().is_empty(), "once");
    input.turn(f32::NAN);
    input.type_text(&"x".repeat(1000));
    assert!(input.wheel == 0.0 && input.typed.len() == 64);
    input.release_all();
    assert!(input.typed.is_empty());
    assert!(!game("function update(dt) end").wheels());
}

/// A puzzle of the day asks which day it is; the clock behind it stays out of reach. A game of before that kept a
/// `game.date` of its own still has its own.
#[test]
fn a_game_knows_the_day() {
    let mut rt = game(r#"
        function init()
          print(game.date)
          print(tostring(os))
          game.date = "the 3rd of May"
          print(game.date)
        end"#);
    rt.frame(1.0 / 60.0, &mut Input::default());
    let log = rt.take_log();
    let part: Vec<i32> = log[0].split('-').map(|n| n.parse().unwrap()).collect();
    assert!(log[0].len() == 10 && part[0] >= 2026 && (1..=12).contains(&part[1]) && (1..=31).contains(&part[2]), "{log:?}");
    assert_eq!(log[1..], ["nil", "the 3rd of May"]);
}

/// Two gamepads are two players once the game asks for the second; before, any of them plays any game (the host sends
/// the keys their buttons stand for).
#[test]
fn each_gamepad_is_a_player_of_its_own() {
    let mut rt = game(r#"
        function update(dt)
          for n = 1, input.pads() do
            local x, y, there = input.stick(n)
            if x ~= 0 or input.pressed("pad" .. n .. ":a") then print(n .. ": " .. string.format("%.1f %.1f", x, y) .. " " .. tostring(there) .. " " .. tostring(input.pressed("pad" .. n .. ":a"))) end
          end
          if gone and not select(3, input.stick(2)) then print("2 is gone, its button too: " .. tostring(not input.down("pad2:a"))) end
          gone = input.down("pad2:a")
        end"#);
    let mut input = Input::default();
    input.pad(1, Some((0.0, 0.0)));
    input.pad(2, Some((0.615, 0.0))); // (half of the way between where a stick rests and where it is all the way out)
    assert!(!rt.pads_apart());
    input.button("pad1:a", true);
    input.button("pad2:right", true);
    let step = |input: &mut Input, rt: &mut Runtime| {
        rt.frame(1.0 / 60.0, input);
        rt.take_log()
    };
    assert_eq!(step(&mut input, &mut rt), ["1: 0.0 0.0 true true", "2: 0.5 0.0 true false"]);
    assert!(rt.pads_apart(), "it asked for the second one: the host lets each be itself");
    input.pad(2, Some((0.0, 0.0)));
    input.button("pad1:a", false);
    input.button("pad2:a", true);
    assert_eq!(step(&mut input, &mut rt), ["2: 1.0 0.0 true true"], "the cross stands for the stick");
    input.pad(2, None);
    assert_eq!(step(&mut input, &mut rt), ["2 is gone, its button too: true"]);
    input.button("pad9:a", true);
    input.button("pad2:z", true);
    assert!(input.down.is_empty());
}

/// A name no key has, and a colour nobody named, stand in the log once; what is right says nothing.
#[test]
fn the_log_names_what_does_not_exist() {
    let mut rt = game(r##"
        function update(dt)
          for _, k in ipairs({"left", "action", "start", "key:q", "key:ä", "key:?", "key:f12", "key:space", "mouse:right", "touch:b", "pad4:rt"}) do input.down(k) end
          input.down("mouse:wheelup") input.pressed("key:Q") input.buffered("jump") input.released("pad5:a")
        end
        function draw()
          gfx.rect(0, 0, 4, 4, "#fff") gfx.rect(0, 0, 4, 4, "duskk") gfx.rect(0, 0, 4, 4, 7)
        end"##);
    let mut input = Input::default();
    for _ in 0..3 {
        rt.frame(1.0 / 60.0, &mut input);
    }
    let log = rt.take_log();
    assert_eq!(log.len(), 6, "{log:?}");
    for (l, word) in log.iter().zip(["“mouse:wheelup”", "“key:Q”", "“jump”", "“pad5:a”", "“duskk”", "not a integer"]) {
        assert!(l.contains(word), "{l}");
    }
}
