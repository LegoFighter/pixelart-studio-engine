//! The composer in Lua: `music.define` keeps a song under a name, `music.play` plays it (at once, or at the next bar
//! line of the song that plays), `music.stop` ends it, `music.channel` turns one of its instruments up or down while
//! it plays, `music.volume` sets how loud all music is, kept with the game's save beside `sound.volume`, and
//! `music.now` says which bar and beat is heard. The song is played by `music.rs`; the host is given it once
//! (`SoundEvent::Music`) and asks for its samples.
//!
//! What a step of the game says of the music holds together: a song asked for starts when the step is over, so a
//! channel turned off right after `music.play` is off from the first note, whatever thread the samples are made on.
//!
//! A song written wrongly (a field there is none of, a bar with a step too many, a pattern the order names and the song
//! does not have) is an error with its line; what a song overdoes (`music.rs`' limits) is left out with one line in
//! the game's log.

use crate::lua_sound::{a, fail, fields, keep, number, say, state};
use crate::music::{self, Instrument, Music, Note, Pattern, Song, Tone};
use crate::runtime::{Runtime, SoundEvent, State};
use crate::synth::{Wave, Q, RATE};
use mlua::{Lua, Table, Value};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The most songs a game defines.
pub const SONGS: usize = 32;

/// An instrument quieter than this in a song whose every instrument is: its numbers are most likely a cue's.
const FAINT: f64 = 0.12;

/// The composer's part of the running game.
#[derive(Default)]
pub(crate) struct Score {
    songs: BTreeMap<String, Arc<Song>>,
    music: Music,
}

/// A step of the game is over: what it said of the music holds from here, and where no host plays it, it goes on by
/// the time of the game.
pub(crate) fn step(st: &mut State, dt: f32) {
    if st.score.songs.is_empty() {
        return;
    }
    let left_out = {
        let mut p = st.score.music.lock();
        p.set_volume(st.synth.music);
        p.pass((dt as f64 * RATE as f64 + 0.5) as u32);
        p.left_out()
    };
    if left_out {
        say(st, format!("music: more than {} voices would sound at once; notes are left out while they do (long releases, chords of instruments with several voices?)", music::AT_ONCE));
    }
}

impl Runtime {
    /// The songs the game defined, by name.
    pub fn songs(&self) -> Vec<(String, Arc<Song>)> {
        self.state.borrow().score.songs.iter().map(|(n, s)| (n.clone(), s.clone())).collect()
    }
}

// ---- a song out of its table

/// The pairs of a table whose keys are names, in the order of the names (a table's own order differs from run to run).
fn named(t: &Table, what: &str, of: &str) -> mlua::Result<BTreeMap<String, Value>> {
    let mut out = BTreeMap::new();
    for pair in t.pairs::<Value, Value>() {
        match pair? {
            (Value::String(k), v) => out.insert(k.to_string_lossy(), v),
            (other, _) => return Err(fail(what, format!("{of}, not under {}", a(&other)))),
        };
    }
    Ok(out)
}

fn list(names: impl IntoIterator<Item = impl AsRef<str>>) -> String {
    names.into_iter().map(|n| n.as_ref().to_string()).collect::<Vec<_>>().join(", ")
}

/// A whole number within a range, or `or` where the table says nothing.
fn whole(t: &Table, key: &str, what: &str, or: u32, most: u32, is: &str) -> mlua::Result<u32> {
    match number(t, key, what)? {
        None => Ok(or),
        Some(n) if n.fract() == 0.0 && n >= 1.0 && n <= most as f64 => Ok(n as u32),
        Some(n) => Err(fail(what, format!("{key} is {is}, a whole number from 1 to {most}, not {n}"))),
    }
}

const TONE: [&str; 10] = ["wave", "vol", "attack", "decay", "sustain", "release", "filter", "tune", "freq", "to"];

