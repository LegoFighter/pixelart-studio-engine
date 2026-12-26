//! Music made in code, since a posted game carries no sound file: the Engine's own composer. A song is numbers and a few lines of note names, played by the synthesizer's own voices
//! (`synth.rs`: the same waves, band-pass and noise, the same exponential fall):
//!
//! - an **instrument** is one to four voices sounding together, and a channel of its own;
//! - a **pattern** has a line of notes for some of the instruments, cut into steps of one length, whole bars long;
//! - the **order** says which pattern follows which, and where the song goes on after its end.
//!
//! **Music is made as it sounds, not ahead.** `Player::render` writes the next samples, however many are asked for:
//! the host's sound device asks for them (the desktop) or the page does, a quarter of a second ahead (the web). A song
//! then costs the memory of its notes and nothing at its start, and a channel's loudness can change in the next
//! sample; ahead, a minute of one song would be 10.6 MB for each channel that may change by itself.
//!
//! **The same samples on every machine, in blocks of any size.** As in `synth.rs` all of it is addition, subtraction,
//! multiplication and division on `f64`, whole numbers and the three series written out there. A step is a whole
//! number of samples, and everything that changes over time is counted in samples, so a song asked for in blocks of 1,
//! 735 or 4096 samples is the same song, and each round of its loop is the same as the round before.

use crate::gfx::Rng;
use crate::synth::{exp, held, ln, wrap, Biquad, Wave, FLOOR, FREQ_MAX, RATE};
use std::sync::{Arc, Mutex, MutexGuard};

/// The most instruments a song has, each a channel of its own.
pub const CHANNELS: usize = 12;
/// The most voices an instrument has.
pub const VOICES: usize = 4;
/// The most notes one step of a line starts ("C4+E4+G4" has three).
pub const CHORD: usize = 4;
/// The most patterns a song has, bars a pattern has, and places its order has.
pub const PATTERNS: usize = 64;
pub const BARS: u32 = 64;
pub const PLACES: usize = 256;
/// The most notes all patterns of a song have together.
pub const NOTES: usize = 8192;
/// The longest a song lasts before it starts over, in seconds.
pub const SONG_SECS: f64 = 600.0;
/// The most voices of music that sound at once, over all songs that sound; a note that would pass it is left out.
pub const AT_ONCE: usize = 64;
/// How much slower and faster than written music goes (`music.speed`).
pub const SPEED: (f64, f64) = (0.25, 4.0);
/// The slowest and the fastest tempo, in beats a minute.
pub const TEMPO: (f64, f64) = (30.0, 300.0);

/// How loud a voice of `vol = 1` is on the scale of `sound.synth`. The built-in effects' voices stand at 0.03 to 0.09,
/// most at 0.045 and above: the loudest instrument is as loud as the quietest of them and a usual one (`vol` 0.5) half
/// as loud, so an effect stays audible over a whole band (measured in tests/music.rs).
pub const UNIT: f64 = 0.03;

/// The shortest change of a loudness, in seconds: nothing goes from one to another in a jump, which would click.
pub const FADE_MIN: f64 = 0.03;
/// What a change of a channel or of the music's volume takes when nothing else is said.
pub const FADE: f64 = 0.05;

/// The most samples made in one go.
const BLOCK: usize = 256;
/// How much game time passes before the runtime takes it that no host plays the music (no sound device, a shot, a
/// test) and lets it go by itself, in samples: 0.2 s.
const GRACE: u32 = RATE / 5;

// ---- a song

/// One voice of an instrument, every number within its limits (`Tone::held`).
#[derive(Clone, Debug, PartialEq)]
pub struct Tone {
    pub wave: Wave,
    /// how loud, 0 to 1 (1: `UNIT`)
    pub vol: f64,
    /// seconds a note rises, in a straight line
    pub attack: f64,
    /// seconds it then falls to `sustain`, by the same ratio in the same time
    pub decay: f64,
    /// how loud it holds, as a part of its loudest, for as long as the note is written
    pub sustain: f64,
    /// seconds it dies away after its written end
    pub release: f64,
    /// a band-pass it passes: its middle in Hz, and its Q
    pub filter: Option<(f64, f64)>,
    /// semitones it sounds above the note written
    pub tune: f64,
    /// the instrument's own pitch in Hz, which a hit ("x") sounds at
    pub freq: Option<f64>,
    /// the pitch it slides to from `freq` while it rises and falls (a note slides by the same ratio)
    pub to: Option<f64>,
}

