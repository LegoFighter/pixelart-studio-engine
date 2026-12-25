//! What a game's Lua may take: its turns and calls, its memory, and what it makes the runtime keep. A game that goes past
//! a limit stops with words a person understands, stays stopped, and leaves the host as it was.

use pxs_runtime::runtime::{FRAME_BUDGET, LOG_LINES, LUA_MEMORY, SPRITES_MOST};
use pxs_runtime::sheet::{Image, Pictures, ANIMS_MOST, PIXELS_MOST};
use pxs_runtime::{Frame, Input, MemSource, Runtime};
use std::rc::Rc;

fn files(main: &str) -> MemSource {
    let mut m = MemSource::default();
    m.0.insert("game.json".into(), br#"{"name":"T","width":32,"height":16}"#.to_vec());
    m.0.insert("scripts/main.lua".into(), main.as_bytes().to_vec());
    m
}

fn game(main: &str) -> Runtime {
    Runtime::load(Rc::new(files(main))).expect("loads")
}

/// Runs one step of a game, and gives why it stopped. It draws after that, and runs no more Lua.
fn stops(main: &str) -> String {
    let mut rt = game(main);
    rt.frame(0.0, &mut Input::default());
    let why = rt.error.clone().unwrap_or_else(|| panic!("the game was not stopped: {main}"));
    rt.take_log();
    for _ in 0..3 {
        rt.frame(0.1, &mut Input::default());
        rt.render(&mut Frame::new(32, 16));
    }
    assert_eq!(rt.error.as_ref(), Some(&why), "it stays as it stopped");
    assert_eq!(rt.take_log(), Vec::<String>::new(), "nothing of it runs any more");
    why
}

const TOO_LONG: &str = "the script ran too long in one frame (an endless loop?)";

// What runs code from anywhere but the game's scripts is not there, for games as for plugins: one list.
#[test]
fn nothing_loads_code_from_a_text_or_a_file() {
    let names = pxs_runtime::TAKEN_OUT.join(", ");
    let mut rt = game(&format!("function init() print({names}) print(_G.load, rawget(_G, 'dofile')) end"));
    rt.frame(0.0, &mut Input::default());
    assert_eq!(rt.error, None);
    assert_eq!(rt.take_log(), ["nil\tnil\tnil\tnil", "nil\tnil"]);
}

// A script is source text. A compiled chunk (here made by the game itself) is refused as the first script and by
// require.
#[test]
fn a_compiled_script_is_refused() {
    let compiled = b"\x1bLua\x54\x00\x19\x93\r\n\x1a\n\x04\x08\x08".to_vec();
    let mut first = files("");
    first.0.insert("scripts/main.lua".into(), compiled.clone());
    let why = Runtime::load(Rc::new(first)).err().expect("not loaded");
    assert!(why.contains("binary chunk"), "{why}");
    let mut second = files("local ok, why = pcall(require, 'other') print(ok, why)");
    second.0.insert("scripts/other.lua".into(), compiled);
    let rt = Runtime::load(Rc::new(second)).expect("the first script is text");
    let log = rt.take_log();
    assert!(log[0].starts_with("false\t") && log[0].contains("binary chunk"), "{log:?}");
}

#[test]
fn an_endless_loop_says_where_it_is() {
    assert_eq!(stops("function update() end\nfunction init()\n  while true do end\nend"), format!("{TOO_LONG} (scripts/main.lua:3 in init)"));
}

// What a coroutine does counts like anything else, whether it runs on or many are made that each run a little.
#[test]
fn the_budget_holds_in_coroutines() {
    for main in [
        "function init() coroutine.wrap(function() while true do end end)() end",
        "function init() coroutine.resume(coroutine.create(function() while true do end end)) end",
        "function init() while true do coroutine.wrap(function() for i = 1, 1000 do end end)() end end",
        "function init() while true do coroutine.resume(coroutine.create(function() for i = 1, 1000 do end end)) end end",
    ] {
        let why = stops(main);
        assert!(why.starts_with(TOO_LONG), "{main}: {why}");
    }
}

// A host that shows a script beside other things gives it less, and never more than a game has.
#[test]
fn a_host_can_allow_less() {
    let work = "function init() for i = 1, 3e6 do end end";
    let run = |budget: u64| {
        let mut rt = Runtime::load_within(Rc::new(files(work)), budget).expect("loads");
        rt.frame(0.0, &mut Input::default());
        rt.error
    };
    assert_eq!(run(4_000_000), None);
    assert!(run(1_000_000).unwrap().starts_with(TOO_LONG));
    let mut rt = Runtime::load_within(Rc::new(files("function init() while true do end end")), u64::MAX).expect("loads");
    rt.frame(0.0, &mut Input::default());
    assert!(rt.error.unwrap().starts_with(TOO_LONG));
}

/// Runs a game whose `init` is this, and gives its error and what it printed.
fn init_says(body: &str) -> (String, Vec<String>) {
    let mut rt = game(&format!("function init()\n{body}\nprint('on') end"));
    rt.frame(0.0, &mut Input::default());
    (rt.error.clone().unwrap_or_default(), rt.take_log())
}

fn all_stopped(bodies: &[&str]) {
    for body in bodies {
        let (why, log) = init_says(body);
        assert!(why.starts_with(TOO_LONG) && why.ends_with(" in init)"), "{body}: {why}");
        assert!(log.is_empty(), "{body}: it went on");
    }
}

// Every way Lua has to go round.
#[test]
fn every_endless_loop_is_stopped() {
    all_stopped(&[
        "while true do end",
        "local a = 1 while a == a do a = a + 1 end",
        "repeat until false",
        "local a = 1 repeat a = a + 1 until a < 0",
        "::again:: goto again",
        "while true do goto next ::next:: end",
        "for i = 1, math.maxinteger do end",
        "for i = 1, 2, 0.0000000001 do end",
        "for x = 0.0, math.huge do end",
        "for i = 1, math.huge do for k = 1, 10 do if k > 5 then break end end end",
        "for _ in function() return 1 end do end",
        // (nothing of it is written in Lua but the turn)
        "for _ in coroutine.running do end",
        "while true do for k, v in pairs({ 1, 2, 3 }) do end end",
    ]);
}

#[test]
fn endless_recursion_is_stopped() {
    all_stopped(&[
        "local function f(n) return f(n + 1) end f(1)",
        "local a, b function a() return b() end function b() return a() end a()",
        "local function f() pcall(f) end while true do f() end",
    ]);
    // (what is not a tail call fills Lua's stack first)
    let (why, log) = init_says("local function f() f() end f()");
    assert!(why.contains("stack overflow") && why.contains("scripts/main.lua:2") && log.is_empty(), "{why}");
}

// Lua itself calls these, in the middle of something else.
#[test]
fn an_endless_metamethod_is_stopped() {
    let mut bodies = vec![];
    for (name, use_) in [("__index", "return t.x"), ("__newindex", "t.x = 1"), ("__add", "return t + 1"), ("__concat", "return t .. 'x'"), ("__eq", "return t == u"), ("__lt", "return t < u"), ("__le", "return t <= u"), ("__len", "return #t"), ("__unm", "return -t"), ("__call", "t()"), ("__pairs", "pairs(t)"), ("__close", "do local c <close> = t end"), ("__tostring", "tostring(t)")] {
        for (what, does) in [("the loop is in it", "while true do end"), ("the loop is around it", "return 1")] {
            let around = if what == "the loop is around it" { format!("local function once() {use_} end while true do once() end") } else { format!("local function once() {use_} end once()") };
            bodies.push(format!("local m = {{ {name} = function() {does} end }} local t, u = setmetatable({{}}, m), setmetatable({{}}, m) {around}"));
        }
    }
    // (tostring wants a text back, and says so before anything is endless)
    bodies.retain(|b| !(b.contains("__tostring") && b.contains("return 1")));
    all_stopped(&bodies.iter().map(String::as_str).collect::<Vec<_>>());
}

// Functions of Lua's library that call back into the script.
#[test]
fn endless_callbacks_of_the_library_are_stopped() {
    all_stopped(&[
        "string.gsub('abc', '.', function() while true do end end)",
        "while true do string.gsub('abc', '.', function() return 'x' end) end",
        "table.sort({ 3, 2, 1 }, function() while true do end end)",
        "local t = {} for i = 1, 100 do t[i] = i % 7 end while true do pcall(table.sort, t, function() return true end) end",
        "local t = {} for i = 1, 100 do t[i] = i % 7 end while true do table.sort(t, function(a, b) return a < b end) end",
        "table.concat(setmetatable({}, { __len = function() while true do end end }))",
    ]);
}

// Nobody who catches errors carries the script on, however often it tries; nor do coroutines that hand on to each other.
#[test]
fn catching_the_stop_does_not_help() {
    all_stopped(&[
        "while true do pcall(error) end",
        "pcall(pcall, function() while true do end end)",
        "local ok = xpcall(function() while true do end end, function() return 'mine' end)",
        "xpcall(function() while true do end end, function() print('handled') end)",
        "local c = coroutine.wrap(function() while true do coroutine.yield() end end) while true do c() end",
        "local function deep(n) if n == 0 then while true do end end coroutine.wrap(deep)(n - 1) end pcall(deep, 20)",
        "local c = coroutine.create(function() local x <close> = setmetatable({}, { __close = function() while true do end end }) coroutine.yield() end) coroutine.resume(c) coroutine.close(c)",
        "while true do coroutine.create(print) end",
    ]);
}

// The scripts run once when a game is loaded, and that is one call with its own budget.
#[test]
fn a_script_that_does_not_end_does_not_load() {
    let why = Runtime::load(Rc::new(files("local a = 1\nwhile true do end"))).err().expect("not loaded");
    assert_eq!(why, format!("{TOO_LONG} (scripts/main.lua:2)"));
}

// Each call has the whole budget, and what long code costs is in the count.
#[test]
fn the_busiest_call_is_known() {
    let mut rt = game("function update() for i = 1, n or 0 do end if n then n = nil else n = 1000000 end end");
    let mut step = || {
        rt.step(1.0 / 60.0, &Input::default());
        assert_eq!(rt.error, None);
        rt.busiest()
    };
    assert!(step() < 100);
    let busy = step();
    assert!((1_000_000..1_000_100).contains(&busy), "{busy}");
    assert!(step() < 100, "asked once, it counts anew");

    let most = FRAME_BUDGET * 6 / 10;
    let mut rt = game(&format!("function update() for i = 1, {most} do end end"));
    for _ in 0..2 {
        rt.step(1.0 / 60.0, &Input::default());
        assert_eq!(rt.error, None, "two calls take more than one budget together");
    }
    let mut rt = game(&format!("function update() local a = 1 for i = 1, 1000 do {} end end", "a = a * 2 % 7 ".repeat(800)));
    rt.step(1.0 / 60.0, &Input::default());
    let busy = rt.busiest();
    assert!((100_000..400_000).contains(&busy), "1000 turns of some thousand instructions: {busy}");
}

// Whoever catches the stop does not go on after it: not with pcall, an error handler, a coroutine, a variable that is
// closed on the way out, or a value print asks for its text.
#[test]
fn a_stopped_script_does_not_go_on() {
    for main in [
        "function init() pcall(function() while true do end end) print('on') end",
        "function init() while true do pcall(function() while true do end end) end end",
        "function init() return pcall(function() while true do end end) end",
        "function init() xpcall(function() while true do end end, function() while true do end end) print('on') end",
        "local co = coroutine.create(function() while true do end end)\nfunction init() coroutine.resume(co) print('on') end",
        "function init() pcall(coroutine.wrap(function() while true do end end)) print('on') end",
        "function init() local c <close> = setmetatable({}, { __close = function() while true do end end }) while true do end end",
        "local t = setmetatable({}, { __tostring = function() while true do end end })\nfunction init() while true do print(t) end end",
    ] {
        let mut rt = game(main);
        rt.frame(0.0, &mut Input::default());
        let why = rt.error.clone().unwrap_or_default();
        assert!(why.starts_with(TOO_LONG), "{main}: {why}");
        assert!(rt.take_log().is_empty(), "{main}: it went on");
    }
}

// The collector would run a finalizer with nothing counting it.
#[test]
fn a_table_has_no_finalizer() {
    let why = stops("function init() setmetatable({}, { __gc = function() end }) end");
    assert!(why.contains("no __gc") && why.contains("main.lua:1"), "{why}");
}

// Memory: a table that only grows, one huge text, and a script that catches the error and tries again.
#[test]
fn a_game_that_fills_its_memory_is_stopped() {
    let mb = (LUA_MEMORY >> 20).to_string();
    for main in [
        "function init() local t = {} for i = 1, 1e9 do t[i] = { i } end end",
        "function init() local s = string.rep('x', 1e9) end",
        "function init() while true do pcall(string.rep, 'x', 1e9) end end",
        "function init() coroutine.wrap(function() local s = 'x' while true do s = s .. s end end)() end",
        "function init() xpcall(function() local s = 'x' while true do s = s .. s end end, print) print('on') end",
    ] {
        let why = stops(main);
        assert!(why.starts_with("the game's scripts filled the") && why.contains(&mb), "{main}: {why}");
    }
    // (what one frame throws away is no memory held)
    let mut rt = game("function update() for i = 1, 40 do local s = string.rep('x', 20000000) end end");
    for _ in 0..3 {
        rt.step(1.0 / 60.0, &Input::default());
    }
    assert_eq!(rt.error, None);
}

// What the runtime keeps for a game is bounded beside the Lua: sprites, the draws of a picture, the log, the images'
// texts, a save's value.
#[test]
fn what_a_game_makes_the_runtime_keep_is_bounded() {
    let art = "sprite.art('a', { '#' }, { ['#'] = '#fff' })\n";
    let why = stops(&format!("{art}function init() while true do sprite.new('a') end end"));
    assert!(why.contains(&format!("{SPRITES_MOST} sprites")), "{why}");
    let why = stops("function draw() while true do gfx.rect(0, 0, 1, 1) end end");
    assert!(why.contains("the draws of one picture") && why.contains("gfx.canvas"), "{why}");
    let why = stops("function draw() local s = string.rep('x', 1000000) while true do gfx.text(0, 0, s) end end");
    assert!(why.contains("the draws of one picture"), "{why}");
    let why = stops("local c = gfx.canvas(1000, 1000)\nfunction draw() while true do gfx.target() gfx.draw(c, 0, 0) gfx.target(c) gfx.pixel(0, 0) end end");
    assert!(why.contains("the draws of one picture"), "{why}");
    let why = stops("function init() local row, rows = string.rep('#', 1000000), {} for i = 1, 1000 do rows[i] = row end gfx.art(rows, {}) end");
    assert!(why.contains("16 M pixels"), "{why}");
    let why = stops("function init() local t = 'x' for i = 1, 30 do t = { t, t } end save.set('t', t) end");
    assert!(why.contains("64 KB"), "{why}");
    // the log leaves out what comes too fast, says so, and cuts a line that is too long
    let mut rt = game("function init() for i = 1, 5000 do print(i) end end function update() print(string.rep('ä', 5000)) end");
    rt.frame(0.0, &mut Input::default());
    let log = rt.take_log();
    assert!(log.len() == LOG_LINES + 1 && log[LOG_LINES].contains("left out"), "{}", log.len());
    rt.frame(0.02, &mut Input::default());
    let log = rt.take_log();
    assert!(log.len() == 1 && log[0].len() < 2100 && log[0].ends_with("ä…"), "{}", log[0].len());
    assert_eq!(rt.error, None);
}

// For a script that is not stopped, what the engine put in place of Lua's own functions does what theirs does: the
// same script in a Lua without the engine prints the same.
#[test]
fn protected_calls_and_coroutines_are_as_in_lua() {
    let script = r#"
        local function gives(...) return select('#', ...), ... end
        function init()
          print(pcall(gives, 1, nil, nil))
          print(select(2, pcall(error, "plain", 0)), select(2, pcall(function() error("here") end)))
          print(xpcall(gives, print, "a", nil))
          print(xpcall(function() error("e", 0) end, function(e) return e .. "!" end))
          print((pcall(xpcall, gives)), (pcall(setmetatable, 1, {})), (pcall(coroutine.create, 1)), (pcall(coroutine.wrap)))
          local co = coroutine.create(function(a) local b = coroutine.yield(a + 1) error({ code = b }) end)
          print(coroutine.resume(co, 1))
          local ok, e = coroutine.resume(co, 7)
          print(ok, e.code, coroutine.status(co), coroutine.resume(co))
          -- a yield goes through pcall
          local w = coroutine.wrap(function() print(pcall(function() return coroutine.yield("out") end)) return "end" end)
          print(w(), w("in"))
          local last
          for k in coroutine.wrap(function() for i = 1, 3 do coroutine.yield(i) end end) do last = k end
          print(last, pcall(w))
          print(pcall(coroutine.wrap(function() error("deep") end)))
          print(pcall(function() local f = coroutine.wrap(function() error("deeper") end) f() end))
          print(pcall(function() local f = coroutine.wrap(function() error({}) end) f() end) == false)
          local shut = 0
          local function closes() local c <close> = setmetatable({}, { __close = function() shut = shut + 1 end }) coroutine.yield() error("x") end
          local d = coroutine.create(closes)
          coroutine.resume(d)
          print(coroutine.close(d), shut, coroutine.isyieldable())
          local f = coroutine.wrap(closes)
          f()
          print(pcall(f), shut)
          print(getmetatable(setmetatable({}, { __index = { x = 1 } })).__index.x, getmetatable(setmetatable({}, nil)))
        end
    "#;
    let mut rt = game(script);
    rt.frame(0.0, &mut Input::default());
    assert_eq!(rt.error, None);
    let plain = mlua::Lua::new();
    let said = Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let to = said.clone();
    let print = plain.create_function(move |_, words: mlua::Variadic<mlua::Value>| {
        to.borrow_mut().push(words.iter().map(|w| w.to_string().unwrap()).collect::<Vec<_>>().join("\t"));
        Ok(())
    });
    plain.globals().set("print", print.unwrap()).unwrap();
    plain.load(script).set_name("@scripts/main.lua").exec().unwrap();
    plain.globals().get::<mlua::Function>("init").unwrap().call::<()>(()).unwrap();
    let (ours, theirs) = (rt.take_log(), said.take());
    assert_eq!(ours, theirs);
    assert!(theirs.len() > 15 && theirs.iter().any(|l| l.contains("deeper")), "{theirs:?}");
}

// The numbers a person reads in docs/lua.md are the runtime's.
// A screen has 1 to 4096 pixels on each side; another one is refused in words before anything of its size is made.
#[test]
fn the_screen_has_a_limit() {
    let load = |w: u64, h: u64, scale: u64| {
        let mut m = files("");
        m.0.insert("game.json".into(), format!(r#"{{"name":"T","width":{w},"height":{h},"scale":{scale}}}"#).into_bytes());
        Runtime::load(Rc::new(m))
    };
    for (w, h) in [(65536, 65537), (4097, 1), (1, 4097), (0, 100), (100, 0), (4_294_967_295, 1)] {
        let e = load(w, h, 1).err().expect("it is refused");
        assert_eq!(e, format!("the game's screen is {w} × {h} pixels in game.json, and each side is 1 to 4096 at most"));
    }
    let rt = load(4096, 4096, 1).unwrap();
    let mut f = Frame::new(rt.size().0, rt.size().1);
    rt.render(&mut f);
    // (a window that opens larger by any number the file names would have no size)
    assert_eq!(load(384, 216, 3).unwrap().size(), (384, 216, 3));
    assert_eq!(load(384, 216, 4_294_967_295).unwrap().size(), (384, 216, 32));
}

#[test]
fn the_reference_names_the_limits() {
    let md = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/lua.md")).unwrap();
    let md = md.split_whitespace().collect::<Vec<_>>().join(" ");
    for want in [format!("{} million turns and calls", FRAME_BUDGET / 1_000_000), format!("{} MB", LUA_MEMORY >> 20), "100,000 sprites".to_string(), format!("{} million pixels", PIXELS_MOST / 1_000_000), "10,000 assets and animations".to_string(), "at most 4096 on each side".to_string()] {
        assert!(md.contains(&want), "docs/lua.md does not say “{want}”");
    }
    assert_eq!((SPRITES_MOST, ANIMS_MOST), (100_000, 10_000));
}

/// A game of one asset with these animations, each of its own picture and data.
fn sheets(anims: impl Iterator<Item = (String, &'static str)>, pictures: &[(&str, Vec<u8>)]) -> MemSource {
    let mut m = files("");
    let anims: Vec<_> = anims.map(|(name, image)| serde_json::json!({"name": name, "image": image, "meta": "atlas/a.json"})).collect();
    m.0.insert("game.json".into(), serde_json::to_vec(&serde_json::json!({"name": "T", "assets": [{"name": "a", "anims": anims}]})).unwrap());
    m.0.insert("atlas/a.json".into(), br#"{"cell":[4,4]}"#.to_vec());
    m.0.extend(pictures.iter().map(|(n, d)| (n.to_string(), d.clone())));
    m
}

/// A PNG that says it is this large and holds next to nothing.
fn claims(w: u32, h: u32) -> Vec<u8> {
    let mut out = vec![];
    let mut e = png::Encoder::new(&mut out, w, h);
    e.set_color(png::ColorType::Rgba);
    e.write_header().unwrap().write_chunk(png::chunk::IDAT, &[0; 8]).unwrap();
    out
}

// A picture is read once and held once, however many animations name it.
#[test]
fn a_picture_named_many_times_is_held_once() {
    let png = Image { w: 64, h: 64, rgba: vec![9; 64 * 64 * 4] }.to_png();
    let rt = Runtime::load(Rc::new(sheets((0..5_000).map(|i| (format!("a{i}"), "atlas/a.png")), &[("atlas/a.png", png)]))).expect("loads");
    let st = rt.state.borrow();
    let first = &st.assets["a"].anims["a0"].image;
    assert_eq!(st.assets["a"].anims.len(), 5_000);
    assert!(st.assets["a"].anims.values().all(|s| Rc::ptr_eq(&s.image, first)), "the picture is there more than once");
}

// All pictures of a game together, and its animations, have a limit; a picture is refused by the size it says it has,
// before anything is set aside for it.
#[test]
fn the_pictures_of_a_game_have_a_limit() {
    let load = |m: MemSource| Runtime::load(Rc::new(m)).err().expect("not loaded");
    let one = |png: Vec<u8>| sheets([("x".to_string(), "atlas/a.png")].into_iter(), &[("atlas/a.png", png)]);
    let words = "the game's pictures are larger than the Engine takes: 128 million pixels together are the most";
    assert_eq!(load(one(claims(16_000, 8_001))), words);
    assert!(load(one(claims(u32::MAX >> 1, u32::MAX >> 1))).starts_with("atlas/a.png: "), "the reader's own limit");
    assert!(Image::from_png(&claims(16_000, 8_001)).unwrap_err().contains("too many"));

    let small = |side: u32| Image { w: side, h: side, rgba: vec![9; (side * side * 4) as usize] }.to_png();
    let src = one(small(4));
    let mut all = Pictures::default();
    all.pixels = PIXELS_MOST - 16;
    all.image("atlas/a.png", &src).expect("the last 16 pixels");
    all.image("atlas/a.png", &src).expect("it is read already");
    assert_eq!((all.pixels, all.image("atlas/b.png", &sheets([].into_iter(), &[("atlas/b.png", small(1))])).unwrap_err()), (PIXELS_MOST, words.to_string()));

    let many = sheets((0..ANIMS_MOST).map(|i| (format!("a{i}"), "atlas/a.png")), &[("atlas/a.png", small(4))]);
    assert_eq!(load(many), "the game has 10001 assets and animations, and 10000 are the most the Engine takes");
}
