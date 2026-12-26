//! The synthesizer: a game makes its sounds in code, as our own pixel games do. Those games have no sound files; every sound of theirs is a few oscillators and noise bursts with an
//! envelope (pixel-core's `RetroAudio`: `tone` and `noise`, and sixteen named effects built from them). This module
//! holds exactly what they use and nothing more:
//!
//! - a voice is a sine, triangle, sawtooth or square oscillator, or white noise;
//! - its pitch may slide to another over its length (an exponential sweep);
//! - its loudness rises in a straight line (the attack), holds, and falls exponentially to silence (the decay);
//! - it may pass a band-pass filter (the games filter their noise bursts and nothing else, always with a band-pass);
//! - it may start late, so a cue is a few voices in a row or on top of each other;
//! - the mix of a cue never leaves -1..1: a cue that would is turned down as a whole.
//!
//! A cue is rendered to mono samples at 44.1 kHz. **The same cue gives the same samples on every machine**: all of it
//! is IEEE 754 addition, subtraction, multiplication and division on `f64`, whole-number arithmetic and conversions,
//! which every platform computes alike. Nothing here calls the platform's maths library (`sin`, `exp`, `ln`, `pow`
//! differ in their last bit between the C libraries of Linux, Windows, macOS and the browser's): the three functions
//! needed are short series written out below. Rust never fuses a multiplication and an addition by itself, and no
//! thread or clock is involved. The noise is a seeded generator (Mulberry32), not the system's randomness.

use crate::gfx::Rng;

/// Samples a second, of every cue, on every player.
pub const RATE: u32 = 44_100;
/// The most voices one cue has; more are left out.
pub const MAX_VOICES: usize = 16;
/// The longest a cue lasts, in seconds; what would sound later is cut.
pub const MAX_SECS: f64 = 4.0;
/// The most voices that sound at once over all cues; a cue that would pass it is left out.
pub const MAX_AT_ONCE: usize = 64;

/// What `RetroAudio` calls silence (-80 dB): where an attack begins and a decay ends.
pub const FLOOR: f64 = 0.0001;
/// The lowest and the highest pitch of a tone, in Hz (`RetroAudio` holds every tone at 40 Hz or above).
pub const FREQ_MIN: f64 = 40.0;
pub const FREQ_MAX: f64 = 20_000.0;
/// The Q of the band-pass when a voice names only its frequency (`RetroAudio`'s).
pub const Q: f64 = 1.2;
/// How high the flat part of a square and of a sawtooth stands. Web Audio builds both from their overtones and then
/// brings the highest point, the overshoot at each jump included, down to 1; the flat part is left at 1 / 1.179
/// (measured in Chromium: a 441 Hz square of gain 1 has an effective value of 0.8437).
pub const FLAT: f64 = 0.8482;

const TAU: f64 = 6.283_185_307_179_586;
const LN2: f64 = 0.693_147_180_559_945_3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Wave {
    Sine,
    Triangle,
    Sawtooth,
    Square,
    Noise,
}