impl Tone {
    /// A voice as an instrument has it when nothing else is said. What is struck (noise, or an instrument with a
    /// pitch of its own) rings out; a tone that plays notes holds them at half its loudest.
    pub fn new(wave: Wave, freq: Option<f64>) -> Tone {
        let noise = wave == Wave::Noise;
        let struck = noise || freq.is_some();
        Tone {
            wave,
            vol: 0.5,
            attack: if struck { 0.001 } else { 0.005 },
            decay: if noise { 0.06 } else if struck { 0.15 } else { 0.3 },
            sustain: if struck { 0.0 } else { 0.5 },
            release: 0.08,
            filter: None,
            tune: 0.0,
            freq,
            to: None,
        }
    }

    /// The same with every number brought into its range: a tone rises for a millisecond at least and a note dies
    /// away over three, so none starts or ends with a click.
    pub fn held(self) -> Tone {
        let least = if self.wave == Wave::Noise { 0.0 } else { 0.001 };
        let hz = |f: f64| held(f, 20.0, FREQ_MAX);
        Tone {
            wave: self.wave,
            vol: held(self.vol, 0.0, 1.0),
            attack: held(self.attack, least, 4.0),
            decay: held(self.decay, 0.005, 8.0),
            sustain: held(self.sustain, 0.0, 1.0),
            release: held(self.release, 0.003, 4.0),
            filter: self.filter.map(|(f, q)| (hz(f), held(q, 0.1, 30.0))),
            tune: held(self.tune, -48.0, 48.0),
            freq: self.freq.map(hz),
            to: self.to.map(hz),
        }
    }
}

/// An instrument: its name, which is its channel's too, and its voices.
#[derive(Clone, Debug, PartialEq)]
pub struct Instrument {
    pub name: String,
    pub voices: Vec<Tone>,
}

/// A note of a pattern: when it starts and how long it is written, in steps; its instrument; its pitch in Hz (none: a
/// hit, at the instrument's own).
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub step: u32,
    pub len: u32,
    pub chan: usize,
    pub freq: Option<f64>,
}

/// A pattern: its notes by the step they start at, and within a step by channel.
#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    pub name: String,
    pub steps: u32,
    pub notes: Vec<Note>,
}

/// A song, ready to be played. Its instruments stand in the order of their names, so it is added up in the same order
/// (and gives the same samples) whatever order a script's table had.
#[derive(Clone, Debug, PartialEq)]
pub struct Song {
    pub tempo: f64,
    /// beats a bar, and steps a beat
    pub beats: u32,
    pub steps: u32,
    pub instruments: Vec<Instrument>,
    pub patterns: Vec<Pattern>,
    /// the patterns as they follow each other
    pub order: Vec<usize>,
    /// the place of `order` it goes back to after the last; none: it ends
    pub back: Option<usize>,
    /// how many samples a step has
    step_len: u32,
    /// the step each place of `order` starts at, and where the last one ends
    starts: Vec<u32>,
}

impl Song {
    /// A song from its parts. `order` names no pattern there is none of, and is not empty; `back` is a place of it. A
    /// song longer than `SONG_SECS` ends there (false: it was cut).
    pub fn new(tempo: f64, beats: u32, steps: u32, instruments: Vec<Instrument>, patterns: Vec<Pattern>, order: Vec<usize>, back: Option<usize>) -> (Song, bool) {
        let (beats, steps) = (beats.max(1), steps.max(1));
        let step_len = ((RATE as f64 * 60.0 / (held(tempo, TEMPO.0, TEMPO.1) * steps as f64) + 0.5) as u32).max(1);
        let most = (SONG_SECS * RATE as f64 / step_len as f64) as u32;
        let (mut starts, mut all) = (vec![0u32], order.len());
        for (i, p) in order.iter().enumerate() {
            let end = starts[i] + patterns[*p].steps;
            if end > most && i > 0 {
                all = i;
                break;
            }
            starts.push(end);
        }
        let whole = all == order.len();
        let order = order[..all].to_vec();
        let back = back.map(|b| b.min(all.saturating_sub(1)));
        (Song { tempo, beats, steps, instruments, patterns, order, back, step_len, starts }, whole)
    }

