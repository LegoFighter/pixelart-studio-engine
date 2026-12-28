//! Holds the port of one of our own pixel games to its original.
//!
//! A port is a game of the Engine (`examples/<game>/`, Lua) that plays as the browser game it was taken from plays.
//! That is proven by machine: `tools/port/original.mjs` runs the original (its own TypeScript, under Node) with a
//! script of inputs and writes down a fingerprint of its whole state after every step, the pictures it showed and the
//! voices its synthesizer was asked for (`tools/port/traces/<game>/<script>.json`). This crate runs the port with the
//! same script in the Engine's runtime, under a probe (`probe.lua`) that prints the same fingerprints, and compares.
//! The scripts and the traces are files of this repository; the tests need no Node and nothing of the original.
//!
//! What both sides share: a script (`tools/port/scripts/<game>/<name>.json`: steps, events before a step, the steps
//! whose pictures are kept), the order of the numbers in a state (`tools/port/games/<game>.mjs` and `.lua`), and the
//! fingerprint (64-bit FNV-1a over the bits of every number).

pub mod whole;

use pxs_runtime::runtime::STEP;
use pxs_runtime::synth::{Cue, Voice, Wave};
use pxs_runtime::{Frame, Input, MemSource, Runtime, SoundEvent};
pub use pxs_runtime::sheet::Image;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The repository's root.
pub fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `tools/port`: the scripts, the traces, the games' own parts.
pub fn tool() -> PathBuf {
    repo().join("tools/port")
}

/// The folder of a ported game.
pub fn game_dir(game: &str) -> PathBuf {
    repo().join("examples").join(game)
}

pub fn read_json(path: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Every file of a game folder by its path inside it, as the runtime reads them.
pub fn game_files(dir: &Path) -> Result<BTreeMap<String, Vec<u8>>, String> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) -> Result<(), String> {
        let mut entries: Vec<_> = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let path = e.path();
            if path.is_dir() {
                walk(root, &path, out)?;
            } else {
                let rel = path.strip_prefix(root).map_err(|e| e.to_string())?.to_string_lossy().replace('\\', "/");
                out.insert(rel, std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?);
            }
        }
        Ok(())
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out)?;
    Ok(out)
}

/// What happens before a step: a key (by the browser's code, and what it types), the pointer, the window's blur.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Key { code: String, down: bool, key: String },
    Pointer { what: String, x: f32, y: f32, button: u8 },
    Blur,
}

/// A script of inputs: what both the original and the port are run with.
#[derive(Clone, Debug, Default)]
pub struct Script {
    pub game: String,
    pub name: String,
    pub steps: u32,
    /// a picture is compared every this many steps
    pub every: u32,
    /// the steps whose pictures are kept as files
    pub shots: BTreeSet<u32>,
    pub events: BTreeMap<u32, Vec<Event>>,
    /// a start of its own: `{"seed": .., "peak": ..}`
    pub start: Option<Value>,
    /// the best score kept from before
    pub best: Option<f64>,
    /// sounds asked of the game directly, before a step: `(step, name, pitch)`; the game plays them as if its rules
    /// had named them
    pub sounds: Vec<(u32, String, Option<f64>)>,
}

