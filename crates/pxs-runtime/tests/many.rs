//! `gfx.many`, `gfx.lines` and `gfx.polys`: one call gives the pixels the single calls give, wherever they go (the
//! screen, a layer, the world under a camera, a canvas, past every edge), in every blend; what is written wrongly is
//! an error with its line, and what is not there is left out with one line in the log.

use pxs_runtime::{Frame, Glide, Input, MemSource, Runtime};
use std::rc::Rc;

/// The scene both ways of drawing share: three pictures, one of them half see-through, and `things(seed, n, kinds)`, a
/// flat list of random things in and round the screen.
const SCENE: &str = r##"
PICS = {
  gfx.art({ ".ab", "abb", "b.a" }, { a = "#c9a94e", b = "#7d6a2c" }),
  gfx.art({ "a", "b", "a", "b", "a" }, { a = "#ff4f6a", b = "#2040ff80" }),
  gfx.canvas(7, 4),
}
gfx.target(PICS[3]) gfx.gradient(0, 0, 7, 4, { "#102030", "#8090a0" }) gfx.pixel(3, 2, "#00000000") gfx.target()
SHADES = { "#ffffff", "#30c04080", "#000000" }
function things(seed, n, kinds)
  local rng, out = math.rng(seed), {}
  for _ = 1, n do for _, k in ipairs(kinds) do out[#out + 1] = k(rng) end end
  return out
end
function X(rng) return rng:range(-12, 76) end
function Y(rng) return rng:range(-9, 41) end
function PIC(rng) return rng:int(0, 3) + rng:next() * 0.9 end
function TURN(rng) return rng:int(0, 3) end
function TONE(rng) return rng:int(0, 3) end
function SIZE(rng) return rng:pick({ 1, 1, -1, 0.4, 2.3 }) end
function PART(rng) return rng:range(-0.2, 1.2) end
function ROW(rng) return rng:int(-1, 6) end
function ANGLE(rng) return rng:pick({ 0, 30, 90, -45, 360 }) end
"##;

fn game(draw: &str) -> Runtime {
    game_within(draw, u64::MAX)
}

fn game_within(draw: &str, budget: u64) -> Runtime {
    let mut m = MemSource::default();
    m.0.insert("game.json".into(), br##"{"name":"Many","width":64,"height":32,"background":"#303848"}"##.to_vec());
    m.0.insert("scripts/main.lua".into(), format!("{SCENE}\n{draw}").into_bytes());
    Runtime::load_within(Rc::new(m), budget).unwrap()
}

/// The pictures of a few steps, the gliding one too.
fn seen(draw: &str) -> Vec<Vec<u32>> {
    let mut rt = game(draw);
    let mut out = vec![];
    for _ in 0..3 {
        rt.step(1.0 / 60.0, &Input::default());
        assert_eq!(rt.error, None, "{draw}");
        assert_eq!(rt.take_log(), Vec::<String>::new(), "{draw}");
        let (mut f, mut g) = (Frame::new(64, 32), Glide::new(64, 32));
        rt.render(&mut f);
        rt.render_glide(&mut g);
        out.extend([f.px, g.frame.px]);
    }
    out
}

/// Every place a draw can go, with `DRAW` in it.
const PLACES: [&str; 8] = [
    "function draw() DRAW end",
    "function update() camera.x, camera.y = 40 + game.time * 20, 12 camera.shake(3, 1) end function draw() gfx.world(true) DRAW end",
    "function update() camera.glide = true camera.x, camera.y = 31.3, 17.8 end function draw() gfx.world(true) gfx.layer(2) DRAW gfx.world(false) DRAW end",
    "function draw() gfx.blend('add') DRAW end",
    "function draw() gfx.blend('multiply') DRAW end",
    "local c = gfx.canvas(50, 28) function draw() gfx.target(c) gfx.blend('normal') DRAW gfx.target() gfx.draw(c, 5, 2) end",
    "local c = gfx.canvas(50, 28) function draw() gfx.target(c) gfx.blend('add') DRAW gfx.blend('multiply') DRAW gfx.target() gfx.draw(c, 5, 2) end",
    // (a picture that is drawn into itself, and one that changes after it was shown)
    "function draw() gfx.target(PICS[3]) DRAW gfx.target() DRAW gfx.target(PICS[3]) gfx.clear('#ff00ff') gfx.target() end",
];

fn same(many: &str, single: &str) {
    for place in PLACES {
        let (a, b) = (seen(&place.replace("DRAW", many)), seen(&place.replace("DRAW", single)));
        assert!(a == b, "{many}\n in {place}");
        assert!(a[0].iter().any(|p| *p != a[0][0]), "nothing to see: {many}\n in {place}");
    }
}

#[test]
fn many_pictures_are_the_pictures_drawn_one_by_one() {
    same(
        "local l = things(1, 150, { X, Y, PIC }) gfx.many(PICS, l)",
        "local l = things(1, 150, { X, Y, PIC }) for i = 1, #l, 3 do local p = PICS[l[i + 2] // 1] if p then gfx.draw(p, l[i], l[i + 1]) end end",
    );
    same(
        "local l = things(2, 150, { X, Y, PIC, TURN }) gfx.many(PICS, l, 100, 4)",
        "local l = things(2, 150, { X, Y, PIC, TURN }) for i = 1, 400, 4 do local p, t = PICS[l[i + 2] // 1], l[i + 3] if p then gfx.draw(p, l[i], l[i + 1], { flip = t % 2 == 1, flipy = t >= 2 }) end end",
    );
    // (one picture, of which only places are given, held at its middle, in one colour, half there, mirrored as a whole)
    same(
        "local l = things(3, 90, { X, Y }) gfx.many(PICS[1], l, nil, { 'x', 'y', anchor = 'center', tint = '#ff8800', alpha = 0.5, flip = true })",
        "local l = things(3, 90, { X, Y }) for i = 1, #l, 2 do gfx.draw(PICS[1], l[i], l[i + 1], { anchor = 'center', tint = '#ff8800', alpha = 0.5, flip = true }) end",
    );
    // (everything a picture may have of its own, in another order, with a number of the game's beside it, from the 11th on)
    same(
        "local l = things(4, 90, { TURN, SIZE, X, PIC, Y, PART, SIZE, ANGLE, X }) gfx.many(PICS, l, 60, { 'flip', 'sx', 'x', 'frame', 'y', 'alpha', 'sy', 'angle', '_', anchor = { 1, 2 }, outline = '#ffffff', from = 11 })",
        "local l = things(4, 90, { TURN, SIZE, X, PIC, Y, PART, SIZE, ANGLE, X }) for i = 91, 90 + 540, 9 do local p, t = PICS[l[i + 3] // 1], l[i] if p then gfx.draw(p, l[i + 2], l[i + 4], { flip = t % 2 == 1, flipy = t >= 2, sx = l[i + 1], sy = l[i + 6], alpha = l[i + 5], angle = l[i + 7], anchor = { 1, 2 }, outline = '#ffffff' }) end end",
    );
    // (a row of a picture, stretched: a road in perspective)
    same(
        "local l = things(5, 80, { X, Y, PIC, ROW, SIZE }) gfx.many(PICS, l, 80, { 'x', 'y', 'frame', 'row', 'sx', anchor = { 2, 0 } })",
        "local l = things(5, 80, { X, Y, PIC, ROW, SIZE }) for i = 1, #l, 5 do local p, r = PICS[l[i + 2] // 1], l[i + 3]
           if p and r >= 0 and r < p.h then
             local was = gfx.target() local b = gfx.blend() local row = gfx.canvas(p.w, 1) gfx.target(row) gfx.draw(p, 0, -r) gfx.target(was) gfx.blend(b)
             gfx.draw(row, l[i], l[i + 1], { sx = l[i + 4], anchor = { 2, 0 } })
           end end",
    );
}

#[test]
fn many_lines_and_polygons_are_those_drawn_one_by_one() {
    same(
        "gfx.lines(things(6, 80, { X, Y, X, Y }), 80, '#30c04080')",
        "local l = things(6, 80, { X, Y, X, Y }) for i = 1, #l, 4 do gfx.line(l[i], l[i + 1], l[i + 2], l[i + 3], '#30c04080') end",
    );
    same(
        "gfx.lines(things(7, 80, { X, Y, X, Y, TONE }), nil, SHADES, 3)",
        "local l = things(7, 80, { X, Y, X, Y, TONE }) for i = 1, #l, 5 do if l[i + 4] > 0 then gfx.line(l[i], l[i + 1], l[i + 2], l[i + 3], SHADES[l[i + 4]], 3) end end",
    );
    same(
        "gfx.polys(things(8, 30, { X, Y, X, Y, X, Y, TONE }), 30, SHADES)",
        "local l = things(8, 30, { X, Y, X, Y, X, Y, TONE }) for i = 1, #l, 7 do if l[i + 6] > 0 then gfx.poly({ l[i], l[i + 1], l[i + 2], l[i + 3], l[i + 4], l[i + 5] }, SHADES[l[i + 6]]) end end",
    );
    same(
        "gfx.polys(things(9, 20, { X, Y, X, Y, X, Y, X, Y, X, Y }), 20, '#6ce8ff', 5) gfx.polys(things(9, 9, { X, Y, X, Y }), 9, '#ffffff', 2)",
        "local l = things(9, 20, { X, Y, X, Y, X, Y, X, Y, X, Y }) for i = 1, #l, 10 do gfx.poly({ table.unpack(l, i, i + 9) }, '#6ce8ff') end l = things(9, 9, { X, Y, X, Y }) for i = 1, #l, 4 do gfx.poly({ table.unpack(l, i, i + 3) }) end",
    );
}

/// The first error of a game that draws this, as a person reads it.
fn stops(draw: &str) -> String {
    let mut rt = game(&format!("function draw()\n{draw}\nend"));
    rt.step(1.0 / 60.0, &Input::default());
    rt.error.unwrap_or_default().lines().next().unwrap_or("").to_string()
}

#[test]
fn a_list_written_wrongly_is_an_error_with_its_line() {
    for (draw, says) in [
        ("gfx.many(PICS, { 1, 2, 1, 3, 4 }, 2)", "gfx.many: the list has 5 numbers, too few for 2 things of 3 numbers"),
        ("gfx.many(PICS, { 1, 2, 1, 3, 'b', 1 })", "gfx.many: number 5 of the list is a string, not a number"),
        ("gfx.many(PICS, { 1, 2 }, 1, { 'x', 'why' })", "gfx.many: a picture has no “why” (it may have x, y, frame, flip, sx, sy, angle, alpha, row, _)"),
        ("gfx.many(PICS, { 1, 2 }, 1, { 'x', 'x' })", "gfx.many: “x” stands twice in what the numbers are"),
        ("gfx.many(PICS, { 1, 2 }, 1, { 'x', 'frame' })", "gfx.many: a picture needs its x and its y"),
        ("gfx.many(PICS, { 1, 2 }, 1, 7)", "gfx.many: what follows is"),
        ("gfx.many({ 1 }, { 1, 2 }, 1, 2)", "gfx.many: number 1 of the images is no image"),
        ("gfx.many('blade', { 1, 2 }, 1, 2)", "gfx.many: the first is an image or a list of images, not a string"),
        ("gfx.lines({ 1, 2, 3 }, 1)", "gfx.lines: the list has 3 numbers, too few for 1 things of 4 numbers"),
        ("gfx.polys({ 1, 2, 3 }, 1, nil, 40)", "gfx.polys: a polygon has 3 to 16 corners here, not 40"),
    ] {
        let said = stops(draw);
        assert!(said.contains(says) && said.contains("main.lua:"), "{draw}: {said}");
    }
    // (nothing to draw is nothing)
    for draw in ["gfx.many(PICS, {})", "gfx.many({}, {}, 0)", "gfx.lines({}, 0)", "gfx.polys({}, -3)", "gfx.many(PICS, { 0/0, 1/0, 1 })"] {
        assert_eq!(stops(draw), "", "{draw}");
    }
}

#[test]
fn a_picture_there_is_none_of_is_left_out_with_one_line_in_the_log() {
    let mut rt = game("function draw() gfx.many(PICS, { 1, 1, 9, 5, 5, 1, 7, 7, 0 }) gfx.lines({ 0, 0, 5, 5, -1 }, 1, SHADES) end");
    for _ in 0..5 {
        rt.step(1.0 / 60.0, &Input::default());
    }
    assert_eq!(rt.error, None);
    assert_eq!(
        rt.take_log(),
        [
            "gfx.many: there is no image 9 (there are 3, and 0 draws nothing); what asks for it is left out",
            "gfx.lines: there is no colour -1 (there are 3, and 0 draws nothing); what asks for it is left out"
        ]
    );
}

// Each thing counts as a turn of a loop would, so a script cannot hold the window with a few calls of a million things.
#[test]
fn many_things_count_against_the_budget() {
    let mut rt = game_within("local l = {} for i = 1, 2 * 10000 do l[i] = 0 end calls = 0 function draw() while true do gfx.many(PICS[2], l, 10000, 2) calls = calls + 1 end end", 200_000);
    rt.step(1.0 / 60.0, &Input::default());
    assert!(rt.error.is_some());
    let calls: i64 = rt.lua().globals().get("calls").unwrap();
    assert!((18..=20).contains(&calls), "{calls}");
}