    /// How many steps a bar has.
    pub fn bar(&self) -> u32 {
        self.beats * self.steps
    }

    /// How many samples a step has: a whole number, so the tempo is met to a fraction of a thousandth.
    pub fn step_len(&self) -> u32 {
        self.step_len
    }

    /// How many steps it has from its start to its end.
    pub fn len(&self) -> u32 {
        self.starts[self.starts.len() - 1]
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// How many samples it has from its start to its end, and how many of them the loop leaves out.
    pub fn samples(&self) -> (u64, u64) {
        let of = |steps: u32| steps as u64 * self.step_len as u64;
        (of(self.len()), of(self.back.map_or(0, |b| self.starts[b])))
    }

    /// How long it lasts from its start to its end, in seconds.
    pub fn secs(&self) -> f64 {
        self.samples().0 as f64 / RATE as f64
    }

    /// The step of the song that sounds `step` steps after its start, rounds of the loop included. None: it is over.
    fn wrapped(&self, step: u64) -> Option<u32> {
        let end = self.len();
        if step < end as u64 {
            return Some(step as u32);
        }
        let from = self.starts[self.back?];
        (end > from).then(|| from + ((step - end as u64) % (end - from) as u64) as u32)
    }

    /// The place of the order a step of the song is in, and the step within its pattern.
    fn place(&self, step: u32) -> (usize, u32) {
        let i = self.starts.partition_point(|s| *s <= step) - 1;
        (i, step - self.starts[i])
    }

    /// The song by itself: from its start through `rounds` rounds of its loop (one that has none plays once), and with
    /// `tail` until its last notes have died away. For files and measurements; a game's music is made as it sounds.
    pub fn render(self: &Arc<Song>, rounds: u32, tail: bool) -> Vec<f32> {
        let (all, first) = self.samples();
        let rounds = if self.back.is_some() { rounds.max(1) as u64 } else { 1 };
        let len = all + (rounds - 1) * (all - first);
        let mut p = Player::default();
        p.play("", self, 0.0, false);
        p.begin();
        let mut out = vec![0.0; len as usize];
        p.render(&mut out);
        if tail {
            p.end();
            let mut more = [0.0; BLOCK];
            while !p.idle() && out.len() < len as usize + 12 * RATE as usize {
                p.render(&mut more);
                out.extend(more);
            }
        }
        out
    }
}

/// The pitch of a note name in Hz: a letter A to G, `#` or `b` if it has one, and its octave, "C1" to "B8" (A4 is 440
/// Hz, C4 the middle C), in tempered tuning.
pub fn pitch_of(name: &str) -> Option<f64> {
    let b = name.as_bytes();
    let letter = [9, 11, 0, 2, 4, 5, 7][b.first()?.to_ascii_lowercase().checked_sub(b'a').filter(|l| *l < 7)? as usize];
    let (bend, octave) = match b.len() {
        2 => (0, b[1]),
        3 if b[1] == b'#' => (1, b[2]),
        3 if b[1] == b'b' => (-1, b[2]),
        _ => return None,
    };
    if !(b'1'..=b'8').contains(&octave) {
        return None;
    }
    Some(440.0 * semitones((octave - b'0') as i32 * 12 + letter + bend - 57))
}

/// How many times a pitch another one is that lies `n` semitones above it.
fn semitones(n: impl Into<f64>) -> f64 {
    exp(n.into() * (std::f64::consts::LN_2 / 12.0))
}

/// One line of a pattern as it is written: its notes (`chan` left at 0) and how many steps it has. `bar` is how many a
/// bar has; `hits`: the instrument has a pitch of its own or needs none, so "x" strikes it. The error is a sentence
/// that says what is wrong and in which bar.
pub fn read_line(text: &str, bar: u32, hits: bool) -> Result<(Vec<Note>, u32), String> {
    let mut notes: Vec<Note> = vec![];
    let mut at = 0u32; // the step the next word is for
    let mut sounding = 0; // how many of the last notes a "-" makes longer
    let mut nth = 0; // the bar being read
    let barred = text.contains('|');
    for part in text.split('|') {
        let from = at;
        if part.trim().is_empty() {
            continue; // (a line may begin and end with its bar lines)
        }
        nth += 1;
        for word in part.split_whitespace() {
            let here = |why: String| if barred { format!("bar {nth}: {why}") } else { why };
            let (what, len) = match word.split_once(':') {
                None => (word, 1),
                Some((w, n)) => match n.parse::<u32>() {
                    Ok(n) if (1..=bar * BARS).contains(&n) => (w, n),
                    _ => return Err(here(format!("“{word}”: after the colon stands how many steps it lasts, a whole number from 1"))),
                },
            };
            match what {
                "." => sounding = 0,
                "-" => {
                    let n = notes.len();
                    notes[n - sounding..].iter_mut().for_each(|x| x.len = x.len.saturating_add(len));
                }
                "x" | "X" => {
                    if !hits {
                        return Err(here("“x” strikes an instrument at its own pitch, and this one has none: write a note, or give the instrument freq".into()));
                    }
                    notes.push(Note { step: at, len, chan: 0, freq: None });
                    sounding = 1;
                }
                _ => {
                    sounding = 0;
                    for name in what.split('+') {
                        let Some(freq) = pitch_of(name) else {
                            return Err(here(format!("“{word}” is neither a note (C4, F#3, Bb2: from C1 to B8, a chord as C4+E4+G4), nor “.” (a rest), “-” (the note goes on) or “x” (a hit)")));
                        };
                        notes.push(Note { step: at, len, chan: 0, freq: Some(freq) });
                        sounding += 1;
                    }
                }
            }
            at = at.saturating_add(len);
        }
        if barred && at - from != bar {
            return Err(format!("bar {nth} (“{}”) has {} steps, and a bar of this song has {bar} (beats × steps)", part.split_whitespace().collect::<Vec<_>>().join(" "), at - from));
        }
    }
    if at % bar != 0 {
        return Err(format!("it has {at} steps, no whole number of bars (a bar of this song has {bar}, beats × steps; a “|” between bars shows which one is off)"));
    }
    Ok((notes, at))
}

// ---- playing

/// A loudness on its way from one value to another, in a straight line counted in samples.
#[derive(Clone, Copy, Debug)]
struct Ramp {
    from: f64,
    to: f64,
    at: u32,
    len: u32,
}

impl Ramp {
    fn still(v: f64) -> Ramp {
        Ramp { from: v, to: v, at: 0, len: 0 }
    }

