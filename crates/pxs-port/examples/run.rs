//! Runs a port under a script and compares it with a trace of the original:
//!
//!   cargo run -p pxs-port --example run -- <script.json> <trace.json> [--full <file>]
//!   cargo run -p pxs-port --example run -- <game> <script's name> [--full <file>] [--cues <file>]
//!
//! Prints what `pxs_port::compare` found. With --full every number of every state is written to the file, a line a
//! step, in the form `tools/port/original.mjs --full` writes them: `diff` (or tools/port/part.mjs) shows where the
//! two runs part. With --film <file> (what `original.mjs --film` wrote: the original's picture after every step) the
//! port draws every step too and every picture is compared: how many are the same in every pixel, and for the
//! others how many pixels differ where the shaken world covers the screen and how many in the strips beside it.
use pxs_port::{compare, read_json, run, How, Script};
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!("usage: run <script.json> <trace.json> [--full <file>]");
        std::process::exit(2);
    }
    let full = args.iter().position(|a| a == "--full").and_then(|i| args.get(i + 1));
    let (mut script, trace) = if args[0].ends_with(".json") {
        (Script::read(Path::new(&args[0])).unwrap_or_else(|e| panic!("{e}")), read_json(Path::new(&args[1])).unwrap_or_else(|e| panic!("{e}")))
    } else {
        pxs_port::script_and_trace(&args[0], &args[1]).unwrap_or_else(|e| panic!("{e}"))
    };
    // (a trace may have been made with other steps between its pictures than the script says)
    script.every = trace["every"].as_u64().map(|e| e as u32).unwrap_or(script.every);
    let film = args.iter().position(|a| a == "--film").and_then(|i| args.get(i + 1));
    let made = run(&script, &How { full: full.is_some(), every_picture: film.is_some(), ..Default::default() }).unwrap_or_else(|e| panic!("{e}"));
    if let Some(file) = film {
        use std::io::Read;
        let mut theirs = std::io::BufReader::new(std::fs::File::open(file).expect("the film"));
        let (mut same, mut shaken, mut inside_most, mut outside_most, mut outside_sum, mut bad) = (0, 0, 0, 0, 0u64, vec![]);
        for (step, mine) in &made.frames {
            let mut rgb = vec![0u8; mine.rgb.len()];
            theirs.read_exact(&mut rgb).expect("a picture of the film");
            if rgb == mine.rgb {
                same += 1;
                continue;
            }
            let (x0, y0, x1, y1) = mine.covered();
            let (mut inside, mut outside) = (0u32, 0u32);
            for y in 0..mine.h {
                for x in 0..mine.w {
                    let i = ((y * mine.w + x) * 3) as usize;
                    if rgb[i..i + 3] != mine.rgb[i..i + 3] {
                        if x >= x0 && x < x1 && y >= y0 && y < y1 { inside += 1 } else { outside += 1 }
                    }
                }
            }
            shaken += 1;
            inside_most = inside_most.max(inside);
            outside_most = outside_most.max(outside);
            outside_sum += outside as u64;
            if inside > 0 {
                bad.push((*step, inside, mine.shake));
            }
        }
        println!("film: {} pictures, {same} the same in every pixel, {shaken} not: at most {inside_most} pixels differ under the shaken world and {outside_most} beside it ({outside_sum} in all); differing under it: {bad:?}", made.frames.len());
        return;
    }
    if let Some(file) = full {
        std::fs::write(file, made.full.join("\n") + "\n").expect("the file");
    }
    for line in &made.log {
        println!("log: {line}");
    }
    // --cues <file>: every cue the runtime played, a line a step (`<step> <name>:<samples>:<fingerprint> ...`, the
    // fingerprint FNV-1a over the bytes of the samples), for tools/port/web.mjs to hold the web player's cues to
    if let Some(file) = args.iter().position(|a| a == "--cues").and_then(|i| args.get(i + 1)) {
        let mut text = String::new();
        for (step, heard) in &made.sounds {
            let cues: Vec<String> = heard
                .iter()
                .map(|h| {
                    let fnv = h.samples.iter().flat_map(|s| s.to_le_bytes()).fold(0xcbf29ce484222325u64, |a, b| (a ^ b as u64).wrapping_mul(0x100000001b3));
                    format!("{}:{}:{fnv:016x}", h.name, h.samples.len())
                })
                .collect();
            text.push_str(&format!("{step} {}\n", cues.join(" ")));
        }
        std::fs::write(file, text).unwrap_or_else(|e| panic!("{file}: {e}"));
    }
    let v = compare(&made, &trace).unwrap_or_else(|e| panic!("{e}"));
    // (one line: the name, the numbers as a differences file states them, and what is wrong)
    println!("{}\t{}\t{:?}", script.name, v.numbers(), v.faults());
}