impl Script {
    pub fn read(path: &Path) -> Result<Script, String> {
        let v = read_json(path)?;
        let bad = |what: &str| format!("{}: {what}", path.display());
        let mut events: BTreeMap<u32, Vec<Event>> = BTreeMap::new();
        for e in v["events"].as_array().into_iter().flatten() {
            let step = e[0].as_u64().ok_or_else(|| bad("an event without its step"))? as u32;
            let event = match e[1].as_str() {
                Some("key") => Event::Key { code: e[2].as_str().unwrap_or("").into(), down: e[3].as_i64().unwrap_or(0) != 0, key: e[4].as_str().unwrap_or("").into() },
                Some("pointer") => Event::Pointer { what: e[2].as_str().unwrap_or("").into(), x: e[3].as_f64().unwrap_or(0.0) as f32, y: e[4].as_f64().unwrap_or(0.0) as f32, button: e[5].as_u64().unwrap_or(0) as u8 },
                Some("blur") => Event::Blur,
                other => return Err(bad(&format!("no event {other:?}"))),
            };
            events.entry(step).or_default().push(event);
        }
        Ok(Script {
            game: v["game"].as_str().ok_or_else(|| bad("no game"))?.into(),
            name: v["name"].as_str().map(str::to_string).unwrap_or_else(|| path.file_stem().unwrap_or_default().to_string_lossy().into()),
            steps: v["steps"].as_u64().ok_or_else(|| bad("no steps"))? as u32,
            every: v["frames"].as_u64().unwrap_or(30).max(1) as u32,
            shots: v["shots"].as_array().into_iter().flatten().filter_map(|s| s.as_u64()).map(|s| s as u32).collect(),
            events,
            start: v.get("start").filter(|s| s.is_object()).cloned(),
            best: v["best"].as_f64(),
            sounds: v["sounds"].as_array().into_iter().flatten().filter_map(|s| Some((s[0].as_u64()? as u32, s[1].as_str()?.to_string(), s[2].as_f64()))).collect(),
        })
    }
}

/// The Engine's name of a key the browser names by its code (and, for a key the Engine names by what it types, by
/// that). None: a key the players do not pass on.
pub fn key_name(code: &str, key: &str) -> Option<String> {
    Some(match code {
        "ArrowLeft" => "left".into(),
        "ArrowRight" => "right".into(),
        "ArrowUp" => "up".into(),
        "ArrowDown" => "down".into(),
        "Space" => "space".into(),
        "Enter" => "enter".into(),
        "Escape" => "escape".into(),
        "Backspace" => "backspace".into(),
        "Tab" => "tab".into(),
        "ShiftLeft" | "ShiftRight" => "shift".into(),
        "ControlLeft" | "ControlRight" => "ctrl".into(),
        _ if code.len() == 4 && code.starts_with("Key") => code[3..].to_ascii_lowercase(),
        _ if code.len() == 6 && code.starts_with("Digit") => code[5..].into(),
        _ if key.chars().count() == 1 => key.to_lowercase(),
        _ => return None,
    })
}

/// A cue the port played: what the game called it, how many voices it has, its samples as the host plays them.
#[derive(Clone, Debug)]
pub struct Heard {
    pub name: String,
    pub voices: usize,
    pub samples: Vec<f32>,
    pub volume: f32,
}

/// A picture of a run: red, green and blue of every pixel.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub w: u32,
    pub h: u32,
    pub rgb: Vec<u8>,
    /// how far the game had shaken its world when it drew this
    pub shake: (i32, i32),
}

/// How far two pictures of the same size are from each other: the pixels that differ, and the most levels (of 255) a
/// channel of one of them does. One level is a rounding; no eye sees it.
pub fn apart(a: &[u8], b: &[u8]) -> (usize, u8) {
    assert_eq!(a.len(), b.len(), "pictures of the same size, three bytes a pixel");
    let far = a.chunks(3).zip(b.chunks(3)).map(|(a, b)| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0));
    far.fold((0, 0), |(n, most), d| (n + (d > 0) as usize, most.max(d)))
}

impl Picture {
    fn of(frame: &Frame, shake: (i32, i32)) -> Picture {
        let mut rgb = Vec::with_capacity(frame.px.len() * 3);
        for p in &frame.px {
            rgb.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, *p as u8]);
        }
        Picture { w: frame.w, h: frame.h, rgb, shake }
    }

    /// The picture's fingerprint, all of it.
    pub fn whole(&self) -> String {
        hex16(Sha256::digest(&self.rgb).as_slice())
    }

    /// The part the shaken world covers: `x0, y0, x1, y1`.
    pub fn covered(&self) -> (u32, u32, u32, u32) {
        let (w, h, (sx, sy)) = (self.w as i32, self.h as i32, self.shake);
        (sx.max(0) as u32, sy.max(0) as u32, (w + sx).min(w).max(0) as u32, (h + sy).min(h).max(0) as u32)
    }

    /// The fingerprint of that part alone.
    pub fn inner(&self) -> String {
        let (x0, y0, x1, y1) = self.covered();
        let mut hash = Sha256::new();
        for y in y0..y1 {
            hash.update(&self.rgb[((y * self.w + x0) * 3) as usize..((y * self.w + x1) * 3) as usize]);
        }
        hex16(hash.finalize().as_slice())
    }

    /// The pixels outside the covered part.
    pub fn uncovered(&self) -> u32 {
        let (x0, y0, x1, y1) = self.covered();
        self.w * self.h - (x1 - x0) * (y1 - y0)
    }
}