    /// Its value `i` samples from now.
    #[inline]
    fn ahead(&self, i: u32) -> f64 {
        let at = self.at + i;
        if at >= self.len { self.to } else { self.from + (self.to - self.from) * (at as f64 / self.len as f64) }
    }

    fn advance(&mut self, n: u32) {
        self.at = (self.at + n).min(self.len);
    }

    fn done(&self) -> bool {
        self.at >= self.len
    }

    /// From where it is now to `v` in `secs` (at least `FADE_MIN`).
    fn go(&mut self, v: f64, secs: f64) {
        *self = Ramp { from: self.ahead(0), to: v, at: 0, len: samples(secs.max(FADE_MIN)) };
    }
}

fn samples(secs: f64) -> u32 {
    (held(secs, 0.0, SONG_SECS) * RATE as f64 + 0.5) as u32
}

/// A voice of a note that sounds.
struct Sounding {
    chan: usize,
    wave: Wave,
    vol: f64,
    phase: f64,
    /// how far a sample moves the phase; while the pitch slides, that many times the sample before
    dt: f64,
    slide: f64,
    sliding: u32,
    /// samples since its start; those it rises, those until it holds, and those until its written end
    t: u32,
    attack: u32,
    held_at: u32,
    gate: u32,
    sustain: f64,
    /// what it still has over `sustain`, and what is left of that a sample later
    over: f64,
    fall: f64,
    /// after its end: how loud it is, what is left of that a sample later, and for how many samples more
    tail: Option<f64>,
    drop: f64,
    left: u32,
    filter: Option<Biquad>,
    noise: Rng,
    done: bool,
}

impl Sounding {
    /// A note of `len` samples on this voice; `freq` none: a hit, which rings out by itself.
    fn new(chan: usize, tone: &Tone, freq: Option<f64>, len: u32, seed: u32) -> Sounding {
        let (attack, decay, release) = (samples(tone.attack), samples(tone.decay).max(1), samples(tone.release).max(1));
        let floor = ln(FLOOR);
        let hz = held(freq.or(tone.freq).unwrap_or(0.0) * semitones(tone.tune), 20.0, FREQ_MAX);
        let slide = match (tone.freq, tone.to) {
            (Some(a), Some(b)) => exp(ln(b / a) / (attack + decay) as f64),
            _ => 1.0,
        };
        Sounding {
            chan,
            wave: tone.wave,
            vol: tone.vol * UNIT,
            phase: 0.0,
            dt: hz / RATE as f64,
            slide,
            sliding: if slide == 1.0 { 0 } else { attack + decay },
            t: 0,
            attack,
            held_at: attack + decay,
            gate: if freq.is_none() { attack + decay } else { len },
            sustain: tone.sustain,
            over: 1.0 - tone.sustain,
            fall: exp(floor / decay as f64),
            tail: None,
            drop: exp(floor / release as f64),
            left: release,
            filter: tone.filter.map(|(f, q)| Biquad::bandpass(f, q)),
            noise: Rng::new(seed as i32),
            done: false,
        }
    }