impl Wave {
    pub const NAMES: [&'static str; 5] = ["sine", "triangle", "sawtooth", "square", "noise"];

    pub fn named(name: &str) -> Option<Wave> {
        Some(match name {
            "sine" => Wave::Sine,
            "triangle" => Wave::Triangle,
            "sawtooth" | "saw" => Wave::Sawtooth,
            "square" => Wave::Square,
            "noise" => Wave::Noise,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        Wave::NAMES[self as usize]
    }

    /// How high a tone stands at `phase` (0..1) when one sample moves the phase by `dt`: within -1..1 (0 for noise,
    /// which has no phase). A cue's voices and the notes of a song (music.rs) are drawn by this one function.
    #[inline]
    pub(crate) fn at(self, phase: f64, dt: f64) -> f64 {
        match self {
            Wave::Sine => sin_turns(phase),
            Wave::Triangle => {
                if phase < 0.25 {
                    4.0 * phase
                } else if phase < 0.75 {
                    2.0 - 4.0 * phase
                } else {
                    4.0 * phase - 4.0
                }
            }
            // (both start at 0 and rise, as Web Audio's do; the jump is smoothed over the two samples round
            // it, so the overtones above half the sample rate do not fold back as false tones)
            Wave::Sawtooth => {
                let p = wrap(phase + 0.5);
                (2.0 * p - 1.0 - blep(p, dt)) * FLAT
            }
            Wave::Square => ((if phase < 0.5 { 1.0 } else { -1.0 }) + blep(phase, dt) - blep(wrap(phase + 0.5), dt)) * FLAT,
            Wave::Noise => 0.0,
        }
    }
}

/// One voice of a cue, every number within its limits (`Voice::new` brings them there).
#[derive(Clone, Debug, PartialEq)]
pub struct Voice {
    pub wave: Wave,
    /// Hz at its start (a tone; noise has no pitch)
    pub freq: f64,
    /// Hz at its end: the pitch slides there over the whole length, by the same ratio in the same time
    pub to: Option<f64>,
    /// its length in seconds
    pub dur: f64,
    /// how loud it is at its loudest, 0 to 1
    pub vol: f64,
    /// seconds its loudness rises, in a straight line from silence
    pub attack: f64,
    /// seconds its loudness falls at the end, exponentially down to silence; between the two it holds
    pub decay: f64,
    /// seconds before it starts
    pub delay: f64,
    /// a band-pass it passes: its middle in Hz, and its Q
    pub filter: Option<(f64, f64)>,
}

pub(crate) fn held(x: f64, lo: f64, hi: f64) -> f64 {
    if x.is_nan() { lo } else { x.clamp(lo, hi) }
}

impl Voice {
    /// A voice as `RetroAudio` shapes it when nothing else is said: a tone rises for 12 ms (or a quarter of its
    /// length when that is shorter), noise begins at once, and both fall away over all the rest. Numbers out of
    /// range are brought into it. None: a voice with no length.
    #[allow(clippy::too_many_arguments)]
    pub fn new(wave: Wave, freq: f64, to: Option<f64>, dur: f64, vol: f64, attack: Option<f64>, decay: Option<f64>, delay: f64, filter: Option<(f64, f64)>) -> Option<Voice> {
        if dur.is_nan() || dur <= 0.0 {
            return None;
        }
        let dur = dur.min(MAX_SECS);
        let attack = held(attack.unwrap_or(if wave == Wave::Noise { 0.0 } else { (dur * 0.25).min(0.012) }), 0.0, dur);
        let decay = held(decay.unwrap_or(dur - attack), 0.0, dur - attack);
        Some(Voice {
            wave,
            freq: if wave == Wave::Noise { 0.0 } else { held(freq, FREQ_MIN, FREQ_MAX) },
            to: to.filter(|t| wave != Wave::Noise && t.is_finite() && *t > 0.0).map(|t| t.min(FREQ_MAX)),
            dur,
            vol: held(vol, 0.0, 1.0),
            attack,
            decay,
            delay: held(delay, 0.0, MAX_SECS),
            filter: filter.filter(|(f, _)| f.is_finite() && *f > 0.0).map(|(f, q)| (f.min(FREQ_MAX), held(q, 0.1, 30.0))),
        })
    }

    /// `RetroAudio.tone(freq, dur, wave, gain, slideTo, delay)`.
    pub fn tone(freq: f64, dur: f64, wave: Wave, gain: f64, slide_to: Option<f64>, delay: f64) -> Option<Voice> {
        Voice::new(wave, freq, slide_to, dur, gain, None, None, delay, None)
    }

    /// `RetroAudio.noise(dur, gain, filterFreq, delay)`.
    pub fn noise(dur: f64, gain: f64, filter_freq: f64, delay: f64) -> Option<Voice> {
        Voice::new(Wave::Noise, 0.0, None, dur, gain, None, None, delay, Some((filter_freq, Q)))
    }

    /// The samples it covers in its cue: the first, and how many (cut where the longest cue ends).
    fn span(&self) -> (usize, usize) {
        let rate = RATE as f64;
        let most = (MAX_SECS * rate) as usize;
        let start = ((self.delay * rate + 0.5) as usize).min(most);
        (start, ((self.dur * rate) as usize).max(1).min(most - start))
    }

    /// Its samples, added to `mix`. `pitch` multiplies its frequencies (the tone's, the slide's end, the filter's
    /// middle) and leaves its length alone, as `RetroAudio.play(kind, pitch)` does; `nth` is its place in the cue,
    /// which seeds its noise.
    fn add(&self, mix: &mut [f64], pitch: f64, nth: usize) {
        let rate = RATE as f64;
        let (start, n) = self.span();
        let n = n.min(mix.len().saturating_sub(start));
        if n == 0 || self.vol <= 0.0 {
            return;
        }
        // the pitch: f0, and each sample that many times the one before when it slides (RetroAudio slides only to
        // a pitch above 20 Hz)
        let f0 = held(self.freq * pitch, FREQ_MIN, FREQ_MAX);
        let slide = match self.to.map(|t| (t * pitch).min(FREQ_MAX)) {
            Some(f1) if f1 > 20.0 && self.wave != Wave::Noise => exp(ln(f1 / f0) / (self.dur * rate)),
            _ => 1.0,
        };
        // the loudness: up in a straight line from the floor, level, then down by the same ratio each sample
        let floor = FLOOR.min(self.vol);
        let fall_at = self.dur - self.decay;
        let fall = if self.decay > 0.0 && self.vol > FLOOR { ln(FLOOR / self.vol) / self.decay } else { 0.0 };
        let fall_step = exp(fall / rate);
        let mut falling: Option<f64> = None;
        let mut filter = self.filter.map(|(f, q)| Biquad::bandpass(held(f * pitch, 20.0, FREQ_MAX), q));
        let mut noise = Rng::new(0x5eed_0000u32.wrapping_add(nth as u32) as i32);
        let (mut phase, mut f) = (0.0f64, f0);
        for (i, out) in mix[start..start + n].iter_mut().enumerate() {
            let t = i as f64 / rate;
            let gain = if t < self.attack {
                floor + (self.vol - floor) * (t / self.attack)
            } else if t < fall_at {
                self.vol
            } else {
                let g = match falling {
                    Some(g) => g * fall_step,
                    None => self.vol * exp(fall * (t - fall_at)),
                };
                falling = Some(g);
                g
            };
            let dt = f / rate;
            let mut s = match self.wave {
                Wave::Noise => 2.0 * noise.next() - 1.0,
                tone => tone.at(phase, dt),
            };
            if let Some(b) = &mut filter {
                s = b.run(s);
            }
            *out += s * gain;
            phase = wrap(phase + dt);
            f *= slide;
        }
    }
}

/// A cue: its voices, as they were given.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Cue {
    pub voices: Vec<Voice>,
}

impl Cue {
    /// How many samples it lasts: up to the end of the voice that ends last.
    pub fn len(&self) -> usize {
        self.voices.iter().take(MAX_VOICES).map(|v| v.span().0 + v.span().1).max().unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// How long it lasts, in seconds.
    pub fn secs(&self) -> f64 {
        self.len() as f64 / RATE as f64
    }

    /// Its samples at `pitch` (1: as written): mono, `RATE` a second, each within -1..1. The voices are added up;
    /// if the sum leaves -1..1 anywhere, the whole cue is turned down until its loudest sample is 1 (so it never
    /// clips, and keeps its shape).
    pub fn render(&self, pitch: f64) -> Vec<f32> {
        let pitch = if pitch.is_finite() && pitch > 0.0 { pitch } else { 1.0 };
        let mut mix = vec![0.0f64; self.len()];
        for (nth, v) in self.voices.iter().take(MAX_VOICES).enumerate() {
            v.add(&mut mix, pitch, nth);
        }
        let peak = mix.iter().fold(0.0f64, |m, s| if s.abs() > m { s.abs() } else { m });
        let turn = if peak > 1.0 { 1.0 / peak } else { 1.0 };
        mix.iter().map(|s| (s * turn).clamp(-1.0, 1.0) as f32).collect()
    }
}

/// A cue as it sounds: its samples.
pub struct Pcm {
    /// its number in the game that made it: the same number, the same samples (a host may keep what it made of them)
    pub id: u32,
    pub rate: u32,
    /// mono, each within -1..1
    pub samples: Vec<f32>,
    /// its loudest sample, as a positive number
    pub peak: f32,
}

impl Pcm {
    pub fn new(id: u32, samples: Vec<f32>) -> Pcm {
        let peak = samples.iter().fold(0.0f32, |m, s| if s.abs() > m { s.abs() } else { m });
        Pcm { id, rate: RATE, samples, peak }
    }

    pub fn secs(&self) -> f64 {
        self.samples.len() as f64 / self.rate as f64
    }

    /// The samples as a WAV file: 16 bit, mono.
    pub fn wav(&self) -> Vec<u8> {
        wav(&self.samples, self.rate)
    }
}

impl std::fmt::Debug for Pcm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Pcm(#{}, {} samples at {} Hz)", self.id, self.samples.len(), self.rate)
    }
}

impl PartialEq for Pcm {
    fn eq(&self, other: &Pcm) -> bool {
        self.rate == other.rate && self.samples == other.samples
    }
}

/// Mono samples as a WAV file of 16 bit.
pub fn wav(samples: &[f32], rate: u32) -> Vec<u8> {
    let bytes = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&bytes.to_le_bytes());
    for s in samples {
        let v = s.clamp(-1.0, 1.0) as f64 * 32767.0;
        out.extend_from_slice(&((v + if v < 0.0 { -0.5 } else { 0.5 }) as i16).to_le_bytes());
    }
    out
}

/// A band-pass as Web Audio's `BiquadFilterNode` of type "bandpass" (its formulas, 0 dB at the middle).
pub struct Biquad {
    b0: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl Biquad {
    pub fn bandpass(freq: f64, q: f64) -> Biquad {
        let turns = freq / RATE as f64;
        let alpha = sin_turns(turns) / (2.0 * q);
        let a0 = 1.0 + alpha;
        Biquad { b0: alpha / a0, b2: -alpha / a0, a1: -2.0 * sin_turns(wrap(turns + 0.25)) / a0, a2: (1.0 - alpha) / a0, x1: 0.0, x2: 0.0, y1: 0.0, y2: 0.0 }
    }

    pub fn run(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.b2 * self.x2 - self.a1 * self.y1 - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }

    /// Filters `s` in place while it turns into another band, by an even step each sample: at the end it is that one.
    pub(crate) fn run_to(&mut self, s: &mut [f64], to: &Biquad) {
        let n = s.len() as f64;
        let (b0, b2, a1, a2) = ((to.b0 - self.b0) / n, (to.b2 - self.b2) / n, (to.a1 - self.a1) / n, (to.a2 - self.a2) / n);
        for s in s {
            self.b0 += b0;
            self.b2 += b2;
            self.a1 += a1;
            self.a2 += a2;
            *s = self.run(*s);
        }
        self.become_like(to);
    }

    /// Takes another's band, and keeps what it has heard.
    pub(crate) fn become_like(&mut self, to: &Biquad) {
        (self.b0, self.b2, self.a1, self.a2) = (to.b0, to.b2, to.a1, to.a2);
    }
}

/// How loud a sound is in the left and in the right ear when it comes from `side`: -1 left, 0 the middle, 1 right.
/// Together they are as loud everywhere, and in the middle each is exactly 1, as a sound without a side is.
pub fn ears(side: f64) -> (f64, f64) {
    if side == 0.0 || side.is_nan() {
        return (1.0, 1.0);
    }
    let turns = (side.clamp(-1.0, 1.0) + 1.0) / 8.0;
    (std::f64::consts::SQRT_2 * sin_turns(0.25 - turns), std::f64::consts::SQRT_2 * sin_turns(turns))
}

/// The part of a number after the point, for numbers from 0 up to (not including) 2.
pub(crate) fn wrap(p: f64) -> f64 {
    if p >= 1.0 { p - 1.0 } else { p }
}

/// What takes the edge off a jump of a square or a sawtooth at phase `p` (0..1) when one sample moves the phase by
/// `dt`: nothing but within one sample of the jump (PolyBLEP).
fn blep(p: f64, dt: f64) -> f64 {
    if p < dt {
        let x = p / dt;
        x + x - x * x - 1.0
    } else if p > 1.0 - dt {
        let x = (p - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// The sine of `p` whole turns (sin 2πp), `p` from 0 to 1: folded into a quarter turn each way, then its series up to
/// x¹⁵ (off by less than 1e-11).
pub fn sin_turns(p: f64) -> f64 {
    let q = if p < 0.25 {
        p
    } else if p < 0.75 {
        0.5 - p
    } else {
        p - 1.0
    };
    let x = TAU * q;
    let x2 = x * x;
    x * (1.0 - x2 / 6.0 * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0 * (1.0 - x2 / 72.0 * (1.0 - x2 / 110.0 * (1.0 - x2 / 156.0 * (1.0 - x2 / 210.0)))))))
}

/// e to the `x`: x = k·ln 2 + r with r within half of ln 2 each way, the series of e^r up to r¹³, times 2^k.
pub fn exp(x: f64) -> f64 {
    let x = held(x, -700.0, 700.0);
    let k = (x / LN2 + if x < 0.0 { -0.5 } else { 0.5 }) as i64;
    let r = x - k as f64 * LN2;
    let mut sum = 1.0;
    for n in (1..=13).rev() {
        sum = 1.0 + sum * r / n as f64;
    }
    sum * f64::from_bits(((1023 + k) as u64) << 52)
}

/// The natural logarithm of `x` (greater than 0): x = m·2^e with m from √½ to √2, then ln m = 2·(z + z³/3 + z⁵/5 +
/// …) with z = (m - 1)/(m + 1), up to z²⁵.
pub fn ln(x: f64) -> f64 {
    if x.is_nan() || x <= 0.0 || x.is_infinite() || x < f64::MIN_POSITIVE {
        return 0.0;
    }
    let bits = x.to_bits();
    let mut e = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | (1023u64 << 52));
    if m > std::f64::consts::SQRT_2 {
        m /= 2.0;
        e += 1;
    }
    let z = (m - 1.0) / (m + 1.0);
    let z2 = z * z;
    let mut sum = 0.0;
    for n in (0..=12).rev() {
        sum = sum * z2 + 1.0 / (2 * n + 1) as f64;
    }
    e as f64 * LN2 + 2.0 * z * sum
}

#[cfg(test)]
mod tests {
    use super::*;