/// A voice of an instrument as Lua writes it: `{ wave = "square", vol = 0.5, attack = 0.005, decay = 0.3, sustain =
/// 0.5, release = 0.08, filter = 900, tune = 12, freq = 150, to = 45 }`; everything may be left out.
fn tone(t: &Table, what: &str) -> mlua::Result<Tone> {
    fields(t, &TONE, what, "an instrument")?;
    let wave = match t.raw_get::<Value>("wave")? {
        Value::Nil => Wave::Triangle,
        Value::String(s) => {
            let s = s.to_string_lossy();
            Wave::named(&s).ok_or_else(|| fail(what, format!("there is no wave “{s}” (there are {})", list(Wave::NAMES))))?
        }
        other => return Err(fail(what, format!("wave is one of {}, not {}", list(Wave::NAMES), a(&other)))),
    };
    let own = Tone::new(wave, number(t, "freq", what)?);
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
    let to = number(t, "to", what)?;
    if to.is_some() && own.freq.is_none() {
        return Err(fail(what, "to is where the pitch slides from freq, so it needs freq beside it"));
    }
    let or = |key: &str, own: f64| number(t, key, what).map(|n| n.unwrap_or(own));
    Ok(Tone {
        vol: or("vol", own.vol)?,
        attack: or("attack", own.attack)?,
        decay: or("decay", own.decay)?,
        sustain: or("sustain", own.sustain)?,
        release: or("release", own.release)?,
        tune: or("tune", 0.0)?,
        filter,
        to,
        ..own
    }
    .held())
}

