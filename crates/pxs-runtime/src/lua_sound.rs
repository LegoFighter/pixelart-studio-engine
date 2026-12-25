//! The game's synthesizer in Lua: `sound.synth` plays a cue described in code, `sound.define` keeps one under a
//! name, `sound.sfx` plays a named one (the sixteen effects of our own pixel games are built in, `sounds.lua`), and
//! `sound.volume` and `sound.mute` set how loud all the game's sound is, kept with its save. The cue is rendered here
//! (`synth.rs`: the same samples on every machine) and queued as a `SoundEvent::Cue`; the host only plays samples.
//! `sound.play`, `sound.loop` and `sound.stop` with the game's files are untouched (`lua_api.rs`).
//!
//! A call sounds once: `update` runs in fixed steps and each call queues one event, however many pictures the
//! screen shows. What a script could overdo is held softly, with one line in the game's log and no error: the voices
//! of a cue (`MAX_VOICES`), its length (`MAX_SECS`), the voices sounding at once (`MAX_AT_ONCE`, counted in game
//! time, so it is the same on every machine), the names defined (`NAMED_MOST`).

use crate::runtime::{SoundEvent, State};
use crate::synth::{Cue, Pcm, Voice, Wave, MAX_AT_ONCE, MAX_SECS, MAX_VOICES, Q};
use mlua::{Lua, Table, Value};
use serde_json::Value as Json;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::OnceLock;

/// The sixteen built-in effects, as a game would write them.
const BUILT_IN: &str = include_str!("sounds.lua");

/// The key of the game's save its volume and mute are kept under.
pub const KEPT: &str = "_sound";

/// The most names a game defines (the sixteen built in count).
pub const NAMED_MOST: usize = 256;

/// The lowest and the highest pitch a cue is played at (`RetroAudio.play`'s).
pub const PITCH_MIN: f64 = 0.4;
pub const PITCH_MAX: f64 = 2.4;

/// How much louder than written a cue may be asked for; it is never louder than full scale.
pub const VOLUME_MAX: f64 = 8.0;

/// The most different lines about its sound a game hears in the log.
const SAID_MOST: usize = 200;

/// The rendered cues kept: at most this many, and this many samples together (45 s).
const MADE_MOST: usize = 64;
const MADE_SAMPLES: usize = 2_000_000;

struct Made {
    cue: Rc<Cue>,
    pitch: u64,
    pcm: Rc<Pcm>,
}

/// The synthesizer's part of the running game.
pub(crate) struct Synth {
    named: HashMap<String, Rc<Cue>>,
    /// what was rendered, the last used last
    made: Vec<Made>,
    /// the cues sounding: when each ends in game time, and its voices
    playing: Vec<(f64, usize)>,
    /// how loud all the game's sound is, 0 to 1 (`sound.volume`), and whether it is off (`sound.mute`)
    volume: f64,
    muted: bool,
    /// how loud the music is of that, 0 to 1 (`music.volume`, lua_music.rs)
    pub(crate) music: f64,
    /// the state of the random pitch offsets of `sound.sfx` and `sound.synth` (xorshift; never 0), apart from
    /// `sound.play`'s so that the files' pitches do not depend on the cues played between them
    seed: u64,
    /// the lines said in the log, each once
    said: BTreeSet<String>,
    ids: u32,
}

impl Default for Synth {
    fn default() -> Synth {
        let named = built_in().iter().map(|(n, c)| (n.clone(), Rc::new(c.clone()))).collect();
        Synth { named, made: vec![], playing: vec![], volume: 1.0, muted: false, music: 1.0, seed: 0xd1b5_4a32_d192_ed03, said: BTreeSet::new(), ids: 0 }
    }
}

impl Synth {
    /// How loud the host plays everything of the game: its volume, or 0 while it is muted.
    pub(crate) fn level(&self) -> f32 {
        if self.muted { 0.0 } else { self.volume as f32 }
    }

    /// What the save keeps of it; nothing while it is as a game starts (full volume, not muted).
    fn kept(&self) -> Option<Json> {
        let mut kept = (self.muted || self.volume != 1.0 || self.music != 1.0).then(|| serde_json::json!({ "muted": self.muted, "volume": self.volume }))?;
        if self.music != 1.0 {
            kept["music"] = self.music.into();
        }
        Some(kept)
    }

