//! `sprite.sheet`: a sprite whose frames the game's Lua draws, what it is in the game, what leaves the game of it, and the
//! game that has nothing but sprites.

use pxs_runtime::made::{block, files, Made};
use pxs_runtime::runtime::{side_of, Sprite};
use pxs_runtime::{Frame, Input, MemSource, Runtime};
use std::rc::Rc;

fn source(scripts: &[(&str, &str)]) -> MemSource {
    let mut m = MemSource::default();
    m.0.insert("game.json".into(), br##"{"name":"T","width":96,"height":64,"background":"#000000"}"##.to_vec());
    for (name, code) in scripts {
        m.0.insert(format!("scripts/{name}"), code.as_bytes().to_vec());
    }
    m
}

fn load(scripts: &[(&str, &str)]) -> Result<Runtime, String> {
    Runtime::load(Rc::new(source(scripts)))
}

fn game(main: &str) -> Runtime {
    load(&[("main.lua", main)]).expect("loads")
}

/// Why a game does not load.
fn refused(main: &str) -> String {
    load(&[("main.lua", main)]).err().unwrap_or_else(|| panic!("it loaded: {main}"))
}

/// The pixels of an animation that show: x, y in its sheet, and the colour.
fn shown(m: &Made, anim: &str) -> Vec<(u32, u32, u32)> {
    let i = &m.anims.iter().find(|a| a.name == anim).expect("the animation").image;
    let at = |n: usize| (n as u32 % i.w, n as u32 / i.w);
    i.rgba.chunks_exact(4).enumerate().filter(|(_, p)| p[3] > 0).map(|(n, p)| (at(n).0, at(n).1, u32::from_be_bytes([0, p[0], p[1], p[2]]))).collect()
}

fn drawn(rt: &mut Runtime) -> Frame {
    rt.step(0.0, &Input::default());
    assert_eq!(rt.error, None);
    let mut f = Frame::new(96, 64);
    rt.render(&mut f);
    f
}

fn px(f: &Frame, x: u32, y: u32) -> u32 {
    f.px[(y * f.w + x) as usize]
}

// Every frame is in its cell (a row a side, a column a frame), and `f` says which one it is.
#[test]
fn a_frame_lies_in_its_cell_and_f_says_which_it_is() {
    let rt = game(
        r##"local seen = {}
        sprite.sheet("box", { w = 8, h = 6, anchor = { 3, 5 }, dirs = 4, anims = { idle = { frames = 1 }, walk = { frames = 4, fps = 12, loop = false } },
          draw = function(f)
            seen[#seen + 1] = f.anim .. " " .. f.frame .. "/" .. f.frames .. " " .. f.t .. " " .. f.dir
            if f.anim == "walk" then gfx.pixel(f.frame, f.dir, "#ff0000") end
          end })
        print(#seen, seen[1], seen[5], seen[8], seen[20])"##,
    );
    assert_eq!(rt.take_log()[1..], ["20\tidle 1/1 0.0 0\twalk 1/4 0.0 0\twalk 4/4 0.75 0\twalk 4/4 0.75 3"]);
    let all = rt.sprites();
    let m = &all[0];
    assert_eq!((m.name.as_str(), m.cell, m.anchor, m.dirs), ("box", [8, 6], [3, 5], 4));
    let told: Vec<_> = m.anims.iter().map(|a| (a.name.as_str(), a.frames, a.fps, a.looped, a.image.w, a.image.h)).collect();
    assert_eq!(told, [("idle", 1, 8.0, true, 8, 24), ("walk", 4, 12.0, false, 32, 24)]);
    let want: Vec<_> = (0..4).flat_map(|dir| (0..4).map(move |k| (k * 8 + k + 1, dir * 6 + dir, 0xff0000))).collect();
    assert_eq!(shown(m, "walk"), want);
}

// It is an asset like any other: made with sprite.new, played, turned, and replaced by the next of its name.
#[test]
fn it_is_an_asset_like_any_other() {
    let mut rt = game(
        r##"local function box(c)
          sprite.sheet("box", { w = 4, h = 4, dirs = 2, anims = { idle = { frames = 1 }, go = { frames = 2, fps = 10, loop = false } },
            draw = function(f) gfx.rect(0, 0, 4, 4, f.anim == "idle" and c or f.dir == 0 and "#00ff00" or "#0000ff") end })
        end
        function init()
          box("#ff0000")
          a = sprite.new("box", 10, 20)
          b = sprite.new("box", 10, 20)
          b.x = 12
          print(a.anim, a:overlaps(b), a:overlaps(sprite.new("box", 40, 20)))
        end
        function game_goes() a:play("go") a.angle = 270 end
        function new_one() box("#ffffff") end"##,
    );
    let f = drawn(&mut rt);
    assert_eq!(rt.take_log(), ["idle\ttrue\tfalse"]);
    // (the default anchor is the middle of the bottom row)
    assert_eq!((px(&f, 8, 17), px(&f, 8, 20), px(&f, 8, 21), px(&f, 7, 20)), (0xff0000, 0xff0000, 0, 0));
    rt.lua().load("game_goes()").exec().unwrap();
    assert_eq!(px(&drawn(&mut rt), 8, 20), 0x0000ff, "the left side, over the one that stands");
    rt.lua().load("new_one()").exec().unwrap();
    assert_eq!(px(&drawn(&mut rt), 13, 20), 0xffffff, "the sprites that are there show the new one");
    assert_eq!(rt.sprites().len(), 1);
}

// Of two sides the first looks right and the second left, whatever says where a sprite looks.
#[test]
fn two_sides_are_right_and_left() {
    let at = |a: f32| side_of(&Sprite { angle: Some(a), ..Sprite::default() }, 2);
    assert_eq!([0.0, 45.0, 90.0, 135.0, 180.0, 360.0].map(at), [0; 6]);
    assert_eq!([225.0, 270.0, 315.0, -90.0].map(at), [1; 4]);
}

// `mirror = true`: draw is asked for what looks right (and down, and up), and every side that looks left is the mirror image
// of its counterpart.
#[test]
fn the_sides_that_look_left_are_mirrored() {
    let of = |dirs: u32| {
        let rt = game(&format!(
            r##"local asked = {{}}
            sprite.sheet("m", {{ w = 8, h = 4, dirs = {dirs}, mirror = true, anims = {{ a = {{ frames = 2 }} }},
              draw = function(f) asked[#asked + 1] = f.dir gfx.pixel(f.frame + 4, 1, ("#0000%02x"):format(f.dir + 1)) end }})
            print(table.concat(asked, " "))"##
        ));
        let m = rt.sprites().remove(0);
        // (the first frame of each side: the column and the colour, which says for which side it was drawn)
        let first: Vec<_> = shown(&m, "a").into_iter().filter(|p| p.0 < 8).map(|(x, y, c)| (y / 4, x, c & 255)).collect();
        assert_eq!(shown(&m, "a").len(), 2 * dirs as usize);
        (rt.take_log(), first)
    };
    assert_eq!(of(2), (vec!["0 0".into()], vec![(0, 5, 1), (1, 2, 1)]));
    assert_eq!(of(4), (vec!["0 0 1 1 2 2".into()], vec![(0, 5, 1), (1, 5, 2), (2, 5, 3), (3, 2, 2)]));
    let eight = vec![(0, 5, 1), (1, 5, 2), (2, 5, 3), (3, 5, 4), (4, 5, 5), (5, 2, 4), (6, 2, 3), (7, 2, 2)];
    assert_eq!(of(8), (vec!["0 0 1 1 2 2 3 3 4 4".into()], eight));
}

// The feet stay under the anchor on both sides, wherever it is: drawn at the same place, the figure stands on the same
// ground when it turns.
#[test]
fn a_mirrored_figure_keeps_its_feet_under_the_anchor() {
    // a foot at the anchor (over both columns of its middle where the width is even), a nose to the right of it
    let columns = |w: u32, anchor: u32, foot: &str| {
        let mut rt = game(&format!(
            r##"sprite.sheet("m", {{ w = {w}, h = 4, anchor = {{ {anchor}, 3 }}, dirs = 2, mirror = true, draw = function(f)
              gfx.rect({foot}, 1, "#ff0000") gfx.pixel({anchor} + 3, 0, "#00ff00") end }})
            function init() s = sprite.new("m", 48, 32) end"##
        ));
        let mut of = |angle: u32| {
            rt.step(0.0, &Input::default());
            rt.lua().load(format!("s.angle = {angle}")).exec().unwrap();
            let f = drawn(&mut rt);
            let at = |c: u32| (0..96).filter(|x| (0..64).any(|y| px(&f, *x, y) == c)).collect::<Vec<u32>>();
            (at(0xff0000), at(0x00ff00))
        };
        let both = (of(90), of(270));
        assert_eq!(rt.take_log(), Vec::<String>::new());
        both
    };
    // an even width with the anchor in its middle: the two columns there change places
    assert_eq!(columns(16, 8, "7, 3, 2"), ((vec![47, 48], vec![51]), (vec![47, 48], vec![44])));
    // an odd one has a column in its middle
    assert_eq!(columns(15, 7, "7, 3, 1"), ((vec![48], vec![51]), (vec![48], vec![45])));
    // an anchor beside the middle is the column that stays
    assert_eq!(columns(16, 5, "5, 3, 1"), ((vec![48], vec![51]), (vec![48], vec![45])));
    assert_eq!(columns(16, 10, "10, 3, 1"), ((vec![48], vec![51]), (vec![48], vec![45])));
}

// What a mirrored side loses is said like anything drawn beside the frame, and so is a figure that forgot its sides.
#[test]
fn the_log_says_what_is_cut_off_and_what_looks_the_same() {
    let log = |def: &str| game(&format!("for i = 1, 2 do sprite.sheet('m', {{ w = 16, h = 8, {def} }}) end")).take_log();
    let cut = log("anchor = { 5, 7 }, dirs = 2, mirror = true, draw = function(f) gfx.rect(4, 2, 9, 6, '#ff0000') end");
    assert_eq!(cut.len(), 1, "once: {cut:?}");
    assert!(cut[0].starts_with("sprite.sheet: “m” is cut off where it looks left: mirrored about its anchor (x = 5), “default” reaches 2 pixels past the left edge of its frame of 16 × 8."), "{cut:?}");
    let over = log("draw = function(f) gfx.rect(4, 2, 13, 5, '#ff0000') end");
    assert_eq!(over.len(), 1);
    assert!(over[0].starts_with("sprite.sheet: “m” is cut off: “default” reaches 1 pixel past the right edge of its frame of 16 × 8."), "{over:?}");
    let same = log("dirs = 4, draw = function(f) gfx.rect(4, 2, 3, 5, '#ff0000') end");
    assert_eq!(same.len(), 1);
    assert!(same[0].starts_with("sprite.sheet: “m” looks to the left exactly as it looks to the right") && same[0].contains("mirror = true"), "{same:?}");
    let empty = log("draw = function(f) gfx.rect(40, 2, 3, 5, '#ff0000') end");
    assert!(empty.len() == 1 && empty[0].contains("“m”, “default” is empty"), "{empty:?}");
    let typo = log("dir = 4, draw = function(f) gfx.rect(4, 2, 3, 5, '#ff0000') end");
    assert!(typo.len() == 1 && typo[0].contains("“dir” is not read"), "{typo:?}");
    // a ground that covers the frame, a mirrored figure in the middle, sides that differ: nothing to say
    assert_eq!(log("draw = function(f) gfx.clear('#ff0000') end"), Vec::<String>::new());
    assert_eq!(log("draw = function(f) gfx.rect(-20, -20, 60, 60, '#ff0000') end"), Vec::<String>::new());
    assert_eq!(log("dirs = 2, mirror = true, draw = function(f) gfx.rect(4, 2, 9, 5, '#ff0000') end"), Vec::<String>::new());
    assert_eq!(log("dirs = 2, draw = function(f) gfx.rect(4 + f.dir, 2, 9, 5, '#ff0000') end"), Vec::<String>::new());
}

// `draw` begins every frame with everything as at the start of a picture, and what it sets is as before when it is over,
// also when it broke off.
#[test]
fn what_draw_sets_is_put_back() {
    for ends in ["", "error('no')", "local x = nil + 1"] {
        let mut rt = game(&format!(
            r##"function draw()
              local c = gfx.canvas(8, 8)
              gfx.target(c) gfx.world(true) gfx.blend("add") camera.x, camera.zoom = 7, 2
              local ok = pcall(sprite.sheet, "s", {{ w = 4, h = 4, anims = {{ a = {{ frames = 2 }} }}, draw = function(f)
                gfx.pixel(f.frame, 0, "#400000")
                gfx.target(gfx.canvas(3, 3)) gfx.world(false) gfx.layer(5) gfx.blend("multiply") camera.x, camera.zoom = 99, 1
                {ends}
              end }})
              gfx.pixel(1, 1, "#100000") gfx.pixel(1, 1, "#100000")
              print(ok, gfx.target() ~= nil, camera.x, camera.zoom)
              gfx.world(false) gfx.blend() gfx.draw(c, 0, 0)
            end"##
        ));
        let f = drawn(&mut rt);
        assert_eq!(rt.take_log(), [format!("{}\ttrue\t7\t2", ends.is_empty())]);
        assert_eq!(px(&f, 1, 1), 0x200000, "the canvas, and light added to it");
        match rt.sprites().first() {
            Some(m) => assert_eq!(shown(m, "a"), [(1, 0, 0x400000), (6, 0, 0x400000)]),
            None => assert!(!ends.is_empty()),
        }
    }
}

// Within a frame its picture is the screen: a canvas is drawn into and left again with gfx.target(), and nothing of it
// reaches the game's own screen.
#[test]
fn a_canvas_inside_a_frame_comes_back_to_the_frame() {
    let mut rt = game(
        r##"sprite.sheet("s", { w = 4, h = 4, draw = function(f)
          print(gfx.target(nil))
          local c = gfx.canvas(2, 2)
          gfx.target(c) gfx.pixel(0, 0, "#0000ff")
          print(gfx.target() == nil)
          gfx.draw(c, 1, 1) gfx.pixel(3, 3, "#ff0000")
        end })"##,
    );
    assert_eq!(rt.take_log(), ["nil", "false"]);
    assert_eq!(shown(&rt.sprites()[0], "default"), [(1, 1, 0x0000ff), (3, 3, 0xff0000)]);
    assert!(drawn(&mut rt).px.iter().all(|p| *p == 0));
}

// What math.random strews lies in the same place in every frame and in every run, and the game's own chance goes on as if
// no sprite had been drawn: it still differs from run to run.
#[test]
fn chance_begins_the_same_in_every_frame() {
    let main = r##"sprite.sheet("s", { w = 32, h = 8, anims = { a = { frames = 3 } }, draw = function(f)
        for i = 1, 5 do gfx.pixel(math.random(0, 31), math.random(0, 7), "#ff0000") end end })
        print(math.random(1, 1 << 40))"##;
    let run = |seed| {
        let rt = Runtime::load_seeded(Rc::new(source(&[("main.lua", main)])), Some(seed)).unwrap();
        (shown(&rt.sprites()[0], "a"), rt.take_log())
    };
    let ((one, said), (two, other)) = (run(1), run(2));
    assert_eq!(one, two);
    assert_ne!(said, other);
    assert_eq!(run(1).1, said);
    let of = |k: u32| one.iter().filter(|p| p.0 / 32 == k).map(|p| (p.0 % 32, p.1)).collect::<Vec<_>>();
    assert!(of(0).len() > 1 && of(0) == of(1) && of(1) == of(2));
}