fn hex16(bytes: &[u8]) -> String {
    bytes.iter().take(8).map(|b| format!("{b:02x}")).collect()
}

/// What a run of the port left: the same things the original's trace holds.
#[derive(Default)]
pub struct Run {
    /// the fingerprint of the state before the first step and after every step
    pub states: Vec<String>,
    /// with `full`: every number of the state, a line a step
    pub full: Vec<String>,
    /// the pictures of the sampled steps
    pub frames: Vec<(u32, Picture)>,
    /// the cues by the step they were played in
    pub sounds: Vec<(u32, Vec<Heard>)>,
    /// what the game printed itself
    pub log: Vec<String>,
    /// what the game kept in its save at the end
    pub save: Option<String>,
}

/// How a run is made.
#[derive(Clone, Debug, Default)]
pub struct How {
    /// keep every number of every state (to find where two runs part)
    pub full: bool,
    /// draw a picture after every step, and keep them all (a speed test, a film)
    pub every_picture: bool,
    /// draw the pictures as a player of the port sees them: with what the original leaves to its page and the port
    /// draws itself (the card of controls). Without it the pictures are the game's own, as the original's are.
    pub as_seen: bool,
}

/// The game's files with the probe in front of its entry script.
fn probed(script: &Script, how: &How) -> Result<MemSource, String> {
    let mut files = game_files(&game_dir(&script.game))?;
    let mut def = serde_json::from_slice::<Value>(files.get("game.json").ok_or("no game.json")?).map_err(|e| format!("game.json: {e}"))?;
    let entry = def["entry"].as_str().unwrap_or("main.lua").trim_end_matches(".lua").replace('/', ".");
    def["entry"] = "_probe.lua".into();
    files.insert("game.json".into(), serde_json::to_vec(&def).unwrap());
    files.insert("scripts/_probe.lua".into(), include_bytes!("probe.lua").to_vec());
    let own = tool().join("games").join(format!("{}.lua", script.game));
    files.insert("scripts/_game.lua".into(), std::fs::read(&own).map_err(|e| format!("{}: {e}", own.display()))?);
    let shots: Vec<String> = script.shots.iter().map(|s| format!("[{s}] = true")).collect();
    let start = match &script.start {
        Some(Value::Object(o)) => format!("{{ {} }}", o.iter().map(|(k, v)| format!("{k} = {v}")).collect::<Vec<_>>().join(", ")),
        _ => "nil".into(),
    };
    let mut sounds: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for (step, name, pitch) in &script.sounds {
        sounds.entry(*step).or_default().push(format!("{{ \"{name}\", {} }}", pitch.map(|p| format!("{p:?}")).unwrap_or("nil".into())));
    }
    let sounds: Vec<String> = sounds.iter().map(|(step, list)| format!("[{step}] = {{ {} }}", list.join(", "))).collect();
    let cfg = format!(
        "return {{ entry = \"{entry}\", every = {}, shots = {{ {} }}, start = {start}, full = {}, draw_all = {}, as_seen = {}, sounds = {{ {} }} }}\n",
        script.every,
        shots.join(", "),
        how.full,
        how.every_picture,
        how.as_seen,
        sounds.join(", ")
    );
    files.insert("scripts/_probe_cfg.lua".into(), cfg.into_bytes());
    Ok(MemSource(files))
}