    /// Its next samples, added to `buf`.
    fn add(&mut self, buf: &mut [f64]) {
        for out in buf {
            // (what holds nothing is over once it has fallen)
            if self.tail.is_none() && self.sustain <= 0.0 && self.t >= self.held_at {
                self.done = true;
                return;
            }
            // how loud: up in a straight line, down towards what it holds, and after its end down to nothing
            let mut level = if self.t < self.attack {
                self.t as f64 / self.attack as f64
            } else if self.t < self.held_at {
                let l = self.sustain + self.over;
                self.over *= self.fall;
                l
            } else {
                self.sustain
            };
            if self.t >= self.gate {
                if self.left == 0 {
                    self.done = true;
                    return;
                }
                level = self.tail.unwrap_or(level);
                self.tail = Some(level * self.drop);
                self.left -= 1;
            }
            let mut s = match self.wave {
                Wave::Noise => 2.0 * self.noise.next() - 1.0,
                tone => tone.at(self.phase, self.dt),
            };
            if let Some(b) = &mut self.filter {
                s = b.run(s);
            }
            *out += s * level * self.vol;
            self.phase = wrap(self.phase + self.dt);
            if self.sliding > 0 {
                self.sliding -= 1;
                self.dt = (self.dt * self.slide).min(FREQ_MAX / RATE as f64);
            }
            self.t += 1;
        }
    }
}

/// A song that sounds: where it is, how loud it and its channels are, and the notes sounding.
struct Deck {
    name: String,
    song: Arc<Song>,
    /// the step it is in, counted from its start; how many samples of it are over, and how many it has
    step: u64,
    into: u32,
    len: u32,
    gain: Ramp,
    levels: Vec<Ramp>,
    voices: Vec<Sounding>,
    /// it fades out, to be gone at the end of `gain`
    leaving: bool,
    /// no more notes: what sounds dies away
    ended: bool,
}

impl Deck {
    fn new(name: &str, song: &Arc<Song>) -> Deck {
        Deck { name: name.into(), song: song.clone(), step: 0, into: 0, len: song.step_len, gain: Ramp::still(1.0), levels: vec![Ramp::still(1.0); song.instruments.len()], voices: vec![], leaving: false, ended: false }
    }

    fn leave(&mut self, fade: f64) {
        let soon = samples(fade.max(FADE_MIN));
        if !self.leaving || self.gain.len - self.gain.at > soon {
            self.leaving = true;
            self.gain.go(0.0, fade);
        }
    }

    fn gone(&self) -> bool {
        (self.leaving && self.gain.done()) || (self.ended && self.voices.is_empty())
    }

    /// Whether it stands on one of its bar lines.
    fn on_bar(&self) -> bool {
        self.into == 0 && self.step % self.song.bar() as u64 == 0
    }

    /// Samples until its next step.
    fn to_step(&self) -> usize {
        (self.len - self.into) as usize
    }

    /// Samples since its start, at the song's own speed.
    fn pos(&self) -> u64 {
        self.step * self.song.step_len as u64 + self.into as u64 * self.song.step_len as u64 / self.len as u64
    }

