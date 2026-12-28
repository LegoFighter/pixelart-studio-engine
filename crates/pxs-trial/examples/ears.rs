//! What the trial start says of the sounds of games: `cargo run --release -p pxs-trial --example ears -- <folder of a game>…`.
use pxs_runtime::MemSource;
use std::path::Path;
use std::time::Instant;

fn main() {
    for dir in std::env::args().skip(1) {
        let mut game = MemSource::default();
        pxs_trial::folder(Path::new(&dir), "", &mut game).unwrap();
        let begun = Instant::now();
        let a = pxs_trial::attempt(game, "").answer;
        println!("{dir}: runs {} in {:.2} s, {}", a["runs"], begun.elapsed().as_secs_f64(), a["sound"]);
    }
}
