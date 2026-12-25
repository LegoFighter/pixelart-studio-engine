//! The gliding camera (`camera.glide`, src/glide.rs): what the screen shows between two pixels is made of pictures the
//! game would draw on whole pixels, the world moved, the HUD still.

use pxs_runtime::{Frame, Glide, Input, MemSource, Runtime};
use std::rc::Rc;

const W: u32 = 32;
const H: u32 = 18;

fn game(main: &str) -> Runtime {
    let mut m = MemSource::default();
    m.0.insert("game.json".into(), format!(r##"{{"name":"T","width":{W},"height":{H},"background":"#102030"}}"##).into_bytes());
    m.0.insert("scripts/main.lua".into(), main.as_bytes().to_vec());
    let mut rt = Runtime::load(Rc::new(m)).expect("the game loads");
    rt.frame(0.0, &mut Input::default());
    assert_eq!(rt.error, None);
    rt
}

/// The game with its camera at the place given, on whole pixels.
fn plain(draw: &str, x: i32, y: i32) -> Frame {
    let mut f = Frame::new(W, H);
    game(&format!("camera.x, camera.y = {}, {}\n{draw}", x + W as i32 / 2, y + H as i32 / 2)).render(&mut f);
    f
}

fn glide(draw: &str, x: f32, y: f32) -> Glide {
    let mut g = Glide::new(W, H);
    game(&format!("camera.glide = true; camera.x, camera.y = {}, {}\n{draw}", x + W as f32 / 2.0, y + H as f32 / 2.0)).render_glide(&mut g);
    g
}

fn large(g: &Glide, k: u32) -> Vec<u32> {
    let mut px = vec![];
    g.large(k, |p| px.push(p));
    assert_eq!(px.len(), (W * k * H * k) as usize);
    px
}

/// A world of colours that are all different, a light and a shade in it.
const WORLD: &str = r##"
local function world()
  gfx.world(true)
  for y = -2, 24 do for x = -2, 40 do gfx.rect(x, y, 1, 1, string.format("#%02x%02x%02x", 40 + x * 4, 40 + y * 6, (x * 7 + y * 13) % 256)) end end
  gfx.blend("add"); gfx.circle(12, 9, 5, "#402010"); gfx.blend("normal")
  gfx.world(false)
end
"##;

/// What lies under and over the world without moving with it: a sky, a shade over everything, a light, words.
const AROUND: &str = r##"
function draw()
  gfx.layer(-9); for y = 0, 17 do gfx.rect(0, y, 32, 1, string.format("#0000%02x", 90 + y * 5)) end
  gfx.layer(0); world()
  gfx.layer(); gfx.blend("multiply"); gfx.rect(0, 0, 32, 18, "#c0a0ff"); gfx.blend("add"); gfx.glow(20, 8, 9, "#ffcc66", 0.7)
  gfx.blend("normal"); gfx.rect(2, 2, 12, 7, "#00000080"); gfx.text(3, 3, "12", "#ffffff")
end
"##;

/// What reaches over every edge of the screen, drawn in all the ways there are: none of it may show in another of the
/// four pictures, which lie beside each other.
const OVER: &str = r##"
local dot = gfx.canvas(9, 7)
gfx.target(dot) gfx.rect(0, 0, 9, 7, "#30c060") gfx.rect(3, 2, 3, 3, "#ffffff80") gfx.target()
function draw()
  world()
  gfx.clear("#40000030")
  for _, at in ipairs({ { -4, -3 }, { 27, -3 }, { -4, 14 }, { 27, 14 }, { 13, -5 }, { 30, 8 } }) do
    local x, y = at[1], at[2]
    gfx.blend("normal") gfx.draw(dot, x, y) gfx.draw(dot, x + 2, y + 1, { flip = true, alpha = 0.4 }) gfx.draw(dot, x, y, { scale = 2, alpha = 0.3 })
    gfx.draw(dot, x + 3, y + 3, { angle = 30, outline = "#ffff00" })
    gfx.blend("add") gfx.draw(dot, x + 1, y + 2, { alpha = 0.6 }) gfx.glow(x + 4, y + 3, 7, "#4060ff", 0.5)
    gfx.blend("multiply") gfx.draw(dot, x + 2, y, { sx = 1.5 }) gfx.blend("normal")
    gfx.rect(x, y + 5, 12, 2, "#ff000090") gfx.circle(x + 4, y + 4, 4, "#00ffff") gfx.line(x - 6, y, x + 14, y + 9, "#ffffff")
    gfx.poly({ x, y, x + 11, y + 2, x + 3, y + 9 }, "#8020a0") gfx.text(x - 2, y + 1, "over", "#ffee00")
  end
  gfx.blend("multiply") gfx.clear("#e0ffd0") gfx.blend("normal")
end
"##;

#[test]
fn between_two_pixels_the_world_moves_and_the_hud_stands() {
    for (scene, one) in [("function draw() world() end", true), (AROUND, false), (OVER, false)] {
        let script = format!("{WORLD}{scene}");
        for (px, py, k) in [(0.25, 0.5, 4), (0.75, 0.0, 4), (0.0, 0.34, 3), (0.5, 0.5, 2), (0.99, 0.01, 5)] {
            let (x, y) = (3, 2);
            let g = glide(&script, x as f32 + px, y as f32 + py);
            assert_eq!(g.step, if one { (1, 1) } else { (W, H) });
            let now = large(&g, k);
            let four = [plain(&script, x, y), plain(&script, x + 1, y), plain(&script, x, y + 1), plain(&script, x + 1, y + 1)];
            // (so many of the k columns of a pixel show the next one)
            let (sx, sy) = ((px * k as f32).round() as u32, (py * k as f32).round() as u32);
            for sy_ in 0..H * k {
                for sx_ in 0..W * k {
                    let (a, b) = (sx_ % k + sx >= k, sy_ % k + sy >= k);
                    let want = four[a as usize + 2 * b as usize].px[(sy_ / k * W + sx_ / k) as usize];
                    assert_eq!(now[(sy_ * W * k + sx_) as usize], want, "at {sx_}, {sy_} of {k} to a pixel, the camera {px}, {py} further");
                }
            }
            // and whoever wants whole pixels gets the first of them
            let mut still = Frame::new(1, 1);
            g.still(&mut still);
            assert_eq!((still.w, still.h, &still.px), (W, H, &four[0].px));
        }
    }
}

#[test]
fn whole_pixels_a_pause_and_a_game_that_does_not_ask_give_the_picture_as_ever() {
    let script = format!("{WORLD}{AROUND}");
    let same = |rt: &Runtime| {
        let (mut g, mut f) = (Glide::new(W, H), Frame::new(W, H));
        rt.render_glide(&mut g);
        rt.render(&mut f);
        assert_eq!((g.step, g.part, g.frame.w, g.frame.h), ((0, 0), (0.0, 0.0), W, H));
        assert_eq!(g.frame.px, f.px);
        assert_eq!(large(&g, 2)[..4], [f.px[0], f.px[0], f.px[1], f.px[1]]);
    };
    same(&game(&format!("camera.glide = true; camera.x, camera.y = 20, 11\n{script}")));
    let without = game(&format!("camera.x, camera.y = 20.3, 11.6\n{script}"));
    assert!(!without.glides());
    same(&without);
    let mut rt = game(&format!("camera.glide = true; camera.x, camera.y = 20.3, 11.6\n{script}"));
    assert!(rt.glides());
    rt.set_paused(true);
    same(&rt);
    // `render` itself never moves by parts: every picture kept or compared is one of whole pixels
    let (mut a, mut b) = (Frame::new(W, H), Frame::new(W, H));
    game(&format!("camera.glide = true; camera.x, camera.y = 20.3, 11.6\n{script}")).render(&mut a);
    without.render(&mut b);
    assert_eq!(a.px, b.px);
}

#[test]
fn the_setting_reads_back_and_the_camera_keeps_its_numbers() {
    let rt = game(
        r#"
        print(tostring(camera.glide)); camera.glide = true; print(tostring(camera.glide))
        camera.x = 7; camera.y = 2.5; print(tostring(camera.x == 7 and camera.y == 2.5)); camera.glide = nil; print(tostring(camera.glide))
        camera.mine = "kept"; print(camera.mine)
        "#,
    );
    assert_eq!(rt.take_log(), ["false", "true", "true", "false", "kept"]);
}
