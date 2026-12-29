//! What a game sounds like, for an AI that has no ears. Two of them wrote music that nobody could hear beside their own
//! effects (2026-12-28), and nothing told them. The trial start hears the ten seconds it plays, measures what else can be
//! measured fairly, and names the two plainest things only: music that is lost beside the game's own effects, and one sound
//! far louder than everything else.
//!
//! What is fair: a sound the run played, as loud as it played it; one the scripts ask for by name with its volume written
//! out (`sound.sfx("fish", { volume = 0.5 })`), for so loud it will be; and a song that is defined, with every instrument
//! on and at the loudest `music.volume` there is, for it does not get louder than that (full, where the scripts set it out
//! of a variable). A cue that is played under a name or with a volume out of a variable is a riddle, for it may get louder
//! than it was here: while there is one, no sound is called louder than all the others. Where little is known, or not all
//! of it was heard in the time there is, nothing is said: a wrong word would be worse. (The ten large games of our own and
//! the 123 small ones were tuned by ear, and none of them hears a word.)
//!
//! Nothing of the game's own is called while it runs: it may have put a function of its own in the place of any of these.
//!
//! Loud is what an ear calls loud: the filters and the blocks of ITU-R BS.1770, mono, and below 150 Hz less than they say,
//! for a phone and a laptop play next to nothing down there. `sound.volume` turns everything alike and counts for nothing.

use pxs_runtime::music::{Player, Song};
use pxs_runtime::synth::{ln, Pcm, RATE};
use pxs_runtime::{hold, Runtime, SoundEvent};
use serde_json::{json, Value as Json};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// What may be spent on listening in all, by the clock.
pub const LISTENS: Duration = Duration::from_millis(700);
/// So many seconds of all songs together are made to be measured, and of one song so many at least and at most.
const SONGS_HEARD: usize = 60;
const SONG_HEARD: (usize, usize) = (6, 40);
/// Music so much softer than the effect in the middle, in dB, is hardly heard beside them. (The quietest of our games is
/// 1 dB louder than its own, the music nobody heard was 10 softer.)
const LOST: f64 = 8.0;
/// It is as loud as it should be when it is this much louder than that effect: what our games have at the least.
const WELL: f64 = 2.0;
/// A sound so much louder than the next loudest, in dB, is far louder than everything else. (Of our 133 games one comes
/// to 9.) It has to be so for the loudest moment of both as well: a click is short, and over 0.4 s a chime of the same
/// strength comes to five times as much. So many others there have to be to say so.
const APART: f64 = 12.0;
const OTHERS: usize = 3;

/// The samples of a step of the game.
const STEP: usize = RATE as usize / 60;
/// The blocks of BS.1770: 0.4 s, one every 0.1 s.
const HOP: usize = RATE as usize / 10;
const HOPS: usize = 4;
/// A moment: as long as the shortest click lasts.
const MOMENT: usize = RATE as usize / 40;

/// A filter of the second order.
#[derive(Clone)]
struct Filter {
    by: [f64; 5],
    was: [f64; 4],
}

impl Filter {
    fn new(b0: f64, b1: f64, b2: f64, a1: f64, a2: f64) -> Filter {
        Filter { by: [b0, b1, b2, a1, a2], was: [0.0; 4] }
    }

    fn run(&mut self, x: f64) -> f64 {
        let ([b0, b1, b2, a1, a2], [x1, x2, y1, y2]) = (self.by, self.was);
        let y = b0 * x + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
        self.was = [x, x1, y, y1];
        y
    }
}

/// How loud what goes through it is, block by block.
#[derive(Clone)]
struct Meter {
    ear: [Filter; 3],
    sum: f64,
    n: usize,
    hops: Vec<f64>,
    /// the same for the moment that goes on, and the loudest one there was
    now: (f64, usize),
    top: f64,
}

