//! Where a game's time goes, line by line, under the script of a trace:
//!
//!   cargo run --release -p pxs-port --example where -- <game folder> <trace.json> [<how many lines> [<how many steps> [<ms>]]]
//!
//! With `<ms>` only the steps that take longer than that are looked at (a level that is prepared, a hitch).
//! The clock is read every few hundred instructions, and what has passed since is laid to the line the game is at: a
//! call into the Engine that takes long shows at its line or the one after it.
use mlua::{HookTriggers, VmState};
use pxs_port::{feed, game_files, Script};
use pxs_runtime::runtime::STEP;
use pxs_runtime::{Frame, Input, MemSource, Runtime};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

#[derive(Default)]
struct Spent {
    last: Option<Instant>,
    lines: HashMap<(String, usize), Duration>,
    functions: HashMap<(String, usize), Duration>,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [dir, trace, rest @ ..] = args.as_slice() else { panic!("usage: where <game folder> <trace.json> [<lines> [<steps> [<ms>]]]") };
    let most: usize = rest.first().and_then(|n| n.parse().ok()).unwrap_or(25);
    let mut script = Script::read(Path::new(trace)).expect("the trace");
    if let Some(n) = rest.get(1).and_then(|n| n.parse().ok()) {
        script.steps = script.steps.min(n);
    }
    let over: f64 = rest.get(2).and_then(|n| n.parse().ok()).unwrap_or(0.0);
    let files = game_files(Path::new(dir)).expect("the game");
    let text = |file: &str, line: usize| {
        let bytes = files.get(file).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
        bytes.lines().nth(line.max(1) - 1).unwrap_or("").trim().chars().take(110).collect::<String>()
    };
    let mut rt = Runtime::load(Rc::new(MemSource(files.clone()))).expect("the game starts");
    let (w, h, _) = rt.size();
    let mut frame = Frame { w, h, px: vec![0; (w * h) as usize] };
    let mut input = Input::default();
    let mut native = Duration::ZERO;
    let spent = Rc::new(RefCell::new(Spent::default()));
    rt.set_up(&input);
    let hooked = spent.clone();
    let hook = move |_: &mlua::Lua, d: &mlua::debug::Debug| {
        let now = Instant::now();
        let mut s = hooked.borrow_mut();
        let source = d.source();
        let file = source.source.as_deref().unwrap_or("?").trim_start_matches(['@', '=']).to_string();
        if let Some(took) = s.last.map(|l| now - l) {
            *s.lines.entry((file.clone(), d.current_line().unwrap_or(0))).or_default() += took;
            *s.functions.entry((file, source.line_defined.unwrap_or(0))).or_default() += took;
        }
        s.last = Some(Instant::now());
        Ok(VmState::Continue)
    };
    rt.lua().set_hook(HookTriggers::new().every_nth_instruction(200), hook).expect("a hook");
    let (mut whole, mut steps) = (Duration::ZERO, 0);
    for step in 1..=script.steps {
        feed(&mut input, script.events.get(&step).map(Vec::as_slice).unwrap_or(&[]));
        let before = (spent.borrow().lines.clone(), spent.borrow().functions.clone());
        let start = Instant::now();
        spent.borrow_mut().last = Some(start);
        rt.frame(STEP, &mut input);
        let drawing = Instant::now();
        rt.render(&mut frame);
        if start.elapsed().as_secs_f64() * 1e3 > over {
            native += drawing.elapsed();
            whole += start.elapsed();
            steps += 1;
        } else {
            (spent.borrow_mut().lines, spent.borrow_mut().functions) = before;
        }
        rt.take_sounds();
        if let Some(e) = &rt.error {
            panic!("step {step}: {e}");
        }
    }
    for w in std::collections::BTreeSet::from_iter(pxs_runtime::pixelcore::left_to_lua()) {
        println!("left to a plain loop: {w}");
    }
    let ms = |d: Duration| d.as_secs_f64() * 1e3 / steps.max(1) as f64;
    println!("{steps} steps, {:.2} ms a step and picture, {:.2} of them the Engine's own drawing", ms(whole), ms(native));
    let s = spent.borrow();
    for (what, of) in [("functions", &s.functions), ("lines", &s.lines)] {
        println!("{what}:");
        let mut rows: Vec<_> = of.iter().collect();
        rows.sort_by(|a, b| b.1.cmp(a.1));
        for ((file, line), took) in rows.into_iter().take(most) {
            println!("{:7.2} ms  {file}:{line}  {}", ms(*took), text(file, *line));
        }
    }
}
