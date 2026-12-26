use pxs_runtime::sheet::Image;
use pxs_runtime::{Frame, Input, MemSource, Runtime, SoundEvent};
use std::rc::Rc;

/// A sheet of 2 sides × 3 frames, 4 × 4 cells; frame n is filled with red = 100 + n*50, side 1 has blue 200.
fn sheet() -> Vec<u8> {
    let (w, h) = (12u32, 8u32);
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            rgba[i] = 100 + (x / 4) as u8 * 50;
            rgba[i + 2] = if y >= 4 { 200 } else { 0 };
            rgba[i + 3] = 255;
        }
    }
    Image { w, h, rgba }.to_png()
}

fn game(main: &str) -> MemSource {
    let mut m = MemSource::default();
    m.0.insert(
        "game.json".into(),
        br##"{"name":"Test","width":64,"height":32,"scale":2,"background":"#000000",
        "assets":[{"name":"box","anims":[{"name":"default","image":"atlas/box.png","meta":"atlas/box.json"}]}],
        "scene":[{"asset":"box","x":10,"y":10,"name":"start"}],
        "sounds":{"jump":"sounds/jump.wav"}}"##
            .to_vec(),
    );
    m.0.insert("atlas/box.png".into(), sheet());
    m.0.insert("atlas/box.json".into(), br#"{"cell":[4,4],"anchor":[0,0],"frames":3,"fps":10}"#.to_vec());
    m.0.insert("scripts/main.lua".into(), main.as_bytes().to_vec());
    m.0.insert("scripts/util.lua".into(), b"return { double = function(x) return x * 2 end }".to_vec());
    m
}

fn px(f: &Frame, x: u32, y: u32) -> u32 {
    f.px[(y * f.w + x) as usize]
}

#[test]
fn sprites_move_with_input_and_animate() {
    let src = game(
        r#"
        local util = require("util")
        function init() hero = sprite.new("box", 0, 0); hero.layer = 1; camera.x = 32; camera.y = 16 end
        function update(dt)
          if input.down("right") then hero.x = hero.x + util.double(10) * dt end
          if input.pressed("action") then sound.play("jump") end
        end
        "#,
    );
    let mut rt = Runtime::load(Rc::new(src)).unwrap();
    let mut f = Frame::new(64, 32);
    let mut input = Input::default();
    rt.step(0.0, &input);
    rt.render(&mut f);
    assert_eq!(rt.error, None);
    // camera centres on (32, 16): world (0, 0) is screen (0, 0); frame 0 is red 100
    assert_eq!(px(&f, 1, 1), 100 << 16);
    // the scene's box at (10, 10)
    assert_eq!(px(&f, 11, 11), 100 << 16);
    input.key_down("d");
    input.key_down("space");
    rt.step(1.0, &input);
    input.end_frame();
    rt.render(&mut f);
    // moved 20 px right, and one second at 10 fps over 3 frames is frame 1 (red 150)
    assert_eq!(px(&f, 21, 1), 150 << 16);
    assert_eq!(px(&f, 1, 1), 0);
    assert_eq!(
        rt.take_sounds(),
        vec![SoundEvent::Play { name: "jump".into(), file: Some("sounds/jump.wav".into()), volume: 1.0, pitch: 1.0, side: 0.0 }]
    );
    rt.step(0.1, &input);
    assert!(rt.take_sounds().is_empty(), "pressed holds for one frame only");
}

