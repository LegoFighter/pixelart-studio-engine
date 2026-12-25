//! Assets drawn from their compiled models. `data/lamp-drone.pxm` is a small side-view drone, compiled by the
//! engine behind pixelart.studio: a hull, a lamp of a glowing material with a light
//! on it, a dome of `skiffcyan` (a name only the game's palette knows), animations idle and fly, 4 frames, bobbing.

use pxs_model::Model;
use pxs_runtime::models::{self, Models};
use pxs_runtime::sheet::{Image, Sheet};
use pxs_runtime::{Frame, Input, MemSource, Runtime};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Instant;

const DRONE: &[u8] = include_bytes!("data/lamp-drone.pxm");

fn golden(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/../pxs-model/tests/golden/{name}.pxm", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// A sheet of one 4 × 4 cell, all red.
fn red_sheet() -> Vec<u8> {
    Image { w: 4, h: 4, rgba: [255, 0, 0, 255].repeat(16) }.to_png()
}

/// A game with the drone; `more` goes into game.json, `files` beside it.
fn game(more: &str, main: &str, files: &[(&str, &[u8])]) -> MemSource {
    let mut m = MemSource::default();
    let json = format!(
        r##"{{"name":"Models","width":96,"height":64,"background":"#000000",
        "assets":[{{"name":"drone","model":"models/drone.pxm"}}]{more}}}"##
    );
    m.0.insert("game.json".into(), json.into_bytes());
    m.0.insert("models/drone.pxm".into(), DRONE.to_vec());
    m.0.insert("scripts/main.lua".into(), main.as_bytes().to_vec());
    for (k, v) in files {
        m.0.insert(k.to_string(), v.to_vec());
    }
    m
}

/// The sheet a sprite of `asset` playing `anim` is drawn from.
fn sheet(rt: &Runtime, asset: &str, anim: &str) -> Sheet {
    let mut st = rt.state.borrow_mut();
    let id = st.spawn(asset, 0.0, 0.0).unwrap();
    st.sprite_mut(id).unwrap().anim = anim.into();
    let sh = st.sheet_of(st.sprite(id).unwrap()).unwrap().clone();
    st.remove(id);
    sh
}

/// The pixels of one frame of a sheet, RGBA.
fn cell(sh: &Sheet, f: u32) -> Vec<[u8; 4]> {
    let [cw, ch] = sh.cell;
    let mut out = vec![];
    for y in 0..ch {
        for x in f * cw..(f + 1) * cw {
            let i = ((y * sh.image.w + x) * 4) as usize;
            out.push(sh.image.rgba[i..i + 4].try_into().unwrap());
        }
    }
    out
}

fn solid(px: &[[u8; 4]]) -> Vec<&[u8; 4]> {
    px.iter().filter(|p| p[3] > 0).collect()
}