// The words of what is wrong: the sprite, what it is, and what to write instead.
#[test]
fn what_is_wrong_is_said_with_what_to_write() {
    let draw = "draw = function(f) end";
    for (call, words) in [
        ("sprite.sheet()", "first comes the sprite's name, a text of 1 to 60 letters, and not nothing"),
        ("sprite.sheet({ w = 4 })", "first comes the sprite's name, a text of 1 to 60 letters, and not a table"),
        ("sprite.sheet('k')", "after the name “k” comes a table"),
        ("sprite.sheet('k', { w = 4, h = 4 })", "“k” has no draw: give it draw = function(f) … end"),
        ("sprite.sheet('k', { w = 4, h = 4, draw = 'x' })", "“k”: draw is a function"),
        (&format!("sprite.sheet('k', {{ h = 4, {draw} }})"), "“k” has no w: w and h are the pixels of one frame, as in w = 32, h = 40"),
        (&format!("sprite.sheet('k', {{ w = 4, h = 513, {draw} }})"), "“k”: h is a whole number from 1 to 512, the pixels of one frame, and not 513"),
        (&format!("sprite.sheet('k', {{ w = 4.5, h = 5, {draw} }})"), "“k”: w is a whole number from 1 to 512, the pixels of one frame, and not 4.5"),
        (&format!("sprite.sheet('k', {{ w = 32, h = 40, anchor = {{ 16, 80 }}, {draw} }})"), "“k”: anchor is the place in the frame it stands on, { x, y } in whole pixels from 0, 0 to 32, 40, as in anchor = { 16, 39 }"),
        (&format!("sprite.sheet('k', {{ w = 4, h = 4, dirs = 3, {draw} }})"), "“k”: dirs is how many sides it has, 1, 2 (right, left), 4 (down, right, up, left) or 8, and not 3"),
        (&format!("sprite.sheet('k', {{ w = 4, h = 4, dirs = {{ 'left' }}, {draw} }})"), "or 8, and not a table"),
        (&format!("sprite.sheet('k', {{ w = 4, h = 4, mirror = true, {draw} }})"), "“k”: mirror = true makes the sides that look left out of those that look right, and this one has a single side: give it dirs = 2"),
        (&format!("sprite.sheet('k', {{ w = 4, h = 4, dirs = 2, mirror = 'x', {draw} }})"), "“k”: mirror is true or false"),
        (&format!("sprite.sheet('k', {{ w = 4, h = 4, anims = {{}}, {draw} }})"), "“k”: anims is empty; name at least one"),
        (&format!("sprite.sheet('k', {{ w = 4, h = 4, anims = 8, {draw} }})"), "“k”: anims is a table of its animations by name, anims = { walk = { frames = 8, fps = 12 } }, and not 8"),
        (&format!("sprite.sheet('k', {{ w = 4, h = 4, anims = {{ walk = 8 }}, {draw} }})"), "“k”: “walk” is a table that says how it runs, { frames = 8, fps = 12 }, and not 8"),
        (&format!("sprite.sheet('k', {{ w = 4, h = 4, anims = {{ 'walk' }}, {draw} }})"), "“k”: its animations go by their names"),
        (&format!("sprite.sheet('k', {{ w = 4, h = 4, anims = {{ walk = {{ frames = 0 }} }}, {draw} }})"), "“k”, “walk”: frames is a whole number from 1 to 64, and not 0"),
        (&format!("sprite.sheet('k', {{ w = 4, h = 4, anims = {{ walk = {{ fps = 4 }} }}, {draw} }})"), "“k”, “walk”: frames is a whole number from 1 to 64, and not nothing"),
        (&format!("sprite.sheet('k', {{ w = 4, h = 4, anims = {{ walk = {{ frames = 2, fps = 0 }} }}, {draw} }})"), "“k”, “walk”: fps is how many frames are shown in a second, a number up to 60"),
        (&format!("sprite.sheet('k', {{ w = 4, h = 4, anims = {{ walk = {{ frames = 2, loop = 0 }} }}, {draw} }})"), "“k”, “walk”: loop is true, or false for what plays once and stays on its last frame, and not 0"),
        (&format!("sprite.sheet('k', {{ w = 512, h = 512, dirs = 2, anims = {{ a = {{ frames = 64 }} }}, {draw} }})"), "“k” is too large: frames of 512 × 512 pixels, 64 of them, 2 sides, are 33 million pixels, and all pictures a game makes have 16 million together"),
        ("sprite.sheet('k', { w = 4, h = 4, draw = function() sprite.sheet('l', {}) end })", "“l” is asked for while a frame of another sprite is drawn"),
    ] {
        let why = refused(call);
        assert!(why.contains(words) && why.contains("sprite.sheet: ") && why.contains("main.lua:1"), "{call}\n  {why}");
    }
}

