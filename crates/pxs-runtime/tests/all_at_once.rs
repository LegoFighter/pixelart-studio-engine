//! `pixelcore.all` works the turns of a loop out side by side, and nobody may be able to tell: each of these small
//! pictures is drawn once that way and once by a plain loop, and has to be the same to the last byte, picture after
//! picture. What cannot be done side by side has to be left to Lua, with the same picture and the same mistakes.

use pxs_runtime::pixelcore::{left_to_lua, one_by_one};
use pxs_runtime::{Frame, Input, MemSource, Runtime};
use std::rc::Rc;

const W: u32 = 320;
const H: u32 = 24;
const PICTURES: usize = 3;

/// What a game draws whose `paint(s, t)` is this, and the mistake it stops with.
fn pictures(paint: &str, plain: bool) -> (Vec<Vec<u32>>, Option<String>) {
    one_by_one(plain);
    let main = format!(
        r##"local pc = require("pixelcore")
        local floor, ceil, abs, min, max, sqrt, fmod = math.floor, math.ceil, math.abs, math.min, math.max, math.sqrt, math.fmod
        local PAL = pc.makePalette({{ night = "#141833", dusk = "#3a2f66", glow = "#f2875c", spark = "#ffe27a", ice = "#9fc7ff80" }})
        local INKS = {{ PAL.night, PAL.dusk, PAL.glow, PAL.spark, PAL.ice }}
        local s, t = pc.surface({W}, {H}), 0
        {paint}
        function update() t = t + 1 end
        function draw() s:clear(PAL.night) paint(s, t) gfx.draw(s:image(), 0, 0) end"##
    );
    let mut m = MemSource::default();
    m.0.insert("game.json".into(), format!(r##"{{"name":"Small","width":{W},"height":{H},"background":"#ff00ff"}}"##).into_bytes());
    m.0.insert("scripts/main.lua".into(), main.into_bytes());
    let mut rt = Runtime::load(Rc::new(m)).unwrap();
    let mut all = vec![];
    for _ in 0..PICTURES {
        rt.step(1.0 / 60.0, &Input::default());
        let mut f = Frame::new(W, H);
        rt.render(&mut f);
        all.push(f.px.to_vec());
    }
    one_by_one(false);
    (all, rt.error.clone())
}

/// Both ways: what was left to Lua, and the mistake.
fn both(what: &str, paint: &str) -> (Vec<String>, Option<String>) {
    let loops = pictures(paint, true);
    left_to_lua();
    let side = pictures(paint, false);
    let left = left_to_lua();
    assert_eq!(side.1, loops.1, "{what}: another mistake");
    for (i, (a, b)) in side.0.iter().zip(&loops.0).enumerate() {
        if let Some(at) = (0..a.len()).find(|&k| a[k] != b[k]) {
            let (x, y) = (at % W as usize, at / W as usize);
            panic!("{what}: picture {i} has {:08x} at {x}, {y}, a plain loop {:08x}", a[at], b[at]);
        }
    }
    if side.1.is_none() {
        let night = loops.0[0][0];
        assert!(loops.0.iter().flatten().any(|&p| p != night), "{what}: nothing is drawn");
    }
    (left, side.1)
}

fn done(what: &str, paint: &str) {
    let (left, error) = both(what, paint);
    assert_eq!(error, None, "{what}");
    assert!(left.is_empty(), "{what}: left to Lua: {left:?}");
}

fn left(what: &str, why: &str, paint: &str) {
    let (left, _) = both(what, paint);
    assert!(left.iter().any(|l| l.contains(why)), "{what}: left to Lua because of {left:?}");
}

/// A row for each y, `one(x, y, t)` a dot of it.
fn rows(before: &str, body: &str) -> String {
    format!("{before}\nfunction paint(s, t)\nfor y = 0, {H} - 1 do\npc.all(0, {W} - 1, function(x)\n{body}\nend)\nend\nend")
}

#[test]
fn turns_that_part_and_meet_again() {
    done("one after the other", &rows("", "s:px(x, y, (x + y + t) % 3 == 0 and PAL.spark or PAL.dusk)"));
    done(
        "ifs in ifs, and some that leave",
        &rows(
            "",
            "local h = pc.hash2d(x, y, t)
            if h > 0.9 then return end
            local col = PAL.dusk
            if x < 100 then
              if h > 0.5 then col = PAL.glow elseif h > 0.3 then return else col = PAL.ice end
            elseif x > 200 and y > 10 or h < 0.05 then
              col = not (h > 0.4) and PAL.spark or nil
            end
            if col == nil then s:blendPx(x, y, PAL.ice, h) return end
            s:px(x, y, col)",
        ),
    );
    done(
        "loops some leave earlier",
        &rows(
            "",
            "local n, z, w = 0, 0.0, 0.0
            while n < 40 do
              z, w = z * z - w * w + (x - 200) / 90, 2 * z * w + (y - 12) / 20
              if z * z + w * w > 4 then break end
              n = n + 1
            end
            for i = 1, 6 do
              if (x + i) % 5 == t % 5 then goto continue end
              if i * 60 > x then break end
              n = n + i
              ::continue::
            end
            repeat n = n - 7 until n < 5
            s:px(x, y, INKS[max(1, min(5, n + 3))])",
        ),
    );
    done("a loop that goes down, and one with fractions", &rows("", "local n = 0 for i = x % 9, 0, -2 do n = n + i end for i = 0, y / 40, 0.25 do n = n + i end s:addPx(x, y, PAL.glow, n / 30)"));
}

#[test]
fn numbers_come_out_as_luas() {
    let body = |of: &str| format!("local a, b = (x - 160) / 7, (y - 20.5) / 3 + t\nlocal i, k = x - 160, y - 20\nlocal v = {of}\ns:px(x, y, {{ floor(v) % 256, floor(v * 256) % 256, floor(v * 65536 + v / 0x8000000) % 256, 255 }})");
    for of in [
        "a + b", "a - b", "a * b", "a / b", "a % b", "a // b", "i + k", "i - k", "i * k", "k == 0 and 0 or i // k", "k == 0 and 0 or i % k", "i / 8", "i % 8", "i // 8", "-i", "-a",
        "i & 7", "i | k", "i ~ k", "~i", "i << 3", "i >> 60", "(i & 0xffff) >> 2", "a ^ 2", "3 - a", "5 // (abs(k) + 1)",
        "floor(a) + ceil(b)", "abs(a) + abs(i)", "sqrt(abs(a))", "fmod(a, 3)", "fmod(i, 7)", "min(a, b, 3)", "max(i, k)", "min(i, 5) / 2",
        "pc.sin(a) + pc.cos(b)", "pc.atan2(b, a)", "pc.hypot(a, b)", "pc.exp(b / 9)", "pc.log(abs(a) + 1)", "pc.pow(abs(a), 1.5)", "pc.tan(b)", "pc.asin(k / 20) - pc.acos(k / 20)",
        "pc.round(a) + pc.round(b)", "pc.int(a * 1e9)", "pc.shl(i, 27)", "pc.shr(i, 3)", "pc.imul(i * 7919, k * 104729)", "pc.fround(a * b)", "pc.hash2d(i, k, t)",
        "(a > b and 1 or 0) + (a == i and 2 or 0) + (i ~= k and 4 or 0) + (i <= k and 8 or 0) + (3 >= a and 16 or 0)",
        "(#INKS + i) * 0.5",
    ] {
        done(of, &rows("", &body(of)));
    }
}

#[test]
fn functions_tables_and_colours_of_each_turn() {
    done(
        "functions, some made in the turn, with several values",
        &rows(
            "local function spread(v, n) if n == 0 then return v, 1 end local a, b = spread(v / 2, n - 1) return a + 1, b * 2 end
            local function shade(k) return k > 0.5 and PAL.glow or PAL.dusk end",
            "local a, b = spread(x, 3)
            local function here(d) return (a + d) % 9 / 9 * (b / 8) end
            local more = function(d) return here(d) + here(d + y) end
            s:px(x, y, shade(more(t)))",
        ),
    );
    done(
        "tables of each turn's own",
        &rows(
            "",
            "local p = { x = x / 40, y = y / 9, near = false }
            p.x = p.x + t
            if p.x % 2 < 1 then p.near = true p.tint = PAL.spark end
            local c = { floor(p.x * 9) % 256, p.near and 200 or 20, y * 6, 255 }
            if x % 3 == 0 then c[2] = 90 end
            s:px(x, y, p.tint and pc.mixColor(c, p.tint, 0.4) or c)",
        ),
    );
    done(
        "lists of the game, their things and their fields",
        &rows(
            "local lights = { { x = 40, y = 9, r = 30, kind = \"lamp\" }, { x = 150, y = 30, r = 44, kind = \"star\" }, { x = 260, y = 5, r = 25, kind = \"lamp\" } }
            local grain = {} for i = 1, 16 do grain[i] = i * 7 % 16 / 16 end
            local names = { \"lamp\", \"star\", \"none\" }",
            "local sum = 0
            for i, l in ipairs(lights) do
              local d = pc.hypot(x - l.x, y - l.y)
              if d < l.r and l.kind ~= \"none\" then sum = sum + (1 - d / l.r) * (l.kind == \"star\" and 2 or 1) end
            end
            for i = 1, #lights do if lights[i].x == x then sum = 3 end end
            local l = lights[x % 3 + 1]
            if l.kind == names[(y + t) % 3 + 1] then sum = sum + 0.2 end
            local r, g = table.unpack(INKS[x % 5 + 1])
            if sum > grain[(y & 3) * 4 + (x & 3) + 1] then s:px(x, y, { r, g, min(255, floor(sum * 90)), 255 }) end",
        ),
    );
    done(
        "a class",
        &rows(
            "local Wave = {} Wave.__index = Wave
            function Wave:at(x) return self.high * pc.sin(x * self.long + self.phase) end
            local w = setmetatable({ high = 12, long = 0.05, phase = 0 }, Wave)",
            "local h = w:at(x + t) if y > 12 + h then s:px(x, y, PAL.ice) end",
        ),
    );
}

#[test]
fn what_is_written() {
    done(
        "a list, each turn a place of its own",
        &format!(
            "local light = pc.fill({W} * {H}, 0)
            function paint(s, t)
              for y = 0, {H} - 1 do
                pc.all(0, {W} - 1, function(x)
                  local at = y * {W} + x + 1
                  light[at] = light[at] // 2 + (x * y + t) % 5
                  if x > 9 then light[at] = light[at] + 0.5 end
                end)
                for x = 0, {W} - 1 do s:px(x, y, INKS[floor(light[y * {W} + x + 1]) % 5 + 1]) end
              end
            end"
        ),
    );
    done(
        "the bytes of the picture",
        &rows(
            "local other = pc.surface(320, 24) other:ditherGradV(0, 0, 320, 24, INKS)",
            "local from, to = ((y + t) % 24 * 320 + x) * 4, (y * 320 + x) * 4
            local d, o = s.data, other.data
            for k = 1, 3 do d[to + k] = o[from + k] * 0.8 + (k == 1 and 20.5 or 0) end
            if x % 7 == 0 then d[to + 2] = 300 end
            if o[-x] == nil and x % 50 == 0 then d[to + 1] = -4 end",
        ),
    );
    done("rectangles", "function paint(s, t) pc.all(0, 60, function(i) s:rect(i * 5, i % 30, 3, 4 + i % 3, INKS[i % 5 + 1]) s:rectBlend(i * 5 + 3, 0, 1, i, PAL.spark, 0.3) end) end");
    done("an offset and the edges", "function paint(s, t) s:setOffset(t - 3, 2) for y = -4, 28 do pc.all(-20, 340, function(x) s:blendPx(x + 0.5, y - 0.5, INKS[(x + y) % 5 + 1], x / 340) end) end s:setOffset(0, 0) end");
}

#[test]
fn how_the_loop_counts() {
    for (first, last, by) in [("0", "319", "1"), ("0", "319", "7"), ("5", "6", "1"), ("9", "3", "1"), ("300", "2", "-3"), ("-3", "255.7", "1"), ("0", "255", "nil"), ("0", "256", "1"), ("1", "8", "1")] {
        let (left, error) = both(
            &format!("from {first} to {last} by {by}"),
            &format!("function paint(s, t) s:px(0, 0, PAL.spark) pc.all({first}, {last}, function(x) s:px(abs(x), 3 + x % 9, {{ x % 256, 99, x // 256 * 90, 255 }}) end, {by}) end"),
        );
        assert!(left.is_empty() && error.is_none(), "{left:?} {error:?}");
    }
    left("from a half", "whole numbers", "function paint(s, t) pc.all(0.5, 99, function(x) s:px(x, 3, PAL.spark) end) end");
    // a step of 0 is the loop's own mistake
    assert!(pictures("function paint(s, t) pc.all(0, 99, function(x) end, 0) end", false).1.unwrap().contains("step is zero"));
}

/// The outcome is Lua's own, whatever the function does.
#[test]
fn what_is_left_to_lua() {
    left("a list that grows", "grows", &rows("local seen = {}", "s:px(x, y, PAL.glow) seen[#seen + 1] = x if #seen > 5000 then s:px(x, y, PAL.spark) end"));
    left("a sum over all turns", "outside", &rows("local n = 0", "n = n + 1 s:px(x, y, INKS[n // 900 % 5 + 1])"));
    left("a text put together", "", &rows("", "local name = \"ink\" .. x % 5 s:px(x, y, name == \"ink3\" and PAL.spark or PAL.dusk)"));
    left("a table of the game changed", "", &rows("local best = { far = 0 }", "if x * y % 97 > best.far then best.far = x * y % 97 end s:px(x, y, { best.far, 0, 0, 255 })"));
    left("a circle in each turn", "", &rows("", "if x % 40 == 0 then s:circle(x, y, 3, PAL.ice) end"));
    left("numbers past what a float can count", "", &rows("", "local n = (x + 1) * 0x7fffffffffff s:px(x, y, INKS[n % 5 + 1])"));
}

/// A mistake in a turn is found where a plain loop finds it: the turns before it have drawn, those after it have not.
#[test]
fn mistakes_are_the_same() {
    let (left, error) = both("a field of nothing", &rows("", "s:px(x, y, INKS[x > 200 and 9 or 1][1] > 0 and PAL.spark or PAL.glow)"));
    assert!(!left.is_empty() && error.unwrap().contains("main.lua"), "it says where");
    both("text and number", &rows("", "if x == 77 then s:px(x < \"a\", y, PAL.glow) end s:px(x, y, PAL.dusk)"));
    // one that never ends is stopped as any script is
    let (_, error) = pictures("function paint(s, t) pc.all(0, 99, function(x) while x < 200 do s:px(x, 3, PAL.glow) end end) end", false);
    assert!(error.is_some());
}

/// The running sums of a loop, added up one after the other: to the last bit.
#[test]
fn sums_are_added_up_one_by_one() {
    done(
        "sums",
        "local bad = false
        function paint(s, t)
          local list, v = pc.sums(0.1 * t, 1 / 3, 300), 0.1 * t
          for i = 1, 300 do if list[i] ~= v then bad = true end v = v + 1 / 3 end
          s:px(3, 3, (bad or #list ~= 300 or #pc.sums(1, 1, 0) ~= 0) and PAL.glow or PAL.spark)
          pc.all(1, 300, function(i) s:px(i, 5, list[i] % 2 < 1 and PAL.spark or PAL.dusk) end)
          if bad then error(\"the sums differ\") end
        end",
    );
}

/// The floor under a lamp that docs/lua.md shows.
#[test]
fn the_floor_in_the_guide() {
    let md = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/lua.md")).unwrap();
    let floor = md.split("**Dot by dot.**").nth(1).and_then(|c| c.split("```lua\n").nth(1)).and_then(|c| c.split("```").next()).expect("the example");
    // (its picture is higher than the one here)
    let floor = floor.replace("for y = 100, 215 do", "for y = 0, 23 do");
    done("the floor", &format!("local lamp, st = {{ x = 120, y = 14 }}, {{ time = 0 }}\nfunction paint(s, t) st.time = t / 9\n{floor}\nend"));
}

/// A list gets back the very kind of number a loop would have put there: 1 and 1.0 are drawn alike, but a text made of
/// them is not ("level-1"). Each calculation is done with whole numbers, with others and with some of each.
#[test]
fn a_list_gets_the_kind_of_number_a_loop_gives() {
    let values = ["i", "i * 0.5", "i + 0.0", "min(i, 8.5)", "max(i, 8.0)", "ONES[i]", "HALVES[i]", "MIXED[i]", "(i % 2 == 0 and i or i * 1.0)", "-i", "3", "3.0"];
    let sums = ["A", "-A", "A + B", "A - B", "A * B", "A / B", "A // B", "A % B", "A ^ 2", "min(A, B)", "max(A, B)", "min(A, B, 4)", "floor(A)", "ceil(A)", "abs(A)", "sqrt(abs(A))", "fmod(A, B)", "A * 0", "min(A, B) + 1", "max(A, B) * 0.5",
        "pc.round(A)", "pc.hash2d(A, B, 1)", "pc.fround(A)", "pc.hypot(A, B)"];
    let mut kinds = std::collections::BTreeSet::new();
    let mut count = 0;
    for a in values {
        for b in ["i", "7.5", "MIXED[i]", "max(i, 8.0)"] {
            let work: String = sums.iter().enumerate().map(|(k, s)| format!("function(i) local A, B = {a}, {b} OUT[{k} * 40 + i] = {} end, ", s.replace('A', "(A)").replace('B', "(B)"))).collect();
            let main = format!(
                r##"local pc = require("pixelcore")
                local floor, ceil, abs, min, max, sqrt, fmod = math.floor, math.ceil, math.abs, math.min, math.max, math.sqrt, math.fmod
                local ONES, HALVES, MIXED, OUT = {{}}, {{}}, {{}}, {{}}
                for i = 1, 40 do ONES[i] = i; HALVES[i] = i / 2; MIXED[i] = i % 3 == 0 and i or i * 1.0 end
                for i = 1, {} do OUT[i] = 0 end
                function init()
                  for _, f in ipairs({{ {work} }}) do pc.all(1, 40, f) end
                  for i = 1, #OUT, 2 do print(tostring(OUT[i]) .. " " .. tostring(OUT[i + 1])) end
                end"##,
                sums.len() * 40
            );
            let run = |plain: bool| {
                one_by_one(plain);
                let mut m = MemSource::default();
                m.0.insert("game.json".into(), br#"{"name":"Kinds","width":16,"height":16}"#.to_vec());
                m.0.insert("scripts/main.lua".into(), main.clone().into_bytes());
                let mut rt = Runtime::load(Rc::new(m)).unwrap();
                rt.step(1.0 / 60.0, &Input::default());
                one_by_one(false);
                (rt.take_log(), rt.error.clone())
            };
            let (loops, side) = (run(true), run(false));
            assert_eq!(loops.1, side.1, "{a}, {b}");
            for (i, (x, y)) in loops.0.iter().zip(&side.0).enumerate() {
                assert_eq!(x, y, "A = {a}, B = {b}: {} at {}", sums[i / 20], i % 20 * 2 + 1);
                kinds.insert(x.contains(".0"));
                count += 1;
            }
            assert_eq!(loops.0.len(), side.0.len());
        }
    }
    assert!(count > 20_000 && kinds.len() == 2, "{count}");
    left_to_lua();
}