/// A song as Lua writes it, and what to say in the log of what was left out.
fn song_of(v: &Value, what: &str) -> mlua::Result<(Song, Vec<String>)> {
    let Value::Table(t) = v else {
        return Err(fail(what, format!("a song is a table, {{ tempo = …, instruments = …, patterns = …, order = … }}, not {}", a(v))));
    };
    let mut notes = vec![];
    fields(t, &["tempo", "beats", "steps", "instruments", "patterns", "order", "loop"], what, "a song")?;
    let tempo = number(t, "tempo", what)?.unwrap_or(120.0);
    if !(music::TEMPO.0..=music::TEMPO.1).contains(&tempo) {
        return Err(fail(what, format!("tempo is in beats a minute, from {} to {}, not {tempo}", music::TEMPO.0, music::TEMPO.1)));
    }
    let beats = whole(t, "beats", what, 4, 16, "how many beats a bar has")?;
    let steps = whole(t, "steps", what, 4, 16, "how many steps a beat has")?;

    // the instruments, each a voice or a list of them
    let Value::Table(all) = t.raw_get::<Value>("instruments")? else {
        return Err(fail(what, "a song needs instruments, each under its name: { lead = { wave = \"square\" }, hat = { wave = \"noise\" } }"));
    };
    let mut instruments: Vec<Instrument> = vec![];
    let mut silent = vec![];
    for (name, v) in named(&all, what, "each instrument stands under its name (lead = { wave = \"square\" })")? {
        let here = format!("{what}: instrument {name}");
        let Value::Table(one) = v else {
            return Err(fail(&here, format!("an instrument is a table, {{ wave = \"square\", … }}, not {}", a(&v))));
        };
        if instruments.len() >= music::CHANNELS {
            silent.push(name);
            continue;
        }
        let n = one.raw_len();
        let mut voices = vec![];
        if n == 0 {
            voices.push(tone(&one, &here)?);
        } else if n > music::VOICES {
            notes.push(format!("{here} has {n} voices; an instrument has {} at most, the others are left out", music::VOICES));
        }
        for i in 1..=n.min(music::VOICES) {
            match one.raw_get::<Value>(i)? {
                Value::Table(v) => voices.push(tone(&v, &here)?),
                other => return Err(fail(&here, format!("voice {i} is a table, {{ wave = \"square\", … }}, not {}", a(&other)))),
            }
        }
        instruments.push(Instrument { name, voices });
    }
    if instruments.is_empty() {
        return Err(fail(what, "a song needs at least one instrument"));
    }
    if !silent.is_empty() {
        notes.push(format!("{what}: a song has {} instruments at most; without {}", music::CHANNELS, list(&silent)));
    }
    if instruments.iter().flat_map(|i| &i.voices).all(|v| v.vol < FAINT) {
        notes.push(format!("{what}: every instrument has a vol under {FAINT}, so the song is hardly heard; in music vol goes from 0 to 1 (usual: 0.5)"));
    }

    // the patterns, each with a line for some of the instruments
    let Value::Table(all) = t.raw_get::<Value>("patterns")? else {
        return Err(fail(what, "a song needs patterns, each under its name with a line of notes for its instruments: { a = { lead = \"C4 - E4 - G4 - - .\" } }"));
    };
    let bar = beats * steps;
    let mut patterns: Vec<Pattern> = vec![];
    let (mut dropped, mut count, mut full) = (vec![], 0, false);
    for (name, v) in named(&all, what, "each pattern stands under its name (a = { lead = \"C4 - E4 -\" })")? {
        let here = format!("{what}: pattern {name}");
        let Value::Table(lines) = v else {
            return Err(fail(&here, format!("a pattern is a table with a line of notes for each instrument that plays, not {}", a(&v))));
        };
        if patterns.len() >= music::PATTERNS {
            dropped.push(name);
            continue;
        }
        let mut read = vec![];
        for (who, line) in named(&lines, &here, "each line stands under the name of its instrument (lead = \"C4 - E4 -\")")? {
            let Value::String(line) = line else {
                return Err(fail(&here, format!("the line of {who} is a string of notes, “C4 - E4 .”, not {}", a(&line))));
            };
            let Some(chan) = instruments.iter().position(|i| i.name == who) else {
                if silent.contains(&who) {
                    continue;
                }
                return Err(fail(&here, format!("there is no instrument {who} (the song has {})", list(instruments.iter().map(|i| &i.name)))));
            };
            let hits = instruments[chan].voices.iter().all(|v| v.wave == Wave::Noise || v.freq.is_some());
            let (line, len) = music::read_line(&line.to_string_lossy(), bar, hits).map_err(|e| fail(&format!("{here}, {who}"), e))?;
            if len > 0 {
                read.push((chan, who, line, len));
            }
        }
        // it lasts as long as its longest line; a shorter one starts over
        let longest = read.iter().map(|r| r.3).max().unwrap_or(0);
        if longest == 0 {
            return Err(fail(&here, "it has no steps: give one of its instruments a line of notes, or of rests (“.:16”)"));
        }
        let long = &read.iter().find(|r| r.3 == longest).expect("the longest").1.clone();
        let steps = longest.min(music::BARS * bar);
        if longest > steps {
            notes.push(format!("{here} has {} bars; a pattern has {} at most, the rest is cut", longest / bar, music::BARS));
        }
        let mut struck: Vec<Note> = vec![];
        for (chan, who, line, len) in read {
            if longest % len != 0 {
                return Err(fail(&format!("{here}, {who}"), format!("it has {} bars and {long} has {}: a shorter line starts over until the pattern ends, so it has to fit into it a whole number of times", len / bar, longest / bar)));
            }
            for from in (0..steps).step_by(len as usize) {
                struck.extend(line.iter().filter(|n| from + n.step < steps).map(|n| Note { step: from + n.step, len: n.len.min(steps - from - n.step), chan, freq: n.freq }));
            }
        }
        struck.sort_by_key(|n| (n.step, n.chan)); // (stable: a chord keeps the order it is written in)
        let mut same = 0;
        let mut last = None;
        let before = struck.len();
        struck.retain(|n| {
            same = if last == Some((n.step, n.chan)) { same + 1 } else { 0 };
            last = Some((n.step, n.chan));
            same < music::CHORD
        });
        if struck.len() < before {
            notes.push(format!("{here}: a chord has {} notes at most, the others are left out", music::CHORD));
        }
        full |= count + struck.len() > music::NOTES;
        struck.truncate(music::NOTES - count);
        count += struck.len();
        patterns.push(Pattern { name, steps, notes: struck });
    }
    if patterns.is_empty() {
        return Err(fail(what, "a song needs at least one pattern"));
    }
    if !dropped.is_empty() {
        notes.push(format!("{what}: a song has {} patterns at most; without {}", music::PATTERNS, list(&dropped)));
    }
    if full {
        notes.push(format!("{what}: a song has {} notes at most in its patterns; the rest is left out", music::NOTES));
    }

    // the order, and where it goes on after its end
    let mut order = vec![];
    match t.raw_get::<Value>("order")? {
        Value::Nil if patterns.len() == 1 => order.push(0),
        Value::Table(o) if o.raw_len() > 0 => {
            for i in 1..=o.raw_len() {
                let v: Value = o.raw_get(i)?;
                let Value::String(name) = &v else {
                    return Err(fail(what, format!("place {i} of the order is the name of a pattern, not {}", a(&v))));
                };
                let name = name.to_string_lossy();
                match patterns.iter().position(|p| p.name == name) {
                    Some(p) => order.push(p),
                    None if dropped.contains(&name) => {}
                    None => return Err(fail(what, format!("place {i} of the order is “{name}”, and there is no such pattern (there are {})", list(patterns.iter().map(|p| &p.name))))),
                }
            }
        }
        _ => return Err(fail(what, "a song with several patterns needs order, their names as they follow each other: { \"a\", \"a\", \"b\" }")),
    }
    let places = order.len();
    if places > music::PLACES {
        order.truncate(music::PLACES);
        notes.push(format!("{what}: the order has {places} places; it has {} at most, the rest is cut", music::PLACES));
    }
    let back = match t.raw_get::<Value>("loop")? {
        Value::Nil | Value::Boolean(true) => Some(0),
        Value::Boolean(false) => None,
        Value::Integer(i) if i >= 1 && i as usize <= places => Some(i as usize - 1),
        _ => return Err(fail(what, format!("loop is the place of the order the song goes back to after its end, 1 to {places}, or false for a song that plays once"))),
    };
    let (song, all) = Song::new(tempo, beats, steps, instruments, patterns, order, back);
    if !all {
        notes.push(format!("{what}: a song lasts {} s at most before it starts over; the rest of its order is cut", music::SONG_SECS));
    }
    Ok((song, notes))
}