    /// The samples of a cue at a pitch: rendered once, then the same ones again.
    fn pcm(&mut self, cue: &Rc<Cue>, pitch: f64) -> Rc<Pcm> {
        let bits = pitch.to_bits();
        if let Some(i) = self.made.iter().position(|m| m.pitch == bits && (Rc::ptr_eq(&m.cue, cue) || m.cue == *cue)) {
            let m = self.made.remove(i);
            let pcm = m.pcm.clone();
            self.made.push(m);
            return pcm;
        }
        self.ids = self.ids.wrapping_add(1);
        let pcm = Rc::new(Pcm::new(self.ids, cue.render(pitch)));
        self.made.push(Made { cue: cue.clone(), pitch: bits, pcm: pcm.clone() });
        while self.made.len() > MADE_MOST || (self.made.len() > 1 && self.made.iter().map(|m| m.pcm.samples.len()).sum::<usize>() > MADE_SAMPLES) {
            self.made.remove(0);
        }
        pcm
    }
}

/// A number from 0 to 1 out of a generator's state (xorshift64*, its top 24 bits): the random part of a jitter.
pub(crate) fn roll(seed: &mut u64) -> f32 {
    let mut x = *seed;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *seed = x;
    (x.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 40) as f32 / (1u32 << 24) as f32
}

pub(crate) fn state(lua: &Lua) -> Rc<RefCell<State>> {
    lua.app_data_ref::<Rc<RefCell<State>>>().expect("runtime state").clone()
}

pub(crate) fn fail(what: &str, why: impl std::fmt::Display) -> mlua::Error {
    mlua::Error::runtime(format!("{what}: {why}"))
}

/// A value's kind with its article, as an error names it: "a string", "an integer", "nil".
pub(crate) fn a(v: &Value) -> String {
    match v.type_name() {
        "nil" => "nil".into(),
        t if t.starts_with(['a', 'e', 'i', 'o', 'u']) => format!("an {t}"),
        t => format!("a {t}"),
    }
}

/// A line in the game's log, once however often it comes up.
pub(crate) fn say(st: &mut State, mut line: String) {
    crate::runtime::cut(&mut line, crate::runtime::LOG_LINE);
    if st.synth.said.len() < SAID_MOST && st.synth.said.insert(line.clone()) {
        st.note(line);
    }
}

pub(crate) fn number(t: &Table, key: &str, what: &str) -> mlua::Result<Option<f64>> {
    match t.raw_get::<Value>(key)? {
        Value::Nil => Ok(None),
        Value::Integer(i) => Ok(Some(i as f64)),
        Value::Number(n) => Ok(Some(n)),
        other => Err(fail(what, format!("{key} is a number, not {}", a(&other)))),
    }
}

/// The fields `t` has, each one of `known`.
pub(crate) fn fields(t: &Table, known: &[&str], what: &str, of: &str) -> mlua::Result<()> {
    for pair in t.pairs::<Value, Value>() {
        let (k, _) = pair?;
        let name = match &k {
            Value::String(s) => s.to_string_lossy(),
            other => return Err(fail(what, format!("{of} has names for its fields ({}), not {}", known.join(", "), a(other)))),
        };
        if !known.contains(&name.as_str()) {
            return Err(fail(what, format!("{of} has no field “{name}” (it has {})", known.join(", "))));
        }
    }
    Ok(())
}

const VOICE: [&str; 9] = ["wave", "freq", "to", "dur", "vol", "attack", "decay", "delay", "filter"];

