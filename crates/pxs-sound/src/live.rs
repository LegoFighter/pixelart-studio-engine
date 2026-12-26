//! What is made while it sounds, on the computer's sound output: the game's music (`pxs_runtime::music`) and the sounds it
//! holds (`pxs_runtime::hold`). The device asks for samples and this hands it the runtime's, made as they are needed on
//! the device's own thread. So they go on through a frame that takes long, and what the game says of them (a channel
//! up, another song, more wind) is heard with the device's next buffer.

use pxs_runtime::hold::Held;
use pxs_runtime::music::Music;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::Arc;
use std::time::Duration;

const BLOCK: usize = 256;
/// What one sample moves the loudness towards what is asked for: all the way in 6 ms, so a pause does not click.
const GLIDE: f32 = 1.0 / 256.0;

/// Where the samples come from: a block of them, with those of each moment beside each other (left, right).
pub(crate) trait Live: Clone + PartialEq + Send + 'static {
    /// Whether it fades when it is dropped, instead of ending with the next sample.
    const FADES: bool;
    fn channels(&self) -> usize;
    /// False: there is nothing now.
    fn fill(&self, block: &mut [f32; BLOCK]) -> bool;
}

impl Live for Music {
    const FADES: bool = false;

    fn channels(&self) -> usize {
        1
    }

    fn fill(&self, block: &mut [f32; BLOCK]) -> bool {
        self.lock().pull(block, 0)
    }
}

/// The sounds held, for a device with two ears or more or, `one`, for one that has a single speaker.
#[derive(Clone, PartialEq)]
pub(crate) struct Ears {
    pub(crate) held: Held,
    pub(crate) one: bool,
}

impl Live for Ears {
    const FADES: bool = true;

    fn channels(&self) -> usize {
        if self.one { 1 } else { 2 }
    }

    fn fill(&self, block: &mut [f32; BLOCK]) -> bool {
        if !self.one {
            return self.held.lock().pull(block.as_chunks_mut::<2>().0);
        }
        let mut both = [[0.0; 2]; BLOCK];
        let some = self.held.lock().pull(&mut both);
        for (b, [l, r]) in block.iter_mut().zip(both) {
            *b = (l + r) / 2.0;
        }
        some
    }
}

#[derive(Default)]
struct Asked {
    /// how loud, as the bits of an f32
    level: AtomicU32,
    paused: AtomicBool,
    over: AtomicBool,
}

/// One of them while it plays. Dropped, it ends.
pub(crate) struct Playing<T> {
    pub(crate) of: T,
    asked: Arc<Asked>,
}

impl<T: Live> Playing<T> {
    pub(crate) fn new(of: T, level: f32, paused: bool) -> (Playing<T>, Stream<T>) {
        let asked = Arc::new(Asked::default());
        let p = Playing { of: of.clone(), asked: asked.clone() };
        p.level(level);
        p.pause(paused);
        (p, Stream { of, asked, block: [0.0; BLOCK], at: BLOCK, gain: if paused { 0.0 } else { level }, stands: false, channel: 0 })
    }

    pub(crate) fn level(&self, level: f32) {
        self.asked.level.store(level.to_bits(), Relaxed);
    }

    pub(crate) fn pause(&self, paused: bool) {
        self.asked.paused.store(paused, Relaxed);
    }
}

impl<T> Drop for Playing<T> {
    fn drop(&mut self) {
        self.asked.over.store(true, Relaxed);
    }
}

/// The samples as rodio asks for them, one at a time. At a level of 0 the music runs on unheard; paused it stands.
pub(crate) struct Stream<T> {
    of: T,
    asked: Arc<Asked>,
    block: [f32; BLOCK],
    at: usize,
    gain: f32,
    /// it is paused and silent
    stands: bool,
    /// whose sample is next, of this moment
    channel: usize,
}

impl<T: Live> Iterator for Stream<T> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        // (what holds for a moment holds for each of its channels)
        if self.channel == 0 {
            let over = self.asked.over.load(Relaxed);
            let paused = self.asked.paused.load(Relaxed);
            let to = if paused || over { 0.0 } else { f32::from_bits(self.asked.level.load(Relaxed)) };
            self.gain = if self.gain < to { (self.gain + GLIDE).min(to) } else { (self.gain - GLIDE).max(to) };
            if over && (!T::FADES || self.gain <= 0.0) {
                return None;
            }
            self.stands = paused && self.gain <= 0.0;
            if !self.stands && self.at == BLOCK {
                self.at = 0;
                if !self.of.fill(&mut self.block) {
                    self.block.fill(0.0);
                }
            }
        }
        self.channel = (self.channel + 1) % self.of.channels();
        if self.stands {
            return Some(0.0);
        }
        let s = self.block[self.at] * self.gain;
        self.at += 1;
        Some(s)
    }
}

impl<T: Live> rodio::Source for Stream<T> {
    // (one span without an end: rodio converts it to the device's rate in one go, with no seam)
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> u16 {
        self.of.channels() as u16
    }