// ---- the calls

/// What follows a song or a channel: `{ fade = 1, at = "bar" }`, or the fade alone, or nothing. The fade in seconds
/// (`or` when nothing is said), and whether it waits for the bar line.
fn how(v: &Value, what: &str, known: &[&str], or: f64) -> mlua::Result<(f64, bool)> {
    let secs = |n: f64| if n.is_finite() { n.clamp(0.0, 60.0) } else { or };
    Ok(match v {
        Value::Nil => (or, false),
        Value::Integer(i) => (secs(*i as f64), false),
        Value::Number(n) => (secs(*n), false),
        Value::Table(o) => {
            fields(o, known, what, "what follows")?;
            let at_bar = match o.raw_get::<Value>("at")? {
                Value::Nil => false,
                Value::String(s) if s == "bar" => true,
                Value::String(s) if s == "now" => false,
                _ => return Err(fail(what, "at is “bar” (the next bar line of the song that plays) or “now”")),
            };
            (number(o, "fade", what)?.map_or(or, secs), at_bar)
        }
        other => return Err(fail(what, format!("what follows is {{ {} }} or the fade in seconds, not {}", known.iter().map(|k| format!("{k} = …")).collect::<Vec<_>>().join(", "), a(other)))),
    })
}

/// A loudness from 0 to 1 as a call takes it; None: nothing was said, the call only tells.
fn loudness(v: &Value, what: &str) -> mlua::Result<Option<f64>> {
    match v {
        Value::Nil => Ok(None),
        Value::Integer(i) => Ok(Some((*i as f64).clamp(0.0, 1.0))),
        Value::Number(n) if n.is_finite() => Ok(Some(n.clamp(0.0, 1.0))),
        other => Err(fail(what, format!("how loud is a number from 0 to 1, not {}", if other.is_number() { "one without a value".to_string() } else { a(other) }))),
    }
}