impl Default for Meter {
    fn default() -> Meter {
        let rate = RATE as f64;
        let tan = |f: f64| (std::f64::consts::PI * f / rate).tan();
        // (the shelf and the high-pass of BS.1770, for 44.1 kHz)
        let (gain, q, k) = (3.999_843_853_97f64, 0.707_175_236_955_419_3, tan(1_681.974_450_955_531_9));
        let vh = 10f64.powf(gain / 20.0);
        let vb = vh.powf(0.499_666_774_154_541_6);
        let a0 = 1.0 + k / q + k * k;
        let shelf = Filter::new((vh + vb * k / q + k * k) / a0, 2.0 * (k * k - vh) / a0, (vh - vb * k / q + k * k) / a0, 2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0);
        let high = |f: f64, q: f64, up: bool| {
            let k = tan(f);
            let a0 = 1.0 + k / q + k * k;
            let b = if up { 1.0 } else { 1.0 / a0 };
            Filter::new(b, -2.0 * b, b, 2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0)
        };
        Meter { ear: [shelf, high(38.135_470_876_139_82, 0.500_327_037_323_877_3, true), high(150.0, std::f64::consts::FRAC_1_SQRT_2, false)], sum: 0.0, n: 0, hops: vec![], now: (0.0, 0), top: 0.0 }
    }
}

impl Meter {
    fn hear(&mut self, samples: &[f32]) {
        for s in samples {
            let x = self.ear.iter_mut().fold(*s as f64, |x, f| f.run(x));
            self.sum += x * x;
            self.n += 1;
            if self.n == HOP {
                self.hops.push(self.sum / HOP as f64);
                (self.sum, self.n) = (0.0, 0);
            }
            self.now = (self.now.0 + x * x, self.now.1 + 1);
            if self.now.1 == MOMENT {
                self.top = self.top.max(self.now.0 / MOMENT as f64);
                self.now = (0.0, 0);
            }
        }
    }

    fn blocks(&self) -> Vec<f64> {
        if self.hops.len() < HOPS {
            return vec![self.hops.iter().sum::<f64>() / HOPS as f64];
        }
        self.hops.windows(HOPS).map(|w| w.iter().sum::<f64>() / HOPS as f64).collect()
    }

    /// The loudest 0.4 s, in LUFS: how loud a sound is.
    fn loudest(&self) -> f64 {
        lufs(self.blocks().into_iter().fold(0.0, f64::max))
    }

    /// The loudest moment, in LUFS.
    fn strongest(&self) -> f64 {
        lufs(self.top)
    }

    /// The loudness of what goes on, in LUFS: without its silences and its softest parts.
    fn whole(&self) -> f64 {
        let b = self.blocks();
        let mean = |least: f64| {
            let l: Vec<f64> = b.iter().copied().filter(|p| lufs(*p) > least).collect();
            if l.is_empty() { 0.0 } else { l.iter().sum::<f64>() / l.len() as f64 }
        };
        lufs(mean(lufs(mean(-90.0)) - 10.0))
    }

    fn seconds(&self) -> f64 {
        self.hops.len() as f64 / 10.0
    }
}

/// The loudness of silence.
const NOTHING: f64 = -100.0;

/// The loudness of a power.
fn lufs(power: f64) -> f64 {
    if power < 1e-10 { NOTHING } else { -0.691 + 10.0 * ln(power) / std::f64::consts::LN_10 }
}

/// A number of times as dB, and back.
fn db(times: f64) -> f64 {
    20.0 * ln(times.max(1e-5)) / std::f64::consts::LN_10
}

fn times(db: f64) -> f64 {
    (10f64.powf(db / 20.0) * 10.0).round() / 10.0
}

/// An effect as loud as it is played. Without a name it was described where it is played.
#[derive(Clone, Debug)]
struct Effect {
    name: String,
    loud: f64,
    /// in its loudest moment
    strong: f64,
    secs: f64,
}

/// What was heard of a game.
#[derive(Default)]
pub struct Ears {
    spent: Duration,
    /// `music.volume` as it is (None: full, for then nothing of it is kept), and the loudest it was
    volume: Option<f64>,
    loudest: f64,
    held: Option<hold::Held>,
    hum: Meter,
    /// by its name, or by its length where it has none
    effects: BTreeMap<String, Effect>,
    /// how loud the samples of a cue are, and their loudest moment, by their number
    known: BTreeMap<u32, (f64, f64)>,
    /// a sound out of a file was played, which is not heard here
    files: bool,
}

