//! Cablecar Otter, the port (`examples/cablecar-otter`), held to its original.
//!
//! The original was run under the scripts of `tools/port/scripts/cablecar-otter/` and left its traces in
//! `tools/port/traces/cablecar-otter/` (`tools/port/traces.sh`). Here the port is run under the same scripts: the
//! state after every step, every sampled picture and every voice of every sound must be the original's. What is
//! known to differ stands in `tools/port/games/cablecar-otter.differences.json` with its numbers, and the numbers
//! are held: a script that comes out better or worse than stated fails until the file says what is measured.
//!
//! Two comparisons need files that are not kept (they are large, or belong to one machine) and are not run by
//! default; `tools/port/README.md` says how to make them:
//!   PORT_EVERY=<folder>  cargo test -p pxs-port --release -- --ignored every_picture
//!   PORT_NATIVE=<folder> cargo test -p pxs-port --release -- --ignored the_browsers_own_maths
//! and the speed of the port: cargo test -p pxs-port --release -- --ignored what_a_frame_costs --nocapture

use pxs_port::{compare, differences, feed, plain, read_json, run, same_sound, script_and_trace, scripts, tool, How, Image, Run, Script};
use pxs_runtime::runtime::STEP;
use pxs_runtime::{Frame, Input, MemSource, Runtime};
use serde_json::Value;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

const GAME: &str = "cablecar-otter";
const SCRIPTS: [&str; 9] = ["buried", "controls", "cover", "long", "peak-1", "peak-2", "peak-3", "peak-4", "sounds"];

/// A script, the original's trace of it and the port's run of it.
struct Made {
    script: Script,
    trace: Value,
    run: Run,
}

/// Each script is run once, whichever test asks first.
fn made(name: &str) -> Arc<Made> {
    static RUNS: [OnceLock<Arc<Made>>; 9] = [const { OnceLock::new() }; 9];
    let i = SCRIPTS.iter().position(|s| *s == name).unwrap_or_else(|| panic!("no script {name}"));
    RUNS[i]
        .get_or_init(|| {
            let (script, trace) = script_and_trace(GAME, name).unwrap_or_else(|e| panic!("{e}"));
            let run = run(&script, &How::default()).unwrap_or_else(|e| panic!("{e}"));
            Arc::new(Made { script, trace, run })
        })
        .clone()
}

/// The script plays as the original did, and comes out as the differences file states.
fn plays_as_the_original(name: &str) {
    let m = made(name);
    let v = compare(&m.run, &m.trace).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert_eq!(v.faults(), Vec::<String>::new(), "{name}: {v:?}");
    let held = differences(GAME).unwrap();
    assert_eq!(v.numbers(), held["scripts"][name]["numbers"], "{name}: the differences file states what is measured, no more and no less");
    // the best score the game keeps is the one the original kept
    let best = m.trace["end"]["best"].as_f64().unwrap_or(0.0);
    match &m.run.save {
        Some(save) => assert_eq!(serde_json::from_str::<Value>(save).unwrap()["best"].as_f64(), Some(best), "{name}: the best score in the save"),
        None => assert_eq!(best, m.script.best.unwrap_or(0.0), "{name}: nothing was saved, so the best score is the one it began with"),
    }
    assert_eq!(m.run.log, Vec::<String>::new(), "{name}: the game prints nothing");
}

macro_rules! scripts {
    ($($test:ident: $name:expr,)*) => { $(
        #[test]
        fn $test() {
            plays_as_the_original($name);
        }
    )* };
}

scripts! {
    buried_plays_as_the_original: "buried",
    controls_plays_as_the_original: "controls",
    cover_plays_as_the_original: "cover",
    long_plays_as_the_original: "long",
    peak_1_plays_as_the_original: "peak-1",
    peak_2_plays_as_the_original: "peak-2",
    peak_3_plays_as_the_original: "peak-3",
    peak_4_plays_as_the_original: "peak-4",
    sounds_plays_as_the_original: "sounds",
}