    /// Starts the notes of the step it stands on, up to `room` voices, played at `speed`. False: some were left out.
    fn strike(&mut self, mut room: usize, speed: f64) -> bool {
        if self.into != 0 {
            return true;
        }
        self.len = ((self.song.step_len as f64 / speed + 0.5) as u32).max(1);
        if self.ended {
            return true;
        }
        let Some(step) = self.song.wrapped(self.step) else {
            self.ended = true;
            return true;
        };
        let (place, at) = self.song.place(step);
        let notes = &self.song.patterns[self.song.order[place]].notes;
        let mut all = true;
        for note in notes[notes.partition_point(|n| n.step < at)..].iter().take_while(|n| n.step == at) {
            for (i, tone) in self.song.instruments[note.chan].voices.iter().enumerate() {
                if room == 0 {
                    all = false;
                    break;
                }
                room -= 1;
                // (noise of its own for every step, channel and voice, the same in each round)
                let seed = step.wrapping_mul(0x9e37_79b9) ^ ((note.chan * VOICES + i) as u32).wrapping_mul(0x85eb_ca6b);
                self.voices.push(Sounding::new(note.chan, tone, note.freq, note.len * self.len, seed));
            }
        }
        all
    }

    /// Its next samples, added to `mix`; `bufs` has a block for each channel.
    fn add(&mut self, mix: &mut [f64], bufs: &mut [f64]) {
        let n = mix.len();
        let mut on = [false; CHANNELS];
        for v in &mut self.voices {
            let buf = &mut bufs[v.chan * BLOCK..v.chan * BLOCK + n];
            if !std::mem::replace(&mut on[v.chan], true) {
                buf.fill(0.0);
            }
            v.add(buf);
        }
        self.voices.retain(|v| !v.done);
        for (c, level) in self.levels.iter_mut().enumerate() {
            if on[c] {
                for (i, (m, s)) in mix.iter_mut().zip(&bufs[c * BLOCK..]).enumerate() {
                    *m += s * level.ahead(i as u32) * self.gain.ahead(i as u32);
                }
            }
            level.advance(n as u32);
        }
        self.gain.advance(n as u32);
        // (never beyond the step: `to_step` is the most that is asked for)
        self.into += n as u32;
        if self.into >= self.len {
            (self.step, self.into) = (self.step + 1, 0);
        }
    }
}

/// A song asked for that has not started.
struct Next {
    deck: Deck,
    /// it waits for the next bar line of the song that plays
    at_bar: bool,
    /// seconds the change takes
    fade: f64,
    /// it was asked for in the step of the game that runs: it starts once that step is over, with everything the
    /// step says of it
    fresh: bool,
}

/// Where the music is, counted from 1 as a script counts.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub song: String,
    pub pattern: String,
    /// which place of the song's order
    pub place: usize,
    /// the bar of the pattern, the beat of the bar, the step of the pattern
    pub bar: u32,
    pub beat: u32,
    pub step: u32,
}

/// The music of a game: the song that plays, the one that waits, and those fading out.
pub struct Player {
    decks: Vec<Deck>,
    next: Option<Next>,
    volume: Ramp,
    /// how fast all of it goes: 1 as it is written
    speed: f64,
    /// a host plays it (it has asked for samples); how many of those it has are still to be heard
    heard: bool,
    ahead: u32,
    /// samples of game time that passed while nobody asked for any, and that nobody will: the music goes by itself
    waiting: u32,
    alone: bool,
    left_out: bool,
    mix: Vec<f64>,
    bufs: Vec<f64>,
}

impl Default for Player {
    fn default() -> Player {
        Player { decks: vec![], next: None, volume: Ramp::still(1.0), speed: 1.0, heard: false, ahead: 0, waiting: 0, alone: false, left_out: false, mix: vec![0.0; BLOCK], bufs: vec![0.0; BLOCK * CHANNELS] }
    }
}

impl Player {
    /// The song that plays: the last one started, unless it fades out or is over.
    fn main(&self) -> Option<&Deck> {
        self.decks.last().filter(|d| !d.leaving && !d.ended)
    }

    /// The song last asked for: the one that waits, else the one that plays.
    fn wanted(&mut self) -> Option<&mut Deck> {
        match &mut self.next {
            Some(n) => Some(&mut n.deck),
            None => self.decks.last_mut().filter(|d| !d.leaving && !d.ended),
        }
    }

