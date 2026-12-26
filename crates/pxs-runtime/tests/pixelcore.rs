//! `require("pixelcore")` draws what pixel-core drew and counts as it counted: the calls, the numbers and the sparks
//! of `tools/port/traces/pixelcore.json`, which `tools/port/pixelcore.mjs` took from pixel-core itself. And the small
//! game docs/lua.md begins its chapter with runs as it stands there.

use pxs_runtime::{Frame, Input, MemSource, Runtime};
use serde_json::Value;
use std::rc::Rc;

fn trace() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/port/traces/pixelcore.json");
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn game(w: u64, h: u64, main: &str) -> Runtime {
    let mut m = MemSource::default();
    m.0.insert("game.json".into(), format!(r##"{{"name":"Small","width":{w},"height":{h},"background":"#ff00ff"}}"##).into_bytes());
    m.0.insert("scripts/main.lua".into(), main.as_bytes().to_vec());
    m.0.insert("data/trace.json".into(), trace().to_string().into_bytes());
    Runtime::load(Rc::new(m)).unwrap()
}

/// 64-bit FNV-1a over a picture's bytes, as the browser's canvas has them (nothing see-through).
fn print_of(rt: &Runtime, w: u32, h: u32) -> String {
    let mut f = Frame::new(w, h);
    rt.render(&mut f);
    let bytes = f.px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]);
    format!("{:016x}", bytes.fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)))
}

fn step(rt: &mut Runtime) {
    rt.step(1.0 / 60.0, &Input::default());
    assert_eq!(rt.error, None);
}

