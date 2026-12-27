//! The game's drawing from Lua: the palette, layers, world and screen, light, images, sprite.art, the new sprite
//! fields, text and pixel-core's helpers.

use pxs_runtime::sheet::Image;
use pxs_runtime::{Frame, Input, MemSource, Runtime};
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

/// A 64 × 32 game with a palette, the box asset and a box called "start" at (10, 10); the camera puts world (0, 0)
/// at screen (0, 0) unless the script moves it.
fn game(main: &str) -> Runtime {
    game_of(64, 32, main)
}

fn game_of(w: u32, h: u32, main: &str) -> Runtime {
    let mut m = MemSource::default();
    let def = format!(
        r##"{{"name":"Draw","width":{w},"height":{h},"scale":2,"background":"sky0",
        "palette":{{"sky0":"#070717","hot":"#ff4f6a","warn":"hot","veil":"#ffffff80"}},
        "assets":[{{"name":"box","anims":[{{"name":"default","image":"atlas/box.png","meta":"atlas/box.json"}}]}}],
        "scene":[{{"asset":"box","x":10,"y":10,"name":"start"}}]}}"##
    );
    m.0.insert("game.json".into(), def.into_bytes());
    m.0.insert("atlas/box.png".into(), sheet());
    m.0.insert("atlas/box.json".into(), br#"{"cell":[4,4],"anchor":[0,0],"frames":3,"fps":10}"#.to_vec());
    let main = format!("camera.x = {}; camera.y = {}\n{main}", w / 2, h / 2);
    m.0.insert("scripts/main.lua".into(), main.into_bytes());
    Runtime::load(Rc::new(m)).expect("loads")
}

/// One frame of `dt` seconds, drawn.
fn frame(rt: &mut Runtime, dt: f32) -> Frame {
    rt.step(dt, &Input::default());
    assert_eq!(rt.error, None);
    let mut f = Frame::new(64, 32);
    rt.render(&mut f);
    f
}

fn px(f: &Frame, x: u32, y: u32) -> u32 {
    f.px[(y * f.w + x) as usize]
}

#[test]
fn palette_names_colour_every_draw() {
    let mut rt = game(
        r##"
        assert(palette.hot == "#ff4f6a" and palette.warn == "#ff4f6a", "a value may name another entry")
        assert(palette.nope == nil)
        assert(not pcall(function() palette.hot = "#000000" end), "read only")
        local n = 0
        for _ in pairs(palette) do n = n + 1 end
        assert(n == 4, n)
        function draw()
          gfx.rect(0, 0, 2, 2, "hot")
          gfx.rect(2, 0, 2, 2, "warn")
          gfx.rect(4, 0, 2, 2, "nope")
          gfx.rect(6, 0, 2, 2, "#ffffff80")
          gfx.rect(8, 0, 2, 2, "veil")
          gfx.rect(10, 0, 2, 2, "#fa0")
        end
        "##,
    );
    let f = frame(&mut rt, 0.0);
    assert_eq!(px(&f, 30, 30), 0x070717, "the background may be a palette name");
    assert_eq!(px(&f, 0, 0), 0xff4f6a);
    assert_eq!(px(&f, 2, 0), 0xff4f6a);
    assert_eq!(px(&f, 4, 0), 0xff00ff, "an unknown name shows as magenta");
    // white at 128 of 255 over #070717, rounded as pixel-core's px
    assert_eq!(px(&f, 6, 0), 0x83838b);
    assert_eq!(px(&f, 8, 0), 0x83838b, "a palette colour keeps its alpha");
    assert_eq!(px(&f, 10, 0), 0xffaa00);
}

#[test]
fn a_name_is_found_in_any_case_by_the_drawing_and_the_palette_table() {
    let mut rt = game(
        r##"
        assert(palette.HOT == "#ff4f6a" and palette.Warn == "#ff4f6a", "palette.HOT is palette.hot")
        function draw()
          gfx.rect(0, 0, 2, 2, "HOT")
          gfx.rect(2, 0, 2, 2, "Warn")
        end
        "##,
    );
    let f = frame(&mut rt, 0.0);
    assert_eq!(px(&f, 0, 0), 0xff4f6a);
    assert_eq!(px(&f, 2, 0), 0xff4f6a);
}