    /// Nothing sounds and nothing is about to.
    pub fn idle(&self) -> bool {
        self.decks.is_empty() && self.next.is_none()
    }

    /// Plays a song: the one before fades out over `fade` seconds and this one in, at once or at the next bar line. A
    /// song that plays already goes on. Returns whether anything changes.
    pub fn play(&mut self, name: &str, song: &Arc<Song>, fade: f64, at_bar: bool) -> bool {
        let same = |d: &Deck| d.name == name && Arc::ptr_eq(&d.song, song);
        if let Some(n) = self.next.as_mut().filter(|n| same(&n.deck)) {
            // (asked for again: as it was asked for last)
            (n.at_bar, n.fade) = (at_bar, fade);
            return false;
        }
        if self.main().is_some_and(same) {
            return self.next.take().is_some();
        }
        self.next = Some(Next { deck: Deck::new(name, song), at_bar, fade, fresh: true });
        true
    }

    /// Fades out everything that plays, over `fade` seconds; what waits does not come.
    pub fn stop(&mut self, fade: f64) {
        self.next = None;
        self.decks.iter_mut().for_each(|d| d.leave(fade));
    }

    /// The step of the game that asked for a song is over: it may start.
    pub fn begin(&mut self) {
        if let Some(n) = &mut self.next {
            n.fresh = false;
        }
    }

    /// The song that plays strikes no more notes; what sounds dies away.
    fn end(&mut self) {
        self.decks.iter_mut().for_each(|d| d.ended = true);
    }

    /// How loud a channel of the song last asked for is to be, 0 to 1, in `fade` seconds; at once in a song that has
    /// not begun. Returns what it was, or the names there are. None: no song.
    pub fn channel(&mut self, name: &str, to: Option<(f64, f64)>) -> Option<Result<f64, Vec<String>>> {
        let deck = self.wanted()?;
        let Some(c) = deck.song.instruments.iter().position(|i| i.name == name) else {
            return Some(Err(deck.song.instruments.iter().map(|i| i.name.clone()).collect()));
        };
        let level = &mut deck.levels[c];
        let was = level.to;
        if let Some((v, fade)) = to {
            if deck.step == 0 && deck.into == 0 {
                *level = Ramp::still(v);
            } else {
                level.go(v, fade);
            }
        }
        Some(Ok(was))
    }

    /// The name of the song `channel` speaks of.
    pub fn wanted_name(&mut self) -> String {
        self.wanted().map(|d| d.name.clone()).unwrap_or_default()
    }

    /// How loud all the music is, 0 to 1.
    pub fn set_volume(&mut self, v: f64) {
        if self.volume.to != v {
            if self.decks.is_empty() {
                self.volume = Ramp::still(v);
            } else {
                self.volume.go(v, FADE);
            }
        }
    }

    /// How fast the music goes from its next step on, `SPEED`; the notes keep their pitch. Returns what it was.
    pub fn set_speed(&mut self, to: Option<f64>) -> f64 {
        let was = self.speed;
        self.speed = to.map_or(was, |v| v.clamp(SPEED.0, SPEED.1));
        was
    }

    /// What is heard now: samples a host has and has not played yet are taken off, game time nobody played is added.
    pub fn now(&self) -> Option<Place> {
        let main = self.main();
        let coming = self.next.as_ref().filter(|n| main.is_none() || (n.fresh && !n.at_bar));
        let deck = coming.map(|n| &n.deck).or(main)?;
        let song = &deck.song;
        let pos = match (self.heard, coming) {
            (true, _) => deck.pos().saturating_sub((self.ahead as f64 * self.speed) as u64),
            (false, Some(n)) if n.fresh => 0,
            (false, _) => deck.pos() + (self.waiting as f64 * self.speed) as u64,
        };
        let (place, step) = song.place(song.wrapped(pos / song.step_len as u64)?);
        Some(Place {
            song: deck.name.clone(),
            pattern: song.patterns[song.order[place]].name.clone(),
            place: place + 1,
            bar: step / song.bar() + 1,
            beat: step % song.bar() / song.steps + 1,
            step: step + 1,
        })
    }

