//! A picture that knows how near each of its pixels is (gfx.depth) and the sheets of inks its faces are painted with
//! (gfx.inks), from Lua.

use pxs_runtime::{Frame, Input, MemSource, Runtime};
use std::rc::Rc;

fn game(main: &str) -> Runtime {
    let mut m = MemSource::default();
    m.0.insert("game.json".into(), br##"{"name":"Depth","width":64,"height":64,"background":"#000000"}"##.to_vec());
    m.0.insert("scripts/main.lua".into(), main.as_bytes().to_vec());
    Runtime::load(Rc::new(m)).expect("loads")
}

/// Runs init and one step; what it printed.
fn run(main: &str) -> Vec<String> {
    let mut rt = game(main);
    rt.step(1.0 / 60.0, &Input::default());
    assert_eq!(rt.error, None);
    rt.take_log()
}

fn fails(main: &str) -> String {
    let mut rt = game(main);
    rt.step(1.0 / 60.0, &Input::default());
    rt.error.clone().expect("an error")
}

/// A floor of material 1 and on it a block of material 2, 8 wide, 8 deep and 10 high, its corner at 0, 0.
const BLOCK: &str = r#"
function floor(d) d:begin(0) d:face({-20, 0, -20}, {1, 0, 0}, {0, 0, 1}, 40, 40, 9) end
function block(d, n, x, z, m)
  d:begin(n, x, 0, z)
  d:face({0, 10, 0}, {1, 0, 0}, {0, 0, 1}, 8, 8, m * 8 + 1, -1)
  d:face({0, 0, 8}, {1, 0, 0}, {0, 1, 0}, 8, 10, m * 8 + 1, 0)
  d:face({8, 0, 8}, {0, 0, -1}, {0, 1, 0}, 8, 10, m * 8 + 1, 1)
end
d = gfx.depth(64, 64)
d:origin(32, 32)
function at(x, y, z) local px, py = d:place(x, y, z) return d:get(px, py) end
"#;

#[test]
fn the_nearer_covers_the_further_whatever_the_order() {
    let out = run(&format!(
        "{BLOCK}
        function shown() local t = {{}} for y = 0, 63 do for x = 0, 63 do t[#t + 1] = (d:get(x, y)) end end return table.concat(t, ' ') end
        function init()
          floor(d) block(d, 1, 0, 0, 2) block(d, 2, 5, 9, 3)
          local a = shown()
          d:clear() block(d, 2, 5, 9, 3) block(d, 1, 0, 0, 2) floor(d)
          print(a == shown())
          print((at(4, 10, 4)), (at(0.5, 8, 8)), (at(8, 5, 4)))  -- the top is lit, the south its own tone, the east in shade
          print(select(3, at(4, 10, 4)), select(3, at(-15, 0, 15)), (d:get(0, 0)), (d:get(-1, 900)))
        end"
    ));
    assert_eq!(out, ["true", "16\t17\t18", "1\t0\t0\t0"]);
}

#[test]
fn a_line_lies_on_the_ground_round_a_thing_and_on_its_shaded_edge() {
    let out = run(&format!(
        "{BLOCK}
        function init()
          floor(d) block(d, 1, 0, 0, 2) d:lines()
          local round, edge, other = 0, 0, 0
          for y = 0, 63 do for x = 0, 63 do
            local ink, near, thing = d:get(x, y)
            if ink == 20 and thing == 0 then round = round + 1 elseif ink == 19 and thing == 1 then edge = edge + 1
            elseif ink % 8 > 2 then other = other + 1 end
          end end
          print(round > 30, edge > 10, other)
        end"
    ));
    assert_eq!(out, ["true\ttrue\t0"]);
}

#[test]
fn a_thing_drawn_once_and_set_in_is_the_thing_drawn_there() {
    let out = run(&format!(
        "{BLOCK}
        function init()
          floor(d) block(d, 3, 4, 2, 2) d:lines()
          local other = gfx.depth(64, 64)
          other:origin(32, 32)
          block(other, 1, 0, 0, 2)
          local e = gfx.depth(64, 64)
          e:origin(32, 32)
          floor(e) e:begin(3) e:set(other, 4 - 2, (4 + 2) / 2, 4 + 2) e:lines()
          local differ = 0
          for y = 0, 63 do for x = 0, 63 do
            local a, na, ta = d:get(x, y) local b, nb, tb = e:get(x, y)
            if a ~= b or na ~= nb or ta ~= tb then differ = differ + 1 end
          end end
          print(differ)
          other:settle()
          local copy = gfx.depth(20, 20)
          copy:paste(e, -20, -20)
          print((copy:get(5, 5)) == (e:get(25, 25)), select(2, copy:get(5, 5)) == select(2, e:get(25, 25)))
        end"
    ));
    assert_eq!(out, ["0", "true\ttrue"]);
}

#[test]
fn sheets_rules_and_slices_paint() {
    let out = run(&format!(
        "{BLOCK}
        function init()
          local s = gfx.inks(4, 4)
          s:fill(0, 0, 4, 4, 9) s:put(1, 2, 17) s:put(9, 9, 1)
          s:fill(2, 0, 2, 1, function(u, v) return 25 + u end)
          print(s:get(1, 2), s(2, 0), s:get(3, 0), s:get(-1, 0), s.w)
          local t = gfx.inks(4, 4, {{ 33, 0, 41 }})
          s:paste(t, 1, 1) print(s:get(1, 1), s:get(2, 1), s:get(3, 1))
          d:begin(1) d:face({{0, 0, 0}}, {{1, 0, 0}}, {{0, 1, 0}}, 4, 4, s)
          print((at(1.5, 2.5, 0)))
          local asked = 0
          d:clear() d:begin(1) d:slice(0, 0, 0, 6, function(nx, ny) asked = asked + 1 return nx < 0 and 9 or 0 end)
          print(asked > 40, (d:get(29, 32)), (d:get(35, 32)))
          d:clear() d:ceiling(5) block(d, 1, 0, 0, 2) print((at(4, 3, 8)), (at(4, 9, 8)))
        end"
    ));
    assert_eq!(out, ["17\t25\t26\t0\t4", "33\t9\t41", "17", "true\t9\t0", "17\t0"]);
}

#[test]
fn a_face_in_columns_is_the_face_drawn_at_once() {
    let out = run(&format!(
        "{BLOCK}
        local function look()
          d:lines(0)
          local all = {{}}
          for y = 0, 63 do for x = 0, 63 do local ink, near = d:get(x, y) all[#all + 1] = ink .. ':' .. near end end
          return table.concat(all, ' ')
        end
        local function roof(x0, x1)
          d:face({{0, 12, 0}}, {{1, 0.5, 0}}, {{0, 0, 1}}, 17, 23, function(u, v) return 17 + (u + v) % 3 end, 1, x0, x1)
        end
        function init()
          d:clear() block(d, 1, 0, 0, 2) roof() d:face({{4, 20, 4}}, {{1, 0, 0}}, {{0, 0, 1}}, 9, 9, 33) local once = look()
          d:clear() block(d, 1, 0, 0, 2) for x = 0, 63, 5 do roof(x, x + 5) end d:face({{4, 20, 4}}, {{1, 0, 0}}, {{0, 0, 1}}, 9, 9, 33)
          print(look() == once)
          d:clear() block(d, 1, 0, 0, 2) roof(0, 30) d:face({{4, 20, 4}}, {{1, 0, 0}}, {{0, 0, 1}}, 9, 9, 33) print(look() == once)
        end"
    ));
    assert_eq!(out, ["true", "false"]);
}

#[test]
fn it_is_shown_in_colours_and_a_picture_stands_in_it() {
    let mut rt = game(&format!(
        "{BLOCK}
        function init()
          floor(d) block(d, 1, 0, 0, 2)
          img = gfx.canvas(64, 64)
          local colours = {{}}
          for k = 0, 40 do colours[k + 1] = 0x000100 * k end
          d:show(img, colours)
          local man = gfx.art({{ 'r', 'r' }}, {{ r = '#ff0000' }})
          -- one behind the block and one before it, by how near they stand
          local x, y = d:place(3, 0, -4)
          d:stand(img, man, x, y - 2, -1)
          x, y = d:place(3, 0, 14)
          d:stand(img, man, x, y - 2, 17)
        end
        function draw() gfx.draw(img, 0, 0) end"
    ));
    rt.step(1.0 / 60.0, &Input::default());
    let mut f = Frame::new(64, 64);
    rt.render(&mut f);
    assert_eq!(rt.error, None);
    let red = f.px.iter().filter(|p| **p == 0xff0000).count();
    assert_eq!(red, 2, "only the one before the block shows");
    let lit = f.px.iter().filter(|p| **p == 16 << 8).count();
    assert!(lit > 50, "the block's top in the colour of its ink: {lit}");
}

#[test]
fn it_counts_among_the_images_and_says_what_is_wrong() {
    // (a settled picture gives back what its pieces took)
    let out = run(
        "function init()
           for i = 1, 12 do local d = gfx.depth(600, 600) d:settle() keep = keep or {} keep[i] = d end
           print(#keep)
           collectgarbage()
         end",
    );
    assert_eq!(out, ["12"]);
    let e = fails("function init() t = {} for i = 1, 40 do t[i] = gfx.depth(1000, 1000) end end");
    assert!(e.contains("gfx.depth") && e.contains("16 M"), "{e}");
    let e = fails("function init() gfx.depth(0, 5) end");
    assert!(e.contains("is no size"), "{e}");
    let e = fails("function init() local d = gfx.depth(4, 4) d:face({0,0,0}, {1,0,0}, {0,0,1}, 4, 4, 'red') end");
    assert!(e.contains("depth:face: the fill is an ink"), "{e}");
}
