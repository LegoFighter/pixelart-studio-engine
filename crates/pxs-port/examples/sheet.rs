//! A contact sheet of a port: moments of the game, the original's picture above and the port's below, each pair
//! under the script and the step it was taken at.
//!
//!   cargo run -p pxs-port --example sheet -- <game> <out.png> <script>:<step> [<script>:<step> ...]
//!
//! The original's pictures are the ones its traces kept (`tools/port/traces/<game>/<script>.<step>.png`: a step a
//! script lists under its shots). The port is run under the same script and drawn as a player sees it. A pair's line
//! says how many pixels of the two differ, and by how much at most.
use pxs_port::{apart, run, script_and_trace, tool, How, Image};
use pxs_runtime::{Frame, Input, MemSource, Runtime};
use std::collections::BTreeMap;
use std::rc::Rc;

const COLUMNS: usize = 4;
const GAP: u32 = 8;
const LINE: u32 = 11;

/// A line of text as the Engine writes it: a strip of `w` pixels.
fn line(text: &str, w: u32, colour: &str) -> Frame {
    let game = format!(r##"{{ "name": "line", "width": {w}, "height": {LINE}, "background": "#10141f" }}"##);
    let lua = format!("function draw() gfx.text(1, 2, {text:?}, {colour:?}) end");
    let files = BTreeMap::from([("game.json".to_string(), game.into_bytes()), ("scripts/main.lua".to_string(), lua.into_bytes())]);
    let mut rt = Runtime::load(Rc::new(MemSource(files))).expect("a line of text");
    rt.frame(0.0, &mut Input::default());
    let mut f = Frame::new(w, LINE);
    rt.render(&mut f);
    f
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        eprintln!("usage: sheet <game> <out.png> <script>:<step> [...]");
        std::process::exit(2);
    }
    let (game, out) = (&args[0], &args[1]);
    let moments: Vec<(String, u32)> = args[2..].iter().map(|m| m.split_once(':').map(|(s, n)| (s.to_string(), n.parse().expect("a step"))).expect("<script>:<step>")).collect();

    // each script is run once, as far as its last moment
    let mut runs = BTreeMap::new();
    for (name, _) in &moments {
        if runs.contains_key(name) {
            continue;
        }
        let (mut script, _) = script_and_trace(game, name).unwrap_or_else(|e| panic!("{e}"));
        script.shots = moments.iter().filter(|m| &m.0 == name).map(|m| m.1).collect();
        script.steps = *script.shots.iter().max().unwrap();
        script.every = u32::MAX;
        runs.insert(name.clone(), run(&script, &How { as_seen: true, ..Default::default() }).unwrap_or_else(|e| panic!("{e}")));
    }

    let (mut w, mut h) = (0, 0);
    let mut pairs = vec![];
    for (name, step) in &moments {
        let path = tool().join("traces").join(game).join(format!("{name}.{step}.png"));
        let theirs = Image::from_png(&std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e} (is the step one of the script's shots?)", path.display()))).expect("a picture");
        let mine = &runs[name].frames.iter().find(|(s, _)| s == step).expect("the port's picture").1;
        let differ = apart(&theirs.rgba.chunks(4).flat_map(|p| [p[0], p[1], p[2]]).collect::<Vec<_>>(), &mine.rgb);
        (w, h) = (theirs.w, theirs.h);
        pairs.push((format!("{name} · step {step}"), differ, theirs, mine.clone()));
    }

    let rows = pairs.len().div_ceil(COLUMNS) as u32;
    let cell = (w + GAP, LINE * 3 + h * 2 + GAP);
    let (sheet_w, sheet_h) = (GAP + cell.0 * COLUMNS as u32, GAP + cell.1 * rows);
    let mut sheet = Image { w: sheet_w, h: sheet_h, rgba: [0x10, 0x14, 0x1f, 0xff].repeat((sheet_w * sheet_h) as usize) };
    let mut put = |x0: u32, y0: u32, pw: u32, rgb: &mut dyn Iterator<Item = [u8; 3]>| {
        for (i, c) in rgb.enumerate() {
            let at = (((y0 + i as u32 / pw) * sheet_w + x0 + i as u32 % pw) * 4) as usize;
            sheet.rgba[at..at + 3].copy_from_slice(&c);
        }
    };
    let said = |(differ, most): (usize, u8)| match most {
        0 => "the same in every pixel".to_string(),
        1 => format!("{differ} pixels differ, by 1 level of 255"),
        _ => format!("{differ} pixels differ, by up to {most} levels of 255"),
    };
    let strip = |f: &Frame| f.px.iter().map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect::<Vec<_>>();
    for (i, (label, differ, theirs, mine)) in pairs.iter().enumerate() {
        let (x, mut y) = (GAP + (i % COLUMNS) as u32 * cell.0, GAP + (i / COLUMNS) as u32 * cell.1);
        put(x, y, w, &mut strip(&line(&format!("{label} · {}", said(*differ)), w, if differ.1 <= 1 { "#9fe8a0" } else { "#ffd75e" })).into_iter());
        y += LINE;
        put(x, y, w, &mut strip(&line("the original", w, "#8a94ad")).into_iter());
        y += LINE;
        put(x, y, w, &mut theirs.rgba.chunks(4).map(|p| [p[0], p[1], p[2]]));
        y += h;
        put(x, y, w, &mut strip(&line("the port, in the Engine", w, "#8a94ad")).into_iter());
        y += LINE;
        put(x, y, w, &mut mine.rgb.chunks(3).map(|p| [p[0], p[1], p[2]]));
    }
    std::fs::write(out, sheet.to_png()).unwrap_or_else(|e| panic!("{out}: {e}"));
    for (label, differ, ..) in &pairs {
        println!("{label}: {}", said(*differ));
    }
    println!("{out}: {sheet_w} x {sheet_h}, {} pairs", pairs.len());
}
