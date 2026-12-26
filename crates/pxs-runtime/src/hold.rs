//! Sounds that are held (`sound.hold`): wind, an engine, rain, a hum. Such a sound is a few voices without a length; it
//! sounds until the game ends it, and the game moves its loudness, pitch, band and side while it does.
//!
//! The host asks for the samples as it needs them (`Holds::pull`), left and right. They are made 64 at a time, always
//! the same 64 however many are asked for: within them the loudness of each ear, the pitch and the filter go in a
//! straight line from where they were to where they shall be, so nothing the game says makes a jump, which is what a
//! click is. The arithmetic is the synthesizer's (synth.rs), so the samples are the same on every machine.

use crate::gfx::Rng;
use crate::music::rounded;
use crate::synth::{ears, exp, held, ln, wrap, Biquad, Wave, FREQ_MAX, RATE};
use std::sync::{Arc, Mutex, MutexGuard};

/// The most sounds held at a time, and the most voices of one; more are left out.
pub const HOLDS_MOST: usize = 8;
pub const VOICES_MOST: usize = 4;
/// The shortest and the longest time a change takes, in seconds. (Shorter than the shortest would be heard as a click.)
pub const OVER_MIN: f64 = 0.01;
pub const OVER_MAX: f64 = 600.0;
/// How far a sound can be moved from its own pitch, down and up.
pub const PITCH_MIN: f64 = 0.125;
pub const PITCH_MAX: f64 = 8.0;

/// The lowest tone and band, in Hz.
const LOW: f64 = 20.0;
/// How many samples are made at a time.
const N: usize = 64;

fn blocks(secs: f64) -> u32 {
    (held(secs, OVER_MIN, OVER_MAX) * RATE as f64 / N as f64 + 0.5) as u32
}

/// A number on its way to another, a step a block.
#[derive(Clone, Copy)]
struct Glide {
    now: f64,
    to: f64,
    left: u32,
}

impl Glide {
    fn at(v: f64) -> Glide {
        Glide { now: v, to: v, left: 0 }
    }

    fn go(&mut self, to: f64, blocks: u32) {
        (self.to, self.left) = (to, if to == self.now { 0 } else { blocks });
    }

    /// The next block; whether it moved.
    fn step(&mut self) -> bool {
        if self.left == 0 {
            return false;
        }
        self.now += (self.to - self.now) / self.left as f64;
        self.left -= 1;
        if self.left == 0 {
            self.now = self.to;
        }
        true
    }
}

/// A voice as the game describes it: a wave, its pitch in Hz (noise has none), how loud, and the band it passes (its
/// middle in Hz, and its Q).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeldVoice {
    pub wave: Wave,
    pub freq: f64,
    pub vol: f64,
    pub filter: Option<(f64, f64)>,
}

struct Voice {
    of: HeldVoice,
    phase: f64,
    /// how far one sample moves the phase, at the end of the last block
    dt: f64,
    noise: Rng,
    band: Biquad,
}

impl Voice {
    fn new(of: HeldVoice, seed: i32) -> Voice {
        let mut v = Voice { of, phase: 0.0, dt: 0.0, noise: Rng::new(seed), band: Biquad::bandpass(LOW, 1.0) };
        (v.dt, v.band) = v.tuned(1.0, 1.0, 1.0);
        v
    }

    /// What a pitch, and the filter's own pitch and Q, make of it.
    fn tuned(&self, pitch: f64, filter: f64, q: f64) -> (f64, Biquad) {
        let (mid, own) = self.of.filter.unwrap_or((LOW, 1.0));
        (held(self.of.freq * pitch, LOW, FREQ_MAX) / RATE as f64, Biquad::bandpass(held(mid * pitch * filter, LOW, FREQ_MAX), held(own * q, 0.1, 30.0)))
    }