// An error in the maker's own draw keeps its place, and says which frame it was.
#[test]
fn an_error_in_draw_says_where_and_in_which_frame() {
    let why = refused("sprite.sheet('k', { w = 4, h = 4, dirs = 2, anims = { walk = { frames = 4 } }, draw = function(f)\n  if f.frame == 3 then gfx.nothing() end\nend })");
    assert!(why.starts_with("scripts/main.lua:2: ") && why.contains("(while sprite.sheet drew “k”, “walk”, frame 3, dir 0)"), "{why}");
    let why = refused("sprite.sheet('k', { w = 4, h = 4, draw = function(f)\n  while true do end\nend })");
    assert!(why.contains("the script ran too long in one frame (an endless loop?) (scripts/main.lua:2 in “k”, “default”, frame 1)"), "{why}");
}

// Sixty-four sprites and no more; another one of a name that is there goes on.
#[test]
fn there_are_sixty_four_at_most() {
    let rt = game("for i = 1, 64 do sprite.sheet('s' .. i, { w = 1, h = 1, draw = function() gfx.clear('#ff0000') end }) end\nsprite.sheet('s3', { w = 2, h = 1, draw = function() gfx.clear('#ff0000') end })\nprint(pcall(sprite.sheet, 't', { w = 1, h = 1, draw = function() end }))");
    let all = rt.sprites();
    assert_eq!(all.len(), 64);
    assert_eq!((all[2].name.as_str(), all[2].cell), ("s3", [2, 1]), "in the order they were made first");
    assert!(rt.take_log()[0].contains("“t” would be sprite number 65, and 64 are the most"));
}