#[test]
fn sides_find_overlap_and_remove() {
    let src = game(
        r#"
        function init()
          local s = sprite.find("start"); s.dir = 1
          other = sprite.new("box", 12, 12)
          hit = s:overlaps(other)
          far = sprite.new("box", 40, 0)
          miss = s:overlaps(far)
          far:remove()
          print(hit, miss, far.alive, #sprite.all("box"))
        end
        "#,
    );
    let mut rt = Runtime::load(Rc::new(src)).unwrap();
    rt.step(0.0, &Input::default());
    assert_eq!(rt.error, None);
    assert_eq!(rt.take_log(), vec!["true\tfalse\tfalse\t2".to_string()]);
    let mut f = Frame::new(64, 32);
    rt.render(&mut f);
    assert_eq!(px(&f, 11, 11), (100 << 16) | 200, "side 1 is the second row");
}

// A removed sprite's number never reaches the sprite that takes its slot: a game that kept the old one (a coin
// taken, then a monster made) must not move or remove the new one through it.
#[test]
fn a_removed_sprite_stays_removed() {
    let src = game(
        r#"
        function init()
          local coin = sprite.new("box", 1, 1)
          coin:remove()
          local monster = sprite.new("box", 20, 20)
          print(coin.alive, monster.alive, #sprite.all("box"))
          coin:remove()
          print(monster.alive, pcall(function() return coin.x end))
          local again = sprite.all("box")[2]
          again.x = 30
          print(monster.x)
        end
        "#,
    );
    let mut rt = Runtime::load(Rc::new(src)).unwrap();
    rt.step(0.0, &Input::default());
    assert_eq!(rt.error, None);
    let log = rt.take_log();
    assert_eq!(log[0], "false\ttrue\t2");
    assert!(log[1].starts_with("true\tfalse\t"), "{}", log[1]);
    assert_eq!(log[2], "30");
}

#[test]
fn the_sandbox_has_no_os_io_or_debug() {
    let src = game(r#"function init() print(os, io, debug, load, package) end"#);
    let mut rt = Runtime::load(Rc::new(src)).unwrap();
    rt.step(0.0, &Input::default());
    assert_eq!(rt.take_log(), vec!["nil\tnil\tnil\tnil\tnil".to_string()]);
}

#[test]
fn errors_are_kept_and_shown_not_fatal() {
    let src = game("function update() local x = nil; x.y = 1 end");
    let mut rt = Runtime::load(Rc::new(src)).unwrap();
    rt.step(0.1, &Input::default());
    let e = rt.error.clone().expect("an error");
    assert!(e.contains("main.lua"), "{e}");
    let mut f = Frame::new(64, 32);
    rt.render(&mut f);
    assert_eq!(px(&f, 0, 0), 0x161924, "the error is drawn on the frame");
}

#[test]
fn an_endless_loop_is_stopped() {
    let src = game("function update() while true do end end");
    let mut rt = Runtime::load(Rc::new(src)).unwrap();
    rt.step(0.1, &Input::default());
    assert!(rt.error.unwrap().contains("too long"));
}

#[test]
fn require_cannot_leave_scripts() {
    let src = game(r#"function init() require("../game") end"#);
    let mut rt = Runtime::load(Rc::new(src)).unwrap();
    rt.step(0.0, &Input::default());
    assert!(rt.error.unwrap().contains("not a script name"));
}

#[test]
fn camera_follows_and_hud_draws_on_top() {
    let src = game(
        r##"
        function init() hero = sprite.find("start"); camera.follow(hero) end
        function draw() gfx.rect(0, 0, 2, 2, "#ffd75e"); gfx.text(10, 20, "HI", "#6cb6ff") end
        "##,
    );
    let mut rt = Runtime::load(Rc::new(src)).unwrap();
    rt.step(0.0, &Input::default());
    let mut f = Frame::new(64, 32);
    rt.render(&mut f);
    assert_eq!(px(&f, 0, 0), 0xffd75e);
    // the hero at (10, 10) is in the middle of the screen (32, 16)
    assert_eq!(px(&f, 33, 17), 100 << 16);
    assert!(f.px.iter().any(|&p| p == 0x6cb6ff), "text is drawn");
}

#[test]
fn the_screen_is_told_from_the_world() {
    let src = game(
        r##"
        function draw()
          gfx.rect(0, 0, 64, 8, "#101010")
          gfx.text(2, 1, "SACKS 2/5", "#ffd75e")
          gfx.rect(40, 20, 20, 10, "#202020")
          gfx.text(42, 22, "GO", "#ffffff")
        end
        "##,
    );
    let mut rt = Runtime::load(Rc::new(src)).unwrap();
    rt.step(0.016, &Input::default());
    assert_eq!(rt.error, None);
    assert_eq!(rt.ui_at(4, 3).as_deref(), Some("the text \"SACKS 2/5\""));
    assert_eq!(rt.ui_at(56, 27).as_deref(), Some("the panel with \"GO\""));
    assert_eq!(rt.ui_at(20, 16), None, "the middle is the world");
}

// A marked place says which code is behind it: where a sprite was made, last moved and given its animation, and
// where the HUD under a screen pixel was drawn (file, line, the functions that led there), also across require.
#[test]
fn a_place_knows_its_code() {
    let mut src = game(
        r##"local hud = require("hud")
function spawn_ghoul(x)
  return sprite.new("box", x, 4)
end
function init()
  ghoul = spawn_ghoul(20)
end
function chase(dt)
  ghoul.x = ghoul.x + 10 * dt
  ghoul:play("walk")
end
function update(dt)
  chase(dt)
end
function draw()
  hud.sacks(2)
end
"##,
    );
    src.0.insert("scripts/hud.lua".into(), b"local M = {}\nfunction M.sacks(n)\n  gfx.rect(0, 0, 40, 8, \"#101010\")\n  gfx.text(2, 1, \"SACKS \" .. n, \"#ffd75e\")\nend\nreturn M\n".to_vec());
    let mut rt = Runtime::load(Rc::new(src)).unwrap();
    rt.step(0.016, &Input::default());
    rt.step(0.016, &Input::default());
    assert_eq!(rt.error, None);
    let st = rt.state.borrow();
    let g = st.sprites.iter().flatten().find(|s| s.x > 15.0).expect("the ghoul");
    let made = g.made.as_ref().expect("where it was made");
    assert_eq!((made.file.as_str(), made.line), ("scripts/main.lua", 3), "{made:?}");
    assert!(made.funcs.iter().any(|f| f == "spawn_ghoul"), "{made:?}");
    let moved = g.moved.as_ref().expect("where it moved");
    assert_eq!(moved.line, 9);
    assert!(moved.said().contains("chase"), "{}", moved.said());
    assert_eq!(g.played.as_ref().map(|o| o.line), Some(10));
    drop(st);
    let at = rt.ui_origins_at(4, 3);
    assert_eq!(at.first().map(|o| (o.file.as_str(), o.line)), Some(("scripts/hud.lua", 4)), "{at:?}");
    assert!(at.iter().any(|o| o.line == 3), "the panel under the text too: {at:?}");
    assert!(at[0].said().contains("sacks"), "{}", at[0].said());
}

// A place is looked up once and known again by where the scripts are: the same line reached another way, in a coroutine, or
// after another script was loaded is a place of its own.
#[test]
fn the_same_line_reached_another_way_is_another_place() {
    let mut src = game(
        r##"local step = 0
local function box(x) gfx.rect(x, 0, 2, 2, "#ffffff") end
local function left() box(0) end
local function right() box(10) end
local function inside() box(20) end
function draw()
  step = step + 1
  for _ = 1, 3 do left() right() end
  coroutine.wrap(inside)()
  if step > 1 then require("late").show() end
  box(30)
end
"##,
    );
    src.0.insert("scripts/late.lua".into(), b"local M = {}\nfunction M.show()\n  gfx.rect(40, 0, 2, 2, \"#ffffff\")\nend\nreturn M\n".to_vec());
    let mut rt = Runtime::load(Rc::new(src)).unwrap();
    for step in 0..3 {
        rt.step(0.016, &Input::default());
        assert_eq!(rt.error, None);
        let said = |x: i32| rt.ui_origins_at(x, 1).iter().map(|o| o.said()).collect::<Vec<_>>();
        assert_eq!(said(0), ["scripts/main.lua:2 in draw › left › box"]);
        assert_eq!(said(10), ["scripts/main.lua:2 in draw › right › box"]);
        assert_eq!(said(20), ["scripts/main.lua:2 in draw › box"]);
        assert_eq!(said(30), ["scripts/main.lua:2 in draw › box"]);
        assert_eq!(said(40), if step > 0 { vec!["scripts/late.lua:3 in draw › show"] } else { vec![] });
    }
}

// Smooth rotation: an angle picks the nearest of however many directions a sheet has; a spin turns
// the picture in its own plane, pixel for pixel.
#[test]
fn angles_pick_rows_and_spins_turn_pixels() {
    use pxs_runtime::runtime::{side_of, Sprite};
    let mut s = Sprite::default();
    s.angle = Some(0.0);
    assert_eq!(side_of(&s, 32), 0);
    s.angle = Some(11.25);
    assert_eq!(side_of(&s, 32), 1);
    s.angle = Some(359.0);
    assert_eq!(side_of(&s, 32), 0);
    s.angle = Some(90.0);
    assert_eq!(side_of(&s, 8), 2);
    s.angle = None;
    s.dir = 2;
    assert_eq!(side_of(&s, 32), 8, "dir 2 of eight is a quarter round in thirty-two");
    assert_eq!(side_of(&s, 8), 2);

    // a bar 5 wide, 1 high, anchored at its middle: turned a quarter it stands 5 high, 1 wide, same colour
    let mut rgba = vec![0u8; 5 * 4];
    for i in 0..5 {
        rgba[i * 4..i * 4 + 4].copy_from_slice(&[255, 0, 0, 255]);
    }
    let meta = pxs_runtime::sheet::SheetMeta { cell: [5, 1], anchor: Some([2, 0]), directions: vec!["S".into()], frames: 1, fps: 8, ..serde_json::from_str(r#"{"cell":[5,1]}"#).unwrap() };
    let sheet = pxs_runtime::sheet::Sheet::new(Image { w: 5, h: 1, rgba }, &meta).unwrap();
    let mut f = Frame::new(16, 16);
    f.sprite_turned(&sheet, 0, 0, 8, 8, false, 1, 90.0, None);
    let red: Vec<(u32, u32)> = (0..16).flat_map(|y| (0..16).map(move |x| (x, y))).filter(|&(x, y)| px(&f, x, y) == 0xff0000).collect();
    assert_eq!(red.len(), 5, "{red:?}");
    assert!(red.iter().all(|&(x, _)| x == red[0].0), "not one column: {red:?}");
}

/// Every built-in recipe loads and runs its update and draw in a game that has none of its own files.
#[test]
fn recipes_are_built_in() {
    let mut m = pxs_runtime::MemSource::default();
    m.0.insert("game.json".into(), br#"{"name":"r","width":160,"height":90}"#.to_vec());
    m.0.insert(
        "scripts/main.lua".into(),
        br##"
local juice = require("recipes.juice")
local fx = require("recipes.particles")
local pop = require("recipes.popups")
local beams = require("recipes.beams")
local warn = require("recipes.telegraph")
local combo = require("recipes.combo")
local ui = require("recipes.screens")
local c = combo.new{}
local fired = false
function init()
  juice.shake(0.6); juice.freeze(2); juice.flash("#ff0000", 0.5)
  fx.burst(80, 45, 12, "#ffd75e"); fx.ring(80, 45, 4, 40, 0.5, "#ffffff")
  fx.burst(80, 45, 8, nil, { colors = { "#ffffff", "#ff9c66" }, glow = 0.4 }); fx.ring(80, 45, 2, 20, 0.3, "#6ce8ff", { edge = false })
  fx.shards(80, 45, 6, { "#5c1630", "#b8283c", "#ff9c66" }); beams.fire(10, 45, 150, 40, "#6ce8ff")
  beams.fire(10, 10, 10, 10, "#6ce8ff", { hit = false, secs = 0.1 })
  pop.add(80, 45, "+120", "#ffd75e"); pop.add(80, 45, "PHASE 2", "#ff5c8a", { big = true })
  pop.add(80, 45, "X2", "#ffd452", { replace = "X" }); pop.add(80, 45, "X3", "#ffd452", { replace = "X" })
  warn.line(10, 10, 150, 80, 0.1, "#ff4f6a", function() fired = true end)
  assert(combo.hit(c, 10) == 10)
end
function update(dt)
  if juice.step(dt) then return end
  fx.update(dt); beams.update(dt); pop.update(dt); warn.update(dt); combo.update(c, dt)
end
function draw()
  fx.draw(); beams.draw(); beams.shot(20, 20, 5, 0, "#ff4f6a"); beams.shot(30, 20, 0, 0, "#ff4f6a", { tail = 0 }); fx.cracks(80, 45, 20, 20, 0.6); warn.draw(); pop.draw(); juice.draw()
  ui.panel(40, 30, 80, 30); ui.center(36, "TITLE", "#ffd75e", 2); ui.prompt(50, "PRESS"); ui.dim(0.3)
  ui.bar(10, 4, 60, 3, 0.5, nil, nil, { 0.66, 0.33 })
  ui.line(70, "SMALL WORDS"); ui.card("GAME OVER", { "SCORE 10", { "BEST 20", "#ffd452" } }, { prompt = "PRESS Z" })
  local _, _, w, h = ui.card("END", { "FAR MORE WORDS THAN ONE LINE OF THIS SMALL SCREEN HOLDS" })
  assert(w <= 152 and h == 31 + 2 * 12, "a line too long for the screen goes on in the next")
  if fired then gfx.text(1, 80, "FIRED") end
end
"##
        .to_vec(),
    );
    let mut rt = pxs_runtime::Runtime::load(std::rc::Rc::new(m)).expect("loads");
    let input = pxs_runtime::input::Input::default();
    for _ in 0..30 {
        rt.step(1.0 / 60.0, &input);
    }
    let mut f = pxs_runtime::Frame::new(160, 90);
    rt.render(&mut f);
    assert!(rt.error.is_none(), "{:?}", rt.error);
}

/// The recipes backdrop, tween, camera and hud load, do what they say and draw: a tween lands on its
/// value and chains, the camera keeps still while the hero is in its dead zone and then follows with juice shaking
/// round it, and the backdrop covers the whole screen with its sky.
#[test]
fn backdrop_tween_camera_and_hud_work() {
    let mut m = pxs_runtime::MemSource::default();
    m.0.insert("game.json".into(), br##"{"name":"r","width":384,"height":216,"background":"#ff00ff","palette":{"hudBg":"#101010"}}"##.to_vec());
    m.0.insert(
        "scripts/main.lua".into(),
        br##"
local backdrop = require("recipes.backdrop")
local tween = require("recipes.tween")
local cam = require("recipes.camera")
local hud = require("recipes.hud")
local juice = require("recipes.juice")
local box = { y = 0, s = 1, c = "#000000" }
local hero = { x = 192, y = 108 }
local done, steps = 0, 0
function init()
  backdrop.make()
  assert(tween.ease.outBack(1) == 1 and tween.ease.linear(0.25) == 0.25 and tween.ease.outBounce(1) == 1)
  assert(tween.ease.outBack(0.6) > 1, "outBack overshoots")
  assert(math.abs(tween.approach(0, 10, 8, 1 / 60) - 10 * (1 - math.exp(-8 / 60))) < 1e-9)
  tween.to(box, 0.1, { y = 40, c = "#ffffff" }, "linear", { done = function() done = done + 1 end })
    :next(0.1, { y = 0 }, "outBack", { done = function() done = done + 1 end })
  tween.to(box, 0.2, { s = 3 })
  tween.to(box, 0.1, { s = 2 }) -- takes s over from the one before
  cam.follow(hero, { zone = { 24, 16 }, ahead = 0, smooth = 0 })
  cam.snap()
  hud.banner("PHASE 2", { sub = "SHIELDS UP" })
end
function update(dt)
  steps = steps + 1
  -- (step n sees what n - 1 tween.updates did)
  if steps == 4 then
    assert(math.abs(box.y - 20) < 1e-4, "linear halfway: " .. box.y)
  end
  if steps == 7 then
    assert(box.y == 40 and box.c == "#ffffff" and done == 1, "first tween lands: " .. box.y)
    assert(box.s == 2, "the newer tween of s won: " .. box.s)
  end
  if steps == 13 then
    assert(math.abs(box.y) < 1e-9 and done == 2 and not tween.busy(box), "chained tween lands: " .. box.y)
  end
  -- the hero walks right: inside the dead zone the camera keeps still, then it keeps him at its edge
  hero.x = 192 + steps
  cam.update(dt)
  if steps == 20 then assert(cam.x == 192, "still in the dead zone: " .. cam.x) end
  if steps == 40 then assert(cam.x == hero.x - 24, "follows at the edge: " .. cam.x .. " " .. hero.x) end
  if steps == 41 then juice.shake(0.8) end
  juice.step(dt)
  if steps == 42 then
    local vx = juice.view()
    assert(vx == cam.x, "juice shakes round where the camera looks")
  end
  tween.update(dt)
end
function draw()
  backdrop.draw()
  hud.lives(4, 4, 3, 4)
  hud.lives(4, 24, 2, 3, { kind = "heart" })
  hud.meter(46, 7, 46, "HEAT", 0.4, "#ffd452")
  hud.boss("CRUISER", 0.5, { marks = { 0.66, 0.33 }, tag = "P2" })
  hud.boss("PRISM", 0.7, { parts = { 1, 0.5, 0 }, y = 30 })
  hud.score(1234, 5678)
  hud.text(4, 200, "READY", nil, { size = 2 })
  hud.draw()
end
"##
        .to_vec(),
    );
    let mut rt = pxs_runtime::Runtime::load(std::rc::Rc::new(m)).expect("loads");
    let input = pxs_runtime::input::Input::default();
    for _ in 0..50 {
        rt.step(1.0 / 60.0, &input);
        assert!(rt.error.is_none(), "{:?}", rt.error);
    }
    let mut f = pxs_runtime::Frame::new(384, 216);
    rt.render(&mut f);
    assert!(rt.error.is_none(), "{:?}", rt.error);
    // the sky covers the screen (no magenta background shows anywhere), dark at the top, lighter in the middle
    let magenta = (0..216).flat_map(|y| (0..384).map(move |x| (x, y))).filter(|&(x, y)| px(&f, x, y) == 0xff00ff).count();
    assert_eq!(magenta, 0, "the backdrop leaves the background showing");
    let lum = |c: u32| ((c >> 16) & 255) + ((c >> 8) & 255) + (c & 255);
    assert!(lum(px(&f, 380, 214)) < lum(px(&f, 380, 108)) + 60, "a sky, not a blaze");
}

// A result offered for sharing: one plain line of at most 200 characters, told to the host once; nil takes it back.
#[test]
fn a_result_is_offered_once_and_taken_back() {
    let mut rt = Runtime::load(Rc::new(game(
        r#"n = 0
        function update()
          n = n + 1
          if n == 2 then game.share("Two rows,\n  and a cat ü\0.") end
          if n == 3 then game.share(("ä"):rep(500)) end
          if n == 4 then game.share(nil) end
        end"#,
    )))
    .unwrap();
    let mut said = Vec::new();
    for _ in 0..5 {
        rt.step(1.0 / 60.0, &Input::default());
        said.push(rt.take_share());
    }
    assert_eq!(said[0], None);
    assert_eq!(said[1].as_deref(), Some("Two rows, and a cat ü."));
    assert_eq!(said[2].as_deref(), Some("ä".repeat(200).as_str()));
    assert_eq!(said[3].as_deref(), Some(""));
    assert_eq!(said[4], None);
}

// The sprite at a pixel is the one whose colour the picture has there: whatever their order, turned, squashed, larger,
// see-through in places or not shown at all, and with a camera between two pixels that shakes.
#[test]
fn the_sprite_at_a_pixel_is_the_one_seen_there() {
    const COLOURS: [(&str, [u8; 3]); 5] = [("a", [200, 0, 0]), ("b", [0, 200, 0]), ("c", [0, 0, 200]), ("d", [200, 200, 0]), ("e", [0, 200, 200])];
    let mut m = MemSource::default();
    let assets: Vec<String> = COLOURS.iter().map(|(n, _)| format!(r#"{{"name":"{n}","anims":[{{"name":"default","image":"{n}.png","meta":"a.json"}}]}}"#)).collect();
    m.0.insert("game.json".into(), format!(r##"{{"name":"T","width":64,"height":48,"background":"#000000","assets":[{}]}}"##, assets.join(",")).into_bytes());
    m.0.insert("a.json".into(), br#"{"cell":[8,8],"anchor":[4,7],"frames":1}"#.to_vec());
    for (n, c) in COLOURS {
        // (a wheel: a hole in it, and empty corners)
        let rgba = (0..64i32).flat_map(|i| [c[0], c[1], c[2], if (4..=14).contains(&((i % 8 - 4).pow(2) + (i / 8 - 4).pow(2))) { 255 } else { 0 }]).collect();
        m.0.insert(format!("{n}.png"), Image { w: 8, h: 8, rgba }.to_png());
    }
    m.0.insert(
        "scripts/main.lua".into(),
        br#"function init()
          camera.x = 30.4; camera.y = 20.7; camera.shake(3, 9)
          local s = sprite.new("a", 30, 34); s.scale = 3
          s = sprite.new("b", 33.6, 30.2); s.scale = 2; s.spin = 40; s.flip = true
          s = sprite.new("c", 24, 26); s.scale = 2; s.sx = 1.5; s.sy = 0.7; s.layer = 2
          s = sprite.new("d", 36, 34); s.scale = 2
          s = sprite.new("e", 30, 40); s.scale = 5; s.visible = false
        end"#
            .to_vec(),
    );
    let mut rt = Runtime::load(Rc::new(m)).unwrap();
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..4 {
        rt.step(1.0 / 60.0, &Input::default());
        assert_eq!(rt.error, None);
        let mut f = Frame::new(64, 48);
        rt.render(&mut f);
        let st = rt.state.borrow();
        for (x, y) in (0..48).flat_map(|y| (0..64).map(move |x| (x, y))) {
            let there = COLOURS.iter().find(|(_, c)| px(&f, x, y) == (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32).map(|(n, _)| *n);
            let named = st.sprite_at(x as i32, y as i32).map(|i| st.sprites[i].as_ref().unwrap().asset.as_str());
            assert_eq!(named, there, "at {x}, {y}");
            seen.extend(there);
        }
    }
    assert_eq!(seen.into_iter().collect::<String>(), "abcd");
}