/// Hands the events of one step to the Engine's input, as its players do: a key by the Engine's name of it, the
/// pointer's place in the game's pixels, the buttons of the mouse, and the lost focus that lets every key go.
pub fn feed(input: &mut Input, events: &[Event]) {
    for e in events {
        match e {
            Event::Key { code, down, key } => match key_name(code, key) {
                Some(name) if *down => input.key_down(&name),
                Some(name) => input.key_up(&name),
                None => {}
            },
            Event::Pointer { what, x, y, button } => {
                input.mouse = (*x, *y);
                let name = if *button == 2 { "mouse:right" } else { "mouse:left" };
                match what.as_str() {
                    "down" => input.button(name, true),
                    "up" => input.button(name, false),
                    _ => {}
                }
            }
            Event::Blur => input.release_all(),
        }
    }
}

/// The game as its players load it, without the probe: for a speed test, a cover, a save file.
pub fn plain(game: &str) -> Result<Runtime, String> {
    Runtime::load(Rc::new(MemSource(game_files(&game_dir(game))?)))
}

/// Runs the port under a script, step by step as the original was run: the events of a step, the step, then what
/// the game says of itself.
pub fn run(script: &Script, how: &How) -> Result<Run, String> {
    let mut rt = Runtime::load(Rc::new(probed(script, how)?))?;
    if let Some(best) = script.best {
        rt.load_save(&serde_json::json!({ "best": best }).to_string());
    }
    let (w, h, _) = rt.size();
    let mut frame = Frame { w, h, px: vec![0; (w * h) as usize] };
    let mut input = Input::default();
    let mut run = Run::default();
    for step in 0..=script.steps {
        if step > 0 {
            feed(&mut input, script.events.get(&step).map(Vec::as_slice).unwrap_or(&[]));
        }
        // (the original's first picture is that of the game set up; every later one follows exactly one step)
        if step == 0 {
            rt.set_up(&input);
        } else {
            rt.frame(STEP, &mut input);
        }
        if let Some(e) = &rt.error {
            return Err(format!("{} at step {step}: {e}", script.name));
        }
        let (mut shake, mut asked) = ((0, 0), vec![]);
        for line in rt.take_log() {
            if let Some(print) = line.strip_prefix("~s ") {
                run.states.push(print.to_string());
            } else if let Some(numbers) = line.strip_prefix("~f ") {
                run.full.push(format!("{step}|{numbers}"));
            } else if let Some(k) = line.strip_prefix("~k ") {
                let mut it = k.split(' ').filter_map(|n| n.parse().ok());
                shake = (it.next().unwrap_or(0), it.next().unwrap_or(0));
            } else if let Some(name) = line.strip_prefix("~sfx ") {
                let (name, voices) = name.rsplit_once(' ').unwrap_or((name, "0"));
                asked.push((name.to_string(), voices.parse().unwrap_or(0)));
            } else if let Some(n) = line.strip_prefix("~synth ") {
                asked.push(("cue".to_string(), n.parse().unwrap_or(0)));
            } else {
                run.log.push(line);
            }
        }
        if run.states.len() != step as usize + 1 {
            return Err(format!("{} at step {step}: the probe printed {} states", script.name, run.states.len()));
        }
        let cues: Vec<(String, Vec<f32>, f32)> = rt
            .take_sounds()
            .into_iter()
            .filter_map(|s| match s {
                SoundEvent::Cue { name, pcm, volume, .. } => Some((name, pcm.samples.clone(), volume)),
                _ => None,
            })
            .collect();
        if cues.len() != asked.len() || cues.iter().zip(&asked).any(|(c, a)| c.0 != a.0) {
            return Err(format!("{} at step {step}: the game asked for {:?} and the runtime played {:?}", script.name, asked, cues.iter().map(|c| &c.0).collect::<Vec<_>>()));
        }
        if !cues.is_empty() {
            run.sounds.push((step, cues.into_iter().zip(asked).map(|((name, samples, volume), (_, voices))| Heard { name, voices, samples, volume }).collect()));
        }
        if how.every_picture || step % script.every == 0 || script.shots.contains(&step) {
            rt.render(&mut frame);
            run.frames.push((step, Picture::of(&frame, shake)));
        }
    }
    run.save = rt.take_save();
    Ok(run)
}