/// Where the original stood during a script: the words of its trace's marks, in order.
fn stood(name: &str) -> Vec<String> {
    let (_, trace) = script_and_trace(GAME, name).unwrap();
    trace["marks"].as_array().unwrap().iter().map(|m| m[1].as_str().unwrap().to_string()).collect()
}

#[test]
fn the_scripts_are_the_ones_listed_and_reach_what_they_are_for() {
    assert_eq!(scripts(GAME).unwrap(), SCRIPTS, "every script of the folder is run here");
    let held = differences(GAME).unwrap();
    let stated: Vec<&String> = held["scripts"].as_object().unwrap().keys().collect();
    assert_eq!(stated, SCRIPTS, "and stated in the differences file");

    // each peak is played to its end: a cleared peak leads to the next, the last one to the victory
    for (peak, name) in ["peak-1", "peak-2", "peak-3"].iter().enumerate() {
        let (peak, was) = (peak + 1, stood(name));
        assert!(was[0].starts_with(&format!("playing peak {peak} ")), "{name}: {was:?}");
        assert!(was.iter().any(|w| w.starts_with(&format!("peak_clear peak {peak} "))), "{name}: {was:?}");
        assert!(was.iter().any(|w| w.starts_with(&format!("playing peak {} ", peak + 1))), "{name}: {was:?}");
    }
    let was = stood("peak-4");
    assert!(was[0].starts_with("playing peak 4 ") && was.iter().any(|w| w.starts_with("victory peak 4 ")), "{was:?}");
    assert!(was.last().unwrap().starts_with("playing peak 1 "), "after the victory a press plays again: {was:?}");

    // one dies, and plays again
    let was = stood("buried");
    assert!(was.iter().any(|w| w == "gameover peak 1 hearts 0") && was.last().unwrap() == "playing peak 1 hearts 3", "{was:?}");

    // the long run: thousands of steps through all four peaks, a victory, a game over and on
    let (script, _) = script_and_trace(GAME, "long").unwrap();
    let was = stood("long");
    assert!(script.steps >= 7000);
    for word in ["peak_clear peak 1", "peak_clear peak 2", "peak_clear peak 3", "victory peak 4", "gameover peak 4"] {
        assert!(was.iter().any(|w| w.starts_with(word)), "long never stood at {word}: {was:?}");
    }

    // one uses every key and every button the game knows
    let (script, trace) = script_and_trace(GAME, "controls").unwrap();
    let text = std::fs::read_to_string(tool().join("scripts").join(GAME).join("controls.json")).unwrap();
    let raw: Value = serde_json::from_str(&text).unwrap();
    let mut used = BTreeSet::new();
    for e in raw["events"].as_array().unwrap() {
        match e[1].as_str().unwrap() {
            "key" => used.insert(e[2].as_str().unwrap().to_string()),
            "pointer" => used.insert(format!("pointer {} {}", e[2].as_str().unwrap(), e[5])),
            other => used.insert(other.to_string()),
        };
    }
    let all = [
        "ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "KeyA", "KeyD", "KeyW", "KeyS", "Space", "KeyZ", "KeyJ", "Enter", "KeyX", "KeyK", "ShiftLeft", "ShiftRight", "KeyR", "KeyM", "KeyH", "Slash", "Escape",
        "pointer down 0", "pointer up 0", "pointer down 2", "pointer move 0", "blur",
    ];
    for one in all {
        assert!(used.contains(one), "controls never uses {one}");
    }
    assert!(script.steps > 600 && trace["frames"].as_array().unwrap().iter().any(|f| f[3] == 1), "and looks at the game under the card of controls");
}

/// A game of one script file with the cablecar's own scripts beside it.
fn with_entry(lua: &str) -> Runtime {
    let mut files = pxs_port::game_files(&pxs_port::game_dir(GAME)).unwrap();
    files.insert("scripts/main.lua".into(), lua.as_bytes().to_vec());
    let mut rt = Runtime::load(Rc::new(MemSource(files))).unwrap();
    rt.frame(0.0, &mut Input::default());
    rt
}