/// A voice as Lua writes it: `{ wave = "square", freq = 240, to = 560, dur = 0.13, vol = 0.05, attack = 0.012, decay
/// = 0.1, delay = 0, filter = 1200 }`. What is left out is `RetroAudio`'s: a triangle, as loud as 0.09 (noise 0.06),
/// its usual rise and fall, no slide, no delay, no filter. None, with what to say of it: a voice that is left out.
fn voice(t: &Table, what: &str) -> mlua::Result<Result<(Voice, Option<String>), String>> {
    fields(t, &VOICE, what, "a voice")?;
    let wave = match t.raw_get::<Value>("wave")? {
        Value::Nil => Wave::Triangle,
        Value::String(s) => {
            let s = s.to_string_lossy();
            Wave::named(&s).ok_or_else(|| fail(what, format!("there is no wave “{s}” (there are {})", Wave::NAMES.join(", "))))?
        }
        other => return Err(fail(what, format!("wave is one of {}, not {}", Wave::NAMES.join(", "), a(&other)))),
    };
    let noise = wave == Wave::Noise;
    let freq = match number(t, "freq", what)? {
        Some(f) => f,
        None if noise => 0.0,
        None => return Err(fail(what, "a tone needs freq, its pitch in Hz")),
    };
    let dur = number(t, "dur", what)?.ok_or_else(|| fail(what, "a voice needs dur, its length in seconds"))?;
    let delay = number(t, "delay", what)?.unwrap_or(0.0);
    let filter = match t.raw_get::<Value>("filter")? {
        Value::Nil => None,
        Value::Integer(i) => Some((i as f64, Q)),
        Value::Number(n) => Some((n, Q)),
        Value::Table(f) => {
            fields(&f, &["freq", "q"], what, "a filter")?;
            let freq = number(&f, "freq", what)?.ok_or_else(|| fail(what, "a filter needs freq, the middle of its band in Hz"))?;
            Some((freq, number(&f, "q", what)?.unwrap_or(Q)))
        }
        other => return Err(fail(what, format!("filter is the middle of a band in Hz, or {{ freq = …, q = … }}, not {}", a(&other)))),
    };
    let vol = number(t, "vol", what)?.unwrap_or(if noise { 0.06 } else { 0.09 });
    let made = Voice::new(wave, freq, number(t, "to", what)?, dur, vol, number(t, "attack", what)?, number(t, "decay", what)?, delay, filter);
    Ok(match made {
        None => Err(format!("{what}: a voice with no length (dur = {dur}) is left out")),
        // (a little slack: 4.0 s written as a sum of parts is not too long)
        Some(v) => Ok((v, (delay.max(0.0) + dur > MAX_SECS + 1e-9).then(|| format!("{what}: a cue lasts {MAX_SECS} s at most; what would sound later is cut")))),
    })
}

/// A cue as Lua writes it: a list of voices, or one voice by itself. With it, what to say in the log of what was
/// left out or cut.
fn cue_of(v: &Value, what: &str) -> mlua::Result<(Cue, Vec<String>)> {
    let Value::Table(t) = v else {
        return Err(fail(what, format!("a cue is a list of voices, {{ {{ wave = …, freq = …, dur = … }}, … }}, not {}", a(v))));
    };
    let (mut cue, mut notes) = (Cue::default(), vec![]);
    let mut made = vec![];
    let n = t.raw_len();
    if n == 0 && t.pairs::<Value, Value>().next().is_some() {
        made.push(voice(t, what)?);
    } else {
        if n > MAX_VOICES {
            notes.push(format!("{what}: a cue has {MAX_VOICES} voices at most; the other {} are left out", n - MAX_VOICES));
        }
        for i in 1..=n.min(MAX_VOICES) {
            match t.raw_get::<Value>(i)? {
                Value::Table(one) => made.push(voice(&one, what)?),
                other => return Err(fail(what, format!("voice {i} is a table, {{ wave = …, freq = …, dur = … }}, not {}", a(&other)))),
            }
        }
    }
    for m in made {
        match m {
            Ok((v, note)) => {
                cue.voices.push(v);
                notes.extend(note);
            }
            Err(note) => notes.push(note),
        }
    }
    if cue.voices.is_empty() && notes.is_empty() {
        notes.push(format!("{what}: a cue without voices makes no sound"));
    }
    Ok((cue, notes))
}

/// How a cue is played: `{ pitch = 1, volume = 1, jitter = 0 }`, or the pitch alone, or nothing.
fn opts_of(v: &Value, what: &str) -> mlua::Result<(f64, f64, f64)> {
    Ok(match v {
        Value::Nil => (1.0, 1.0, 0.0),
        Value::Integer(i) => (*i as f64, 1.0, 0.0),
        Value::Number(n) => (*n, 1.0, 0.0),
        Value::Table(o) => {
            fields(o, &["pitch", "volume", "jitter"], what, "what follows the cue")?;
            (number(o, "pitch", what)?.unwrap_or(1.0), number(o, "volume", what)?.unwrap_or(1.0), number(o, "jitter", what)?.unwrap_or(0.0))
        }
        other => return Err(fail(what, format!("what follows the cue is {{ pitch = …, volume = …, jitter = … }} or a pitch, not {}", a(other)))),
    })
}

