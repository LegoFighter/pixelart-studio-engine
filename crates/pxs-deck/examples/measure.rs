//! How long the slides of a game take on this computer, and what its drawings use of their budget:
//! cargo run --release -p pxs-deck --example measure -- <folder of a game>
//! (The numbers in docs/decks.md and `living::BUDGET` come from here.)

use pxs_deck::facts::Files;
use pxs_deck::{Facts, Page, Player};
use pxs_runtime::{Input, MemSource, Runtime};
use std::rc::Rc;
use std::time::Instant;

fn folder(dir: &std::path::Path, under: &str, out: &mut Files) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = format!("{under}{}", e.file_name().to_string_lossy());
        if e.path().is_dir() {
            folder(&e.path(), &format!("{name}/"), out);
        } else if let Ok(d) = std::fs::read(e.path()) {
            out.insert(name, d);
        }
    }
}

fn main() {
    let dir = std::env::args().nth(1).expect("the folder of a game");
    let mut files = Files::new();
    folder(dir.as_ref(), "", &mut files);
    let facts = Facts::of(&files);
    let tr = |s: &str| s.to_string();
    // (its picture, where one lies beside it)
    let back = files.get("cover.png").and_then(|b| pxs_runtime::sheet::Image::from_png(b).ok());
    println!("{:<22} {:>9} {:>9} {:>9}", "slide", "opens ms", "mean ms", "worst ms");
    for (w, h) in [(320, 180), (480, 270)] {
        println!("-- {w} × {h}");
        for s in Page::ALL.into_iter().flat_map(|p| facts.slides(p, &tr)) {
            let id = s.id.clone();
            let began = Instant::now();
            let mut p = Player::show(&files, &facts, s, true);
            p.back(back.clone());
            p.run(0.016, w, h);
            let opens = began.elapsed().as_secs_f32() * 1000.0;
            let (mut all, mut worst) = (0.0, 0f32);
            for _ in 0..600 {
                let one = Instant::now();
                p.run(1.0 / 60.0, w, h);
                p.spots(&tr);
                let ms = one.elapsed().as_secs_f32() * 1000.0;
                all += ms;
                worst = worst.max(ms);
            }
            println!("{id:<22} {opens:>9.1} {:>9.2} {worst:>9.2}", all / 600.0);
        }
    }
    for (path, lua) in files.iter().filter(|(p, _)| p.starts_with("design/") && p.ends_with(".lua")) {
        let mut src = files.clone();
        src.insert("scripts/main.lua".into(), lua.clone());
        let mut def: serde_json::Value = serde_json::from_slice(&files["game.json"]).unwrap();
        for (k, v) in [("width", 320.into()), ("height", 180.into()), ("scene", serde_json::json!([])), ("entry", "main.lua".into())] {
            def[k] = v;
        }
        src.insert("game.json".into(), def.to_string().into_bytes());
        let mut rt = Runtime::load(Rc::new(MemSource(src))).unwrap();
        rt.frame(0.0, &mut Input::default());
        let init = rt.busiest();
        for _ in 0..600 {
            rt.frame(1.0 / 60.0, &mut Input::default());
        }
        println!("{path}: {init} turns and calls to begin, {} in its busiest step ({:?})", rt.busiest(), rt.error);
    }
    println!("-- what an endless loop holds the window for");
    for most in [2_000_000u64, 5_000_000, 10_000_000, 20_000_000] {
        for (what, body) in [("empty", ""), ("tables", "local t = {i, i}"), ("texts", "local s = 'a' .. i"), ("draws", "gfx.rect(i % 320, i % 180, 30, 30, '#ff0000')"), ("coroutines", "coroutine.wrap(function() end)()")] {
            let mut src = Files::new();
            src.insert("game.json".into(), br#"{"name":"x","width":320,"height":180}"#.to_vec());
            src.insert("scripts/main.lua".into(), format!("function draw() local i = 0 while true do i = i + 1 {body} end end").into_bytes());
            let mut rt = Runtime::load_within(Rc::new(MemSource(src)), most).unwrap();
            let one = Instant::now();
            rt.frame(1.0 / 60.0, &mut Input::default());
            println!("{most:>9} {what:<10} {:>7.0} ms  {}", one.elapsed().as_secs_f32() * 1000.0, rt.error.unwrap_or_default().chars().take(60).collect::<String>());
        }
    }
}