// Each frame may take what a call of draw() may, so many of them drawn at once do not end what each alone does not; and all
// of one call together have an end.
#[test]
fn many_frames_do_not_use_up_a_calls_budget() {
    let main = |frames: u32, turns: u32| {
        format!(
            "sprite.sheet('s', {{ w = 1, h = 1, anims = {{ a = {{ frames = {frames} }} }}, draw = function() gfx.clear('#ff0000') for i = 1, {turns} do end end }})
             for i = 1, 50000 do end print('done')"
        )
    };
    let load = |main: String| Runtime::load_within(Rc::new(source(&[("main.lua", &main)])), 100_000);
    assert_eq!(load(main(9, 90_000)).expect("each within its own").take_log(), ["done"]);
    let why = load(main(2, 110_000)).err().expect("one frame too long");
    assert!(why.contains("ran too long") && why.contains("“a”, frame 1"), "{why}");
    let why = load(main(64, 90_000)).err().expect("too much together");
    assert!(why.contains("ran too long") && why.contains("“a”, frame 12"), "{why}");
    // what the call has itself is not given back by drawing a sprite
    let why = load("while true do sprite.sheet('s', { w = 1, h = 1, draw = function() gfx.clear('#ff0000') end }) end".into()).err().expect("an endless loop");
    assert!(why.contains("ran too long"), "{why}");
}