/// Queues a cue for the host, once: rendered (or found rendered), at its pitch with the jitter in it, as loud as
/// asked but never past full scale. Nothing is queued while the game is muted, and nothing past `MAX_AT_ONCE`.
fn play(st: &mut State, name: &str, cue: &Rc<Cue>, (pitch, volume, jitter): (f64, f64, f64)) {
    let mut pitch = if pitch.is_finite() && pitch > 0.0 { pitch } else { 1.0 };
    let jitter = if jitter.is_finite() { jitter.clamp(0.0, 1.0) } else { 0.0 };
    if jitter > 0.0 {
        pitch *= 1.0 + jitter * (2.0 * roll(&mut st.synth.seed) as f64 - 1.0);
    }
    let pitch = pitch.clamp(PITCH_MIN, PITCH_MAX);
    let volume = if volume.is_finite() { volume.clamp(0.0, VOLUME_MAX) } else { 1.0 };
    let voices = cue.voices.len();
    if voices == 0 || volume <= 0.0 || st.synth.level() <= 0.0 {
        return;
    }
    let now = st.time;
    st.synth.playing.retain(|(end, _)| *end > now);
    if st.synth.playing.iter().map(|(_, n)| n).sum::<usize>() + voices > MAX_AT_ONCE {
        say(st, format!("sound: more than {MAX_AT_ONCE} voices would sound at once; a cue is left out while they do (the same sound asked for every step?)"));
        return;
    }
    let pcm = st.synth.pcm(cue, pitch);
    st.synth.playing.push((now + pcm.secs(), voices));
    let volume = if pcm.peak > 0.0 { volume.min(1.0 / pcm.peak as f64) } else { volume };
    st.ask(SoundEvent::Cue { name: name.to_string(), pcm, volume: volume as f32 });
}

/// After `sound.volume`, `sound.mute` or `music.volume`: the host is told when the level changed, and the save keeps
/// all three (and forgets them once they are as a game starts).
pub(crate) fn keep(st: &mut State, before: f32) {
    if st.synth.level() != before {
        let volume = st.synth.level();
        st.ask(SoundEvent::Volume { volume });
    }
    let kept = st.synth.kept();
    if st.save.data.get(KEPT) != kept.as_ref() {
        match kept {
            Some(v) => st.save.data.insert(KEPT.into(), v),
            None => st.save.data.remove(KEPT),
        };
        st.save.changed = true;
    }
}

/// The host gave the game's save (`Runtime::load_save`): the volume and the mute kept in it are the game's again.
/// A save without them leaves what the scripts set while they loaded.
pub(crate) fn restore(st: &mut State) {
    let before = st.synth.level();
    if let Some(k) = st.save.data.get(KEPT) {
        st.synth.muted = k.get("muted").and_then(Json::as_bool).unwrap_or(false);
        let loud = |key: &str| k.get(key).and_then(Json::as_f64).filter(|v| v.is_finite()).map_or(1.0, |v| v.clamp(0.0, 1.0));
        (st.synth.volume, st.synth.music) = (loud("volume"), loud("music"));
    }
    if st.synth.level() != before {
        let volume = st.synth.level();
        st.ask(SoundEvent::Volume { volume });
    }
}

/// `save.clear()` forgot everything: the volume and the mute are the player's setting, not the game's progress, and
/// stay.
pub(crate) fn after_clear(st: &mut State) {
    if let Some(v) = st.synth.kept() {
        st.save.data.insert(KEPT.into(), v);
    }
}