/// The screen is what draw() draws: the draws are cleared and the pen put back
/// right before each draw(), so screen draws made in init() or update() never show; drawing into an image works
/// anywhere, init() included.
#[test]
fn the_screen_is_what_draw_draws() {
    let mut rt = game(
        r##"
        function init()
          img = gfx.canvas(2, 2)
          gfx.target(img); gfx.rect(0, 0, 2, 2, "#00ff00")
          gfx.layer(-5); gfx.blend("add"); gfx.world(true)   -- left set on purpose: draw() starts at the defaults
          gfx.rect(20, 0, 2, 2, "#0000ff")                   -- into the image still (the target is the pen's)
        end
        function update()
          gfx.target(); gfx.rect(0, 0, 4, 4, "#ffffff")      -- on the screen in update(): not shown
          gfx.layer(-5)
        end
        function draw()
          assert(gfx.layer() == nil and gfx.world() == false and gfx.blend() == "normal" and gfx.target() == nil)
          gfx.draw(img, 8, 0)
        end
        "##,
    );
    let mut f = Frame::new(64, 32);
    for _ in 0..3 {
        let mut input = Input::default();
        rt.frame(1.0 / 60.0, &mut input);
        assert_eq!(rt.error, None);
        rt.render(&mut f);
        assert_eq!(px(&f, 0, 0), 0x070717, "update()'s screen draw is not shown");
        assert_eq!(px(&f, 8, 0), 0x00ff00, "the image drawn in init() is");
        assert_eq!(px(&f, 9, 1), 0x00ff00);
    }
}

#[test]
fn layers_put_a_backdrop_under_a_sprite_and_a_glow_over_it() {
    let mut rt = game(
        r##"
        function init() top = sprite.new("box", 20, 4); top.layer = 2 end
        function draw()
          gfx.layer(-1); gfx.rect(0, 0, 64, 32, "#204060")   -- under every sprite
          gfx.layer(1); gfx.rect(20, 4, 2, 2, "#00ff00")     -- over the box (layer 0), under `top` (layer 2)
          gfx.layer(0); gfx.rect(13, 13, 1, 1, "#0000ff")    -- the box's layer: after its sprites
          assert(gfx.layer() == 0, "gfx.layer tells the layer it was")
          gfx.glow(10, 10, 2, "#ffffff", 1)                  -- no layer: over everything
        end
        "##,
    );
    let f = frame(&mut rt, 0.0);
    assert_eq!(px(&f, 0, 0), 0x204060, "the backdrop");
    assert_eq!(px(&f, 11, 12), 100 << 16, "the box over the backdrop");
    assert_eq!(px(&f, 13, 13), 0x0000ff, "a draw of the box's layer comes after the box");
    assert_eq!(px(&f, 20, 4), 100 << 16, "a sprite of a higher layer over the draw");
    assert_eq!(px(&f, 10, 10), 0xffffff, "the glow's middle is added over the box");
    assert_eq!(px(&f, 12, 10), 100 << 16, "the glow's light stops at its radius");
    assert_eq!(rt.ui_at(0, 0), None, "a backdrop is the world, not the game's own screen");
}

#[test]
fn world_draws_move_with_the_camera_and_screen_draws_stay() {
    let mut rt = game(
        r##"
        local n = 0
        function update(dt) n = n + 1; if n == 2 then camera.x = 22 end end
        function draw()
          assert(gfx.world(true) == false, "every frame begins in screen pixels")
          gfx.rect(5, 5, 1, 1, "#ff0000")
          gfx.world(false)
          gfx.rect(5, 8, 1, 1, "#00ff00")
          gfx.world(true) -- (left on: the next frame begins at the default anyway)
        end
        "##,
    );
    let f = frame(&mut rt, 0.0);
    assert_eq!(px(&f, 5, 5), 0xff0000);
    assert_eq!(px(&f, 5, 8), 0x00ff00);
    // the camera 10 px left: the world moves right, the screen stays
    let f = frame(&mut rt, 0.0);
    assert_eq!(px(&f, 15, 5), 0xff0000);
    assert_eq!(px(&f, 5, 5), 0x070717);
    assert_eq!(px(&f, 5, 8), 0x00ff00);
    assert_eq!(rt.ui_at(15, 5), None, "a world draw is not the game's own screen");
    assert_eq!(rt.ui_at(5, 8).as_deref(), Some("a panel at 5,8 (1x1)"));
}

#[test]
fn light_adds() {
    let mut rt = game(
        r##"
        function draw()
          gfx.rect(0, 0, 4, 4, "#402010")
          assert(gfx.blend("add") == "normal")
          gfx.rect(0, 0, 2, 2, "#ff2010")
          gfx.rect(2, 0, 2, 2, "#ff201080")
          gfx.blend("normal")
          gfx.rect(2, 2, 2, 2, "#ff201080")
          assert(not pcall(gfx.blend, "screen"), "an unknown blend is an error")
        end
        "##,
    );
    let f = frame(&mut rt, 0.0);
    assert_eq!(px(&f, 0, 0), 0xff4020, "min(255, dst + src)");
    assert_eq!(px(&f, 2, 0), 0xc03018, "dst + src · alpha");
    assert_eq!(px(&f, 3, 3), 0xa02010, "normal: alpha");
}

// What the old games draw by hand reaches the pen from Lua: a centre between pixels for circle, ring and glow, a
// fraction of a colour for one pixel (pixel-core's blendPx and addPx), and a blend that multiplies.
#[test]
fn fractions_and_multiply_from_lua() {
    let mut rt = game(
        r##"
        function draw()
          gfx.clear("#000000")
          gfx.circle(5.5, 5.3, 3, "#ffffff")
          gfx.circle(20, 5, 3, "#ffffff")
          gfx.ring(40.5, 7.5, 5.5, "#ffffff")
          gfx.rect(0, 20, 64, 12, "#101010")
          gfx.glow(8.3, 27.6, 6, "#ff8040", 0.45)
          -- one pixel, a fraction of its colour
          gfx.rect(56, 0, 8, 1, "#0ac81e")
          gfx.pixel(56, 0, "#fa1464", 0.37)
          gfx.pixel(57, 0, "#fa1464", 0.28); gfx.pixel(57, 0, "#fa1464", 0.28)
          gfx.pixel(58, 0, "#fa146480", 0.5)
          gfx.pixel(59, 0, "#fa1464", 0)
          gfx.pixel(60, 0, "#fa1464")
          gfx.pixel(63, 0, "#fa1464", -1); gfx.pixel(63, 0, "#fa1464", 0 / 0) -- nothing of it
          -- a picture of light for later: one grey pixel, one left empty
          lamp = lamp or gfx.canvas(2, 1)
          gfx.target(lamp); gfx.pixel(0, 0, "#808080"); gfx.target()
          assert(gfx.blend("add") == "normal")
          gfx.pixel(61, 0, "#646464", 1.5)
          gfx.pixel(62, 0, "#640000", math.huge)
          -- multiply: a shade over what is there
          gfx.rect(56, 2, 8, 2, "#c86432")
          assert(gfx.blend("multiply") == "add")
          gfx.rect(57, 2, 2, 1, "#80808080")
          gfx.pixel(60, 2, "#000000", 0.1)
          gfx.pixel(61, 2, "#ffffff")
          gfx.pixel(62, 2, "#ff8000")
          gfx.draw(lamp, 56, 3)
          assert(gfx.blend() == "multiply" and gfx.blend() == "normal")
        end
        "##,
    );
    let f = frame(&mut rt, 0.0);
    let rows = |x0: u32, y0: u32, w: u32, h: u32| -> Vec<String> { (y0..y0 + h).map(|y| (x0..x0 + w).map(|x| if px(&f, x, y) == 0xffffff { '#' } else { '.' }).collect()).collect() };
    // (pixel-core's circle(5.5, 5.3, 3), and the whole-number one as it always was)
    assert_eq!(rows(0, 3, 11, 7), ["....####...", "...######..", "...######..", "...######..", "...######..", "....####...", "..........."]);
    assert_eq!(rows(15, 2, 11, 7), ["....###....", "...#####...", "..#######..", "..#######..", "..#######..", "...#####...", "....###...."]);
    // (pixel-core's ring(8.5, 7.5, 5.5), 32 to the right)
    assert_eq!(rows(35, 2, 13, 3), ["....####.....", "..##....##...", ".#........#.."]);
    // (pixel-core's glow(8.3, 7.6, 6) on #101010, 20 down: its brightest pixel is left of and below the centre's)
    assert_eq!([px(&f, 8, 27), px(&f, 8, 28), px(&f, 9, 28), px(&f, 7, 23)], [0x6b3d27, 0x704028, 0x663b26, 0x151211]);
    assert_eq!([px(&f, 56, 0), px(&f, 57, 0), px(&f, 58, 0), px(&f, 59, 0), px(&f, 60, 0)], [0x638538, 0x7d7240, 0x469b30, 0x0ac81e, 0xfa1464]);
    assert_eq!(px(&f, 61, 0), 0xa0ffb4, "add: dst + src · 1.5, at most 255");
    assert_eq!([px(&f, 62, 0), px(&f, 63, 0)], [0xffc81e, 0x0ac81e], "any amount of a colour is at most white in its channels; less than nothing is nothing");
    assert_eq!([px(&f, 56, 2), px(&f, 57, 2), px(&f, 58, 2), px(&f, 58, 3)], [0xc86432, 0x964b26, 0x964b26, 0xc86432]);
    assert_eq!([px(&f, 56, 3), px(&f, 57, 3)], [0x643219, 0xc86432], "a picture drawn with multiply is a light map; where it is empty nothing changes");
    assert_eq!([px(&f, 60, 2), px(&f, 61, 2), px(&f, 62, 2)], [0xb45a2d, 0xc86432, 0xc83200]);
}

// "erase" takes out of a canvas what a draw covers, by its alpha, whichever way the draw lays its pixels; the screen has
// nothing behind it and stays as it is.
#[test]
fn erase_takes_out_of_a_canvas() {
    let mut rt = game(
        r##"
        function draw()
          gfx.clear("#0000ff")
          page, hole = page or gfx.canvas(64, 16), hole or gfx.canvas(24, 4)
          gfx.target(hole) gfx.clear("#00000000") gfx.rect(0, 0, 20, 4, "#123456") gfx.rect(20, 0, 2, 4, "#ffffff80")
          gfx.target(page) gfx.clear("#ff0000")
          assert(gfx.blend("erase") == "normal")
          gfx.draw(hole, 0, 0)                          -- a picture: 20 solid, 2 half, 2 empty
          gfx.draw(hole, 30, 0, { alpha = 0.5 })        -- half of it
          gfx.rect(0, 8, 8, 2, "#ffffff")               -- small and large blocks, one pixel, a line
          gfx.rect(10, 8, 40, 8, "#00000080")
          gfx.pixel(60, 8, "#ffffff") gfx.line(56, 12, 58, 12, "#ffffff")
          gfx.rect(0, 8, 8, 2, "#ffffff")               -- nothing is left to take: it stays empty
          gfx.target()
          gfx.blend("normal")
          gfx.draw(page, 0, 0)
          gfx.blend("erase") gfx.rect(0, 16, 64, 16, "#ffffff") gfx.draw(page, 0, 16) gfx.pixel(1, 17, "#ffffff")
          gfx.blend("normal")
        end
        "##,
    );
    for _ in 0..2 {
        let f = frame(&mut rt, 0.0);
        let row = |y: u32, xs: &[u32]| -> Vec<u32> { xs.iter().map(|&x| px(&f, x, y)).collect() };
        assert_eq!(row(1, &[0, 7, 19, 20, 21, 22, 25]), [0x0000ff, 0x0000ff, 0x0000ff, 0x7f0080, 0x7f0080, 0xff0000, 0xff0000]);
        assert_eq!(row(1, &[29, 30, 49, 50, 52]), [0xff0000, 0x800080 - 0x80 + 0x7f, 0x800080 - 0x80 + 0x7f, 0xbf0040, 0xff0000]);
        assert_eq!(row(8, &[0, 7, 8, 10, 49, 50, 60, 61]), [0x0000ff, 0x0000ff, 0xff0000, 0x7f0080, 0x7f0080, 0xff0000, 0x0000ff, 0xff0000]);
        assert_eq!(row(12, &[55, 56, 58, 59]), [0xff0000, 0x0000ff, 0x0000ff, 0xff0000]);
        assert_eq!(row(17, &[0, 1, 30, 63]), [0x0000ff; 4], "the screen stays as it is");
    }
}

/// The alpha of a drawn image is the number the game gives, not that number in single precision: 0.21 of 255 over 105
/// is 136.5, and pixel-core rounds what a Lua number makes of it (137). Kept as an f32 it was a level darker.
#[test]
fn a_drawn_images_alpha_is_kept_in_full() {
    let mut rt = game(
        r##"local dot = gfx.art({ "a" }, { a = "#45f0ff" })
        function draw()
          gfx.rect(0, 0, 2, 1, "#ffe169")
          gfx.draw(dot, 0, 0, { alpha = 0.06 * 3.5 })
          gfx.draw(dot, 1, 0, { alpha = 0.06 * 3.5, tint = "#45f0ff", flip = true })
        end"##,
    );
    let f = frame(&mut rt, 0.0);
    assert_eq!((px(&f, 0, 0), px(&f, 1, 0)), (0xd8e489, 0xd8e489));
}

#[test]
fn art_is_one_image_for_the_same_content() {
    let mut rt = game(
        r##"
        local rows = { "ab.", ".a." }
        function draw()
          local a = gfx.art(rows, { a = "#ff0000", b = "hot" })
          assert(a == gfx.art({ "ab.", ".a." }, { a = "#ff0000", b = "hot" }), "the same art is one image")
          assert(a ~= gfx.art(rows, { a = "#00ff00", b = "hot" }), "other colours are other art")
          assert(a.w == 3 and a.h == 2)
          if first then assert(first == a, "and stays one from frame to frame") end
          first = a
          gfx.draw(a, 1, 1)
          gfx.draw(a, 10, 1, { scale = 2, flip = true })
          gfx.draw(a, 30, 10, { anchor = "center", flipy = true })
          assert(not pcall(gfx.target, a), "art is shared, so it is not drawn into")
        end
        "##,
    );
    let f = frame(&mut rt, 0.0);
    let used = rt.state.borrow().images.used();
    assert_eq!(used, 12, "two pieces of art of 3 × 2");
    assert_eq!([px(&f, 1, 1), px(&f, 2, 1), px(&f, 3, 1)], [0xff0000, 0xff4f6a, 0x070717]);
    assert_eq!([px(&f, 1, 2), px(&f, 2, 2)], [0x070717, 0xff0000]);
    // mirrored and twice as big: ".ba" over ".a."
    assert_eq!([px(&f, 11, 2), px(&f, 12, 1), px(&f, 13, 2), px(&f, 14, 1), px(&f, 15, 2)], [0x070717, 0xff4f6a, 0xff4f6a, 0xff0000, 0xff0000]);
    assert_eq!([px(&f, 12, 3), px(&f, 13, 4), px(&f, 14, 3)], [0xff0000, 0xff0000, 0x070717]);
    // centred on (30, 10), upside down: ".a." over "ab."
    assert_eq!([px(&f, 29, 9), px(&f, 30, 9), px(&f, 29, 10), px(&f, 30, 10)], [0x070717, 0xff0000, 0xff0000, 0xff4f6a]);
    for _ in 0..5 {
        frame(&mut rt, 1.0 / 60.0);
    }
    assert_eq!(rt.state.borrow().images.used(), used, "asking again costs no pixels");
}

#[test]
fn a_canvas_is_drawn_into_at_once() {
    let mut rt = game(
        r##"
        function init()
          cv = gfx.canvas(8, 8)
          assert(gfx.target(cv) == nil)
          gfx.circle(4, 4, 2, "#ffffff")
          gfx.layer(-5); gfx.world(true) -- (no layer, no camera in an image: it is drawn into as it is)
          gfx.rect(0, 7, 1, 1, "#00ff00")
          gfx.target(); gfx.layer(); gfx.world(false)
        end
        function draw()
          gfx.draw(cv, 0, 0)
          gfx.target(cv); gfx.clear("#ff0000"); gfx.target()
        end
        "##,
    );
    let f = frame(&mut rt, 0.0);
    assert_eq!(px(&f, 4, 4), 0xffffff);
    assert_eq!(px(&f, 0, 7), 0x00ff00);
    assert_eq!(px(&f, 0, 0), 0x070717, "a canvas begins see-through");
    // the screen shows the canvas as it was when it was drawn; the clear after it shows the next frame
    let f = frame(&mut rt, 0.0);
    assert_eq!(px(&f, 0, 0), 0xff0000);
}

// gfx.forget lets go of art nobody holds any more, and of nothing else: not what a table, a function, a waiting coroutine or a
// draw of this picture holds, whether the collector came by or not.
#[test]
fn only_art_nobody_holds_is_forgotten() {
    let mut rt = game(
        r##"
        local function art(n, w) return gfx.art({ ("a"):rep(w or 4) }, { a = string.format("#0000%02x", n) }) end
        kept = { art(1) }
        local up = art(2)
        function reads() return up end
        waits = coroutine.wrap(function() local own = art(3) while true do coroutine.yield(own) end end)
        waits()
        local weak = setmetatable({ art(4) }, { __mode = "v" })
        canvas = gfx.canvas(2, 2)
        art(5) art(6)
        before = gfx.forget()                    -- (the collector has not come by: all of them may still be somebody's)
        for i = 10, 40 do art(i) end
        collectgarbage()
        after = gfx.forget()
        same = kept[1] == art(1) and reads() == art(2) and waits() == art(3) and weak[1] == nil
        assert(kept[1].w == 4 and canvas.w == 2)
        function draw()
          gfx.draw(art(200, 5), 0, 0)
          gfx.many(art(201, 5), { 0, 1, 1 }, 1)
          collectgarbage()
          left = gfx.forget()
        end
        "##,
    );
    let f = frame(&mut rt, 0.016);
    let of = |name: &str| rt.lua().globals().get::<i64>(name).unwrap();
    assert!(of("before") >= 3 * 4 + 4, "{}", of("before"));
    assert_eq!(of("after"), 3 * 4 + 4, "the three held and the canvas");
    assert!(rt.lua().globals().get::<bool>("same").unwrap());
    assert_eq!(of("left"), 3 * 4 + 4, "what is only shown is forgotten too ...");
    assert_eq!((px(&f, 4, 0), px(&f, 4, 1)), (200, 201), "... and shows all the same");
}

#[test]
fn the_images_of_a_game_are_capped() {
    let mut rt = game(
        r##"
        function init()
          local ok, err = pcall(gfx.canvas, 5000, 5000)
          assert(not ok and tostring(err):find("16 M"), tostring(err))
          big = gfx.canvas(4096, 4096)
          ok, err = pcall(gfx.canvas, 1, 1)
          assert(not ok and tostring(err):find("16777217"), tostring(err))
          big = nil
          small = gfx.canvas(1, 1) -- (the canvas let go of is collected to make room)
          assert(not pcall(gfx.canvas, 0, 4), "no size")
        end
        "##,
    );
    frame(&mut rt, 0.0);
    assert_eq!(rt.state.borrow().images.used(), 1);
}

#[test]
fn sprites_squash_fade_and_take_an_outline() {
    let mut rt = game(
        r##"
        local n = 0
        function init() box = sprite.find("start"); box.sx = 2; box.sy = 0.5; box.outline = "hot" end
        function update()
          n = n + 1
          if n == 2 then box.sx, box.sy, box.outline, box.alpha = 1, 1, nil, 0.5 end
          assert(box.sx == (n == 1 and 2 or 1) and box.alpha == (n == 1 and 1 or 0.5))
          assert((box.outline == "#ff4f6a") == (n == 1), "the outline reads back as #rrggbb")
        end
        "##,
    );
    let f = frame(&mut rt, 0.0);
    // 8 × 2 from (10, 10), the outline 1 px round it (not on the diagonals)
    assert_eq!([px(&f, 10, 10), px(&f, 17, 11)], [100 << 16, 100 << 16]);
    assert_eq!([px(&f, 9, 10), px(&f, 18, 11), px(&f, 10, 9), px(&f, 17, 12)], [0xff4f6a; 4]);
    assert_eq!([px(&f, 18, 12), px(&f, 10, 13)], [0x070717; 2]);
    let f = frame(&mut rt, 0.0);
    // half of red 100 over #070717
    assert_eq!(px(&f, 10, 10), (54 << 16) | (4 << 8) | 12);
    assert_eq!(px(&f, 9, 10), 0x070717, "the outline is gone");
}

#[test]
fn sprite_art_is_an_asset() {
    let mut rt = game(
        r##"
        function init()
          sprite.art("gem", { { "aa", "b." }, { "bb", "a." } }, { a = "#ff0000", b = "hot" }, { fps = 1, anchor = { 0, 0 } })
          g = sprite.new("gem", 2, 2)
          assert(g:overlaps(sprite.new("gem", 3, 3)))
          assert(not g:overlaps(sprite.new("gem", 30, 20)))
          sprite.art("hero", { walk = { { "b" }, { "a" } }, idle = { { "a" } } }, { a = "#00ff00", b = "#0000ff" })
          h = sprite.new("hero", 40, 4)
          assert(h.anim == "idle", h.anim)
          g.flipy = true
        end
        local n = 0
        function update()
          n = n + 1
          if n == 3 then
            -- again with the same name: the sprites of it are drawn with the new art
            g.flipy = false
            sprite.art("gem", { "c" }, { c = "#ffffff" }, { anchor = { 0, 0 } })
          end
        end
        "##,
    );
    let f = frame(&mut rt, 0.0);
    // upside down: "b." over "aa"
    assert_eq!([px(&f, 2, 2), px(&f, 3, 2), px(&f, 2, 3)], [0xff4f6a, 0x070717, 0xff0000]);
    assert_eq!(px(&f, 40, 4), 0x00ff00, "the first animation by name when there is no \"default\"");
    // a second later at 1 fps: the second frame, "bb" over "a." upside down
    let f = frame(&mut rt, 1.0);
    assert_eq!([px(&f, 2, 2), px(&f, 3, 3)], [0xff0000, 0xff4f6a]);
    let used = rt.state.borrow().images.used();
    assert_eq!(used, 2 * 2 * 2 + 1 + 2, "the gem's two frames, the hero's three");
    let f = frame(&mut rt, 0.0);
    assert_eq!(px(&f, 2, 2), 0xffffff);
    assert_eq!(rt.state.borrow().images.used(), 1 + 3, "the old art's pixels are given back");
}

#[test]
fn text_tells_its_width() {
    let mut rt = game(
        r##"
        function draw()
          assert(gfx.text(0, 0, "Hi!") == 17, "the 5 x 7 font: 6 px a character")
          assert(gfx.text(0, 10, "A1x", "#ffffff", { font = "tiny" }) == 11)
          assert(gfx.text(0, 30, "A", "#ffffff", 2) == 10, "the size as a number, as before")
          local w, h = gfx.measure("AB\nC", { size = 2 })
          assert(w == 22 and h == 32, w .. " x " .. h)
          gfx.text(63, 20, "AB", "#ff0000", { align = "right", shadow = true })
        end
        "##,
    );
    let f = frame(&mut rt, 0.0);
    // "AB" is 11 wide, so it starts at 52; A's top row is ".###."
    assert_eq!([px(&f, 52, 20), px(&f, 53, 20), px(&f, 55, 20), px(&f, 56, 20)], [0x070717, 0xff0000, 0xff0000, 0x070717]);
    assert_eq!(px(&f, 54, 21), 0x000000, "the shadow, one pixel down and right");
    assert_eq!(rt.ui_at(57, 23).as_deref(), Some("the text \"AB\""));
}

/// The two fonts of pixel-core draw every letter as they always did: games that stand count on each pixel.
#[test]
fn the_old_fonts_stay_as_they_are() {
    let mut rt = game_of(
        400,
        200,
        r##"
        local ALL = {
          " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[]_|°·×",
          "abcdefghijklmnopqrstuvwxyzß{}~äöüàâæçéèêëîïôœùûÿñáíóúãõąćęłńśźżčď",
          "ěňřšťůýžåøğıışțăơưđấềịợủỹ¿¡«»„“”’…–€ÄÖÜÀÇÉÈÊŁŚŻŘŐŰĞİÞĐ漢★♥♦→←↑↓",
        }
        function draw()
          gfx.clear("#000000")
          for i, t in ipairs(ALL) do
            gfx.text(2, i * 10, t)
            gfx.text(2, 30 + i * 10, t, "#ff0000", { font = "tiny", shadow = "#0000ff" })
            gfx.text(200, 60 + i * 20, t:sub(1, 30), "#ffff00", { size = 2, align = "center" })
          end
          gfx.text(398, 150, "Two\nlines, right", "#ffffff", { align = "right", shadow = true })
          gfx.text(2, 150, "Two\ntiny", "#ffffff", { font = "tiny", size = 3 })
        end"##,
    );
    rt.step(0.0, &Input::default());
    assert_eq!(rt.error, None);
    let mut f = Frame::new(400, 200);
    rt.render(&mut f);
    let sum = f.px.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, p| (h ^ *p as u64).wrapping_mul(0x100_0000_01b3));
    assert_eq!(sum, 0xea4e_2002_611d_e13e, "{sum:#x}");
}

/// The font for reading, `font = "book"`: small letters of its own, each as wide as it is, in every option of a text.
#[test]
fn the_font_for_reading() {
    let mut rt = game(
        r##"
        local BOOK = { font = "book" }
        function draw()
          assert(gfx.text(1, 4, "Äi", "#ff0000", BOOK) == 7)
          assert(gfx.text(1, 18, "ag", "#00ff00", { font = "book", shadow = "#0000ff" }) == 9)
          assert(gfx.text(63, 20, "il", "#ff0000", { font = "book", align = "right" }) == 4)
          assert(gfx.text(40, 2, "o\nmo", "#ffff00", { font = "book", align = "center" }) == 12)
          local w, h = gfx.measure("mil\nI", { font = "book", size = 2 })
          assert(w == 24 and h == 40, w .. " x " .. h)

          local text = "The bell is silent, and nobody asks."
          for _, o in ipairs({ BOOK, { font = "book", size = 2 }, { font = "tiny" }, 1 }) do
            local rows = gfx.wrap(text, 60, o)
            assert(#rows > 1 and table.concat(rows, " ") == text)
            for _, row in ipairs(rows) do assert(gfx.measure(row, o) <= 60, row) end
          end
          assert(#gfx.wrap(text, 1000) == 1 and #gfx.wrap("", 10) == 1 and #gfx.wrap(12345, 11, "") == 3)
        end
        "##,
    );
    let f = frame(&mut rt, 0.0);
    let row = |x: u32, y: u32, n: u32, c: u32| (0..n).map(|i| if px(&f, x + i, y) == c { '#' } else { '.' }).collect::<String>();
    // the dots of Ä lie over its y, and its foot stands with that of the i on row 6
    assert_eq!([2, 3, 4, 10, 11].map(|y| row(1, y, 7, 0xff0000)), [".#.#...", ".......", ".###..#", "#...#.#", "......."]);
    // g hangs two rows under the line
    assert_eq!([20, 24, 26, 27].map(|y| row(1, y, 9, 0x00ff00)), [".##...###", ".###..###", ".....###.", "........."]);
    assert_eq!(px(&f, 3, 21), 0x0000ff, "the shadow, one pixel down and right");
    assert_eq!([20, 26].map(|y| row(59, y, 4, 0xff0000)), ["#.#.", "#..#"]);
    // each line by itself in the middle, the second 11 further down
    assert_eq!([4, 15].map(|y| row(34, y, 12, 0xffff00)), [".....##.....", "######...##."]);
}

#[test]
fn shapes_and_helpers_from_lua() {
    let mut rt = game(
        r##"
        local r = math.rng(12345)
        assert(r:next() == 0.9797282677609473, "pixel-core's makeRng")
        local d = math.rng(7)
        local seen = {}
        for _ = 1, 200 do
          local n = d:int(1, 3)
          assert(n >= 1 and n <= 3 and math.type(n) == "integer")
          seen[n] = true
          local x = d:range(2, 4)
          assert(x >= 2 and x < 4)
        end
        assert(seen[1] and seen[2] and seen[3], "both ends are in")
        assert(d:pick({}) == nil and d:pick({ "a" }) == "a")
        assert(d:chance(1) and not d:chance(0))
        assert(gfx.hash(3, 7, 42) == 0.9769913090858608, "pixel-core's hash2d")
        assert(gfx.mix("#070717", "#6ce8ff", 0.3) == "#254b5d", "pixel-core's mixColor")
        assert(gfx.mix("sky0", "sky0", 0) == "#070717")
        assert(gfx.bayer(0, 0) == 0.5 / 16 and gfx.bayer(1, 0) == 8.5 / 16)
        function draw()
          gfx.pixel(0.9, 0.9, "#ffffff")
          gfx.frame(2, 0, 4, 3, "hot")
          gfx.line(8, 0, 15, 3, "#00ff00")
          gfx.circle(20, 4, 3, "#0000ff")
          gfx.ring(30, 6, 5, "#ffffff", { dash = 3, phase = 1 })
          gfx.tri(40, 0, 44, 0, 40, 4, "#ff0000")
          gfx.poly({ { 46, 0 }, { 50, 0 }, { 50, 4 }, { 46, 4 } }, "#00ff00")
          gfx.dither(0, 20, 8, 4, "#000000", "#ffffff", 0.4)
          gfx.gradient(10, 16, 8, 12, { "#000000", "#0000ff", "#00ff00", "#ff0000" })
          gfx.panel(20, 20, 8, 6, "#111111", "#222222", "#333333")
        end
        "##,
    );
    let f = frame(&mut rt, 0.0);
    assert_eq!(px(&f, 0, 0), 0xffffff, "positions are floored");
    assert_eq!([px(&f, 2, 0), px(&f, 5, 2), px(&f, 3, 1)], [0xff4f6a, 0xff4f6a, 0x070717]);
    assert_eq!([px(&f, 8, 0), px(&f, 9, 0), px(&f, 10, 1), px(&f, 15, 3)], [0x00ff00; 4]);
    assert_eq!([px(&f, 20, 1), px(&f, 17, 4), px(&f, 17, 2)], [0x0000ff, 0x0000ff, 0x070717]);
    assert_eq!([px(&f, 28, 1), px(&f, 29, 1)], [0xffffff, 0xffffff], "the ring's first dash");
    assert_eq!([px(&f, 40, 4), px(&f, 44, 0), px(&f, 43, 2)], [0xff0000, 0xff0000, 0x070717]);
    assert_eq!([px(&f, 46, 0), px(&f, 50, 4), px(&f, 48, 2), px(&f, 51, 2)], [0x00ff00, 0x00ff00, 0x00ff00, 0x070717]);
    let dither: Vec<String> = (20..24).map(|y| (0..8).map(|x| if px(&f, x, y) == 0xffffff { '#' } else { '.' }).collect()).collect();
    assert_eq!(dither, ["#.#.#.#.", ".#...#..", "#.#.#.#.", "...#...#"]);
    // the dither follows the screen's grid, as pixel-core's (x 10 is 2 into a Bayer cell), so dithers side by side
    // meet without a seam
    let grad: Vec<String> = (16..28).map(|y| (10..18).map(|x| match px(&f, x, y) { 0xff0000 => 'r', 0x00ff00 => 'g', 0x0000ff => 'b', _ => '.' }).collect()).collect();
    assert_eq!(grad[2..6], ["b.b.b.b.", ".b.b.b.b", "bbgbbbgb", "bbbgbbbg"]);
    assert_eq!([px(&f, 20, 20), px(&f, 22, 21), px(&f, 21, 22)], [0x222222, 0x333333, 0x111111]);
}

/// The speed SPEC asks for: a full-screen gradient, 3 glows, 200 shapes and 100 sprites well under 2 ms natively.
/// `cargo test -p pxs-runtime --release --test draw -- --ignored --nocapture`
#[test]
#[ignore]
fn a_busy_frame_draws_fast() {
    let mut rt = game_of(480, 270, 
        r##"
        function init()
          sprite.art("dot", { { ".aa.", "abba", "abba", ".aa." } }, { a = "#ffd75e", b = "#ff4f6a" })
          for i = 1, 100 do local s = sprite.new("dot", (i * 37) % 480, (i * 53) % 270); s.outline = i % 3 == 0 and "#000000" or nil end
        end
        function draw()
          gfx.layer(-10)
          assert(game.width == 480, "the screen of a real game")
          gfx.gradient(0, 0, 480, 270, { "#070717", "#1b1440", "#3a2a6a", "#6d68ba" })
          gfx.layer()
          for i = 1, 3 do gfx.glow(i * 120, 135, 40, "#ff8040") end
          for i = 1, 200 do
            local k = i % 4
            if k == 0 then gfx.rect(i * 2, i, 6, 4, "#ffffff")
            elseif k == 1 then gfx.circle(i * 2, 100 + i % 50, 4, "hot")
            elseif k == 2 then gfx.line(i, 0, i + 30, 60, "#00ff00")
            else gfx.text(i * 2, 200, "7", "#ffd75e") end
          end
        end
        "##,
    );
    let mut f = Frame::new(480, 270);
    rt.step(0.0, &Input::default());
    assert_eq!(rt.error, None);
    let t = std::time::Instant::now();
    let n = 200;
    for _ in 0..n {
        rt.render(&mut f);
    }
    let per = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
    println!("render: {per:.3} ms a frame");
    let t = std::time::Instant::now();
    for _ in 0..n {
        rt.step(1.0 / 60.0, &Input::default());
    }
    println!("step (the Lua that records it): {:.3} ms a frame", t.elapsed().as_secs_f64() * 1000.0 / n as f64);
}

// A host can show more than the game's screen: what is drawn past its edges stands round it, in the world and on the
// screen alike, and the picture inside is the one `render` gives.
#[test]
fn a_larger_frame_shows_what_is_drawn_past_the_edges() {
    let mut rt = game("function draw() gfx.rect(-4, -2, 2, 2, 'hot') gfx.rect(64, 0, 3, 3, 'warn') gfx.pixel(5, 5, 'hot') end");
    rt.frame(0.0, &mut Input::default());
    assert_eq!(rt.error, None);
    let (mut own, mut more) = (Frame::new(64, 32), Frame::new(80, 40));
    rt.render(&mut own);
    rt.render_at(&mut more, 8, 4);
    let at = |x: i32, y: i32| more.px[((y + 4) * 80 + x + 8) as usize];
    assert_eq!((at(-4, -2), at(66, 2), at(5, 5)), (0xff4f6a, 0xff4f6a, 0xff4f6a));
    for y in 0..32 {
        for x in 0..64 {
            assert_eq!(at(x, y), own.px[(y * 64 + x) as usize], "{x}, {y}");
        }
    }
}

/// The trap everybody falls into once: the background wiped on the top layer, the world drawn under it. The game's log
/// says so, once, with the line; a clear on its own layer, a see-through one and one that ends a picture say nothing.
#[test]
fn a_clear_that_hides_the_scene_is_said() {
    let said = |draw: &str| {
        let mut m = pxs_runtime::MemSource::default();
        m.0.insert("game.json".into(), br##"{"name":"C","width":64,"height":32}"##.to_vec());
        m.0.insert("scripts/main.lua".into(), format!("function draw()\n{draw}\nend").into_bytes());
        let mut rt = pxs_runtime::Runtime::load(std::rc::Rc::new(m)).expect("the game loads");
        (0..3).for_each(|_| rt.step(1.0 / 60.0, &pxs_runtime::Input::default()));
        assert_eq!(rt.error, None);
        rt.take_log()
    };
    let log = said("gfx.clear('#112233')\ngfx.layer(-10)\ngfx.rect(0, 0, 9, 9, '#ffffff')");
    assert_eq!(log.len(), 1, "{log:?}");
    assert!(log[0].contains("main.lua:2: gfx.clear is on the top layer") && log[0].contains("layer -10"), "{log:?}");
    for fine in [
        "gfx.layer(-100) gfx.clear('#112233') gfx.layer(-10) gfx.rect(0, 0, 9, 9, '#ffffff')",
        "gfx.clear('#11223380') gfx.layer(-10) gfx.rect(0, 0, 9, 9, '#ffffff')",
        "gfx.layer(-10) gfx.rect(0, 0, 9, 9, '#ffffff') gfx.layer() gfx.clear('#112233') gfx.text(1, 1, 'MENU')",
        "gfx.clear('#112233') gfx.rect(0, 0, 9, 9, '#ffffff')",
    ] {
        assert_eq!(said(fine), Vec::<String>::new(), "{fine}");
    }
}
