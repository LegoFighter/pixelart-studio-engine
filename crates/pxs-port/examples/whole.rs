//! Runs a port under the scripts of `tools/port/whole.mjs` and compares every picture and every voice:
//!
//!   cargo run --release -p pxs-port --example whole -- <game folder> <trace.json>... [--json]
//!   cargo run --release -p pxs-port --example whole -- <game folder> <trace.json> --shot <step> <file.rgb>
//!
//! With --json one line for the game: `{"game", "pictures", "equal", "voices", "voices_equal", "cost_ms", ...}`.
use pxs_port::whole::compare;
use std::path::Path;

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let json = args.iter().position(|a| a == "--json").map(|i| args.remove(i)).is_some();
    let shot = args.iter().position(|a| a == "--shot").map(|i| {
        let cut: Vec<String> = args.drain(i..i + 3).collect();
        (cut[1].parse::<u32>().expect("a step"), cut[2].clone())
    });
    let (dir, traces) = args.split_first().expect("usage: whole <game folder> <trace.json>...");
    let mut all = vec![];
    for trace in traces {
        let (f, picture) = compare(Path::new(dir), Path::new(trace), shot.as_ref().map(|s| s.0)).unwrap_or_else(|e| panic!("{trace}: {e}"));
        if let (Some((_, file)), Some(p)) = (&shot, picture) {
            std::fs::write(file, &p.rgb).expect("the picture");
            println!("{}x{}", p.w, p.h);
            return;
        }
        if !json {
            println!(
                "{}: {} of {} pictures equal, {} of {} voices, {} pictures with letters the original leaves empty, {:.2} ms a step and picture (longest {:.1}){}{}{}",
                f.name,
                f.equal,
                f.pictures,
                f.voices_equal,
                f.voices,
                f.letters,
                f.cost.as_secs_f64() * 1e3,
                f.longest.as_secs_f64() * 1e3,
                if f.other.is_empty() { String::new() } else { format!("; first others: {:?}", f.other) },
                if f.sound_other.is_empty() { String::new() } else { format!("; sounds: {}", f.sound_other.join(" | ")) },
                f.error.as_ref().map(|e| format!("; STOPPED at {e}")).unwrap_or_default(),
            );
        }
        all.push(f);
    }
    if json {
        let n = all.len().max(1) as f64;
        let line = serde_json::json!({
            "game": Path::new(dir).file_name().map(|n| n.to_string_lossy()),
            "scripts": all.len(),
            "pictures": all.iter().map(|f| f.pictures).sum::<u32>(),
            "equal": all.iter().map(|f| f.equal).sum::<u32>(),
            "letters": all.iter().map(|f| f.letters).sum::<u32>(),
            "voices": all.iter().map(|f| f.voices).sum::<u32>(),
            "voices_equal": all.iter().map(|f| f.voices_equal).sum::<u32>(),
            "cost_ms": (all.iter().map(|f| f.cost.as_secs_f64()).sum::<f64>() / n * 1e5).round() / 100.0,
            "longest_ms": (all.iter().map(|f| f.longest.as_secs_f64()).fold(0.0, f64::max) * 1e4).round() / 10.0,
            "first_other": all.iter().find_map(|f| f.other.first().map(|s| format!("{} step {s}", f.name))),
            "sound": all.iter().find_map(|f| f.sound_other.first().cloned()),
            "error": all.iter().find_map(|f| f.error.clone()),
        });
        println!("{line}");
    }
    if !all.iter().all(|f| f.same()) {
        std::process::exit(1);
    }
}