#[test]
fn a_model_is_drawn_into_frames_and_again_in_another_light() {
    let rt = Runtime::load(Rc::new(game("", "", &[]))).unwrap();
    let day = sheet(&rt, "drone", "default");
    // laid out as the server lays out the drone's sheet: one row, its 4 frames, 8 a second, a loop
    assert_eq!((day.sides, day.frames, day.fps, day.looped), (1, 4, 8.0, true));
    assert_eq!(day.image.w, day.cell[0] * 4);
    assert_eq!(day.image.h, day.cell[1]);
    // the cell reaches as far left of the origin as right of it: flip mirrors it about the origin
    assert_eq!(day.cell[0] as i32, 2 * day.anchor[0] + 1);
    let frames: Vec<_> = (0..4).map(|f| cell(&day, f)).collect();
    for (f, px) in frames.iter().enumerate() {
        assert!(solid(px).len() > 200, "frame {f} is nearly empty");
    }
    assert_ne!(frames[0], frames[1], "the drone does not bob");
    // "default" and an animation the model does not have are its first; another animation is its own
    assert_eq!(sheet(&rt, "drone", "idle").image.rgba, day.image.rgba);
    assert_eq!(sheet(&rt, "drone", "swim").image.rgba, day.image.rgba);
    assert_ne!(sheet(&rt, "drone", "fly").image.rgba, day.image.rgba);

    // at night: the same cells, darker, the lamp as bright as by day
    rt.state.borrow_mut().models.set_light("night").unwrap();
    let night = sheet(&rt, "drone", "default");
    assert_eq!((night.cell, night.anchor, night.frames), (day.cell, day.anchor, day.frames));
    assert_ne!(night.image.rgba, day.image.rgba);
    let light = |px: &[&[u8; 4]]| px.iter().map(|p| p[0] as u32 + p[1] as u32 + p[2] as u32).sum::<u32>();
    let (d, n) = (cell(&day, 0), cell(&night, 0));
    assert!(light(&solid(&n)) < light(&solid(&d)) * 3 / 4, "the night is not darker");
    // (the lamp is the bright yellow: its blue well under its green; the pale dome is not)
    let lamp = |px: &[[u8; 4]]| px.iter().filter(|p| p[3] > 0 && p[0] > 200 && p[1] > 180 && p[2] + 40 < p[1]).count();
    let (ln, ld) = (lamp(&n), lamp(&d));
    assert!(ld > 5 && ln * 4 >= ld * 3, "the lamp went out: {ln} yellow pixels by night, {ld} by day");
    // and back to the day it was
    rt.state.borrow_mut().models.set_light("day").unwrap();
    assert_eq!(sheet(&rt, "drone", "default").image.rgba, day.image.rgba);
}

