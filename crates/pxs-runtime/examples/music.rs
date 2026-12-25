//! Writes the songs a game defines (`music.define`) as WAV files (16 bit, mono, 44.1 kHz), to listen to them:
//!
//!   cargo run --release -p pxs-runtime --example music -- <game folder> <out folder> [rounds] [loudest sample]
//!
//! Each file is the song from its start through `rounds` rounds of its loop (default 2; one without a loop plays
//! once) and until its last notes have died away, the samples every player plays. In a game music is quiet, since
//! the effects have to be heard over it; with a loudest sample (0.7) all files are turned up by the same factor, which
//! puts the loudest sample of them all there. It prints how long and how loud each is in the game, and what it costs:
//! the memory of its notes, the time to its first 1/60 s, and the time each further 1/60 s takes.

use pxs_runtime::music::{Note, Player};
use pxs_runtime::synth::{wav, RATE};
use pxs_runtime::{DirSource, Runtime};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [game, out, rest @ ..] = &args[..] else {
        eprintln!("usage: music <game folder> <out folder> [rounds] [loudest sample]");
        std::process::exit(2);
    };
    let rounds: u32 = rest.first().and_then(|r| r.parse().ok()).unwrap_or(2);
    let top: Option<f32> = rest.get(1).and_then(|r| r.parse().ok());
    let rt = Runtime::load(Rc::new(DirSource(PathBuf::from(game)))).expect("the game loads");
    rt.take_log().iter().for_each(|l| eprintln!("{l}"));
    std::fs::create_dir_all(out).expect("the folder");
    let mut made = vec![];
    for (name, song) in rt.songs() {
        let began = Instant::now();
        let mut p = Player::default();
        p.play(&name, &song, 0.0, false);
        p.begin();
        p.render(&mut [0.0; RATE as usize / 60]);
        let start = began.elapsed().as_secs_f64();
        let began = Instant::now();
        let s = song.render(rounds, true);
        let took = began.elapsed().as_secs_f64();
        let secs = s.len() as f64 / RATE as f64;
        let notes: usize = song.patterns.iter().map(|p| p.notes.len()).sum();
        println!(
            "{name}.wav  {secs:.1} s, a round {:.1} s; loudest sample {:.3}, effective {:.4}; {notes} notes ({:.0} KB), starts in {:.0} µs, then {:.0} µs a picture",
            (song.samples().0 - song.samples().1) as f64 / RATE as f64,
            peak(&s),
            (s.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / s.len() as f64).sqrt(),
            (notes * std::mem::size_of::<Note>()) as f64 / 1e3,
            start * 1e6,
            took / secs / 60.0 * 1e6,
        );
        made.push((name, s));
    }
    let up = top.map_or(1.0, |t| t / made.iter().map(|(_, s)| peak(s)).fold(1e-6, f32::max));
    for (name, s) in &mut made {
        s.iter_mut().for_each(|x| *x *= up);
        std::fs::write(PathBuf::from(out).join(format!("{name}.wav")), wav(s, RATE)).expect("the file");
    }
    println!("in the files {up:.2} times as loud as in the game");
}

fn peak(s: &[f32]) -> f32 {
    s.iter().fold(0.0, |m, x| m.max(x.abs()))
}