/// A voice of the original's trace as the Engine's synthesizer takes it (`RetroAudio.tone` and `.noise`).
pub fn voice(v: &Value) -> Option<Voice> {
    let n = |k: &str| v[k].as_f64().unwrap_or(0.0);
    match v["wave"].as_str()? {
        "noise" => Voice::noise(n("dur"), n("vol"), n("filter"), n("delay")),
        wave => Voice::tone(n("freq"), n("dur"), Wave::named(wave)?, n("vol"), v["to"].as_f64(), n("delay")),
    }
}

/// The samples of a cue made of these voices of the original, as the Engine renders them.
pub fn rendered(voices: &[Value]) -> Option<Vec<f32>> {
    Some(Cue { voices: voices.iter().map(voice).collect::<Option<Vec<_>>>()? }.render(1.0))
}

/// Whether the cues the port played in a step are the voices the original asked its synthesizer for in that step:
/// cue by cue, the port's samples against the same voices of the original rendered by the same synthesizer, sample
/// for sample, at full volume.
pub fn same_sound(theirs: &[Value], mine: &[Heard]) -> Result<(), String> {
    let names = || mine.iter().map(|h| h.name.as_str()).collect::<Vec<_>>().join(", ");
    if mine.iter().map(|h| h.voices).sum::<usize>() != theirs.len() {
        return Err(format!("the original plays {} voices, the port {} ({})", theirs.len(), mine.iter().map(|h| h.voices).sum::<usize>(), names()));
    }
    let mut at = 0;
    for heard in mine {
        let part = &theirs[at..at + heard.voices];
        at += heard.voices;
        match rendered(part) {
            Some(samples) if samples == heard.samples && heard.volume == 1.0 => {}
            Some(samples) => {
                let far = samples.iter().zip(&heard.samples).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
                return Err(format!("{} sounds different ({} against {} samples, furthest apart {far}, volume {})", heard.name, heard.samples.len(), samples.len(), heard.volume));
            }
            None => return Err(format!("a voice of the original the synthesizer does not take: {part:?}")),
        }
    }
    Ok(())
}

/// What a comparison of a run with its trace found.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Verdict {
    pub steps: u32,
    /// steps (the start included) whose state has the original's fingerprint
    pub states_equal: u32,
    /// the first step whose state differs
    pub first_other: Option<u32>,
    pub frames: u32,
    /// pictures equal in every pixel
    pub frames_equal: u32,
    /// pictures drawn under a shake that are equal wherever the shaken world covers the screen, and differ only in
    /// the strips it moved out of
    pub frames_equal_inside: u32,
    /// the most pixels such a picture has outside the covered part
    pub most_uncovered: u32,
    /// of all the pictures: those taken while the card of controls was open (the page's card in the original, the
    /// port's own in the port; they are compared without it)
    pub frames_under_card: u32,
    /// the steps of the pictures that differ where they must not
    pub frames_other: Vec<u32>,
    /// steps in which either side made a sound
    pub sound_steps: u32,
    pub voices: u32,
    /// voices whose samples are the same, sample for sample
    pub voices_equal: u32,
    /// what differs in sound, in words
    pub sound_other: Vec<String>,
}

impl Verdict {
    /// The numbers of a verdict as a game's differences file states them (`tools/port/games/<game>.differences.json`).
    pub fn numbers(&self) -> Value {
        serde_json::json!({
            "steps": self.steps,
            "states_equal": self.states_equal,
            "frames": self.frames,
            "frames_equal": self.frames_equal,
            "frames_equal_inside": self.frames_equal_inside,
            "most_uncovered": self.most_uncovered,
            "frames_under_card": self.frames_under_card,
            "sound_steps": self.sound_steps,
            "voices": self.voices,
            "voices_equal": self.voices_equal,
        })
    }

