//! Holds the pictures of a game against those of another build: a sum over every picture of a run whose keys are always
//! the same, on whole pixels and with the camera that glides, and what each part of a picture cost. Whoever makes the
//! drawing faster runs it before and after: the sums must not change.
//!
//! `cargo run --release -p pxs-runtime --example same -- <steps> <a game's folder>...`

use pxs_runtime::{DirSource, Frame, Glide, Input, Runtime};
use std::rc::Rc;
use std::time::Instant;

const KEYS: [&str; 12] = ["left", "right", "up", "down", "a", "d", "w", "s", "space", "z", "x", "enter"];

fn sum(mut h: u64, px: &[u32]) -> u64 {
    for p in px {
        h = (h ^ *p as u64).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(5);
    }
    h
}

fn mid(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let steps: u32 = args.next().and_then(|n| n.parse().ok()).ok_or("say how many steps")?;
    for folder in args {
        let mut rt = Runtime::load_within(Rc::new(DirSource(folder.clone().into())), u64::MAX)?;
        rt.set_hands(std::env::var("HANDS").ok().and_then(|h| h.parse().ok()).unwrap_or(1));
        let (w, h, _) = rt.size();
        let (mut frame, mut glide, mut input, mut seed) = (Frame::new(w, h), Glide::new(w, h), Input::default(), 0x2545_f491u32);
        let (mut whole, mut parts) = (0xcbf2_9ce4_8422_2325u64, 0xcbf2_9ce4_8422_2325u64);
        let (mut a, mut b, mut c) = (vec![], vec![], vec![]);
        for _ in 0..steps {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            if (seed >> 16) % 6 == 0 {
                let key = KEYS[(seed >> 20) as usize % KEYS.len()];
                if input.down.contains(key) { input.key_up(key) } else { input.key_down(key) }
            }
            let t = Instant::now();
            rt.frame(pxs_runtime::runtime::STEP, &mut input);
            a.push(t.elapsed().as_secs_f64() * 1e3);
            let t = Instant::now();
            rt.render(&mut frame);
            b.push(t.elapsed().as_secs_f64() * 1e3);
            let t = Instant::now();
            rt.render_glide(&mut glide);
            c.push(t.elapsed().as_secs_f64() * 1e3);
            whole = sum(whole, &frame.px);
            parts = sum(sum(parts, &glide.frame.px), &[glide.part.0.to_bits(), glide.part.1.to_bits(), glide.step.0]);
            rt.take_sounds();
            rt.take_log();
            if let Some(e) = &rt.error {
                return Err(format!("{folder} stopped: {e}"));
            }
        }
        let name = folder.trim_end_matches('/').rsplit('/').next().unwrap_or_default().to_string();
        println!("{name:16} {whole:016x} {parts:016x}");
        eprintln!("{name:16} the game {:5.2} ms, its picture {:5.2} ms, gliding {:5.2} ms", mid(&mut a), mid(&mut b), mid(&mut c));
    }
    Ok(())
}