// sprite.art is among them, its animations in one size of cell; the game's own sheets are not.
#[test]
fn art_leaves_the_game_too() {
    let rt = game(
        r##"sprite.art("bug", { idle = { { "a" } }, fly = { { "aaa", "a.a" }, { "a.a", "aaa" } } }, { a = "#ff0000" })
        sprite.sheet("s", { w = 2, h = 2, draw = function() gfx.clear("#00ff00") end })"##,
    );
    let all = rt.sprites();
    assert_eq!(all.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["bug", "s"]);
    let bug = &all[0];
    assert_eq!((bug.cell, bug.dirs, bug.anims.len()), ([3, 2], 1, 2));
    let fly = shown(bug, "fly");
    assert_eq!(fly.len(), 10);
    assert_eq!(shown(bug, "idle"), [(bug.anchor[0] as u32, bug.anchor[1] as u32, 0xff0000)], "it stands on the same place");
}

// The bytes a page gets, and the files of `--sprites`: the same pictures, and names that are safe as files'.
#[test]
fn the_block_and_the_files() {
    let rt = game(
        r##"local function one(name) sprite.sheet(name, { w = 3, h = 2, anims = { ["a b"] = { frames = 2, fps = 7.5 } }, draw = function(f) gfx.pixel(f.frame, 0, "#ff0000") end }) end
        one("../x") one("..?x") one("Ritter ü")"##,
    );
    let all = rt.sprites();
    let bytes = block(&all);
    let n = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    assert_eq!(n(0), bytes.len() - 4);
    let told: serde_json::Value = serde_json::from_slice(&bytes[8..8 + n(4)]).unwrap();
    assert_eq!(told["sprites"][0]["name"], "../x");
    assert_eq!(told["sprites"][0]["cell"], serde_json::json!([3, 2]));
    assert_eq!(told["sprites"][0]["anchor"], serde_json::json!([1, 1]));
    let anim = &told["sprites"][1]["anims"][0];
    let files = files(&all);
    let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["sprites.json", "___x.a_b.png", "___x.a_b-2.png", "Ritter__.a_b.png"]);
    let (at, size) = (anim["at"].as_u64().unwrap() as usize, anim["size"].as_u64().unwrap() as usize);
    assert_eq!(&bytes[8 + n(4) + at..][..size], &files[2].1[..]);
    let mut anim = anim.as_object().unwrap().clone();
    (anim.remove("at"), anim.remove("size"));
    anim.insert("file".into(), "___x.a_b-2.png".into());
    let written: serde_json::Value = serde_json::from_slice(&files[0].1).unwrap();
    assert_eq!(written["sprites"][1]["anims"][0], serde_json::Value::Object(anim));
    assert_eq!(block(&[]), [&18u32.to_le_bytes()[..], &14u32.to_le_bytes(), br#"{"sprites":[]}"#].concat()[..], "none is an empty list");
}

const TWO: &str = r##"
sprite.sheet("ball", { w = 8, h = 8, anims = { idle = { frames = 1 }, spin = { frames = 2, fps = 2, loop = false } },
  draw = function(f) gfx.rect(0, 0, 8, 8, f.anim == "idle" and "#ff0000" or f.frame == 1 and "#00ff00" or "#0000ff") end })
sprite.sheet("eye", { w = 8, h = 8, dirs = 4, draw = function(f) gfx.rect(0, 0, 8, 8, ({ [0] = "#00ffff", "#ff00ff", "#ffff00", "#ffffff" })[f.dir]) end })"##;

/// The game of nothing but these sprites, a step with these keys, and the colours that are in the picture.
struct Show(Runtime);

impl Show {
    fn of(scripts: &[(&str, &str)]) -> Show {
        let mut s = Show(load(scripts).expect("loads"));
        s.press(&[], 0.01);
        s
    }

    fn press(&mut self, keys: &[&str], dt: f32) -> Vec<u32> {
        let mut input = Input::default();
        keys.iter().for_each(|k| input.key_down(k));
        self.0.step(dt, &input);
        assert_eq!(self.0.error, None);
        let mut f = Frame::new(96, 64);
        self.0.render(&mut f);
        let strong = [0xff0000, 0x00ff00, 0x0000ff, 0x00ffff, 0xff00ff, 0xffff00, 0xffffff];
        strong.into_iter().filter(|c| f.px.contains(c)).collect()
    }
}

// A game that has sprites and no main.lua shows them: side by side, turned with left and right, one animation after the
// other with up, down and the action key.
#[test]
fn a_game_of_nothing_but_sprites_shows_them() {
    let mut show = Show::of(&[("sprites.lua", TWO)]);
    assert_eq!(show.0.take_log(), Vec::<String>::new());
    assert_eq!(show.press(&[], 0.01), [0xff0000, 0x00ffff], "both");
    assert_eq!(show.press(&["right"], 0.01), [0xff0000, 0xff00ff], "the one with sides turns");
    assert_eq!(show.press(&["left"], 0.01), [0xff0000, 0x00ffff]);
    assert_eq!(show.press(&["down"], 0.01), [0x00ff00, 0x00ffff], "the next animation");
    assert_eq!(show.press(&[], 0.6), [0x0000ff, 0x00ffff], "it runs");
    show.press(&[], 0.5);
    show.press(&[], 0.5);
    assert_eq!(show.press(&[], 0.01), [0x00ff00, 0x00ffff], "what plays once is shown again");
    assert_eq!(show.press(&["up"], 0.01), [0xff0000, 0x00ffff]);
}

// It stands wherever nothing was written into main.lua yet, does without a game.json, and is the page's way to the sprites.
// A game that has begun is itself, and its sprites are there without being asked for.
#[test]
fn sprites_alone_or_with_a_game() {
    let starter = "-- The game.\n\nfunction init()\nend\n\nfunction update(dt)\nend\n\nfunction draw()\nend\n";
    assert_eq!(Show::of(&[("sprites.lua", TWO), ("main.lua", starter)]).press(&[], 0.01), [0xff0000, 0x00ffff]);
    let mut alone = source(&[("sprites.lua", TWO)]);
    alone.0.remove("game.json");
    assert_eq!(Runtime::load(Rc::new(alone)).expect("loads").sprites().len(), 2);
    for main in ["function init() sprite.new('ball', 40, 40) end", "require('sprites')\nsprite.new('ball', 40, 40)"] {
        let mut s = Show::of(&[("sprites.lua", TWO), ("main.lua", main)]);
        assert_eq!(s.press(&[], 0.01), [0xff0000], "{main}");
        assert_eq!(s.0.sprites().len(), 2);
    }
    // a script of that name from before sprite.sheet waits to be asked
    assert_eq!(load(&[("sprites.lua", "print('here')"), ("main.lua", "x = 1")]).unwrap().take_log(), Vec::<String>::new());
    // made at the head of main.lua before they are there: the words say what to do
    let why = load(&[("sprites.lua", TWO), ("main.lua", "sprite.new('ball', 1, 1)")]).err().expect("not there yet");
    assert!(why.contains("there is no asset “ball”") && why.contains("require(\"sprites\")"), "{why}");
}

// Without either script it says what it said before; an empty sprites.lua, or a broken one, says what is the matter.
#[test]
fn without_sprites_a_missing_main_is_said_as_before() {
    let mut none = source(&[]);
    let why = Runtime::load(Rc::new(none.clone())).err().expect("no script");
    assert!(why.contains("main.lua") && !why.contains("sprites"), "{why}");
    none.0.clear();
    assert!(Runtime::load(Rc::new(none)).err().expect("nothing at all").contains("game.json"));
    let empty = Show::of(&[("sprites.lua", "-- soon\n")]);
    assert!(empty.0.take_log()[0].contains("sprites.lua makes no sprite yet"));
    let why = load(&[("sprites.lua", "\nsprite.sheet('k', { w = 4 })")]).err().expect("broken");
    assert!(why.contains("sprites.lua:2") && why.contains("“k” has no h"), "{why}");
}

// Many sprites, long names and one larger than the screen: nothing runs out of the picture, and what does not fit is on
// another page.
#[test]
fn the_show_holds_many_and_large_ones() {
    let many = r##"for i = 1, 40 do sprite.sheet("a sprite with quite a long name " .. i, { w = 16, h = 16, draw = function() gfx.clear(i > 30 and "#00ff00" or "#ff0000") end }) end
    sprite.sheet("large", { w = 300, h = 200, draw = function() gfx.clear("#0000ff") end })"##;
    let mut show = Show::of(&[("sprites.lua", many)]);
    let mut seen = show.press(&[], 0.01);
    assert_eq!(seen, [0xff0000]);
    for _ in 0..60 {
        show.press(&[], 0.01);
        seen.extend(show.press(&["x"], 0.01));
    }
    assert!(seen.contains(&0x00ff00) && seen.contains(&0x0000ff), "{seen:x?}");
}

// The figure of the reference is what every AI begins from: it draws without a word in the log.
#[test]
fn the_figure_of_the_reference_draws() {
    let md = include_str!("../../../docs/lua.md");
    let code = md.split("```lua\n").find(|c| c.starts_with("-- scripts/sprites.lua\n")).expect("the example").split("```").next().unwrap();
    let show = Show::of(&[("sprites.lua", code)]);
    assert_eq!(show.0.take_log(), Vec::<String>::new());
    let all = show.0.sprites();
    assert_eq!((all.len(), all[0].dirs), (1, 4));
    // every frame has something in it, and its feet are on the ground: the row of the anchor
    for a in &all[0].anims {
        let on: Vec<_> = shown(&all[0], &a.name).iter().map(|p| (p.0 / 28, p.1 / 28, p.1 % 28)).collect();
        for (side, k) in (0..4).flat_map(|s| (0..a.frames).map(move |k| (s, k))) {
            assert!(on.contains(&(k, side, 26)), "{}, side {side}, frame {}", a.name, k + 1);
        }
    }
}

/// The one drawn on the grid: nothing in the log, its feet on the ground, and clean from near: hardly a pixel stands alone.
#[test]
fn the_scout_of_the_reference_is_clean() {
    let md = include_str!("../../../docs/lua.md");
    let code = md.split("```lua\n").filter(|c| c.starts_with("-- scripts/sprites.lua\n")).nth(1).expect("the example on the grid").split("```").next().unwrap();
    let show = Show::of(&[("sprites.lua", code)]);
    assert_eq!(show.0.take_log(), Vec::<String>::new());
    let all = show.0.sprites();
    assert_eq!((all.len(), all[0].dirs), (1, 4));
    for a in &all[0].anims {
        let on: Vec<_> = shown(&all[0], &a.name).iter().map(|p| (p.0 / 24, p.1 / 30, p.1 % 30)).collect();
        for (side, k) in (0..4).flat_map(|s| (0..a.frames).map(move |k| (s, k))) {
            assert!(on.contains(&(k, side, 28)), "{}, side {side}, frame {}: off the ground", a.name, k + 1);
        }
    }
}

/// What recipes.grid reckons: rows from dark to light, shapes joined and cut, single pixels taken in and counted, one line
/// round everything, a drawing as letters that says the same.
#[test]
fn a_drawing_on_the_grid_is_clean() {
    let mut rt = game(
        r##"
        local grid = require("recipes.grid")
        function init()
          local r = grid.ramp("#3c6cd0")
          assert(#r == 5 and r[4] == "#3c6cd0")
          local c = grid.canvas(20, 20)
          local round, hole = c:oval(10, 10, 7, 7), c:box(8, 8, 4, 4)
          assert(round:has(10, 4) and not round:has(1, 1) and not (round - hole):has(9, 9) and (round * hole):has(9, 9))
          c:fill(round, r)
          assert(c:colour(10, 3) == r[1] and c:colour(8, 8) ~= r[1] and c:colour(0, 0) == nil)
          -- a pixel alone among others of its row is taken in, and counted while it is there
          c:fill(round, r, { level = 4, line = false })
          c:put(10, 10, { "x" }, { x = { r, 2 } })
          local share, where = c:alone()
          assert(#where == 1 and where[1][1] == 10 and share > 0 and share < 1)
          c:tidy()
          assert(c:alone() == 0 and c:colour(10, 10) == r[4])
          c:outline()
          assert(c:colour(10, 3) == r[1] and c:colour(10, 10) == r[4])
          -- a line has no doubled corners: no three of its pixels stand round a corner
          local line = c:stroke({ { 2, 2 }, { 17, 9 } }, true)
          line:each(function(x, y) assert(not ((line:has(x + 1, y) or line:has(x - 1, y)) and (line:has(x, y + 1) or line:has(x, y - 1)))) end)
          -- laid from the other side, and written down as letters
          local b = grid.canvas(20, 20)
          b:put(2, 3, { "ab" }, { a = "#ff0000", b = "#00ff00" })
          local d = grid.canvas(20, 20)
          d:lay(b, 0, 0, true)
          assert(d:colour(17, 3) == "#ff0000" and d:colour(16, 3) == "#00ff00")
          local rows, colours = d:art()
          assert(#rows == 20 and rows[1] == (".") :rep(20) and colours[rows[4]:sub(18, 18)] == "#ff0000")
          for _, f in ipairs { grid.egg(10, 10, 6, 6), grid.pillar(10, 6), grid.puff(round, 4) } do assert(f(7, 7) > f(13, 13)) end
          assert(#c:blob { { 4, 4 }, { 12, 4 }, { 12, 12 }, { 4, 12 } }:shrink():grow():edge() >= 0 and c:strand { { 3, 3, 2 }, { 9, 9, 1 } }:move(1, 0):has(4, 3))
          c:tint(c:of(r), 3) c:shade(c:painted():side(-1, 0), 1) c:wipe(hole)
          assert(c:colour(9, 9) == nil and c:colour(10, 5) == r[3])
          print("all of it")
        end
        "##,
    );
    rt.step(1.0 / 60.0, &Input::default());
    assert_eq!(rt.take_log(), vec!["all of it".to_string()], "{:?}", rt.error);
}

/// The larger one, built of the parts of recipes.figure: nothing in the log, nothing cut off, and in the walk the foot
/// that stands goes back evenly under the body.
#[test]
fn the_knight_of_the_reference_draws() {
    let md = include_str!("../../../docs/lua.md");
    let code = md.split("```lua\n").filter(|c| c.starts_with("-- scripts/sprites.lua\n")).nth(2).expect("the second example").split("```").next().unwrap();
    let show = Show::of(&[("sprites.lua", code)]);
    assert_eq!(show.0.take_log(), Vec::<String>::new());
    let all = show.0.sprites();
    assert_eq!((all.len(), all[0].dirs), (1, 2));
    for a in &all[0].anims {
        let on: Vec<_> = shown(&all[0], &a.name).iter().map(|p| (p.0 / 80, p.1 / 52, p.1 % 52)).collect();
        for (side, k) in (0..2).flat_map(|s| (0..a.frames).map(move |k| (s, k))) {
            assert!(on.contains(&(k, side, 49)) || on.contains(&(k, side, 50)), "{}, side {side}, frame {}: off the ground", a.name, k + 1);
        }
    }
}

/// What recipes.figure reckons: five tones that grow darker, a knee as far from the hip as from the foot, a foot that is too
/// far away brought into reach, steps without a slide.
#[test]
fn the_parts_of_a_figure_hold_together() {
    let mut rt = game(
        r##"
        local F = require("recipes.figure")
        local function far(a, b, c, d) return math.sqrt((a - c) ^ 2 + (b - d) ^ 2) end
        function init()
          local r = F.ramp("#3c6cd0")
          assert(#r == 5 and r[3] == "#3c6cd0", r[3])
          local function sum(c) return tonumber(c:sub(2, 3), 16) + tonumber(c:sub(4, 5), 16) + tonumber(c:sub(6, 7), 16) end
          for i = 2, 5 do assert(sum(r[i]) < sum(r[i - 1]), "tone " .. i) end
          local kx, ky, fx, fy = F.joint(10, 10, 12, 18, 6)
          assert(math.abs(far(10, 10, kx, ky) - 6) < 0.01 and math.abs(far(kx, ky, 12, 18) - 6) < 0.01 and kx > 11 and fx == 12 and fy == 18)
          assert(F.joint(10, 10, 12, 18, 6, -1) < 11)
          kx, ky, fx, fy = F.joint(10, 10, 10, 40, 6)
          assert(fy > 21.9 and fy < 22, fy)
          local a, b, c = F.step(0, 8, 5), F.step(0.125, 8, 5), F.step(0.25, 8, 5)
          assert(a == 8 and math.abs((a - b) - (b - c)) < 0.001)
          local x, up = F.step(0.75, 8, 5)
          assert(math.abs(x) < 0.001 and math.abs(up + 5) < 0.001)
          print("all of it")
        end
        "##,
    );
    rt.step(1.0 / 60.0, &Input::default());
    assert_eq!(rt.take_log(), vec!["all of it".to_string()], "{:?}", rt.error);
}
