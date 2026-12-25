//! What a game takes while it runs: the memory of its Lua, its draws and sprites, and the time of a step with its
//! picture. The runtime's limits (`runtime.rs`) were chosen from these numbers.
//!
//! `cargo run --release -p pxs-runtime --example measure -- <the game's folder> [steps]`

use pxs_runtime::{DirSource, Frame, Input, Runtime};
use std::rc::Rc;
use std::time::Instant;

/// Keys a game may read, pressed and let go at random (always the same way), so it is played and not only watched.
const KEYS: [&str; 12] = ["left", "right", "up", "down", "a", "d", "w", "s", "space", "z", "x", "enter"];

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let folder = args.next().ok_or("name the game's folder")?;
    let steps: u32 = args.next().and_then(|n| n.parse().ok()).unwrap_or(18_000);
    let mut rt = Runtime::load(Rc::new(DirSource(folder.clone().into())))?;
    let loaded = rt.held();
    let (w, h, _) = rt.size();
    let (mut frame, mut input, mut seed) = (Frame::new(w, h), Input::default(), 0x2545_f491u32);
    let (mut most, mut times) = (loaded, Vec::with_capacity(steps as usize));
    for _ in 0..steps {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        if (seed >> 16) % 6 == 0 {
            let key = KEYS[(seed >> 20) as usize % KEYS.len()];
            if input.down.contains(key) { input.key_up(key) } else { input.key_down(key) }
        }
        let t = Instant::now();
        rt.frame(pxs_runtime::runtime::STEP, &mut input);
        rt.render(&mut frame);
        times.push(t.elapsed().as_secs_f64() * 1e6);
        rt.take_sounds();
        rt.take_log();
        most = most.most(rt.held());
        if let Some(e) = &rt.error {
            return Err(format!("the game stopped: {e}"));
        }
    }
    times.sort_by(f64::total_cmp);
    let at = |part: f64| times[((times.len() - 1) as f64 * part) as usize];
    let mean = times.iter().sum::<f64>() / times.len() as f64;
    println!("{folder}: {steps} steps; Lua {:.1} MB loaded, {:.1} MB at most; {} draws and {} sprites at most", loaded.lua as f64 / 1048576.0, most.lua as f64 / 1048576.0, most.draws, most.sprites);
    println!("  a step with its picture: mean {mean:.0} µs, median {:.0} µs, 99 of 100 under {:.0} µs", at(0.5), at(0.99));
    Ok(())
}