    /// Adds its next block to `out`, moving to another pitch and band on the way.
    fn add(&mut self, out: &mut [f64; N], to: Option<(f64, Biquad)>) {
        let mut s = [0.0f64; N];
        match self.of.wave {
            Wave::Noise => s.iter_mut().for_each(|s| *s = 2.0 * self.noise.next() - 1.0),
            tone => {
                let end = to.as_ref().map_or(self.dt, |t| t.0);
                let more = (end - self.dt) / N as f64;
                for s in &mut s {
                    self.dt += more;
                    *s = tone.at(self.phase, self.dt);
                    self.phase = wrap(self.phase + self.dt);
                }
                self.dt = end;
            }
        }
        if self.of.filter.is_some() {
            match &to {
                Some((_, b)) => self.band.run_to(&mut s, b),
                None => s.iter_mut().for_each(|s| *s = self.band.run(*s)),
            }
        }
        for (o, s) in out.iter_mut().zip(s) {
            *o += s * self.of.vol;
        }
    }
}

/// What a game says of a sound it holds; what is None stays as it is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Change {
    pub volume: Option<f64>,
    /// how many times its own pitch, its filters' too
    pub pitch: Option<f64>,
    pub side: Option<f64>,
    /// the middle of its first filter's band in Hz (the others keep their distance), and that filter's Q
    pub filter: Option<f64>,
    pub q: Option<f64>,
}

struct Hold {
    id: u32,
    voices: Vec<Voice>,
    volume: Glide,
    side: Glide,
    /// natural logarithms, so a glide takes as long for each octave
    pitch: Glide,
    filter: Glide,
    q: Glide,
    /// how loud each ear was at the end of the last block
    ears: (f64, f64),
    /// no sample of it was made yet: it may still begin anywhere
    fresh: bool,
    ending: bool,
}

impl Hold {
    fn change(&mut self, c: &Change, blocks: u32) {
        if let Some(v) = c.volume {
            self.volume.go(v, blocks);
        }
        let first = self.voices.iter().find_map(|v| v.of.filter);
        let blocks = if self.fresh { 0 } else { blocks };
        let go = |g: &mut Glide, to: Option<f64>| {
            if let Some(to) = to {
                g.go(to, blocks);
                if blocks == 0 {
                    g.now = to;
                }
            }
        };
        go(&mut self.side, c.side);
        go(&mut self.pitch, c.pitch.map(ln));
        if let Some((f, q)) = first {
            go(&mut self.filter, c.filter.map(|to| ln(to / f)));
            go(&mut self.q, c.q.map(|to| ln(to / q)));
        }
    }

    /// Adds its next block to both ears.
    fn add(&mut self, out: &mut [[f64; 2]; N]) {
        let was = self.ears;
        if self.volume.step() | self.side.step() | self.fresh {
            let (l, r) = ears(self.side.now);
            self.ears = (self.volume.now * l, self.volume.now * r);
        }
        let moved = self.pitch.step() | self.filter.step() | self.q.step() | self.fresh;
        let (pitch, filter, q) = if moved { (exp(self.pitch.now), exp(self.filter.now), exp(self.q.now)) } else { (1.0, 1.0, 1.0) };
        // (what nobody hears costs nothing: it stands still, and is at its new pitch when it is heard again)
        if self.fresh || (was, self.ears) == ((0.0, 0.0), (0.0, 0.0)) {
            for v in self.voices.iter_mut().filter(|_| moved) {
                let (dt, band) = v.tuned(pitch, filter, q);
                v.dt = dt;
                v.band.become_like(&band);
            }
            self.fresh = false;
            if (was, self.ears) == ((0.0, 0.0), (0.0, 0.0)) {
                return;
            }
        }
        let mut mono = [0.0f64; N];
        for v in &mut self.voices {
            let to = moved.then(|| v.tuned(pitch, filter, q));
            v.add(&mut mono, to);
        }
        let (l, r) = ((self.ears.0 - was.0) / N as f64, (self.ears.1 - was.1) / N as f64);
        for (i, (o, m)) in out.iter_mut().zip(mono).enumerate() {
            let i = (i + 1) as f64;
            o[0] += m * (was.0 + l * i);
            o[1] += m * (was.1 + r * i);
        }
    }
}