#[test]
fn the_rules_keep_their_promises() {
    let mut rt = with_entry(include_str!("cablecar-otter/promises.lua"));
    assert_eq!(rt.error, None);
    let kept: Vec<String> = rt.take_log().into_iter().filter(|l| l.starts_with("kept: ")).collect();
    assert_eq!(kept.len(), 7, "{kept:?}");
}

#[test]
fn the_games_own_sine_is_its_twins() {
    // the same numbers, in the same order, as tools/port/exact.mjs is tried with: the rules count with exact.lua,
    // the original was run with exact.mjs, and both must answer with the same bits
    let lua = r#"
        local exact = require("exact")
        function init()
          local h = 0xcbf29ce484222325
          local function take(v) h = (h ~ string.unpack("<i8", string.pack("<d", v + 0.0))) * 0x100000001b3 end
          for i = 0, 39999 do
            local a = (i * 7919 % 20011 - 10005) / 13
            local b = (i * 104729 % 30011 - 15005) / 1877
            take(exact.sin(a)) take(exact.cos(a)) take(exact.sin(b)) take(exact.cos(b))
            take(exact.atan2(b, a)) take(exact.atan2(a, b)) take(exact.exp(b)) take(exact.exp(b / 64))
          end
          print(string.format("%016x", h))
        end
    "#;
    let mut rt = with_entry(lua);
    assert_eq!(rt.error, None);
    let twin = read_json(&tool().join("traces/exact.json")).unwrap();
    assert_eq!(twin["answers"], 320000);
    assert_eq!(rt.take_log(), vec![twin["fnv"].as_str().unwrap().to_string()]);
    // (how far the twin is from the sine of the machine that wrote the traces: the last bit at most)
    for f in ["sin", "cos", "atan2", "exp"] {
        assert!(twin["worst"][f].as_f64().unwrap() <= 1.0, "{f}");
    }
}

#[test]
fn the_games_art_is_the_books() {
    // the drawing code of the game is the book's examples of it, file for file (a "-" in a name is a "_" here)
    let book = pxs_port::repo().join("crates/pxs-book/book").join(GAME);
    let art = pxs_port::game_dir(GAME).join("scripts/art");
    let mut seen = 0;
    for e in std::fs::read_dir(&book).unwrap().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if let Some(stem) = name.strip_suffix(".lua") {
            let mine = art.join(format!("{}.lua", stem.replace('-', "_")));
            assert_eq!(std::fs::read(e.path()).unwrap(), std::fs::read(&mine).unwrap_or_default(), "{name} is not {}", mine.display());
            seen += 1;
        }
    }
    assert_eq!(seen, 13);
    assert_eq!(std::fs::read_dir(&art).unwrap().count(), 13, "and nothing else is in the game's art");
}

#[test]
fn each_of_the_sixteen_sounds_is_the_originals() {
    let m = made("sounds");
    let kinds = ["jump", "land", "clamp", "swing_launch", "catapult", "throw", "snow_hit", "pulley_shift", "rescue", "bell", "shatter", "hurt", "avalanche_warn", "peak_clear", "victory", "gameover"];
    let asked: Vec<&(u32, String, Option<f64>)> = m.script.sounds.iter().collect();
    // each of them three times: as the rules name it without a pitch, lower, higher
    assert_eq!(asked.len(), 48);
    let theirs = |step: u32| m.trace["sounds"].as_array().unwrap().iter().find(|s| s[0] == step).map(|s| s[1].as_array().unwrap().clone()).unwrap_or_default();
    let mut table = vec![];
    for (i, (step, kind, pitch)) in asked.iter().map(|a| (a.0, a.1.as_str(), a.2)).enumerate() {
        assert_eq!(kind, kinds[i % 16]);
        let voices = theirs(step);
        let mine = m.run.sounds.iter().find(|(s, _)| *s == step).map(|(_, h)| h.as_slice()).unwrap_or(&[]);
        assert!(!voices.is_empty(), "{kind}: the original plays nothing at step {step}");
        same_sound(&voices, mine).unwrap_or_else(|e| panic!("{kind} at pitch {pitch:?}: {e}"));
        if i < 16 {
            let cues: Vec<String> = mine.iter().map(|h| if h.name == "cue" { format!("{} of its own", h.voices) } else { format!("{} ({})", h.name, h.voices) }).collect();
            table.push(format!("{kind:<15} {:>2} voices  {}", voices.len(), cues.join(" + ")));
        }
    }
    // (printed with --nocapture: the table of the report)
    println!("{}", table.join("\n"));
    // and the click of a new start (R)
    let (step, voices) = m.trace["sounds"].as_array().unwrap().last().map(|s| (s[0].as_u64().unwrap() as u32, s[1].as_array().unwrap().clone())).unwrap();
    let mine = &m.run.sounds.last().unwrap();
    assert_eq!((mine.0, mine.1[0].name.as_str()), (step, "click"));
    same_sound(&voices, &mine.1).unwrap();
}