pub(crate) fn install(lua: &Lua, g: &Table) -> mlua::Result<()> {
    let music = lua.create_table()?;
    music.set(
        "define",
        lua.create_function(|lua, (name, song): (String, Value)| {
            if name.is_empty() || name.chars().count() > 64 {
                return Err(fail("music.define", "a song's name has 1 to 64 characters"));
            }
            let (song, notes) = song_of(&song, &format!("music.define “{name}”"))?;
            let st = state(lua);
            let mut st = st.borrow_mut();
            for n in notes {
                say(&mut st, n);
            }
            if !st.score.songs.contains_key(&name) && st.score.songs.len() >= SONGS {
                say(&mut st, format!("music.define: a game defines {SONGS} songs at most; “{name}” is left out"));
                return Ok(());
            }
            st.score.songs.insert(name, Arc::new(song));
            Ok(())
        })?,
    )?;
    music.set(
        "play",
        lua.create_function(|lua, (name, opts): (String, Value)| {
            let (fade, at_bar) = how(&opts, "music.play", &["fade", "at"], 0.0)?;
            let st = state(lua);
            let mut st = st.borrow_mut();
            let Some(song) = st.score.songs.get(&name).cloned() else {
                let have = if st.score.songs.is_empty() { "none is defined yet: music.define(name, song)".to_string() } else { format!("there are {}", list(st.score.songs.keys())) };
                say(&mut st, format!("music.play: there is no song “{name}” ({have})"));
                return Ok(());
            };
            if st.score.music.lock().play(&name, &song, fade, at_bar) {
                let music = st.score.music.clone();
                st.ask(SoundEvent::Music { name, music });
            }
            Ok(())
        })?,
    )?;
    music.set(
        "stop",
        lua.create_function(|lua, opts: Value| {
            let (fade, _) = how(&opts, "music.stop", &["fade"], music::FADE)?;
            state(lua).borrow().score.music.lock().stop(fade);
            Ok(())
        })?,
    )?;
    // (these two give back what was set before, as sound.volume does; without a loudness they only tell)
    music.set(
        "channel",
        lua.create_function(|lua, (names, v, opts): (Value, Value, Value)| {
            let what = "music.channel";
            let names: Vec<String> = match &names {
                Value::String(s) => vec![s.to_string_lossy()],
                Value::Table(t) => t.sequence_values::<String>().collect::<mlua::Result<_>>().map_err(|_| fail(what, "a list of channels is a list of names, { \"kick\", \"hat\" }"))?,
                other => return Err(fail(what, format!("a channel goes by the name of its instrument, not {}", a(other)))),
            };
            let to = loudness(&v, what)?;
            let (fade, _) = how(&opts, what, &["fade"], music::FADE)?;
            let st = state(lua);
            let mut st = st.borrow_mut();
            let mut was = None;
            for name in names {
                let (got, song) = {
                    let mut p = st.score.music.lock();
                    (p.channel(&name, to.map(|v| (v, fade))), p.wanted_name())
                };
                match got {
                    Some(Ok(v)) => was = was.or(Some(v)),
                    Some(Err(have)) => say(&mut st, format!("{what}: “{song}” has no channel “{name}” (it has {})", list(have))),
                    None if to.is_none() => {} // (asking which channels are on, in silence: none)
                    None => say(&mut st, format!("{what}: no song plays, so “{name}” is no channel of it (music.play comes first)")),
                }
            }
            Ok(was)
        })?,
    )?;
    music.set(
        "volume",
        lua.create_function(|lua, v: Value| {
            let new = loudness(&v, "music.volume")?;
            let st = state(lua);
            let mut st = st.borrow_mut();
            let was = st.synth.music;
            if let Some(v) = new {
                st.synth.music = v;
                let level = st.synth.level();
                keep(&mut st, level);
            }
            Ok(was)
        })?,
    )?;
    music.set(
        "speed",
        lua.create_function(|lua, v: Value| {
            let to = match &v {
                Value::Nil => None,
                Value::Integer(n) if *n > 0 => Some(*n as f64),
                Value::Number(n) if *n > 0.0 && n.is_finite() => Some(*n),
                _ => return Err(fail("music.speed", format!("how fast the music goes is a number above 0 (1: as it is written, 1.25: a quarter faster), not {}", a(&v)))),
            };
            Ok(state(lua).borrow().score.music.lock().set_speed(to))
        })?,
    )?;
    music.set(
        "now",
        lua.create_function(|lua, ()| {
            let Some(at) = state(lua).borrow().score.music.lock().now() else { return Ok(None) };
            let t = lua.create_table()?;
            t.set("song", at.song)?;
            t.set("pattern", at.pattern)?;
            t.set("place", at.place)?;
            t.set("bar", at.bar)?;
            t.set("beat", at.beat)?;
            t.set("step", at.step)?;
            Ok(Some(t))
        })?,
    )?;
    g.set("music", music)
}
