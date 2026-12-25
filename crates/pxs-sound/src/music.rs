//! The game's music on the computer's sound output: the device asks for samples and this hands it the runtime's
//! (`pxs_runtime::music`), made as they are needed on the device's own thread. So the music goes on through a frame
//! that takes long, and what the game says of it (a channel up, another song) is heard with the device's next buffer.

use pxs_runtime::music::Music;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::Arc;
use std::time::Duration;

const BLOCK: usize = 256;
/// What one sample moves the loudness towards what is asked for: all the way in 6 ms, so a pause does not click.
const GLIDE: f32 = 1.0 / 256.0;

#[derive(Default)]
struct Asked {
    /// how loud, as the bits of an f32
    level: AtomicU32,
    paused: AtomicBool,
    over: AtomicBool,
}

/// The game's music while it plays. Dropped, it ends.
pub(crate) struct Playing {
    pub(crate) music: Music,
    asked: Arc<Asked>,
}

impl Playing {
    pub(crate) fn new(music: Music, level: f32, paused: bool) -> (Playing, Stream) {
        let asked = Arc::new(Asked::default());
        let p = Playing { music: music.clone(), asked: asked.clone() };
        p.level(level);
        p.pause(paused);
        (p, Stream { music, asked, block: [0.0; BLOCK], at: BLOCK, gain: if paused { 0.0 } else { level } })
    }

    pub(crate) fn level(&self, level: f32) {
        self.asked.level.store(level.to_bits(), Relaxed);
    }

    pub(crate) fn pause(&self, paused: bool) {
        self.asked.paused.store(paused, Relaxed);
    }
}

impl Drop for Playing {
    fn drop(&mut self) {
        self.asked.over.store(true, Relaxed);
    }
}

/// The samples as rodio asks for them, one at a time. At a level of 0 the music runs on unheard; paused it stands.
pub(crate) struct Stream {
    music: Music,
    asked: Arc<Asked>,
    block: [f32; BLOCK],
    at: usize,
    gain: f32,
}

impl Iterator for Stream {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.asked.over.load(Relaxed) {
            return None;
        }
        let paused = self.asked.paused.load(Relaxed);
        let to = if paused { 0.0 } else { f32::from_bits(self.asked.level.load(Relaxed)) };
        self.gain = if self.gain < to { (self.gain + GLIDE).min(to) } else { (self.gain - GLIDE).max(to) };
        if paused && self.gain <= 0.0 {
            return Some(0.0);
        }
        if self.at == BLOCK {
            self.at = 0;
            if !self.music.lock().pull(&mut self.block, 0) {
                self.block.fill(0.0);
            }
        }
        let s = self.block[self.at] * self.gain;
        self.at += 1;
        Some(s)
    }
}

impl rodio::Source for Stream {
    // (one span without an end: rodio converts it to the device's rate in one go, with no seam)
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> u16 {
        1
    }

    fn sample_rate(&self) -> u32 {
        pxs_runtime::synth::RATE
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pxs_runtime::{MemSource, Runtime, SoundEvent};

    fn game() -> (Runtime, Music) {
        let mut m = MemSource::default();
        m.0.insert("game.json".into(), br#"{"name":"T","width":16,"height":16}"#.to_vec());
        let main = r#"
            music.define("a", { tempo = 120, instruments = { lead = { wave = "square" } }, patterns = { a = { lead = "A3:16 | C4:16" } } })
            function init() music.play("a") end
        "#;
        m.0.insert("scripts/main.lua".into(), main.as_bytes().to_vec());
        let mut rt = Runtime::load(std::rc::Rc::new(m)).unwrap();
        rt.step(1.0 / 60.0, &Default::default());
        assert_eq!(rt.error, None);
        let music = rt.take_sounds().into_iter().find_map(|e| if let SoundEvent::Music { music, .. } = e { Some(music) } else { None }).expect("the song");
        (rt, music)
    }

    // What the device gets is the runtime's samples, not one of them changed; paused it stands still without a jump
    // and goes on with the sample after; muted it runs on; dropped it ends.
    #[test]
    fn the_device_gets_the_runtimes_samples_and_a_pause_loses_none() {
        let (rt, music) = game();
        let want = rt.songs()[0].1.render(1, false);
        let (playing, mut stream) = Playing::new(music, 1.0, false);
        let first: Vec<f32> = stream.by_ref().take(10_000).collect();
        assert!(first == want[..10_000]);
        assert!(first.iter().any(|x| x.abs() > 0.01));

        playing.pause(true);
        let fading: Vec<f32> = stream.by_ref().take(255).collect();
        let standing: Vec<f32> = stream.by_ref().take(5_000).collect();
        assert!(standing[1..].iter().all(|x| *x == 0.0), "silent while paused");
        let mut last = first[9_999];
        for (i, x) in fading.iter().enumerate() {
            // (never further from the sample before than the song itself moves there)
            let song = (want[10_000 + i] - want[9_999 + i]).abs();
            assert!((x - last).abs() <= song + 0.001, "a click at {i} of the pause");
            last = *x;
        }
        playing.pause(false);
        let again: Vec<f32> = stream.by_ref().take(2_000).collect();
        let at = 10_000 + 255 + usize::from(standing[0] != 0.0);
        assert!(again[256..] == want[at + 256..at + 2_000], "it goes on where it was");

        playing.level(0.0);
        let muted: Vec<f32> = stream.by_ref().take(3_000).collect();
        assert!(muted[256..].iter().all(|x| *x == 0.0));
        playing.level(1.0);
        let back: Vec<f32> = stream.by_ref().take(1_000).collect();
        let at = at + 2_000 + 3_000;
        assert!(back[256..] == want[at + 256..at + 1_000], "muted, the song went on");
        drop(playing);
        assert_eq!(stream.next(), None);
    }
}
