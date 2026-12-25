//! Writes the sixteen built-in effects as WAV files (16 bit, mono, 44.1 kHz), to listen to them:
//!
//!   cargo run -p pxs-runtime --example sounds -- <folder> [pitch]
//!
//! Each file is the cue as every player plays it (the same samples), named `<nn>-<name>.wav` in the order of
//! `sounds.lua`; `index.txt` lists them with their length, their loudest sample and their voices. With a pitch other
//! than 1 the files carry it in their names. The files are as quiet as the effects are in our games (a voice is 0.03
//! to 0.09 of full scale): turn the volume up to listen.

use pxs_runtime::synth::{wav, RATE};
use std::fmt::Write as _;
use std::path::PathBuf;

/// A number as the index shows it: four places at most, no trail of a binary fraction.
fn n(x: f64) -> f64 {
    (x * 10_000.0).round() / 10_000.0
}

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(dir) = args.next().map(PathBuf::from) else {
        eprintln!("usage: sounds <folder> [pitch]");
        std::process::exit(2);
    };
    let pitch: f64 = args.next().and_then(|p| p.parse().ok()).unwrap_or(1.0);
    std::fs::create_dir_all(&dir).expect("the folder");
    let mut index = format!(
        "The sixteen built-in effects of the pixelart.studio Engine (sound.sfx), pitch {pitch}: {RATE} Hz, mono, 16 bit.\nAs quiet as they are in our games (a voice is 0.03 to 0.09 of full scale): turn the volume up to listen.\n\n"
    );
    for (i, (name, cue)) in pxs_runtime::built_in_sounds().iter().enumerate() {
        let samples = cue.render(pitch);
        let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let file = if pitch == 1.0 { format!("{:02}-{name}.wav", i + 1) } else { format!("{:02}-{name}-x{pitch}.wav", i + 1) };
        std::fs::write(dir.join(&file), wav(&samples, RATE)).expect("the file");
        writeln!(index, "{file}  {:.3} s  peak {peak:.3}", samples.len() as f64 / RATE as f64).unwrap();
        for v in &cue.voices {
            let slide = v.to.map(|t| format!(" to {t} Hz")).unwrap_or_default();
            let what = match v.filter {
                Some((f, q)) if v.wave.name() == "noise" => format!("noise through a band at {f} Hz (Q {q})"),
                Some((f, q)) => format!("{} {} Hz{slide} through a band at {f} Hz (Q {q})", v.wave.name(), v.freq),
                None if v.wave.name() == "noise" => "noise".to_string(),
                None => format!("{} {} Hz{slide}", v.wave.name(), v.freq),
            };
            let late = if v.delay > 0.0 { format!(", starts at {} s", n(v.delay)) } else { String::new() };
            writeln!(index, "    {what}, {} s, volume {}, rises {} s, falls {} s{late}", n(v.dur), n(v.vol), n(v.attack), n(v.decay)).unwrap();
        }
    }
    let name = if pitch == 1.0 { "index.txt".to_string() } else { format!("index-x{pitch}.txt") };
    std::fs::write(dir.join(name), &index).expect("the index");
    print!("{index}");
}