/// What everything measures: the effects, the loudest song with every instrument on, and what the game held.
#[derive(Default)]
struct Measured {
    effects: Vec<Effect>,
    music: Option<(String, f64)>,
    songs: usize,
    /// how many times as loud the music can still get, with `music.volume` and the vol of every instrument at 1
    room: f64,
    hum: f64,
    /// of every sound the scripts play it is known how loud it gets
    all: bool,
}

impl Ears {
    /// After each step of the game: what it asked for, and what it holds.
    pub fn hear(&mut self, rt: &Runtime, step: u32) {
        let events = rt.take_sounds();
        let begun = Instant::now();
        for e in events {
            match e {
                SoundEvent::Hold { held } => self.held = Some(held),
                SoundEvent::Cue { name, pcm, volume, .. } if self.spent < LISTENS => self.effect(name, &pcm, volume as f64),
                SoundEvent::Play { .. } | SoundEvent::Loop { .. } => self.files = true,
                _ => {}
            }
        }
        if let Some(h) = &self.held {
            let mut some = [[0.0f32; 2]; STEP];
            if h.lock().pull(&mut some) && self.spent < LISTENS {
                self.hum.hear(&some.map(|s| (s[0] + s[1]) / 2.0));
            }
        }
        if step % 30 == 1 {
            self.volumed(rt);
        }
        self.spent += begun.elapsed();
    }

    /// `music.volume` as it is now, out of what the game keeps: it lies there while it is not full.
    fn volumed(&mut self, rt: &Runtime) {
        if let Some(kept) = rt.take_save() {
            self.volume = serde_json::from_str::<Json>(&kept).ok().and_then(|k| k["_sound"]["music"].as_f64());
        }
        self.loudest = self.loudest.max(self.volume.unwrap_or(1.0));
    }

    fn effect(&mut self, name: String, pcm: &Pcm, volume: f64) {
        // (one that is only made ready is played too softly to be heard)
        if volume * (pcm.peak as f64) < 1e-4 {
            return;
        }
        let (own, strong) = *self.known.entry(pcm.id).or_insert_with(|| {
            let mut m = Meter::default();
            m.hear(&pcm.samples);
            m.hear(&[0.0; HOP]);
            (m.loudest(), m.strongest())
        });
        let (name, key) = if name == "cue" { (String::new(), format!(" {}", pcm.samples.len())) } else { (name.clone(), name) };
        let e = Effect { name, loud: own + db(volume), strong: strong + db(volume), secs: pcm.secs() };
        let was = self.effects.entry(key).or_insert_with(|| e.clone());
        if was.loud < e.loud {
            *was = e;
        }
    }

    /// When the run is over and its picture taken: what there is to say, `{"music": {"name", "songs", "times", "room"},
    /// "loud": {"name", "seconds", "times"}}`, each of them null when all is well. Null: it was not measured.
    pub fn says(self, rt: &Runtime, scripts: &[String]) -> Json {
        self.measured(rt, scripts).map_or(Json::Null, |m| found(&m))
    }