/// The sixteen effects of our own pixel games by name, in the order `sounds.lua` defines them. They are read from
/// that Lua once, by the same reader that reads a game's cues.
pub fn built_in() -> &'static [(String, Cue)] {
    static ALL: OnceLock<Vec<(String, Cue)>> = OnceLock::new();
    ALL.get_or_init(|| {
        let lua = crate::lua_api::bare_lua().expect("a Lua for the built-in effects");
        let out = Rc::new(RefCell::new(Vec::<(String, Cue)>::new()));
        let into = out.clone();
        let define = lua
            .create_function(move |_, (name, cue): (String, Value)| {
                let (cue, notes) = cue_of(&cue, "sound.define")?;
                if let Some(n) = notes.first() {
                    return Err(mlua::Error::runtime(n.clone()));
                }
                into.borrow_mut().push((name, cue));
                Ok(())
            })
            .expect("sound.define");
        let sound = lua.create_table().expect("a table");
        sound.set("define", define).expect("sound.define");
        lua.globals().set("sound", sound).expect("sound");
        lua.load(BUILT_IN).set_name("=sounds.lua").exec().expect("the built-in effects are sound");
        out.take()
    })
}

/// The source of the built-in effects: the Lua a game could have written itself.
pub fn built_in_source() -> &'static str {
    BUILT_IN
}

pub(crate) fn install(lua: &Lua, sound: &Table) -> mlua::Result<()> {
    sound.set(
        "synth",
        lua.create_function(|lua, (cue, opts): (Value, Value)| {
            let (cue, notes) = cue_of(&cue, "sound.synth")?;
            let opts = opts_of(&opts, "sound.synth")?;
            let st = state(lua);
            let mut st = st.borrow_mut();
            for n in notes {
                say(&mut st, n);
            }
            play(&mut st, "cue", &Rc::new(cue), opts);
            Ok(())
        })?,
    )?;
    sound.set(
        "define",
        lua.create_function(|lua, (name, cue): (String, Value)| {
            if name.is_empty() || name.chars().count() > 64 {
                return Err(fail("sound.define", "a cue's name has 1 to 64 characters"));
            }
            let (cue, notes) = cue_of(&cue, "sound.define")?;
            let st = state(lua);
            let mut st = st.borrow_mut();
            for n in notes {
                say(&mut st, n);
            }
            if !st.synth.named.contains_key(&name) && st.synth.named.len() >= NAMED_MOST {
                say(&mut st, format!("sound.define: a game defines {NAMED_MOST} cues at most; “{name}” is left out"));
                return Ok(());
            }
            st.synth.named.insert(name, Rc::new(cue));
            Ok(())
        })?,
    )?;
    sound.set(
        "sfx",
        lua.create_function(|lua, (name, opts): (String, Value)| {
            let opts = opts_of(&opts, "sound.sfx")?;
            let st = state(lua);
            let mut st = st.borrow_mut();
            match st.synth.named.get(&name).cloned() {
                Some(cue) => play(&mut st, &name, &cue, opts),
                None => {
                    let built: Vec<&str> = built_in().iter().map(|(n, _)| n.as_str()).collect();
                    say(&mut st, format!("sound.sfx: there is no cue “{name}” (built in: {}; a game adds its own with sound.define)", built.join(", ")));
                }
            }
            Ok(())
        })?,
    )?;
    // both give back what was set before, as gfx.layer and its kind do; without an argument they only tell
    sound.set(
        "volume",
        lua.create_function(|lua, v: Value| {
            let st = state(lua);
            let mut st = st.borrow_mut();
            let was = st.synth.volume;
            let new = match v {
                Value::Nil => return Ok(was),
                Value::Integer(i) => i as f64,
                Value::Number(n) if n.is_finite() => n,
                other => return Err(fail("sound.volume", format!("the volume is a number from 0 to 1, not {}", if other.is_number() { "one without a value".to_string() } else { a(&other) }))),
            };
            let before = st.synth.level();
            st.synth.volume = new.clamp(0.0, 1.0);
            keep(&mut st, before);
            Ok(was)
        })?,
    )?;
    sound.set(
        "mute",
        lua.create_function(|lua, v: Value| {
            let st = state(lua);
            let mut st = st.borrow_mut();
            let was = st.synth.muted;
            let new = match v {
                Value::Nil => return Ok(was),
                Value::Boolean(b) => b,
                other => return Err(fail("sound.mute", format!("true mutes and false lets it sound again, not {}", a(&other)))),
            };
            let before = st.synth.level();
            st.synth.muted = new;
            keep(&mut st, before);
            Ok(was)
        })?,
    )?;
    Ok(())
}
