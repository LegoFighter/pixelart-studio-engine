//! `camera.zoom`: the world larger or smaller, everything in screen pixels as it is.

use pxs_runtime::{Frame, Input, MemSource, Runtime};
use std::rc::Rc;

fn game(main: &str) -> Runtime {
    let mut m = MemSource::default();
    m.0.insert("game.json".into(), br##"{"name":"Z","width":64,"height":32,"background":"#101010"}"##.to_vec());
    m.0.insert("scripts/main.lua".into(), main.as_bytes().to_vec());
    let mut rt = Runtime::load(Rc::new(m)).expect("the game loads");
    rt.step(1.0 / 60.0, &Input::default());
    assert_eq!(rt.error, None);
    rt
}

fn picture(rt: &Runtime) -> Frame {
    let mut f = Frame::new(64, 32);
    rt.render(&mut f);
    f
}

const WORLD: &str = r##"
function world()
  gfx.world(true)
  for y = 0, 31 do for x = 0, 63 do gfx.pixel(x, y, string.format("#%02x%02x40", x * 4, y * 8)) end end
  gfx.glow(32, 16, 9, "#ffcc88", 0.5)
  gfx.world(false)
end
"##;

/// Twice as large, every pixel of the world is two by two of the screen's, and the middle stays where it was.
#[test]
fn twice_as_large_is_two_by_two() {
    let plain = picture(&game(&format!("{WORLD} function draw() world() end")));
    let large = picture(&game(&format!("{WORLD} function init() camera.zoom = 2 end function draw() world() end")));
    for y in 0..32 {
        for x in 0..64 {
            assert_eq!(large.px[y * 64 + x], plain.px[(8 + y / 2) * 64 + 16 + x / 2], "{x}, {y}");
        }
    }
    // half as large: every second pixel, and the ground round the world
    let small = picture(&game(&format!("{WORLD} function init() camera.zoom = 0.5 end function draw() world() end")));
    assert_eq!(small.px[0], 0x101010);
    for (x, y) in [(16, 8), (31, 15), (47, 23)] {
        assert_eq!(small.px[y * 64 + x], plain.px[((y - 8) * 2 + 1) * 64 + (x - 16) * 2 + 1], "{x}, {y}");
    }
}

/// What lies in screen pixels under and over the world is not touched, light of the world falls on it, and 1 is the
/// picture there always was.
#[test]
fn only_the_world_is_zoomed() {
    let main = |zoom: &str| format!(r##"
        function init() {zoom} end
        function draw()
          gfx.layer(-10)
          for x = 0, 63 do gfx.pixel(x, 3, x % 2 == 0 and "#ff0000" or "#00ff00") end
          gfx.layer(-5) gfx.world(true)
          gfx.rect(30, 14, 4, 4, "#0000ff")
          gfx.rect(20, 0, 2, 32, "#ffffff80")
          gfx.world(false) gfx.layer()
          gfx.rect(0, 28, 64, 4, "#abcdef")
        end"##);
    let one = picture(&game(&main("")));
    assert!(one.px == picture(&game(&main("camera.zoom = 1"))).px);
    let two = picture(&game(&main("camera.zoom = 2")));
    let at = |f: &Frame, x: usize, y: usize| f.px[y * 64 + x];
    // the striped line under it is as sharp as before where the world does not cover it
    assert!((0..64).filter(|x| !(8..12).contains(x)).all(|x| at(&two, x, 3) == if x % 2 == 0 { 0xff0000 } else { 0x00ff00 }));
    assert_eq!((at(&two, 28, 12), at(&two, 35, 19), at(&two, 27, 12), at(&two, 36, 20)), (0x0000ff, 0x0000ff, 0x101010, 0x101010));
    assert_eq!(at(&two, 9, 10), at(&one, 20, 10), "half-transparent white on the ground");
    assert!((28..32).all(|y| (0..64).all(|x| at(&two, x, y) == 0xabcdef)), "the HUD is not zoomed");
}

/// Between two whole zooms, moved, shaken, on a frame larger than the screen: no picture that breaks, and the mouse finds
/// the place in the world it points at.
#[test]
fn any_zoom_draws_and_the_mouse_finds_the_world() {
    for (zoom, x) in [(0.25, 0.0), (0.3, 7.7), (0.99, -300.2), (1.01, 32.0), (1.5, 31.9), (3.7, 12.34), (16.0, 1.0)] {
        let rt = game(&format!(r#"{WORLD}
            function init()
              camera.zoom, camera.x, camera.y = {zoom}, {x}, 16.25
              camera.shake(3, 1)
              gfx.layer(1)
            end
            function draw()
              world()
              local x, y = camera.to_world(10, 20)
              local a, b = camera.to_screen(x, y)
              assert(math.abs(a - 10) < 0.01 and math.abs(b - 20) < 0.01, a .. " " .. b)
              camera.shake(0, 0)
            end"#));
        picture(&rt);
        let mut large = Frame::new(100, 60);
        rt.render_at(&mut large, 18, 14);
    }
    let rt = game("function draw() local x, y = camera.to_world(32, 16) print(x .. \" \" .. y) camera.zoom = 4 print(camera.to_world(0, 0)) end");
    assert_eq!(rt.state.borrow().log, ["32.0 16.0", "24\t12"]);
}

#[test]
fn a_zoom_that_is_none_says_so() {
    let mut rt = game("function update() if t then camera.zoom = 'large' end t = true print(camera.zoom) end");
    rt.step(1.0 / 60.0, &Input::default());
    assert_eq!(rt.error, None);
    let log = rt.state.borrow().log.clone();
    assert!(log.iter().any(|l| l.contains("camera.zoom is a number above 0")) && log.last().is_some_and(|l| l == "1"), "{log:?}");
    let rt = game("function init() camera.zoom = 100 print(camera.zoom) camera.zoom = nil print(camera.zoom) end");
    assert_eq!(rt.state.borrow().log, ["16", "1"]);
}

/// A place somebody shows on the picture is the place in the world, and the sprite, that is seen there.
#[test]
fn what_is_shown_under_a_pixel_is_named_through_the_zoom() {
    for (zoom, inside, beside) in [(1, (33, 17), (37, 17)), (2, (35, 19), (40, 19)), (4, (39, 23), (48, 23))] {
        let rt = game(&format!(r##"
            function init()
              sprite.art("dot", {{ "dddd", "dddd", "dddd", "dddd" }}, {{ d = "#d05040" }})
              s = sprite.new("dot", 34, 18)
              camera.zoom = {zoom}
            end"##));
        let f = picture(&rt);
        let st = rt.state.borrow();
        for ((x, y), there) in [(inside, true), (beside, false)] {
            assert_eq!(f.px[y as usize * 64 + x as usize] == 0xd05040, there, "zoom {zoom}: {x}, {y}");
            assert_eq!(st.sprite_at(x, y).is_some(), there, "zoom {zoom}: {x}, {y}");
        }
        let (x, y) = st.pixel_at(inside.0, inside.1);
        assert!((32..36).contains(&x) && (16..20).contains(&y), "zoom {zoom}: {x}, {y}");
    }
}