    fn measured(mut self, rt: &Runtime, scripts: &[String]) -> Option<Measured> {
        if self.files || !rt.state.borrow().def.sounds.is_empty() {
            return None;
        }
        let (begun, spent) = (Instant::now(), self.spent);
        self.volumed(rt);
        let all = all_known(scripts, &self.effects);
        let late = || begun.elapsed() + spent > LISTENS;
        for (name, volume) in asked_for(scripts) {
            if late() {
                return None;
            }
            // (ten seconds later: one sound is not made twice at once)
            rt.state.borrow_mut().time += 10.0;
            let _ = rt.lua().load(format!("sound.mute(false) sound.sfx({name:?}, {{ volume = {volume} }})")).exec();
            for e in rt.take_sounds() {
                if let SoundEvent::Cue { name, pcm, volume, .. } = e {
                    self.effect(name, &pcm, volume as f64);
                }
            }
        }
        let volume = volumes(scripts).into_iter().fold(self.loudest, f64::max);
        let songs = rt.songs();
        let most = (SONGS_HEARD / songs.len().max(1)).clamp(SONG_HEARD.0, SONG_HEARD.1);
        let (mut music, mut it) = (None, None);
        for (name, song) in &songs {
            let loud = of_song(song, most, late)? + db(volume);
            if music.as_ref().is_none_or(|(_, l)| *l < loud) {
                (music, it) = (Some((name.clone(), loud)), Some(song));
            }
        }
        // (heard once more, and not reckoned out of the loudest vol: that may be a kick, which counts for next to nothing)
        let room = match (&music, it) {
            (Some((_, loud)), Some(song)) => {
                let mut full = Song::clone(song);
                full.instruments.iter_mut().flat_map(|i| &mut i.voices).for_each(|v| v.vol = 1.0);
                times((of_song(&Arc::new(full), most, late)? - loud).clamp(0.0, 40.0))
            }
            _ => 1.0,
        };
        let hum = if self.hum.seconds() > 0.5 { self.hum.loudest() } else { NOTHING };
        Some(Measured { effects: self.effects.into_values().collect(), music, songs: songs.len(), room, hum, all })
    }
}

/// The two plainest things.
fn found(m: &Measured) -> Json {
    let mut by: Vec<&Effect> = m.effects.iter().collect();
    by.sort_by(|a, b| a.loud.total_cmp(&b.loud));
    let music = m.music.as_ref().filter(|(_, l)| *l > NOTHING);
    let lost = music.zip(by.get(by.len().saturating_sub(1) / 2)).filter(|((_, loud), middle)| by.len() > 1 && *loud < middle.loud - LOST);
    let loud = by.split_last().filter(|(_, others)| m.all && others.len() >= OTHERS).and_then(|(top, others)| {
        let next = others.iter().map(|e| e.loud).fold(m.hum, f64::max).max(music.map_or(NOTHING, |(_, l)| *l));
        let strong = others.iter().map(|e| e.strong).fold(NOTHING, f64::max);
        (top.loud - next > APART && top.strong - strong > APART)
            .then(|| json!({ "name": top.name, "seconds": (top.secs * 10.0).round() / 10.0, "times": times((top.loud - next).min(top.strong - strong)) }))
    });
    json!({
        "music": lost.map(|((name, l), middle)| json!({ "name": name, "songs": m.songs, "times": times(middle.loud + WELL - l), "room": m.room })),
        "loud": loud,
    })
}

/// A song with every instrument on, in LUFS; None: there was no time to hear it.
fn of_song(song: &Arc<Song>, most: usize, late: impl Fn() -> bool) -> Option<f64> {
    let (mut p, mut m, mut some) = (Player::default(), Meter::default(), [0.0f32; HOP]);
    p.play("", song, 0.0, false);
    p.begin();
    for _ in 0..most * 10 {
        if late() {
            return None;
        }
        if p.idle() {
            break;
        }
        p.render(&mut some);
        m.hear(&some);
    }
    Some(m.whole())
}

/// The scripts without what is only said beside them.
fn lines(scripts: &[String]) -> impl Iterator<Item = &str> {
    scripts.iter().flat_map(|s| s.lines()).map(|l| l.split("--").next().unwrap_or(""))
}

/// Every volume the scripts set the music to: in so many figures, or full where it is out of a variable.
fn volumes(scripts: &[String]) -> Vec<f64> {
    const SET: &str = "music.volume";
    let set = |rest: &str| {
        let Some(given) = rest.trim_start().strip_prefix('(') else { return Some(1.0) }; // (called by another name)
        let first = given.split([',', ')']).next().unwrap_or("").trim();
        (!first.is_empty()).then(|| number(first).unwrap_or(1.0).clamp(0.0, 1.0))
    };
    lines(scripts).flat_map(|l| l.match_indices(SET).filter_map(|(at, _)| set(&l[at + SET.len()..])).collect::<Vec<_>>()).collect()
}