#[test]
fn the_light_is_the_games_and_luas() {
    let main = r#"
        function init()
          assert(game.light == "dusk", "begins at " .. tostring(game.light))
          game.light = "Night"
          assert(game.light == "night")
          local ok, err = pcall(function() game.light = "noon" end)
          assert(not ok and tostring(err):find("“dusk”"), tostring(err))
          ok, err = pcall(function() game.light = 3 end)
          assert(not ok and tostring(err):find("game.light"), tostring(err))
          assert(game.light == "night")
          game.time = 5 -- (time stays the runtime's, as before)
        end
    "#;
    let mut rt = Runtime::load(Rc::new(game(r#","light":"dusk""#, main, &[]))).unwrap();
    rt.step(0.0, &Input::default());
    assert_eq!(rt.error, None);
    assert_eq!(rt.state.borrow().models.light(), "night");
    // what the sprites show is drawn in it
    let night = models::draw(&Model::read(DRONE).unwrap(), "idle", "night", &[]);
    assert_eq!(sheet(&rt, "drone", "default").image.rgba, night.image.rgba);

    // a light game.json does not know is a mistake that shows
    let bad = Runtime::load(Rc::new(game(r#","light":"noon""#, "", &[]))).err().unwrap();
    assert!(bad.contains("game.json") && bad.contains("“night”"), "{bad}");
}

#[test]
fn the_games_palette_colours_what_the_model_leaves_open() {
    let plain = Runtime::load(Rc::new(game("", "", &[]))).unwrap();
    let pal = r##","palette":{"skiffCyan":"dome","dome":"#ff0000","hull":"#00ff00"}"##;
    let rt = Runtime::load(Rc::new(game(pal, "", &[]))).unwrap();
    let red = |sh: &Sheet| cell(sh, 0).iter().filter(|p| p[3] > 0 && p[0] > 150 && p[1] < 90 && p[2] < 90).count();
    let green = |sh: &Sheet| cell(sh, 0).iter().filter(|p| p[3] > 0 && p[1] > 150 && p[0] < 90 && p[2] < 90).count();
    let (before, after) = (sheet(&plain, "drone", "default"), sheet(&rt, "drone", "default"));
    // the dome is the game's red (a name it leads to another); the hull stays the model's own blue
    assert_eq!(red(&before), 0);
    assert!(red(&after) > 10, "the dome did not take the game's colour");
    assert_eq!(green(&after), 0, "the game's palette overrode the model's own colour");
    // a palette set later draws the sheets again
    rt.state.borrow_mut().models.set_palette(&BTreeMap::new());
    assert_eq!(sheet(&rt, "drone", "default").image.rgba, before.image.rgba);
}

#[test]
fn a_model_that_cannot_be_read_falls_back_to_the_sheets() {
    let mut src = MemSource::default();
    let json = br#"{"name":"Fallback","assets":[
        {"name":"lamp","model":"models/lamp.pxm","anims":[{"name":"default","image":"atlas/lamp.png","meta":"atlas/lamp.json"}]},
        {"name":"drone","model":"models/drone.pxm"}]}"#;
    src.0.insert("game.json".into(), json.to_vec());
    src.0.insert("atlas/lamp.png".into(), red_sheet());
    src.0.insert("atlas/lamp.json".into(), br#"{"cell":[4,4],"anchor":[2,3]}"#.to_vec());
    src.0.insert("models/drone.pxm".into(), DRONE.to_vec());
    src.0.insert("scripts/main.lua".into(), vec![]);
    for model in [None, Some(&b"PXSM\x09 a newer model"[..]), Some(&b"not a model"[..])] {
        let mut src = src.clone();
        if let Some(m) = model {
            src.0.insert("models/lamp.pxm".into(), m.to_vec());
        }
        let rt = Runtime::load(Rc::new(src)).unwrap();
        let sh = sheet(&rt, "lamp", "default");
        assert_eq!((sh.cell, sh.anchor), ([4, 4], [2, 3]), "{model:?}");
        let log = rt.take_log();
        assert!(log.len() == 1 && log[0].contains("lamp is drawn from its sheets"), "{log:?}");
        // the drone beside it is still drawn from its model
        assert_eq!(sheet(&rt, "drone", "default").frames, 4);
    }
    // without sheets to fall back on it is an error that says why
    let mut bare = game("", "", &[]);
    bare.0.remove("models/drone.pxm");
    let e = Runtime::load(Rc::new(bare)).err().unwrap();
    assert!(e.contains("models/drone.pxm"), "{e}");
}

#[test]
fn a_model_plays_in_the_game() {
    let main = r#"
        local n = 0
        function init() d = sprite.new("drone", 48, 40); camera.x = 48; camera.y = 32 end
        function update(dt) n = n + 1; d.flip = n > 1 end
    "#;
    let mut rt = Runtime::load(Rc::new(game("", main, &[]))).unwrap();
    let (mut a, mut b, mut c) = (Frame::new(96, 64), Frame::new(96, 64), Frame::new(96, 64));
    rt.step(0.0, &Input::default());
    rt.render(&mut a);
    // flipped, still on its first frame: mirrored about its origin, which stays at x 48
    rt.step(0.05, &Input::default());
    rt.render(&mut b);
    assert_eq!(rt.error, None);
    assert!(a.px.iter().filter(|&&p| p != 0).count() > 200);
    for y in 0..64 {
        for x in 1..96 {
            assert_eq!(a.px[y * 96 + x], b.px[y * 96 + 96 - x], "{x},{y}");
        }
    }
    // a frame later it bobs
    rt.step(0.1, &Input::default());
    rt.render(&mut c);
    assert_ne!(b.px, c.px);
}

#[test]
fn once_or_looping_as_the_server_says() {
    let fx = Model::read(&golden("ops-fx")).unwrap();
    // `once burst`, 12 frames: the last pose is its end, and it stays there
    let burst = models::draw(&fx, "burst", "day", &[]);
    assert_eq!((burst.frames, burst.looped), (12, false));
    assert_eq!(burst.frame_at(99.0, None), 11);
    let bolt = models::draw(&fx, "bolt", "day", &[]);
    assert!(bolt.looped);
    // an animation named for something that happens once plays once unless declared a loop
    let drone = Model::read(DRONE).unwrap();
    assert!(!models::plays_once(&drone, "idle") && !models::plays_once(&drone, "fly"));
    for once in ["jump", "Die", "power-up_land", "open door"] {
        assert!(models::plays_once(&drone, once), "{once}");
    }
    assert!(!models::plays_once(&drone, "jumping-jack"));
}

#[test]
fn models_keep_their_sheets_until_asked_again() {
    let mut m = Models::new("day", &BTreeMap::new()).unwrap();
    m.insert("drone", Model::read(DRONE).unwrap());
    assert!(m.contains("drone") && !m.contains("lamp"));
    assert!(m.sheet("lamp", "default").is_none());
    let a = m.sheet("drone", "fly").unwrap() as *const Sheet;
    assert_eq!(m.sheet("drone", "FLY").unwrap() as *const Sheet, a, "drawn twice");
    m.set_light("day").unwrap();
    assert_eq!(m.sheet("drone", "fly").unwrap() as *const Sheet, a, "the same light threw it away");
    assert!(m.set_light("noon").is_err());
    assert_eq!(m.light(), "day");
}

// The sheets drawn from models count with the game's pictures: one there is no room for is not drawn, which is said
// once, and the others stay.
#[test]
fn a_model_without_room_is_left_out() {
    let mut m = Models::new("day", &BTreeMap::new()).unwrap();
    m.insert("drone", Model::read(DRONE).unwrap());
    let size = m.sheet("drone", "idle").map(|s| s.image.w as u64 * s.image.h as u64).unwrap();
    assert!(!m.left_out());
    let mut m = Models::new("day", &BTreeMap::new()).unwrap();
    m.beside(pxs_runtime::sheet::PIXELS_MOST - size);
    m.insert("drone", Model::read(DRONE).unwrap());
    assert!(m.sheet("drone", "idle").is_some(), "it fits exactly");
    assert!(m.sheet("drone", "fly").is_none() && m.sheet("drone", "fly").is_none());
    assert!(m.left_out() && !m.left_out(), "said once");
    assert!(m.sheet("drone", "idle").is_some());
}

#[test]
fn sprite_art_takes_the_place_of_a_model() {
    let src = game(
        "",
        r##"
        function init()
          sprite.art("drone", { { "oo", "oo" } }, { o = "#00ff00" }, { anchor = { 0, 0 } })
          d = sprite.new("drone", 10, 10)
        end
        "##,
        &[],
    );
    let mut rt = Runtime::load(Rc::new(src)).unwrap();
    assert!(rt.state.borrow().models.contains("drone"));
    rt.step(1.0 / 60.0, &Input::default());
    assert_eq!(rt.error, None);
    assert!(!rt.state.borrow().models.contains("drone"), "the art replaced the model");
    let sh = sheet(&rt, "drone", "default");
    assert_eq!((sh.cell, sh.frames), ([2, 2], 1), "the art's sheet, not the model's");
    let mut f = Frame::new(96, 64);
    rt.render(&mut f);
    assert_eq!(f.px[(10 * 96 + 10) as usize], 0x00ff00);
}

/// What a model frame costs to draw: `cargo test --release -p pxs-runtime --test models -- --ignored --nocapture`.
#[test]
#[ignore]
fn what_a_frame_costs() {
    let mut list = vec![("lamp-drone".to_string(), DRONE.to_vec())];
    for g in ["cat-familiar-side", "ship-lantern-side", "ops-heroes", "ops-lights", "ops-fx", "ops-ship", "ops-backdrops"] {
        list.push((g.to_string(), golden(g)));
    }
    for (name, data) in list {
        let m = Model::read(&data).unwrap();
        let anim = m.anims().first().cloned().unwrap_or_default();
        for light in ["day", "night"] {
            let runs = 20;
            let t0 = Instant::now();
            let mut sh = models::draw(&m, &anim, light, &[]);
            for _ in 1..runs {
                sh = models::draw(&m, &anim, light, &[]);
            }
            let per_sheet = t0.elapsed().as_secs_f64() * 1000.0 / runs as f64;
            println!(
                "{name:<20} {:>3}x{:<3} canvas, {:>2} frames of {:>3}x{:<3}, {light:<5}: {:>7.3} ms a sheet, {:>6.3} ms a frame",
                m.canvas().0,
                m.canvas().1,
                sh.frames,
                sh.cell[0],
                sh.cell[1],
                per_sheet,
                per_sheet / sh.frames as f64
            );
        }
    }
}
