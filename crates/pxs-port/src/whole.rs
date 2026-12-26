//! The check that asks nothing of a game but itself: the original's pictures and voices under a script of random hands
//! (`tools/port/whole.mjs`), and the port's under the same script, step by step.
//!
//! A picture is compared by its fingerprint, every pixel of it. A voice is compared by its samples: what the port gave
//! the runtime to play against the original's voices rendered by the same synthesizer. Steps are matched by their
//! number, and the first picture is that of the game set up (`Runtime::set_up`), as the original's is.

use crate::{feed, game_files, rendered, Script};
use pxs_runtime::runtime::STEP;
use pxs_runtime::{Frame, Input, MemSource, Runtime, SoundEvent};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// What one script found.
#[derive(Debug, Default, Clone)]
pub struct Found {
    pub name: String,
    pub pictures: u32,
    pub equal: u32,
    /// the first steps whose picture differs
    pub other: Vec<u32>,
    pub voices: u32,
    pub voices_equal: u32,
    /// what differs in sound, in words (the first few)
    pub sound_other: Vec<String>,
    /// where the game stopped with a mistake
    pub error: Option<String>,
    /// of the equal pictures: those that show characters the original's font leaves empty (as a player sees them they
    /// differ in these)
    pub letters: u32,
    /// what a step and its picture cost: on average, and the longest
    pub cost: Duration,
    pub longest: Duration,
}

impl Found {
    pub fn same(&self) -> bool {
        self.error.is_none() && self.pictures == self.equal && self.voices == self.voices_equal && self.sound_other.is_empty()
    }
}

fn print(frame: &Frame) -> String {
    let mut rgba = Vec::with_capacity(frame.px.len() * 4);
    for p in &frame.px {
        rgba.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]);
    }
    crate::hex16(Sha256::digest(&rgba).as_slice())
}

/// Runs the port in `dir` under the script of a trace (the trace holds its script) and compares. `shot`: a step whose
/// picture is handed back, red, green, blue.
pub fn compare(dir: &Path, trace_file: &Path, shot: Option<u32>) -> Result<(Found, Option<crate::Picture>), String> {
    let script = Script::read(trace_file)?;
    let trace = crate::read_json(trace_file)?;
    let every = trace["every"].as_u64().unwrap_or(1).max(1) as u32;
    let frames = trace["frames"].as_str().ok_or("the trace has no pictures")?;
    let mut sounds: BTreeMap<u32, &Vec<Value>> = BTreeMap::new();
    for s in trace["sounds"].as_array().into_iter().flatten() {
        sounds.insert(s[0].as_u64().unwrap_or(0) as u32, s[1].as_array().ok_or("voices that are none")?);
    }
    let mut found = Found { name: script.name.clone(), ..Default::default() };
    let mut picture = None;
    let mut voices = Voices::default();
    pxs_runtime::tongue::set("en");
    pxs_runtime::pixelcore::old_letters(true);
    pxs_runtime::pixelcore::left_empty();
    let mut rt = match Runtime::load(Rc::new(MemSource(game_files(dir)?))) {
        Ok(rt) => rt,
        Err(e) => {
            found.error = Some(e);
            return Ok((found, None));
        }
    };
    let (w, h, _) = rt.size();
    let mut frame = Frame { w, h, px: vec![0; (w * h) as usize] };
    let mut input = Input::default();
    let mut sum = Duration::ZERO;
    for step in 0..=script.steps {
        let began = Instant::now();
        if step == 0 {
            rt.set_up(&input);
        } else {
            feed(&mut input, script.events.get(&step).map(Vec::as_slice).unwrap_or(&[]));
            rt.frame(STEP, &mut input);
        }
        let drawn = step % every == 0;
        if drawn && rt.error.is_none() {
            rt.render(&mut frame);
        }
        let took = began.elapsed();
        sum += took;
        if step > 0 {
            found.longest = found.longest.max(took);
        }
        if let Some(e) = &rt.error {
            found.error = Some(format!("step {step}: {e}"));
            break;
        }
        if drawn {
            let at = found.pictures as usize * 16;
            let theirs = frames.get(at..at + 16).unwrap_or("");
            found.pictures += 1;
            let letters = pxs_runtime::pixelcore::left_empty() > 0;
            if theirs == print(&frame) {
                found.equal += 1;
                found.letters += letters as u32;
            } else if found.other.len() < 12 {
                found.other.push(step);
            }
            if shot == Some(step) {
                picture = Some(crate::Picture::of(&frame, (0, 0)));
                break;
            }
        }
        let theirs = sounds.get(&step).map(|v| v.as_slice()).unwrap_or(&[]);
        let mine: Vec<(String, Vec<f32>)> = rt
            .take_sounds()
            .into_iter()
            .filter_map(|s| match s {
                SoundEvent::Cue { name, pcm, volume, .. } if volume == 1.0 => Some((name, pcm.samples.clone())),
                SoundEvent::Cue { name, .. } => Some((name, vec![])),
                _ => None,
            })
            .collect();
        found.voices += theirs.len() as u32;
        match voices.same(theirs, &mine) {
            Ok(()) => found.voices_equal += theirs.len() as u32,
            Err(what) if found.sound_other.len() < 6 => found.sound_other.push(format!("step {step}: {what}")),
            Err(_) => {}
        }
    }
    // (what a stopped game did not come to is not equal: it counts among what was to be compared)
    found.cost = sum / (script.steps + 1);
    let whole = (script.steps / every + 1).max(found.pictures);
    if shot.is_none() {
        found.pictures = whole;
        found.voices = sounds.values().map(|v| v.len() as u32).sum();
    }
    Ok((found, picture))
}

/// The original's voices as samples, each rendered once.
#[derive(Default)]
struct Voices(HashMap<String, Rc<Vec<f32>>>);

impl Voices {
    fn of(&mut self, voices: &[Value]) -> Option<Rc<Vec<f32>>> {
        let key = voices.iter().map(|v| v.to_string()).collect::<String>();
        if let Some(known) = self.0.get(&key) {
            return Some(known.clone());
        }
        let made = Rc::new(rendered(voices)?);
        if self.0.len() > 400 {
            self.0.clear();
        }
        self.0.insert(key, made.clone());
        Some(made)
    }

    /// Whether these cues are those voices, in order: each cue is the next one or the next few of them.
    fn same(&mut self, theirs: &[Value], mine: &[(String, Vec<f32>)]) -> Result<(), String> {
        let mut at = 0;
        for (name, samples) in mine {
            let mut hit = None;
            for n in 1..=(theirs.len() - at).min(8) {
                if self.of(&theirs[at..at + n]).is_some_and(|v| *v == *samples) {
                    hit = Some(n);
                    break;
                }
            }
            let Some(n) = hit else { return Err(format!("the port's {name} (its {} samples) is none of what the original plays from voice {} on: {}", samples.len(), at + 1, theirs.get(at).map(|v| v.to_string()).unwrap_or("nothing".into()))) };
            at += n;
        }
        if at < theirs.len() {
            return Err(format!("the original plays {} voices more: {}", theirs.len() - at, theirs[at]));
        }
        Ok(())
    }
}