    /// What must hold of every script, whatever a differences file says: the same state after every step, the same
    /// samples of every voice, and no picture that differs where the game drew it.
    pub fn faults(&self) -> Vec<String> {
        let mut out = vec![];
        if self.states_equal != self.steps + 1 {
            out.push(format!("the state differs from step {} on ({} of {} are the same)", self.first_other.unwrap_or(0), self.states_equal, self.steps + 1));
        }
        if !self.frames_other.is_empty() {
            out.push(format!("the pictures of the steps {:?} differ", self.frames_other));
        }
        if self.frames_equal + self.frames_equal_inside != self.frames {
            out.push(format!("{} of {} pictures are the same", self.frames_equal + self.frames_equal_inside, self.frames));
        }
        out.extend(self.sound_other.iter().cloned());
        if self.voices_equal != self.voices {
            out.push(format!("{} of {} voices are the same", self.voices_equal, self.voices));
        }
        out
    }
}

/// What a game's port is known to differ in, and the numbers its scripts are held to.
pub fn differences(game: &str) -> Result<Value, String> {
    read_json(&tool().join("games").join(format!("{game}.differences.json")))
}

/// The names of a game's scripts.
pub fn scripts(game: &str) -> Result<Vec<String>, String> {
    let dir = tool().join("scripts").join(game);
    let mut names: Vec<String> = std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten().filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".json").map(str::to_string)).collect();
    names.sort();
    Ok(names)
}

/// Compares a run of the port with the original's trace.
pub fn compare(run: &Run, trace: &Value) -> Result<Verdict, String> {
    let mut v = Verdict { steps: trace["steps"].as_u64().unwrap_or(0) as u32, ..Default::default() };
    let states = trace["states"].as_str().ok_or("the trace has no states")?;
    if states.len() != run.states.len() * 8 {
        return Err(format!("the trace has {} states and the run {}", states.len() / 8, run.states.len()));
    }
    for (i, s) in run.states.iter().enumerate() {
        if &states[i * 8..i * 8 + 8] == s {
            v.states_equal += 1;
        } else if v.first_other.is_none() {
            v.first_other = Some(i as u32);
        }
    }
    let frames = trace["frames"].as_array().ok_or("the trace has no frames")?;
    if frames.len() != run.frames.len() {
        return Err(format!("the trace has {} pictures and the run {}", frames.len(), run.frames.len()));
    }
    for (theirs, (step, mine)) in frames.iter().zip(&run.frames) {
        if theirs[0].as_u64() != Some(*step as u64) {
            return Err(format!("the trace's picture of step {} stands where the run has step {step}", theirs[0]));
        }
        v.frames += 1;
        v.frames_under_card += theirs[3].as_u64().unwrap_or(0) as u32;
        if theirs[1].as_str() == Some(&mine.whole()) {
            v.frames_equal += 1;
        } else if mine.shake != (0, 0) && theirs[2].as_str() == Some(&mine.inner()) {
            v.frames_equal_inside += 1;
            v.most_uncovered = v.most_uncovered.max(mine.uncovered());
        } else {
            v.frames_other.push(*step);
        }
    }
    let theirs: BTreeMap<u32, &Vec<Value>> = trace["sounds"].as_array().into_iter().flatten().filter_map(|s| Some((s[0].as_u64()? as u32, s[1].as_array()?))).collect();
    let mine: BTreeMap<u32, &Vec<Heard>> = run.sounds.iter().map(|(s, h)| (*s, h)).collect();
    let steps: BTreeSet<u32> = theirs.keys().chain(mine.keys()).copied().collect();
    for step in steps {
        v.sound_steps += 1;
        let empty_theirs = vec![];
        let empty_mine = vec![];
        let (theirs, mine) = (theirs.get(&step).copied().unwrap_or(&empty_theirs), mine.get(&step).copied().unwrap_or(&empty_mine));
        v.voices += theirs.len() as u32;
        match same_sound(theirs, mine) {
            Ok(()) => v.voices_equal += theirs.len() as u32,
            Err(what) => v.sound_other.push(format!("step {step}: {what}")),
        }
    }
    Ok(v)
}

/// The script and the trace of one run of a game.
pub fn script_and_trace(game: &str, name: &str) -> Result<(Script, Value), String> {
    let script = Script::read(&tool().join("scripts").join(game).join(format!("{name}.json")))?;
    let trace = read_json(&tool().join("traces").join(game).join(format!("{name}.json")))?;
    Ok((script, trace))
}