    /// The next song starts if it is its time.
    fn turn(&mut self) {
        let due = match (&self.next, self.main()) {
            (None, _) => false,
            (Some(n), _) if n.fresh => false,
            (Some(n), Some(d)) => !n.at_bar || d.on_bar(),
            (Some(_), None) => true,
        };
        if !due {
            return;
        }
        let Some(mut next) = self.next.take() else { return };
        // (two songs fade at most: what was fading before is gone in a moment)
        let n = self.decks.len();
        for (i, d) in self.decks.iter_mut().enumerate() {
            d.leave(if i + 1 < n { FADE_MIN } else { next.fade });
        }
        if next.fade > 0.0 {
            next.deck.gain = Ramp { from: 0.0, to: 1.0, at: 0, len: samples(next.fade) };
        }
        self.decks.push(next.deck);
    }

    /// The next samples of the music, mono at `RATE`: as many as `out` holds, in blocks of any size the same.
    pub fn render(&mut self, out: &mut [f32]) {
        let mut rest = out;
        while !rest.is_empty() {
            self.turn();
            if self.decks.is_empty() {
                rest.fill(0.0);
                return;
            }
            let mut n = BLOCK.min(rest.len());
            for i in 0..self.decks.len() {
                let sounding: usize = self.decks.iter().map(|d| d.voices.len()).sum();
                let d = &mut self.decks[i];
                self.left_out |= !d.strike(AT_ONCE.saturating_sub(sounding), self.speed);
                n = n.min(d.to_step());
            }
            let mix = &mut self.mix[..n];
            mix.fill(0.0);
            for d in &mut self.decks {
                d.add(mix, &mut self.bufs);
            }
            self.decks.retain(|d| !d.gone());
            let (now, later) = rest.split_at_mut(n);
            for (i, (o, m)) in now.iter_mut().zip(mix.iter()).enumerate() {
                *o = rounded(m * self.volume.ahead(i as u32)) as f32;
            }
            self.volume.advance(n as u32);
            rest = later;
        }
    }

    /// The next samples for a host that plays them; `ahead`: how many of those it had before are still to be heard. A
    /// host that needs none asks for none now and then, so `now` keeps up with what is heard. False: there is no music
    /// now, and nothing was written.
    pub fn pull(&mut self, out: &mut [f32], ahead: usize) -> bool {
        self.heard = true;
        self.waiting = 0;
        self.ahead = (ahead + out.len()).min(RATE as usize * 4) as u32;
        if self.idle() {
            return false;
        }
        self.render(out);
        true
    }

    /// A step of the game of `n` samples has passed. Where no host plays the music it goes by itself, so a script sees
    /// the same bars pass in a shot and on a machine without sound.
    pub fn pass(&mut self, n: u32) {
        let starts = self.decks.is_empty();
        let fresh = self.next.as_ref().is_some_and(|n| n.fresh);
        self.begin();
        if self.heard || self.idle() || (starts && fresh) {
            return;
        }
        self.waiting += n;
        self.alone |= self.waiting > GRACE;
        if self.alone {
            let mut out = [0.0f32; BLOCK];
            while self.waiting > 0 {
                let k = self.waiting.min(BLOCK as u32);
                self.render(&mut out[..k as usize]);
                self.waiting -= k;
            }
        }
    }

    /// Whether notes were left out since the last time this was asked, because more than `AT_ONCE` voices would have
    /// sounded.
    pub fn left_out(&mut self) -> bool {
        std::mem::take(&mut self.left_out)
    }
}

/// Up to half of full scale a sample stays as it is; above, it comes ever closer to full scale and never reaches it.
/// Music of usual loudness stays far below; a song of a dozen loud instruments is rounded off instead of clipped.
pub(crate) fn rounded(x: f64) -> f64 {
    let a = x.abs();
    if a <= 0.5 {
        return x;
    }
    let y = 1.0 - 0.25 / a;
    if x < 0.0 { -y } else { y }
}

/// A game's music, shared by the game (which says what plays) and the host (which asks for its samples, maybe on the
/// thread of the sound device).
#[derive(Clone, Default)]
pub struct Music(Arc<Mutex<Player>>);

impl Music {
    pub fn lock(&self) -> MutexGuard<'_, Player> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl std::fmt::Debug for Music {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Music")
    }
}

impl PartialEq for Music {
    fn eq(&self, other: &Music) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