    fn sample_rate(&self) -> u32 {
        pxs_runtime::synth::RATE
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// A sound from one side: what `of` plays, mixed to one channel, as loud in each ear as `ears` says.
pub(crate) struct Sided<S> {
    of: S,
    ears: (f32, f32),
    right: Option<f32>,
}

impl<S> Sided<S> {
    pub(crate) fn new(of: S, side: f32) -> Sided<S> {
        let (l, r) = pxs_runtime::synth::ears(side as f64);
        Sided { of, ears: (l as f32, r as f32), right: None }
    }
}

impl<S: rodio::Source> Iterator for Sided<S> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if let Some(r) = self.right.take() {
            return Some(r);
        }
        let n = self.of.channels().max(1);
        let mut sum = self.of.next()?;
        for _ in 1..n {
            sum += self.of.next().unwrap_or(0.0);
        }
        let s = sum / n as f32;
        self.right = Some(s * self.ears.1);
        Some(s * self.ears.0)
    }
}

impl<S: rodio::Source> rodio::Source for Sided<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.of.current_span_len().map(|n| n.div_ceil(self.of.channels().max(1) as usize) * 2 + usize::from(self.right.is_some()))
    }

    fn channels(&self) -> u16 {
        2
    }

    fn sample_rate(&self) -> u32 {
        self.of.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.of.total_duration()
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

    fn held() -> Held {
        let mut m = MemSource::default();
        m.0.insert("game.json".into(), br#"{"name":"T","width":16,"height":16}"#.to_vec());
        m.0.insert("scripts/main.lua".into(), b"function init() sound.hold({ wave = 'sine', freq = 300, vol = 0.5 }, { side = 0.5 }) end".to_vec());
        let mut rt = Runtime::load(std::rc::Rc::new(m)).unwrap();
        rt.step(1.0 / 60.0, &Default::default());
        assert_eq!(rt.error, None);
        rt.take_sounds().into_iter().find_map(|e| if let SoundEvent::Hold { held } = e { Some(held) } else { None }).expect("the sound held")
    }

    // A sound held goes to the device left and right beside each other; a pause and the end fade both alike, and what is
    // left out while it stands is a whole number of moments, so left stays left.
    #[test]
    fn what_is_held_reaches_both_ears_and_fades_at_a_pause_and_at_the_end() {
        let mut want = vec![[0.0f32; 2]; 30_000];
        assert!(held().lock().pull(&mut want));
        let (playing, mut stream) = Playing::new(Ears { held: held(), one: false }, 1.0, false);
        assert_eq!(rodio::Source::channels(&stream), 2);
        let mut take = |n: usize| stream.by_ref().take(2 * n).collect::<Vec<f32>>().as_chunks::<2>().0.to_vec();
        assert!(take(10_000) == want[..10_000]);
        playing.pause(true);
        let fading = take(700);
        assert!(fading[256..].iter().all(|x| *x == [0.0; 2]) && fading[0] != [0.0; 2]);
        playing.pause(false);
        assert!(take(1_000)[256..] == want[10_000 + 255 + 256..][..744], "it goes on where it was");
        drop(playing);
        let end: Vec<f32> = stream.collect();
        assert!((500..=512).contains(&end.len()), "{}", end.len());
        assert!(end.as_chunks::<2>().0.windows(2).all(|w| (w[1][1] - w[0][1]).abs() < 0.04), "no click");

        let (_playing, stream) = Playing::new(Ears { held: held(), one: true }, 1.0, false);
        let one: Vec<f32> = stream.take(3_000).collect();
        assert!(one.iter().zip(&want).all(|(m, [l, r])| *m == (l + r) / 2.0), "one speaker has both ears");
    }

    // A sound from a side has two channels, as loud together as it was; more channels than one are mixed first.
    #[test]
    fn a_sound_from_a_side_has_an_ear_for_each_channel() {
        use rodio::Source as _;
        let src = |ch: u16, s: &[f32]| rodio::buffer::SamplesBuffer::new(ch, 44_100, s.to_vec());
        let left = Sided::new(src(1, &[0.5, -0.25, 0.1]), -1.0);
        assert_eq!((left.channels(), left.sample_rate()), (2, 44_100));
        let left: Vec<f32> = left.collect();
        assert_eq!(left.len(), 6);
        assert!(left.as_chunks::<2>().0.iter().zip([0.5, -0.25, 0.1]).all(|([l, r], s)| (l - s * std::f32::consts::SQRT_2).abs() < 1e-6 && r.abs() < 1e-9), "{left:?}");
        let both: Vec<f32> = Sided::new(src(2, &[0.5, 0.1, 0.2, 0.4]), 0.0).collect();
        assert_eq!(both, [0.3, 0.3, 0.3, 0.3].map(|x: f32| x).to_vec());
        for side in [-1.0, -0.6, 0.0, 0.3, 1.0] {
            let v: Vec<f32> = Sided::new(src(1, &[1.0]), side).collect();
            assert!((v[0] * v[0] + v[1] * v[1] - 2.0).abs() < 1e-6, "{side}");
        }
    }
}
