//! What the trial start says of the words of games: `cargo run --release -p pxs-trial --example words -- <folder for pictures> <folder of a game>…`.
//! Of every sentence that it calls hard to read it writes the picture, for an eye that judges whether that is so.
use pxs_runtime::MemSource;
use std::path::Path;
use std::time::Instant;

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().expect("a folder for the pictures");
    std::fs::create_dir_all(&out).unwrap();
    for dir in args {
        let mut game = MemSource::default();
        pxs_trial::folder(Path::new(&dir), "", &mut game).unwrap();
        let begun = Instant::now();
        let a = pxs_trial::attempt(game.clone(), "").answer;
        println!("{dir}: runs {} in {:.2} s, {}", a["runs"], begun.elapsed().as_secs_f64(), a["words"]);
        for (n, h) in a["words"]["hard"].as_array().into_iter().flatten().enumerate() {
            let at = (h["seconds"].as_f64().unwrap() * 60.0).round() as u32 + 1;
            let name = Path::new(&dir).iter().rev().map(|p| p.to_string_lossy()).find(|p| p != "play" && p != "files").unwrap().into_owned();
            std::fs::write(format!("{out}/{name}-{n}-{}-{}.png", h["x"], h["y"]), pxs_trial::attempt_for(game.clone(), "", at).picture).unwrap();
        }
    }
}
