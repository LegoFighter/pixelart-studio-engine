//! Several processors draw one picture (src/hands.rs): it is the picture one of them draws, pixel for pixel.

use pxs_runtime::{Frame, Glide, Input, MemSource, Runtime};
use std::rc::Rc;

const W: u32 = 320;
const H: u32 = 180;

/// Everything that can lie across the edge of a band, on the screen and in a canvas as large as the screen.
const GAME: &str = r##"
local page
local function shapes(n)
  for i = 0, 40 do
    local a = i * 37 % 320
    gfx.line(a, -900 - i * 31, 320 - a * 3, 1100 + i * 57, "#80c0ff")
    gfx.line(-700, i * 9 - 40, 1300, 200 - i * 7, "#ff804080", 1 + i % 4)
  end
  for i, blend in ipairs { "normal", "add", "multiply" } do
    gfx.blend(blend)
    gfx.rect(20 * i + n, 10, 150, 160, "#4060a0") gfx.rect(30 * i, 25, 90, 130, "#a0604070")
    gfx.circle(90 * i, 80, 47, "#30508090") gfx.glow(70 * i, 100, 66, "#ffcc66", 0.6)
    gfx.poly({ 10 * i, 5, 300, 60 + i, 160, 178, 4, 120 }, "#20406060")
    gfx.dither(100, 20 * i, 90, 70, "#ffffff", "#203040", 0.4) gfx.gradient(200, 10 * i, 60, 150, { "#ff0000", "#0000ff80" })
  end
  gfx.blend("normal")
  for y = 0, 160, 13 do gfx.text(5 + y, y, "Hello", "#ffffff", { size = 1 + y % 3 }) end
end
function draw()
  page = page or gfx.canvas(320, 180)
  gfx.target(page) gfx.clear("#00000000") shapes(3) gfx.target()
  gfx.clear("#182028") gfx.world(true) shapes(0) gfx.world(false)
  for i, blend in ipairs { "normal", "add", "multiply" } do
    gfx.blend(blend)
    gfx.draw(page, 5 * i, -4 * i) gfx.draw(page, -9, 7 * i, { alpha = 0.35, flip = true })
    gfx.draw(page, 11, 3, { tint = "#80ff40", alpha = 0.8 }) gfx.draw(page, 150, 90, { scale = 0.6, spin = 20 * i, flipy = true })
  end
  gfx.target(page) gfx.blend("multiply") gfx.draw(page, 1, 1) gfx.target() gfx.blend("normal")
  gfx.target(page) gfx.blend("erase") gfx.circle(60, 60, 41, "#ffffff90") gfx.draw(page, 9, 4, { alpha = 0.3 }) gfx.target() gfx.blend("normal")
  gfx.draw(page, 160, 90)
end
"##;

fn pictures(hands: usize) -> Vec<Vec<u32>> {
    let mut m = MemSource::default();
    m.0.insert("game.json".into(), format!(r##"{{"name":"T","width":{W},"height":{H},"background":"#102030"}}"##).into_bytes());
    m.0.insert("scripts/main.lua".into(), format!("camera.glide = true; camera.x, camera.y = 171.4, 93.7\n{GAME}").into_bytes());
    let mut rt = Runtime::load(Rc::new(m)).expect("the game loads");
    rt.set_hands(hands);
    let (mut out, mut frame, mut glide) = (vec![], Frame::new(W, H), Glide::new(W, H));
    for _ in 0..3 {
        rt.frame(1.0 / 60.0, &mut Input::default());
        assert_eq!(rt.error, None);
        rt.render(&mut frame);
        rt.render_glide(&mut glide);
        assert!(glide.step.0 > 1, "four pictures of a camera between the pixels");
        out.extend([frame.px.clone(), glide.frame.px.clone()]);
    }
    out
}

#[test]
fn many_hands_draw_what_one_draws() {
    let one = pictures(1);
    assert!(one[0].iter().collect::<std::collections::HashSet<_>>().len() > 1000, "a picture with much in it");
    for hands in [2, 4, 7] {
        for (n, (a, b)) in one.iter().zip(pictures(hands)).enumerate() {
            let other = a.iter().zip(&b).filter(|(a, b)| a != b).count();
            assert!(a.len() == b.len() && other == 0, "picture {n} with {hands} hands: {other} pixels are others");
        }
    }
}

/// The sheet of an asset with a model is drawn when it is first shown, and again in another light: the threads must not
/// all begin it at once.
#[test]
fn a_model_is_drawn_once_before_the_others_come() {
    let mut m = MemSource::default();
    m.0.insert("game.json".into(), format!(r##"{{"name":"T","width":{W},"height":{H},"assets":[{{"name":"drone","model":"models/drone.pxm"}}]}}"##).into_bytes());
    m.0.insert("models/drone.pxm".into(), include_bytes!("data/lamp-drone.pxm").to_vec());
    m.0.insert(
        "scripts/main.lua".into(),
        br##"n = 0 function init() for i = 1, 30 do sprite.new("drone", 10 * i, 6 * i) end end
             function update() n = n + 1 game.light = ({ "day", "dusk", "night" })[n % 3 + 1] end"##
            .to_vec(),
    );
    let run = |hands: usize| {
        let mut rt = Runtime::load(Rc::new(m.clone())).expect("the game loads");
        rt.set_hands(hands);
        let (mut frame, mut out) = (Frame::new(W, H), vec![]);
        for _ in 0..4 {
            rt.frame(1.0 / 60.0, &mut Input::default());
            rt.render(&mut frame);
            out.push(frame.px.clone());
        }
        assert_eq!(rt.error, None);
        out
    };
    let one = run(1);
    for _ in 0..40 {
        assert!(run(6) == one);
    }
}
