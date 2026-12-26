//! `pixelcore.all` runs the scripts of people nobody knows. Whatever such a script does with it: it is stopped in time as
//! any other, it cannot fill the memory, and nothing it draws on is gone while it still draws.

use pxs_runtime::pixelcore::left_to_lua;
use pxs_runtime::{Frame, Input, MemSource, Runtime};
use std::rc::Rc;
use std::time::Instant;

/// Runs a script for a few pictures: the mistake it stops with, what it said, and how many seconds it took.
fn run(main: &str, budget: u64) -> (Option<String>, String, f64) {
    let mut m = MemSource::default();
    m.0.insert("game.json".into(), br##"{"name":"Small","width":320,"height":200,"background":"#ff00ff"}"##.to_vec());
    m.0.insert("scripts/main.lua".into(), format!("local pc = require(\"pixelcore\")\n{main}").into_bytes());
    let began = Instant::now();
    let mut rt = match Runtime::load_within(Rc::new(m), budget) {
        Ok(rt) => rt,
        Err(e) => return (Some(e), String::new(), began.elapsed().as_secs_f64()),
    };
    for _ in 0..3 {
        rt.step(1.0 / 60.0, &Input::default());
        rt.render(&mut Frame::new(320, 200));
    }
    let said = rt.take_log().join("\n");
    (rt.error.clone(), said, began.elapsed().as_secs_f64())
}

const ALL: u64 = 100_000_000;

/// Turns that each go round and round: the budget stops them as it stops a plain loop.
#[test]
fn a_long_call_is_stopped_in_time() {
    let work = "local s = pc.surface(16, 16)
        function draw() pc.all(1, 9999999, function(i) local v = 0 for k = 1, 20000 do v = v + k end s:px(i % 16, 3, { v % 255, 0, 0, 255 }) end) end";
    let (error, _, took) = run(work, 1_000_000);
    assert!(error.is_some(), "it is stopped");
    assert!(took < 10.0, "it took {took:.1} s");
}

/// Turns that each cover the whole picture: what is kept to take it back does not grow without end.
#[test]
fn large_rects_do_not_fill_the_memory() {
    let work = "local s = pc.surface(320, 200)
        function draw() pc.all(1, 20000, function(i) s:rect(0, 0, 320, 200, { i % 255, 0, 0, 255 }) end) end";
    let (_, _, took) = run(work, 2_000);
    let peak = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let peak = peak.lines().find_map(|l| l.strip_prefix("VmHWM:")).and_then(|l| l.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0) / 1024;
    assert!(peak < 700, "{peak} MB, {took:.1} s");
}

/// A surface that nothing but a weak table holds, and the collector made as busy as a script can make it: it stays as long
/// as the call draws on it, and is gone some time after.
#[test]
fn a_surface_stays_while_it_is_drawn_on() {
    // (functions the call has not met: it reads their code, and all these texts give the collector its turn)
    let late: String = (0..3).map(|f| {
        let names: String = (0..5000).map(|i| format!("t.name_{f}_{i}_of_nothing = 1 ")).collect();
        format!("late[{}] = function(x) if x > 1e9 then local t = {{}} {names} end return x end ", f + 1)
    }).collect();
    let work = format!(
        "collectgarbage(\"incremental\", 1, 1000, 1)
        local px, late, gone = pc.surface(1, 1).px, {{}}, 0
        {late}
        local red, green = {{ 255, 0, 0, 255 }}, {{ 0, 255, 0, 255 }}
        local round = 0
        function draw()
          local weak = setmetatable({{}}, {{ __mode = \"v\" }})
          do weak[1] = pc.surface(64, 64)[1] end
          round = round + 1
          local one = late[round]
          pc.all(0, 299, function(x)
            if weak[1] ~= nil then
              px(weak, x % 64, 5, red)
              one(x)
              px(weak, x % 64, 6, green)
            end
          end)
          for i = 1, 200 do local junk = {{ i }} end
          collectgarbage()
          if weak[1] == nil then gone = gone + 1 end
          print(\"gone \" .. gone)
        end"
    );
    left_to_lua();
    let (error, said, _) = run(&work, ALL);
    assert_eq!((error, left_to_lua()), (None, vec![]), "it runs side by side");
    assert!(said.contains("gone 3"), "nothing holds it afterwards: {said}");
}

/// Large pictures filled again and again count against the budget, as turns do.
#[test]
fn what_is_drawn_counts() {
    for call in [
        "s:clear(c)",
        "s:rect(0, 0, 320, 200, c)",
        "s:rectBlend(0, 0, 320, 200, c, 0.5)",
        "s:circle(160, 100, 1e8, c)",
        "s:glow(160, 100, 1e8, c)",
        "s:ring(160, 100, 1e8, c)",
        "s:ditherRect(0, 0, 320, 200, c, c, 0.5)",
        "s:ditherGradV(0, 0, 320, 200, { c, c })",
        "s:sprite({ (\"a\"):rep(300), (\"a\"):rep(300) }, { a = c }, 0, 0, { scale = 200 })",
        "s:drawText((\"a\"):rep(3000), 0, 0, c, { scale = 9 })",
        "s:drawTiny((\"a\"):rep(30000), 0, 0, c)",
        "s.data:fill(9)",
    ] {
        let work = format!("local s, c = pc.surface(320, 200), {{ 255, 0, 0, 90 }}\nfunction draw() while true do {call} end end");
        let (error, _, took) = run(&work, 1_000_000);
        assert!(error.is_some_and(|e| !e.contains("nil value")) && took < 3.0, "{call}: {took:.1} s");
    }
}

/// Numbers that are none, in every guise their bits can have.
#[test]
fn odd_numbers_stay_numbers() {
    let work = "local s = pc.surface(320, 200)
        function draw()
          for kind = 0, 12 do
            for place = 0, 3 do
              local odd = string.unpack(\"<d\", string.pack(\"<I8\", 0xfff8000000000000 | kind << 40 | place * 1000))
              local list = {} for i = 1, 300 do list[i] = odd end
              pc.all(0, 299, function(x)
                local v = list[x + 1]
                s:px(x, 3, v == v and { 255, 0, 0, 255 } or { 0, 255, 0, 255 })
                local w = odd + x
                if w == w or odd == nil or not odd then s:px(x, 4, { 255, 0, 0, 255 }) end
                local u = v if u then s:px(x, 5, { u, v, w, 255 }) end
              end)
              if s.data[4 * 3 * 320 + 2] ~= 255 then error(\"kind \" .. kind) end
            end
          end
        end";
    assert_eq!(run(work, ALL).0, None);
}