/// Whether nothing the scripts play is a riddle: every `sound.sfx` in them is a call that says name and volume, and of the
/// sounds described where they are played (`sound.synth`) as many were heard as there are.
fn all_known(scripts: &[String], heard: &BTreeMap<String, Effect>) -> bool {
    const PLAYS: &str = "sound.sfx";
    let clear = |l: &str| l.match_indices(PLAYS).all(|(at, _)| l[at + PLAYS.len()..].trim_start().strip_prefix('(').and_then(call).is_some());
    let made: usize = lines(scripts).map(|l| l.matches("sound.synth").count()).sum();
    lines(scripts).all(clear) && made <= heard.values().filter(|e| e.name.is_empty()).count()
}

/// The calls of `sound.sfx` that say how loud in so many figures: the name, and the volume.
fn asked_for(scripts: &[String]) -> Vec<(String, f64)> {
    const PLAYS: &str = "sound.sfx(";
    let mut out = vec![];
    for line in lines(scripts) {
        for (at, _) in line.match_indices(PLAYS) {
            if let Some(c) = call(&line[at + PLAYS.len()..]).filter(|c| !out.contains(c)) {
                out.push(c);
            }
        }
    }
    out
}

/// What stands behind `sound.sfx(`: a name in quotes, then nothing, a pitch, or a table whose volume is a figure.
fn call(rest: &str) -> Option<(String, f64)> {
    let (name, rest) = named(rest)?;
    if name.is_empty() || name.len() > 64 || !name.chars().all(|c| c.is_ascii_alphanumeric() || " _-.:/".contains(c)) {
        return None;
    }
    let rest = rest.trim_start();
    if rest.starts_with(')') {
        return Some((name.into(), 1.0));
    }
    let rest = rest.strip_prefix(',')?.trim_start();
    let mut volume = 1.0;
    if let Some(table) = rest.strip_prefix('{') {
        for field in table.split_once('}')?.0.split(',') {
            if let Some((_, v)) = field.split_once('=').filter(|(k, _)| k.trim() == "volume") {
                volume = number(v)?;
            }
        }
    } else {
        number(rest.split(')').next()?)?;
    }
    Some((name.into(), volume))
}

/// A text in quotes, and what comes after it.
fn named(rest: &str) -> Option<(&str, &str)> {
    let rest = rest.trim_start();
    let quote = rest.chars().next().filter(|c| "\"'".contains(*c))?;
    rest[1..].split_once(quote)
}