/// Fourteen hundred calls of every kind, on, past and across every edge, moved by an offset, with fractions and with
/// colours that are see-through: after every twenty the picture is the original's, byte for byte.
#[test]
fn the_surface_draws_what_pixel_core_drew() {
    let t = trace();
    let (w, h) = (t["width"].as_u64().unwrap(), t["height"].as_u64().unwrap());
    let mut rt = game(w, h, r##"
        local pc, t, at = require("pixelcore"), nil, 0
        local s
        function init()
          t = game.data("trace")
          s = pc.surface(t.width, t.height)
          s:clear(t.clear)
        end
        function update()
          for i = at + 1, at + t.every do s[t.calls[i][1]](s, table.unpack(t.calls[i], 2)) end
          at = at + t.every
        end
        function draw() gfx.draw(s:image(), 0, 0) end
    "##);
    let calls = t["calls"].as_array().unwrap();
    for (i, print) in t["prints"].as_array().unwrap().iter().enumerate() {
        step(&mut rt);
        let names: Vec<&str> = calls[i * 20..i * 20 + 20].iter().map(|c| c[0].as_str().unwrap()).collect();
        assert_eq!(&print_of(&rt, w as u32, h as u32), print, "the picture after call {}: {names:?}", i * 20 + 20);
    }
}

/// Sine and its kin, the 32-bit arithmetic, the noise, the generator, rounding and numbers as texts: the same bits.
#[test]
fn the_numbers_are_pixel_cores() {
    let mut rt = game(8, 8, r##"
        local pc = require("pixelcore")
        local at = {}
        for i = 0, 3999 do at[#at + 1] = { (i * 7919 % 20011 - 10005) / 13, (i * 104729 % 30011 - 15005) / 1877 } end
        local function fnv(texts)
          local h = 0xcbf29ce484222325
          for _, s in ipairs(texts) do
            for i = 1, #s do h = (h ~ s:byte(i)) * 0x100000001b3 end
          end
          return ("%016x"):format(h)
        end
        local function take(name, f)
          local out = {}
          for _, v in ipairs(at) do
            for _, n in ipairs({ f(v[1], v[2]) }) do out[#out + 1] = string.pack("<d", n + 0.0) end
          end
          print(name .. " " .. fnv(out))
        end
        take("sin", pc.sin)
        take("cos", pc.cos)
        take("tan", pc.tan)
        take("asin", function(_, b) return pc.asin(b / 8) end)
        take("acos", function(_, b) return pc.acos(b / 8) end)
        take("exp", function(_, b) return pc.exp(b * 3) end)
        take("log", function(a) return pc.log(math.abs(a) + 0.001) end)
        take("atan2", pc.atan2)
        take("hypot", pc.hypot)
        take("pow", function(a, b) return pc.pow(math.abs(a), b) end)
        take("powWhole", function(a, b) return pc.pow(a / 50, pc.round(b)) end)
        take("round", function(a) return pc.round(a * 6.5) end)
        take("int", function(a) return pc.int(a * 987654321) end)
        take("imul", function(a, b) return pc.imul(a * 1e5, b * 1e6) end)
        take("shr", function(a) return pc.shr(a * 1e6, 5) end)
        take("shl", function(a) return pc.shl(a * 1e6, 7) end)
        take("fround", pc.fround)
        take("hash2d", function(a, b) return pc.hash2d(a, b, a * b) end)
        local roll = pc.makeRng(-77)
        take("makeRng", function() return roll() end)
        take("mixColor", function(a, b) return table.unpack(pc.mixColor(pc.hex("#13f"), pc.hex("#a0b1c2d3"), (a + b) / 100)) end)
        local fixed, texts = {}, {}
        for _, v in ipairs(at) do
          local a, b = v[1], v[2]
          fixed[#fixed + 1] = pc.fixed(a / 7, 2) .. " " .. pc.fixed(pc.round(a) / 8, 1) .. " " .. pc.fixed(pc.round(a) / 2, 0)
          local t = pc.str(a) .. " " .. pc.str(b / 1e9) .. " " .. pc.str(pc.round(b))
          if not t:find("e") then texts[#texts + 1] = t end
        end
        print("toFixed " .. fnv({ table.concat(fixed, "|") }))
        print("text " .. fnv({ table.concat(texts, "|") }))
    "##);
    step(&mut rt);
    let log = rt.take_log();
    let t = trace();
    let want = t["numbers"].as_object().unwrap();
    assert_eq!(log.len(), want.len());
    for line in log {
        let (name, print) = line.split_once(' ').unwrap();
        assert_eq!(want[name], print, "{name}");
    }
}

/// Sparks, rising words, the shake and the short freeze, seen through the picture they draw.
#[test]
fn juice_moves_as_it_did() {
    let t = trace();
    let (w, h) = (t["width"].as_u64().unwrap(), t["height"].as_u64().unwrap());
    let mut rt = game(w, h, r##"
        local pc = require("pixelcore")
        local j, s, i = pc.Juice.new(), pc.surface(96, 64), -1
        function update()
          i = i + 1
          if i % 37 == 0 then
            j:burst(20 + i / 3, 30, 9 + i, { 255, 180, 40, 255 }, i % 2 == 1 and { angle = 1.2, spread = 2, speed = 90, size = 3 } or {})
          end
          if i % 50 == 5 then
            j:popup(40, 40, "+" .. i, { 120, 255, 200, 255 })
            j:shake(0.6)
            j:freeze(3.4)
          end
          print(j:step(1 / 60) and "+" or "-")
          s:clear({ 12, 12, 24, 255 })
          s:setOffset(j.shakeX, j.shakeY)
          j:draw(s)
        end
        function draw() gfx.draw(s:image(), 0, 0) end
    "##);
    let want = t["juice"].as_array().unwrap();
    for i in 0..want.len() * 8 {
        step(&mut rt);
        let still = rt.take_log().concat();
        if i % 8 == 0 {
            assert_eq!(want[i / 8], format!("{}{still}", print_of(&rt, w as u32, h as u32)), "step {i}");
        }
    }
}

/// Lists, sets and maps do what the names promise; a mistake says what is wrong in words of the library.
#[test]
fn lists_sets_and_mistakes() {
    let mut rt = game(8, 8, r##"
        local pc = require("pixelcore")
        local function same(a, b) assert(table.concat(a, ",") == b, table.concat(a, ",") .. " is not " .. b) end
        same(pc.splice({ 1, 2, 3, 4 }, 1, 2), "2,3")
        local l = { 1, 2, 3, 4 }
        pc.splice(l, 1, 2, 7, 8, 9) same(l, "1,7,8,9,4")
        pc.splice(l, -1, 1) same(l, "1,7,8,9")
        pc.splice(l, 2) same(l, "1,7")
        same(pc.slice({ 1, 2, 3, 4, 5 }, 1, -1), "2,3,4") same(pc.slice({ 1, 2, 3 }, -2), "2,3") same(pc.slice({ 1 }, 3), "")
        same(pc.concat({ 1 }, {}, { 2, 3 }), "1,2,3") same(pc.reverse({ 1, 2, 3 }), "3,2,1")
        same(pc.map({ 5, 6 }, function(v, i) return v * 10 + i end), "50,61")
        same(pc.filter({ 5, 6, 7 }, function(v) return v ~= 6 end), "5,7") same(pc.fill(3, function(i) return i end), "0,1,2")
        -- equal ones stay in their order, whatever the length
        for n = 0, 40 do
          local t = {}
          for i = 1, n do t[i] = { k = i * 7 % 5, i = i } end
          pc.sort(t, function(a, b) return a.k - b.k end)
          for i = 2, n do assert(t[i - 1].k < t[i].k or t[i - 1].k == t[i].k and t[i - 1].i < t[i].i) end
        end
        local m = pc.Map({ { "b", 1 }, { "a", 2 } })
        m:set("c", 3) m:delete("b") m:set("b", 4) m:set("a", 5)
        same(m:keys(), "a,c,b") same(m:values(), "5,3,4") assert(m.size == 3 and m:get("b") == 4 and not m:has("x"))
        local s = pc.Set({ 3, 1, 3.0 })
        assert(s.size == 2 and s:has(1)) s:clear() assert(s.size == 0 and not s:has(1))
        assert(pc.str(7.0) == "7" and pc.str(0.1) == "0.1" and pc.padStart(7, 3, "0") == "007" and pc.padStart("1234", 3) == "1234")
        assert(pc.charAt("a★b", 1) == "★" and pc.substring("a★b", 1) == "★b" and pc.charAt("ab", 2) == "")
        local surface = pc.surface(4, 4)
        surface:px(1, 1, { 9, 8, 7, 255 })
        local kept = surface:cloneData()
        assert(#kept == 64 and kept[21] == 9 and kept[24] == 255 and kept[65] == nil)
        surface:clear({ 0, 0, 0, 255 })
        surface.data:set(kept) assert(surface.data[21] == 9) surface.data[21] = 300 assert(surface.data[21] == 255)
        for _, f in ipairs({ function() surface.px(1, 1, { 0, 0, 0 }) end, function() surface:rect(1, 1, 1, 1) end, function() surface:px("x", 1, { 0, 0, 0 }) end, function() pc.surface(0, 5) end, function() pc.surface(90000, 90000) end }) do
          local ok, e = pcall(f)
          assert(not ok) print((tostring(e):gsub("\n.*", "")))
        end
        assert(getmetatable(kept) == false)
        for i = 1, 400 do pc.surface(384, 216) end
    "##);
    step(&mut rt);
    let log = rt.take_log().join("\n");
    for what in ["a surface is called with a colon", "a colour is a list", "number expected, got string", "no such size"] {
        assert!(log.contains(what), "{log}");
    }
}

fn chapter() -> String {
    let md = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/lua.md")).unwrap();
    let from = md.find("\n## A small engine for pixel games (`pixelcore`)").expect("the chapter");
    let rest = &md[from + 4..];
    rest[..rest.find("\n## ").unwrap_or(rest.len())].to_string()
}

/// The small game of the chapter, as it stands there: it runs, takes the keys, makes its sounds, ends, and starts again.
#[test]
fn the_game_in_the_guide_runs() {
    let text = chapter();
    let code = text.split("```lua\n").nth(1).unwrap().split("```").next().unwrap();
    assert!(code.lines().count() < 80, "{} lines are no small game", code.lines().count());
    let mut rt = game(384, 216, code);
    let mut input = Input::default();
    let (mut pictures, mut sounds) = (std::collections::BTreeSet::new(), 0);
    for i in 0..3600 {
        if i % 90 == 10 { input.key_down("right") }
        if i % 90 == 50 { input.key_up("right"); input.key_down("left") }
        if i % 90 == 88 { input.key_up("left") }
        if i % 600 == 599 { input.key_down("space") }
        if i % 600 == 5 { input.key_up("space") }
        rt.frame(1.0 / 60.0, &mut input);
        assert_eq!(rt.error, None, "step {i}");
        sounds += rt.take_sounds().len();
        if i % 60 == 0 { pictures.insert(print_of(&rt, 384, 216)); }
    }
    assert_eq!(rt.take_log(), Vec::<String>::new());
    assert!(pictures.len() > 50 && sounds > 10, "{} pictures, {sounds} sounds", pictures.len());
    // the card of controls lies over the picture and goes away again
    let before = print_of(&rt, 384, 216);
    for key in ["h", "h"] {
        input.key_down(key);
        rt.frame(1.0 / 60.0, &mut input);
        input.key_up(key);
        rt.frame(1.0 / 60.0, &mut input);
        pictures.insert(print_of(&rt, 384, 216));
    }
    assert_ne!(before, print_of(&rt, 384, 216));
    assert_eq!(rt.error, None);
}