/// The original's picture of a step a script lists under its shots.
fn their_picture(script: &str, step: u32) -> Image {
    let path = tool().join("traces").join(GAME).join(format!("{script}.{step}.png"));
    Image::from_png(&std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))).unwrap()
}

#[test]
fn the_screens_are_the_originals_pixel_for_pixel() {
    let held = differences(GAME).unwrap();
    let screens = held["screens"].as_object().unwrap();
    for (what, at) in screens {
        let (script, step, stands) = (at["script"].as_str().unwrap(), at["step"].as_u64().unwrap() as u32, at["stands"].as_str().unwrap());
        let m = made(script);
        // the original stood there as the file says
        let was = m.trace["marks"].as_array().unwrap().iter().filter(|k| k[0].as_u64().unwrap() <= step as u64).last().unwrap()[1].as_str().unwrap().to_string();
        assert!(was.starts_with(stands), "{what}: at step {step} of {script} the original stood at {was:?}");
        let theirs = their_picture(script, step);
        let mine = &m.run.frames.iter().find(|(s, _)| *s == step).unwrap_or_else(|| panic!("{what}: {script} has no picture of step {step}")).1;
        let rgb: Vec<u8> = theirs.rgba.chunks(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
        let differ = rgb.chunks(3).zip(mine.rgb.chunks(3)).filter(|(a, b)| a != b).count();
        assert_eq!(differ, at["pixels_that_differ"].as_u64().unwrap() as usize, "{what} ({script}, step {step})");
    }
    for needed in ["the first picture", "a peak's name", "peak clear", "victory", "game over"] {
        assert!(screens.contains_key(needed), "no screen {needed:?}");
    }
}

#[test]
fn the_card_of_controls_is_drawn_by_the_game() {
    // In the original the card is the page's (text over the game, no pixels of it). The port draws its own into the
    // picture: there is nothing to hold it to but itself, so its picture is kept by its fingerprint, and what it
    // must say is looked for in the script that draws it.
    let held = differences(GAME).unwrap();
    let at = &held["card_of_controls"];
    let (mut script, _) = script_and_trace(GAME, at["script"].as_str().unwrap()).unwrap();
    let step = at["step"].as_u64().unwrap() as u32;
    script.steps = step;
    script.shots = [step].into();
    let seen = run(&script, &How { as_seen: true, ..Default::default() }).unwrap();
    let bare = run(&script, &How::default()).unwrap();
    let (with, without) = (&seen.frames.last().unwrap().1, &bare.frames.last().unwrap().1);
    assert_eq!(with.whole(), at["picture"].as_str().unwrap(), "the card's picture");
    let changed = with.rgb.chunks(3).zip(without.rgb.chunks(3)).filter(|(a, b)| a != b).count();
    assert!(changed > 384 * 216 * 9 / 10, "the card dims the whole picture: {changed} pixels");
    let text = std::fs::read_to_string(pxs_port::game_dir(GAME).join("scripts/screens.lua")).unwrap();
    for word in ["RUN", "JUMP", "SNOWBALL", "RESTART", "SOUND", "PLAY"] {
        assert!(text.contains(word), "the card does not say {word}");
    }
}

#[test]
fn the_picture_is_vivid_and_moves() {
    // (the promise the original's own tests make of its cover: no blank or dark picture, and one that moves)
    let m = made("peak-1");
    let picture = |step: u32| &m.run.frames.iter().find(|(s, _)| *s == step).unwrap().1;
    let p = picture(330);
    assert_eq!((p.w, p.h), (384, 216));
    let colours: BTreeSet<&[u8]> = p.rgb.chunks(3).collect();
    let bright = p.rgb.chunks(3).filter(|c| c[0] as u32 + c[1] as u32 + c[2] as u32 > 260).count();
    assert!(colours.len() > 24, "{} colours", colours.len());
    assert!(bright > 384 * 216 * 4 / 10, "{bright} bright pixels");
    let moved = p.rgb.chunks(3).zip(picture(360).rgb.chunks(3)).filter(|(a, b)| a != b).count();
    assert!(moved > 1500, "{moved} pixels changed in half a second");
}

#[test]
fn the_cover_of_its_card_is_a_moment_of_the_original() {
    // The card's shot is a way through the real game: the keys of the script "cover" up to the step the picture is
    // taken at. Played as the Engine plays a shot (its editor, its player), it ends in the picture the original
    // showed at that step.
    let def: pxs_runtime::GameDef = serde_json::from_slice(&std::fs::read(pxs_port::game_dir(GAME).join("game.json")).unwrap()).unwrap();
    let shot = def.shot().expect("the card has a shot");
    let mut rt = plain(GAME).unwrap();
    let mut input = Input::default();
    for i in 0..shot.at {
        for k in &shot.keys {
            if k.to == i {
                input.key_up(&k.key);
            }
            if k.from == i {
                input.key_down(&k.key);
            }
        }
        rt.frame(1.0 / 60.0, &mut input);
        assert_eq!(rt.error, None);
    }
    let (w, h, _) = rt.size();
    let mut f = Frame::new(w, h);
    rt.render(&mut f);
    let theirs = their_picture("cover", shot.at);
    let differ = theirs.rgba.chunks(4).zip(&f.px).filter(|(a, b)| [a[0], a[1], a[2]] != [(**b >> 16) as u8, (**b >> 8) as u8, **b as u8]).count();
    assert_eq!(differ, 0, "the cover is the original's picture of step {}", shot.at);
}

/// One script against a trace of a folder that is not kept: the numbers of the comparison.
fn against(folder: &str, name: &str) -> pxs_port::Verdict {
    let (mut script, _) = script_and_trace(GAME, name).unwrap();
    let trace = read_json(&std::path::Path::new(folder).join(format!("{name}.json"))).unwrap();
    script.every = trace["every"].as_u64().unwrap() as u32;
    let made = run(&script, &How::default()).unwrap();
    compare(&made, &trace).unwrap()
}

#[test]
#[ignore = "needs traces with every picture: OUT=<folder> MORE='--every 1' tools/port/traces.sh cablecar-otter, then PORT_EVERY=<folder>"]
fn every_picture_of_every_script() {
    let folder = std::env::var("PORT_EVERY").expect("PORT_EVERY names the folder of the traces");
    let held = differences(GAME).unwrap();
    for name in SCRIPTS {
        let v = against(&folder, name);
        println!("{name}: {} pictures, {} the same in every pixel, {} the same where the shaken world is drawn", v.frames, v.frames_equal, v.frames_equal_inside);
        assert_eq!(v.faults(), Vec::<String>::new(), "{name}");
        assert_eq!(v.frames, v.steps + 1);
        assert_eq!(serde_json::json!([v.frames, v.frames_equal, v.frames_equal_inside]), held["every_picture"][name], "{name}");
    }
}

#[test]
#[ignore = "needs traces made with the browser's own sine: OUT=<folder> MORE=--native tools/port/traces.sh cablecar-otter, then PORT_NATIVE=<folder>"]
fn the_browsers_own_maths() {
    // What the original does when its sine, cosine, arc tangent and exponential are the machine's own (as in a
    // browser) and not the port's: where its state first leaves the port's, and whether a player could tell.
    let folder = std::env::var("PORT_NATIVE").expect("PORT_NATIVE names the folder of the traces");
    for name in SCRIPTS {
        let v = against(&folder, name);
        let (_, kept) = script_and_trace(GAME, name).unwrap();
        let native = read_json(&std::path::Path::new(&folder).join(format!("{name}.json"))).unwrap();
        println!(
            "{name}: {} of {} states the same, first other at step {:?}; {} of {} pictures the same; the same course of the game: {}; the same end: {}",
            v.states_equal,
            v.steps + 1,
            v.first_other,
            v.frames_equal + v.frames_equal_inside,
            v.frames,
            native["marks"] == kept["marks"],
            native["end"] == kept["end"]
        );
    }
}

#[test]
#[ignore = "a speed test: run it with --release --nocapture"]
fn what_a_frame_costs() {
    // The long run, as a player's machine plays it, in milliseconds a frame (16.7 is all there is): the rules (the
    // game's update), the Lua that draws (the game's draw, which hands the runtime its drawing calls) and the
    // picture (the runtime carrying them out). The rules are timed in a second run whose draw does nothing.
    let (script, _) = script_and_trace(GAME, "long").unwrap();
    let timed = |rt: &mut Runtime, picture: bool| {
        let (w, h, _) = rt.size();
        let mut frame = Frame::new(w, h);
        let mut input = Input::default();
        rt.frame(0.0, &mut input);
        let (mut step_ms, mut draw_ms) = (vec![], vec![]);
        for step in 1..=script.steps {
            feed(&mut input, script.events.get(&step).map(Vec::as_slice).unwrap_or(&[]));
            let t = std::time::Instant::now();
            rt.frame(STEP, &mut input);
            step_ms.push(t.elapsed().as_secs_f64() * 1000.0);
            if picture {
                let t = std::time::Instant::now();
                rt.render(&mut frame);
                draw_ms.push(t.elapsed().as_secs_f64() * 1000.0);
            }
            rt.take_sounds();
            assert_eq!(rt.error, None);
        }
        (step_ms, draw_ms)
    };
    let (both, picture) = timed(&mut plain(GAME).unwrap(), true);
    let mut files = pxs_port::game_files(&pxs_port::game_dir(GAME)).unwrap();
    files.insert("scripts/_rules_only.lua".into(), b"require('main')\nfunction draw() end\n".to_vec());
    let mut def: Value = serde_json::from_slice(&files["game.json"]).unwrap();
    def["entry"] = "_rules_only.lua".into();
    files.insert("game.json".into(), serde_json::to_vec(&def).unwrap());
    let (rules, _) = timed(&mut Runtime::load(Rc::new(MemSource(files))).unwrap(), false);
    let drawing: Vec<f64> = both.iter().zip(&rules).map(|(b, r)| (b - r).max(0.0)).collect();

    let said = |name: &str, ms: &[f64]| {
        let mut sorted = ms.to_vec();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let mean = ms.iter().sum::<f64>() / ms.len() as f64;
        // the busiest second: the 60 steps in a row that cost the most
        let (mut busiest, mut at) = (0.0, 0);
        for i in 0..ms.len().saturating_sub(60) {
            let sum: f64 = ms[i..i + 60].iter().sum();
            if sum > busiest {
                (busiest, at) = (sum, i);
            }
        }
        let worst = ms.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap();
        println!("{name}: mean {mean:.3} ms, half under {:.3}, 99 of 100 under {:.3}, worst {:.3} (step {}); the busiest second (from step {at}) {:.3} ms a frame", sorted[sorted.len() / 2], sorted[sorted.len() * 99 / 100], worst.1, worst.0 + 1, busiest / 60.0);
        busiest / 60.0
    };
    let r = said("the rules (update)", &rules);
    let d = said("the Lua that draws (draw)", &drawing);
    let p = said("the picture (the runtime)", &picture);
    said("update and draw together", &both);
    assert!(r + d + p < 16.0, "a frame does not fit into its sixtieth of a second");
}