/// The sounds a game holds.
pub struct Holds {
    all: Vec<Hold>,
    made: u32,
    block: [[f32; 2]; N],
    /// how much of the block was handed out
    at: usize,
}

impl Default for Holds {
    fn default() -> Holds {
        Holds { all: vec![], made: 0, block: [[0.0; 2]; N], at: N }
    }
}

impl Holds {
    /// Begins to hold a sound that rises to its loudness within `over` seconds. Its number; None: as many as can be
    /// are held already.
    pub fn start(&mut self, voices: &[HeldVoice], how: &Change, over: f64) -> Option<u32> {
        if self.held() >= HOLDS_MOST {
            return None;
        }
        self.made = self.made.wrapping_add(1);
        let seed = |i: usize| 0x401d_0000u32.wrapping_add(self.made.wrapping_mul(VOICES_MOST as u32)).wrapping_add(i as u32) as i32;
        let voices = voices.iter().take(VOICES_MOST).enumerate().map(|(i, v)| Voice::new(*v, seed(i))).collect();
        let still = Glide::at(0.0);
        let mut h = Hold { id: self.made, voices, volume: still, side: still, pitch: still, filter: still, q: still, ears: (0.0, 0.0), fresh: true, ending: false };
        h.change(&Change { volume: how.volume.or(Some(1.0)), ..*how }, blocks(over));
        self.all.push(h);
        Some(self.made)
    }

    /// How many are held (those that fade out no longer are).
    pub fn held(&self) -> usize {
        self.all.iter().filter(|h| !h.ending).count()
    }

    /// Moves one within `over` seconds; nothing for one that was ended.
    pub fn set(&mut self, id: u32, to: &Change, over: f64) {
        if let Some(h) = self.all.iter_mut().find(|h| h.id == id && !h.ending) {
            h.change(to, blocks(over));
        }
    }

    /// Ends one, or all of them, within `over` seconds.
    pub fn end(&mut self, id: Option<u32>, over: f64) {
        for h in self.all.iter_mut().filter(|h| !h.ending && id.is_none_or(|id| h.id == id)) {
            h.volume.go(0.0, blocks(over));
            h.ending = true;
        }
        // (one that was never heard is over at once. Of those that fade the oldest go quickly when there are too many)
        self.all.retain(|h| !h.ending || !h.fresh);
        let fading = self.all.iter().filter(|h| h.ending).count();
        for h in self.all.iter_mut().filter(|h| h.ending).take(fading.saturating_sub(HOLDS_MOST)) {
            let soon = h.volume.left.min(blocks(OVER_MIN));
            h.volume.go(0.0, soon);
        }
    }

    /// The next samples, left and right, 44,100 of each a second and each within -1..1. False: nothing is held and
    /// nothing fades any more, and nothing was written.
    pub fn pull(&mut self, out: &mut [[f32; 2]]) -> bool {
        if self.all.is_empty() && self.at == N {
            return false;
        }
        for (i, o) in out.iter_mut().enumerate() {
            if self.at == N {
                if self.all.is_empty() {
                    out[i..].fill([0.0; 2]);
                    break;
                }
                self.next();
            }
            *o = self.block[self.at];
            self.at += 1;
        }
        true
    }

    fn next(&mut self) {
        let mut mix = [[0.0f64; 2]; N];
        for h in &mut self.all {
            h.add(&mut mix);
        }
        self.all.retain(|h| !(h.ending && h.volume.left == 0));
        for (b, m) in self.block.iter_mut().zip(mix) {
            *b = m.map(|s| rounded(s) as f32);
        }
        self.at = 0;
    }
}

/// The sounds a game holds, shared by the game (which says how they sound) and the host (which asks for their samples,
/// maybe on the thread of the sound device).
#[derive(Clone, Default)]
pub struct Held(Arc<Mutex<Holds>>);

impl Held {
    pub fn lock(&self) -> MutexGuard<'_, Holds> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Held")
    }
}

impl PartialEq for Held {
    fn eq(&self, other: &Held) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