    // The three functions written out above against the platform's own, which they stand in for.
    #[test]
    fn sine_exp_and_ln_are_right_to_ten_places() {
        for i in 0..=4000 {
            let p = i as f64 / 4000.0 * 0.999_999;
            assert!((sin_turns(p) - (TAU * p).sin()).abs() < 1e-10, "sin of {p} turns");
        }
        for i in -2000..=2000 {
            let x = i as f64 / 100.0;
            let (mine, theirs) = (exp(x), x.exp());
            assert!((mine - theirs).abs() <= theirs * 1e-12, "exp({x}): {mine} for {theirs}");
        }
        for i in 1..=4000 {
            for x in [i as f64 / 1000.0, i as f64 * 7.3, 1e-4 / i as f64] {
                assert!((ln(x) - x.ln()).abs() < 1e-12, "ln({x}): {} for {}", ln(x), x.ln());
            }
        }
        assert_eq!(exp(0.0), 1.0);
        assert_eq!(ln(1.0), 0.0);
        assert_eq!(sin_turns(0.0), 0.0);
    }

    #[test]
    fn a_voice_is_brought_within_its_limits() {
        let v = Voice::new(Wave::Square, 5.0, Some(90_000.0), 9.0, 3.0, Some(-1.0), Some(99.0), -2.0, Some((1200.0, 0.0))).unwrap();
        assert_eq!((v.freq, v.to, v.dur, v.vol, v.attack, v.decay, v.delay), (40.0, Some(20_000.0), 4.0, 1.0, 0.0, 4.0, 0.0));
        assert_eq!(v.filter, Some((1200.0, 0.1)));
        assert!(Voice::new(Wave::Sine, 440.0, None, 0.0, 1.0, None, None, 0.0, None).is_none());
        assert!(Voice::new(Wave::Sine, 440.0, None, f64::NAN, 1.0, None, None, 0.0, None).is_none());
        // RetroAudio's shapes: a tone rises 12 ms, or a quarter of a short one; noise begins at once
        let t = Voice::tone(440.0, 0.2, Wave::Sine, 0.09, None, 0.0).unwrap();
        assert_eq!((t.attack, t.decay), (0.012, 0.2 - 0.012));
        assert_eq!(Voice::tone(440.0, 0.02, Wave::Sine, 0.09, None, 0.0).unwrap().attack, 0.005);
        let n = Voice::noise(0.05, 0.05, 420.0, 0.0).unwrap();
        assert_eq!((n.attack, n.decay, n.filter), (0.0, 0.05, Some((420.0, 1.2))));
    }
}