fn number(s: &str) -> Option<f64> {
    s.trim().parse::<f64>().ok().filter(|n| n.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attempt;
    use pxs_runtime::MemSource;

    fn sound(main: &str) -> Json {
        let mut g = MemSource::default();
        g.0.insert("game.json".into(), br#"{"name": "T", "width": 160, "height": 90}"#.to_vec());
        g.0.insert("scripts/main.lua".into(), main.into());
        let a = attempt(g, "e1").answer;
        assert_eq!(a["error"], "");
        a["sound"].clone()
    }

    /// The first song an AI wrote for its cat on the roofs, and the effects beside it, with other numbers.
    fn cat(bell: f64, bass: f64, hey: f64, more: &str) -> String {
        format!(
            "function init()
               sound.define('soft', {{ wave = 'sine', freq = 130, to = 70, dur = 0.14, vol = 0.09 }})
               sound.define('fish', {{ {{ wave = 'sine', freq = 660, dur = 0.12, vol = 0.07 }}, {{ wave = 'sine', freq = 990, dur = 0.2, vol = 0.06, delay = 0.09 }} }})
               sound.define('hey', {{ {{ wave = 'triangle', freq = 330, to = 260, dur = 0.18, vol = {hey} }}, {{ wave = 'triangle', freq = 300, to = 220, dur = 0.25, vol = {hey}, delay = 0.2 }} }})
               sound.define('win', {{ wave = 'triangle', freq = 520, dur = 0.4, vol = 0.06 }})
               music.define('night', {{ tempo = 66, beats = 4, steps = 2,
                 instruments = {{ bell = {{ wave = 'sine', vol = {bell}, attack = 0.02, release = 0.6 }}, bass = {{ wave = 'triangle', vol = {bass}, attack = 0.08, release = 0.8 }} }},
                 patterns = {{ a = {{ bell = 'E5 - . B4 G4 - . .', bass = 'C3:4 G3:4' }}, b = {{ bell = 'D5 - . A4 F#4 - . .', bass = 'B2:4 F#3:4' }} }}, order = {{ 'a', 'b' }} }})
               music.play('night')
             end
             function update()
               if input.pressed('action') then sound.sfx('soft') end
               if false then sound.sfx(\"fish\") sound.sfx('hey', {{ volume = 1 }}) sound.sfx('win', 1.2) end
               {more}
             end
             function draw() end"
        )
    }

    #[test]
    fn music_nobody_hears_is_named() {
        let s = sound(&cat(0.22, 0.35, 0.08, ""));
        assert!(s["loud"].is_null() && s["music"]["name"] == "night" && s["music"]["songs"] == 1, "{s}");
        let times = s["music"]["times"].as_f64().unwrap();
        assert!((3.5..5.0).contains(&times) && s["music"]["room"] == 3.7, "{s}");
        // as loud as that it is well, and so it is where the game sets its volume lower only for a while
        assert_eq!(sound(&cat(0.22 * 4.0, 1.0, 0.08, "")), json!({ "music": null, "loud": null }));
        assert!(sound(&cat(0.9, 0.9, 0.08, "music.volume(0.1)"))["music"].is_object());
        assert!(sound(&cat(0.9, 0.9, 0.08, "music.volume(0.1) if false then music.volume(1) end"))["music"].is_null());
        // a kick may stand at 1 already: that nobody hears it makes the melody no louder, and there is room for that
        let kick = cat(0.1, 0.35, 0.08, "").replace("instruments = {", "instruments = { kick = { wave = 'sine', freq = 140, to = 46, decay = 0.24, vol = 1 },").replace("patterns = { a = {", "patterns = { a = { kick = 'x . . . x . . .',");
        let s = sound(&kick);
        assert!(s["music"]["room"].as_f64().unwrap() > 2.0, "{s}");
    }

    #[test]
    fn a_sound_far_louder_than_all_is_named() {
        let s = sound(&cat(0.9, 0.9, 0.8, ""));
        assert!(s["music"].is_null() && s["loud"]["name"] == "hey" && s["loud"]["times"].as_f64().unwrap() > 5.0, "{s}");
        // a few times as loud is a choice; and of a sound out of a file nothing is known, so nothing is said
        assert!(sound(&cat(0.9, 0.9, 0.2, ""))["loud"].is_null());
        // one described where it is played has no name
        let s = sound(&cat(0.9, 0.9, 0.08, "if input.pressed('action') then sound.synth({ wave = 'square', freq = 440, dur = 0.5, vol = 1 }) end"));
        assert!(s["loud"]["name"] == "" && s["loud"]["seconds"] == 0.5, "{s}");
    }

    #[test]
    fn where_little_is_known_nothing_is_said() {
        assert_eq!(sound("function draw() end"), json!({ "music": null, "loud": null }));
        // only a song, and only two effects
        assert_eq!(sound("function init() music.define('a', { instruments = { x = { vol = 0.01 } }, patterns = { a = { x = 'C4:16' } } }) music.play('a') sound.sfx('jump') end"), json!({ "music": null, "loud": null }));
        // what is played with a volume out of a variable was not heard, and is not guessed at
        assert_eq!(asked_for(&["sound.sfx('a', { volume = v }) sound.sfx(\"b\", { pitch = p, volume = .5 }) sound.sfx(name) -- sound.sfx('c')\nsound.sfx('d')".into()]), [("b".to_string(), 0.5), ("d".to_string(), 1.0)]);
        assert_eq!(volumes(&["music.volume(0.4) music.volume(2, 1) music.volume()".into()]), [0.4, 1.0]);
        assert_eq!(volumes(&["music.volume(0.4) music.volume(v) -- music.volume(w)\nlocal set = music.volume".into()]), [0.4, 1.0, 1.0]);
        // while one sound is a riddle, none is louder than all the others: said of a helper, of a volume out of a variable
        // (played here or not, for it may get louder), of another name for sound.sfx, of one made where it is played that was
        // not heard. One that was heard is none.
        for (more, riddle) in [
            ("local function at(n) sound.sfx(n) end", true),
            ("if false then sound.sfx('far', { volume = near }) end", true),
            ("if input.pressed('action') then sound.sfx('soft', { volume = near }) end", true),
            ("local play = sound.sfx", true),
            ("if false then sound.synth({ freq = 90 }) end", true),
            ("if input.pressed('action') then sound.synth({ freq = 90, dur = 0.1, vol = 0.05 }) end", false),
        ] {
            assert_eq!(sound(&cat(0.9, 0.9, 0.8, more))["loud"].is_null(), riddle, "{more}");
        }
    }

    // A click of the Engine's own is over in a moment. That a chime lasts makes it no louder: whichever four of them a game
    // plays, none is called too loud.
    #[test]
    fn a_long_sound_is_not_a_loud_one() {
        let all: String = pxs_runtime::built_in_sounds().iter().map(|(n, _)| format!("sound.sfx('{n}') ")).collect();
        let mut g = MemSource::default();
        g.0.insert("game.json".into(), br#"{"name": "T", "width": 160, "height": 90}"#.to_vec());
        g.0.insert("scripts/main.lua".into(), format!("function update() {all}end").into_bytes());
        let (mut rt, mut ears) = (Runtime::load(std::rc::Rc::new(g)).unwrap(), Ears::default());
        rt.step(1.0 / 60.0, &pxs_runtime::Input::default());
        ears.hear(&rt, 1);
        let e: Vec<Effect> = ears.effects.into_values().collect();
        assert_eq!(e.len(), 16);
        let mut sets = 0;
        for four in (0u32..1 << e.len()).filter(|s| s.count_ones() == 4) {
            let effects: Vec<Effect> = e.iter().enumerate().filter(|(i, _)| four >> i & 1 == 1).map(|(_, e)| e.clone()).collect();
            let names: Vec<String> = effects.iter().map(|e| e.name.clone()).collect();
            assert_eq!(found(&Measured { effects, all: true, hum: NOTHING, room: 1.0, ..Default::default() })["loud"], Json::Null, "{names:?}");
            sets += 1;
        }
        assert_eq!(sets, 1820);
    }

    // A game may put a function of its own in the place of the Engine's, and remember what it is given. Listening does not
    // call it: a game that runs is never said to stop.
    #[test]
    fn nothing_of_the_games_own_is_called() {
        let fade = "local set, level = music.volume, 0
            function music.volume(v) level = v return set(v) end
            function init() music.volume(0.1) end
            function update(dt) if level < 1 then music.volume(math.min(1, level + dt / 8)) end end";
        assert_eq!(sound(fade), json!({ "music": null, "loud": null }));
        // soft for as long as the story lasts, and the run does not come to its end: how loud it gets is not known
        let story = cat(0.9, 0.9, 0.08, "").replace("music.play('night')", "music.play('night') LOUD, scene = { story = 0.1, play = 1 }, 'story' music.volume(LOUD[scene])");
        assert!(sound(&story)["music"].is_null());
    }

    // The games of the Engine's own that lie beside it, tuned by ear: not a word about one of them. (Most of our games are not
    // in the public repository: there it is the one that is.)
    #[test]
    fn our_own_games_hear_no_word() {
        let all = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/"));
        for name in ["cablecar-otter", "accordion-climber", "alibi-clock", "ant-aqueduct", "bellows-knight"] {
            if !all.join(name).exists() && name != "cablecar-otter" {
                continue;
            }
            let mut g = MemSource::default();
            crate::folder(&all.join(name), "", &mut g).unwrap();
            let a = attempt(g, "e1").answer;
            assert_eq!(a["sound"], json!({ "music": null, "loud": null }), "{name}: {a}");
        }
    }
}
