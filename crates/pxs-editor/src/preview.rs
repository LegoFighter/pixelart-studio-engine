//! Where the open game's clip comes from: whoever picks a game sees some seconds of it, moving. The player that shows it
//! is clip.rs. Best first:
//!
//! 1. the run the game's card describes (`card.preview`, docs/lua.md): whoever writes the game writes it;
//! 2. the maker's own last play of the game as it is now. While they play, only the inputs of each step are noted and
//!    how lively its picture was (`Take`); the liveliest seconds are played again afterwards, without a window;
//! 3. the way to the game's cover (`card.shot`) and the seconds around it;
//! 4. some seconds of the game left to itself.
//!
//! It is made on a thread, once per state of the game (`state`: a hash of what a run depends on), and lies in the
//! encrypted cache under its project, so it stands there at once the next time. A clip is a film and no longer the game:
//! when somebody changes the files, here or from elsewhere, the old one plays on until the new one is made.
//!
//! A game from a file nobody pressed Play for runs none of its Lua here: its file brings its clip along.

use crate::app::{Editor, Msg};
use crate::clip::Still;
use crate::scene::{Paint, Scene};
use pxs_api::cache::Cache;
use pxs_api::store::sha256_hex;
use pxs_pxge::clip::{film, Clip};
use pxs_runtime::preview::{self, Start};
use pxs_runtime::{Frame, GameDef, Input, MemSource};
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;

/// What the app keeps about the open game's clip.
#[derive(Default)]
pub struct Making {
    project: String,
    /// the files as they were when a clip was last looked for (`glance`)
    seen: u64,
    /// files that changed since, and when that was noticed: they may be changing still
    changed: Option<(u64, f64)>,
    /// a thread is at it: set, it stops
    stop: Option<Arc<AtomicBool>>,
    /// the state of the game the clip that plays was made of
    pub state: String,
    /// the state whose picture the account was given
    shared: String,
    /// it was looked for, and there is nothing of this game to show
    pub nothing: bool,
    /// the maker's last play with something to show, and the one that runs, until it has
    take: Option<Take>,
    next: Option<Take>,
    /// `take` is the play that runs
    running: bool,
    /// the file's own clip is up (a game that waits for Play)
    filed: bool,
}

/// What a thread found.
pub struct Made {
    project: String,
    /// of the files it was given (none: the last clip of this game, before its files were here)
    seen: Option<u64>,
    state: String,
    clip: Option<Clip>,
    /// the clip that plays is of this very state
    same: bool,
    stopped: bool,
}

/// Steps between a change of the files and a new clip: an agent writes file after file.
const QUIET: f64 = 1.5;

impl Editor {
    /// Sees to it that the player has what there is of the open game. Called wherever the player is drawn, in every
    /// frame: it looks at what changed and leaves the work to a thread.
    pub fn preview_now(&mut self, ctx: &egui::Context) {
        if !self.game_open() {
            return;
        }
        if self.preview.project != self.work.project {
            self.preview.leave();
            self.preview = Making { project: self.work.project.clone(), ..Default::default() };
            self.show.clear();
            if let (Some(cache), false) = (self.cache.clone(), self.file.is_some()) {
                // (the clip as it was when the game was last looked at, while its files are still on their way)
                let project = self.work.project.clone();
                self.jobs.spawn(move || Msg::Preview(Box::new(Made { clip: kept(&cache, &project).map(|k| k.1), project, seen: None, state: String::new(), same: false, stopped: false })));
            }
        }
        if self.waits_for_play() {
            return self.preview_of_file();
        }
        if !self.work.loaded || self.missing_sheets() > 0 {
            return;
        }
        if self.empty_game() {
            self.preview.nothing = true;
        } else {
            let seen = self.glance();
            let own = self.preview.take.as_ref().is_some_and(|t| t.seen == seen && t.lively());
            if self.preview.seen == 0 || own && self.preview.stop.is_none() {
                self.make_preview(seen, own);
            } else if seen != self.preview.seen {
                let now = ctx.input(|i| i.time);
                let since = match self.preview.changed {
                    Some((s, at)) if s == seen => at,
                    _ => self.preview.changed.insert((seen, now)).1,
                };
                if now - since >= QUIET {
                    self.make_preview(seen, false);
                } else {
                    ctx.request_repaint_after(std::time::Duration::from_secs_f64(QUIET - (now - since)));
                }
            }
        }
        self.preview_until_then();
    }

    /// What stands while there is no clip: the game's cover, or a scene of our own when the game has nothing to show.
    fn preview_until_then(&mut self) {
        if self.show.clip().is_some() {
            return;
        }
        // (while a clip is being made, the cover too runs the game for a moment: a chosen one is there at once)
        if !self.empty_game() {
            self.need_cover();
            let project = &self.work.project;
            if let Some(png) = self.cover.as_ref().filter(|c| &c.project == project && !c.busy && !c.blank).and_then(|c| c.png.as_ref()) {
                if self.show.empty() || self.preview.nothing {
                    if let Some(still) = Still::of(png) {
                        self.show.stand(still);
                    }
                }
            }
        }
        if self.show.empty() && (self.preview.nothing || self.cover.as_ref().is_some_and(|c| c.blank)) {
            self.show.dream(self.own_scene());
        }
    }

    /// A game that waits for Play: what its file brings, and nothing of it runs.
    fn preview_of_file(&mut self) {
        if std::mem::replace(&mut self.preview.filed, true) {
            return;
        }
        let Some(f) = &self.file else { return };
        if let Some(clip) = Clip::read(f.clip.as_slice()).ok().filter(|_| !f.clip.is_empty()) {
            self.show.play(clip);
        } else if let Some(still) = Still::of(&f.picture).filter(|_| !crate::exporting::blank(&f.picture)) {
            self.show.stand(still);
        } else {
            self.preview.nothing = true;
            self.show.dream(self.own_scene());
        }
    }

    /// The scene in the game's size, its palette and its light.
    fn own_scene(&self) -> Scene {
        let def = pxs_deck::facts::def(&self.work.files);
        let (w, h, light) = def.as_ref().map_or((0, 0, ""), |d| (d.width, d.height, d.light.as_str()));
        let palette = def.as_ref().map(|d| pxs_runtime::gfx::Palette::new(&d.palette));
        // (the names the maker gave: the Engine's own colours are in every palette)
        let colours: Vec<u32> = def.iter().flat_map(|d| d.palette.keys()).filter_map(|n| palette.as_ref().and_then(|p| p.get(n))).filter(|c| c.a == 255).map(|c| c.rgb).collect();
        Scene::new(w, h, &Paint::of(&colours, light))
    }

    /// Looks for the clip of the game as it is now, on a thread: the one in the cache or in the game's file, or a new
    /// one. `own`: from the maker's last play.
    fn make_preview(&mut self, seen: u64, own: bool) {
        self.preview.leave();
        let stop = Arc::new(AtomicBool::new(false));
        self.preview.stop = Some(stop.clone());
        self.preview.seen = seen;
        self.preview.changed = None;
        let take = self.preview.take.as_mut().filter(|_| own).map(|t| {
            t.used = t.step;
            t.clone()
        });
        let (project, cache, state, files) = (self.work.project.clone(), self.cache.clone(), self.preview.state.clone(), self.game_source());
        let filed = self.file.as_ref().filter(|f| !f.clip.is_empty()).map(|f| (f.head.fingerprint, f.clip.clone()));
        self.jobs.spawn(move || {
            let (state, clip, same) = make(files, take, filed, cache.as_deref(), &project, &state, &stop);
            Msg::Preview(Box::new(Made { project, seen: Some(seen), state, clip, same, stopped: stop.load(Relaxed) }))
        });
    }

    /// A thread is back.
    pub fn preview_made(&mut self, m: Made) {
        if m.project != self.preview.project || m.stopped {
            return;
        }
        let Some(seen) = m.seen else {
            // (the clip of last time: only as long as there is nothing newer)
            if let Some(clip) = m.clip.filter(|_| self.show.clip().is_none() && self.preview.state.is_empty() && !self.waits_for_play()) {
                self.show.play(clip);
            }
            return;
        };
        if seen != self.preview.seen {
            return;
        }
        self.preview.stop = None;
        if m.same {
            return;
        }
        self.preview.state = m.state;
        match m.clip {
            Some(clip) => {
                self.preview.nothing = false;
                self.show.play(clip);
            }
            None => self.preview.nothing = true,
        }
        self.share_cover();
    }

    /// Gives the account the picture of the game as it is saved there, at the moment its card names: it stands for the
    /// game on the wall, here and in the browser, for everybody who works on it. Once for each state of the game.
    pub fn share_cover(&mut self) {
        let project = self.work.project.clone();
        let state = self.preview.state.clone();
        // (game.json the Engine completes by itself when a game is opened: that is no work of the maker's in between)
        let between = self.work.dirty.iter().any(|f| f != "game.json");
        if !self.signed_in() || self.file_only() || self.waits_for_play() || !self.work.loaded || self.missing_sheets() > 0 || between {
            return;
        }
        if state.is_empty() || self.preview.project != project || self.empty_game() || self.preview.seen != self.glance() || self.preview.shared == state {
            return;
        }
        let Some(row) = self.projects.iter().find(|p| p.id == project) else { return };
        let has = !row.cover.is_empty();
        self.preview.shared = state.clone();
        let (cache, client, src) = (self.cache.clone(), self.client.clone(), self.game_source());
        self.jobs.spawn(move || {
            let at = format!("{project}/shared");
            let known = has && cache.as_ref().and_then(|c| c.get(&at)).is_some_and(|s| s == state.as_bytes());
            let word = (!known).then(|| crate::exporting::cover(&src)).flatten().filter(|p| !crate::exporting::blank(p)).and_then(|p| client.set_cover(&project, false, &p).ok());
            if let (Some(c), Some(_)) = (&cache, &word) {
                let _ = c.put(&at, state.as_bytes());
            }
            Msg::Wall(crate::wall::Read::Shared(project, word))
        });
    }

    /// The clip a save file of the open game carries: the one that plays, or the one its file had.
    pub fn clip_for_file(&self) -> Vec<u8> {
        let own = self.show.clip().filter(|_| self.preview.project == self.work.project).map(|c| c.bytes().to_vec());
        own.or_else(|| self.file.as_ref().map(|f| f.clip.clone())).unwrap_or_default()
    }

    /// What `math.random` starts with in the play that begins now. From here on the play is noted, unless the game's
    /// card says itself what is to be seen of it.
    pub fn preview_play(&mut self, save: Option<String>) -> i64 {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as i64);
        let told = pxs_deck::facts::def(&self.work.files).and_then(|d| d.preview()).is_some_and(|p| p.is_ok());
        // (the last play stays what it was until this one has something to show)
        let seen = self.glance();
        self.preview.next = (!told).then(|| Take::new(seen, Start { seed, save }));
        self.preview.running = false;
        seed
    }

    /// A number for the files of the game as they lie in memory, for a look in every frame: it reads a few bytes of
    /// each. Another number says that something may have changed, `state` whether it did.
    pub fn glance(&self) -> u64 {
        let mut h = DefaultHasher::new();
        let mut one = |name: &str, data: &[u8]| {
            let n = data.len();
            (name, n, data.as_ptr() as usize).hash(&mut h);
            for at in [0, n / 2, n.saturating_sub(16)] {
                data[at..(at + 16).min(n)].hash(&mut h);
            }
        };
        for (k, v) in self.work.files.iter().filter(|(k, _)| runs(k)) {
            one(k, v);
        }
        if let Some(f) = self.file.as_ref().filter(|f| f.local) {
            f.assets.iter().for_each(|(k, v)| one(k, v));
        } else if let Some(p) = &self.project {
            for a in &p.assets {
                for anim in std::iter::once("default").chain(a.moves.iter().map(String::as_str)) {
                    if let Some((png, json)) = self.sheets.get(&(a.id.clone(), anim.to_string())) {
                        one(anim, png);
                        one(&a.name, json);
                    }
                }
                if let Some(Some(m)) = self.models.get(&a.id) {
                    one(&a.id, m);
                }
            }
        }
        h.finish().max(1)
    }
}

impl Making {
    /// The game is put down: whatever is opened next begins anew.
    /// The game got another number: what plays is still of it.
    pub fn moved(&mut self, from: &str, to: &str) {
        if self.project == from {
            self.project = to.to_string();
        }
    }

    pub fn forget(&mut self) {
        self.leave();
        self.project.clear();
    }

    /// Ends what a thread is still doing for it.
    fn leave(&mut self) {
        if let Some(stop) = self.stop.take() {
            stop.store(true, Relaxed);
        }
    }
}

// --- making it

/// Whether a run of the game depends on this file.
fn runs(name: &str) -> bool {
    !name.starts_with("design/")
}

/// The number of a state of the game: two states of one number have the same clip. Of game.json only what a run reads
/// counts, so a new sentence on the idea card makes no new clip.
pub fn state<D: AsRef<[u8]>>(files: &BTreeMap<String, D>) -> String {
    let mut all = String::from("clip 1\n");
    for (name, data) in files.iter().filter(|(k, _)| runs(k)).map(|(k, d)| (k, d.as_ref())) {
        let hash = match serde_json::from_slice::<serde_json::Value>(data) {
            Ok(serde_json::Value::Object(mut o)) if name == "game.json" => {
                let card = o.remove("card");
                for part in ["idea", "version"] {
                    o.remove(part);
                }
                for part in ["preview", "shot"] {
                    if let Some(v) = card.as_ref().and_then(|c| c.get(part)) {
                        o.insert(format!("card {part}"), v.clone());
                    }
                }
                // (sorted: the order the parts stand in says nothing)
                let sorted: BTreeMap<String, serde_json::Value> = o.into_iter().collect();
                sha256_hex(&serde_json::to_vec(&sorted).unwrap_or_default())
            }
            _ => sha256_hex(data),
        };
        all += &format!("{hash} {name}\n");
    }
    sha256_hex(all.as_bytes())
}

fn place(project: &str) -> String {
    format!("{project}/clip")
}

/// The clip in the cache, with the state it was made of.
pub fn kept(cache: &Cache, project: &str) -> Option<(String, Clip)> {
    let mut bytes = cache.get(&place(project)).filter(|b| b.len() > 64)?;
    let clip = bytes.split_off(64);
    Some((String::from_utf8(bytes).ok()?, Clip::read(clip).ok()?))
}

/// The clip of these files: its state, the clip, and whether that is the state of the one that plays (`now`). `take`:
/// the maker's last play of them, which goes before one that is kept.
fn make(files: MemSource, take: Option<Take>, filed: Option<([u8; 32], Vec<u8>)>, cache: Option<&Cache>, project: &str, now: &str, stop: &AtomicBool) -> (String, Option<Clip>, bool) {
    let state = state(&files.0);
    if take.is_none() {
        if state == now {
            return (state, None, true);
        }
        if let Some((_, clip)) = cache.and_then(|c| kept(c, project)).filter(|k| k.0 == state) {
            return (state, Some(clip), false);
        }
        if let Some(clip) = filed.filter(|f| f.0 == pxs_pxge::fingerprint(&files.0)).and_then(|f| Clip::read(f.1).ok()) {
            return (state, Some(clip), false);
        }
    }
    let Some(def) = files.0.get("game.json").and_then(|b| serde_json::from_slice::<GameDef>(b).ok()) else { return (state, None, false) };
    let src: Rc<dyn pxs_runtime::Source> = Rc::new(files);
    let had = take.is_some() && state == now;
    let clip = told(&src, &def, stop).or_else(|| take.and_then(|t| again(&src, &def, &t, stop)));
    if clip.is_none() && had {
        // (the play gave nothing: what is there stays)
        return (state, None, true);
    }
    let clip = clip.or_else(|| found(&src, &def, stop));
    if let (Some(cache), Some(clip), false) = (cache, &clip, stop.load(Relaxed)) {
        let _ = cache.put(&place(project), &[state.as_bytes(), clip.bytes()].concat());
    }
    (state, clip, false)
}

/// Runs the game and films the cuts. `feed` begins a run anew when it is asked for one. None: it did not get through,
/// or it was stopped.
fn filmed(src: &Rc<dyn pxs_runtime::Source>, def: &GameDef, start: &Start, cuts: &[(u32, u32)], mouse: bool, keys: bool, mut feed: impl FnMut(u32, &mut Input), stop: &AtomicBool) -> Option<Clip> {
    let mut whole = true;
    let clip = film(def.width as usize, def.height as usize, |w| {
        let mut cut = usize::MAX;
        let ran = preview::run(
            src.clone(),
            start,
            cuts,
            mouse,
            |step, input| {
                feed(step, input);
                !stop.load(Relaxed)
            },
            |m| {
                if m.cut != cut {
                    w.cut();
                    cut = m.cut;
                }
                let held = preview::held(m.input).filter(|_| keys);
                w.picture(&m.picture.px, held, m.mouse.then_some((m.input.mouse.0.max(0.0) as u16, m.input.mouse.1.max(0.0) as u16)));
                !w.full()
            },
        );
        whole = ran.is_ok();
    });
    clip.filter(|_| whole && !stop.load(Relaxed))
}

/// The clip the card of these files tells, for a test.
#[cfg(test)]
pub fn told_by(files: &BTreeMap<String, Vec<u8>>) -> Option<Clip> {
    let src: Rc<dyn pxs_runtime::Source> = Rc::new(pxs_runtime::MemSource(files.clone()));
    told(&src, &pxs_deck::facts::def(files)?, &AtomicBool::new(false))
}

/// 1. The run of the card.
fn told(src: &Rc<dyn pxs_runtime::Source>, def: &GameDef, stop: &AtomicBool) -> Option<Clip> {
    let p = def.preview()?.ok()?;
    filmed(src, def, &Start::default(), &p.cuts, !p.mouse.is_empty(), true, |step, input| p.feed(step, input), stop)
}

/// 2. The liveliest seconds of the maker's play, played again. A second run that does not show what the first one did
/// is not theirs, and is not taken.
fn again(src: &Rc<dyn pxs_runtime::Source>, def: &GameDef, take: &Take, stop: &AtomicBool) -> Option<Clip> {
    let cuts = pick(&take.beats, 4, CUT);
    let last = cuts.last()?.1;
    let (mut meter, mut wrong) = (Meter::default(), false);
    let clip = film(def.width as usize, def.height as usize, |w| {
        let (mut cut, mut next) = (usize::MAX, 0);
        let ran = preview::run(
            src.clone(),
            &take.start,
            &cuts,
            take.mouse,
            |step, input| {
                while let Some((_, i)) = take.inputs.get(next).filter(|i| i.0 <= step) {
                    *input = i.clone();
                    next += 1;
                }
                !stop.load(Relaxed) && step < last
            },
            |m| {
                if m.cut != cut {
                    w.cut();
                    cut = m.cut;
                }
                if let Ok(i) = take.beats.binary_search_by_key(&m.step, |b| b.step) {
                    wrong |= take.beats[i].picture != meter.look(m.picture).1;
                }
                w.picture(&m.picture.px, preview::held(m.input), m.mouse.then_some((m.input.mouse.0.max(0.0) as u16, m.input.mouse.1.max(0.0) as u16)));
                !wrong && !w.full()
            },
        );
        wrong |= ran.is_err();
    });
    clip.filter(|_| !wrong && !stop.load(Relaxed))
}

/// 3. and 4. The way to the cover and the seconds around it; else what the game does by itself.
fn found(src: &Rc<dyn pxs_runtime::Source>, def: &GameDef, stop: &AtomicBool) -> Option<Clip> {
    let shot = def.shot().map(|s| (s, true)).unwrap_or_else(|| (crate::exporting::any_shot(), false));
    for (keys, end, at, shown) in [(shot.0.keys, shot.0.at + 90, Some(shot.0.at).filter(|_| shot.1), shot.1), (vec![], 480, None, false)] {
        let run = preview::Preview { keys, ..Default::default() };
        let (mut meter, mut beats) = (Meter::default(), vec![]);
        // (as far as it gets: a game that stops with an error is filmed up to there)
        let _ = preview::run(
            src.clone(),
            &Start::default(),
            &[(0, end)],
            false,
            |step, input| {
                run.feed(step, input);
                !stop.load(Relaxed)
            },
            |m| {
                let (moved, picture) = meter.look(m.picture);
                beats.push(Beat { step: m.step, moved, picture, sounds: m.sounds.min(255) as u8, pressed: !m.input.pressed.is_empty(), held: !m.input.down.is_empty() });
                true
            },
        );
        let mut cuts = pick(&beats, 3, CUT);
        // (the moment of the cover itself is one of them, when the picture moves there)
        if let Some(at) = at {
            let from = at.saturating_sub(90);
            let around = (from, from + CUT);
            if beats.len() as u32 >= around.1 && worth(&beats, around).is_some() {
                cuts.retain(|c| c.1 <= around.0 || c.0 >= around.1);
                cuts.push(around);
                cuts.sort();
            }
        }
        if cuts.is_empty() || stop.load(Relaxed) {
            continue;
        }
        if let Some(clip) = filmed(src, def, &Start::default(), &cuts, false, shown, |step, input| run.feed(step, input), stop) {
            return Some(clip);
        }
    }
    None
}

// --- which seconds are lively

/// The length of a cut the Engine chooses: two and a half seconds.
const CUT: u32 = 150;

/// One picture of a run, as far as it says whether something happens in it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Beat {
    step: u32,
    /// how much of the picture is another than before, 0 to 1
    moved: f32,
    /// a number for the picture
    picture: u64,
    sounds: u8,
    pressed: bool,
    held: bool,
}

/// Looks at pictures, about five thousand pixels of each, spread over it.
#[derive(Clone, Default)]
struct Meter {
    last: Vec<u32>,
}

impl Meter {
    fn look(&mut self, f: &Frame) -> (f32, u64) {
        let (w, h) = (f.w as usize, f.h as usize);
        let by = (((w * h) as f32 / 5000.0).sqrt() as usize).max(1);
        let (mut at, mut other, mut sum) = (0, 0u32, 0xcbf2_9ce4_8422_2325u64);
        let first = self.last.is_empty();
        for (i, y) in (0..h).step_by(by).enumerate() {
            // (every other row begins further in: nothing thin stands between all of them)
            for x in (i % 2 * by / 2..w).step_by(by) {
                let p = f.px[y * w + x];
                sum = (sum ^ p as u64).wrapping_mul(0x100_0000_01b3);
                match self.last.get_mut(at) {
                    Some(l) => {
                        other += (*l != p) as u32;
                        *l = p;
                    }
                    None => self.last.push(p),
                }
                at += 1;
            }
        }
        (if first || at == 0 { 0.0 } else { other as f32 / at as f32 }, sum)
    }
}

/// How lively a part of a run is. None: it is not to be shown: it stands still for the most part, or the whole picture
/// jumps to another one (a menu that opens, a new level).
fn worth(beats: &[Beat], (from, to): (u32, u32)) -> Option<f32> {
    let i = beats.partition_point(|b| b.step < from);
    let part = &beats[i..beats.partition_point(|b| b.step < to)];
    let n = part.len() as f32;
    if part.len() < 30 {
        return None;
    }
    let still = part.iter().filter(|b| b.moved == 0.0).count() as f32 / n;
    if still > 0.6 || part[1..].iter().any(|b| b.moved > 0.75) {
        return None;
    }
    let moved = part.iter().map(|b| (b.moved * 4.0).min(1.0).sqrt()).sum::<f32>() / n;
    let count = |f: fn(&Beat) -> u32, most: f32| (part.iter().map(f).sum::<u32>() as f32 / most).min(1.0);
    Some(0.45 * moved + 0.25 * count(|b| b.sounds.min(1) as u32, 5.0) + 0.2 * count(|b| b.pressed as u32, 4.0) + 0.1 * part.iter().filter(|b| b.held).count() as f32 / n)
}

/// The liveliest parts of a run, at most `most` of `len` steps, in the order they were played in. They lie a second
/// apart at least, and one much duller than the best is left out.
fn pick(beats: &[Beat], most: usize, len: u32) -> Vec<(u32, u32)> {
    let (Some(first), Some(last)) = (beats.first(), beats.last()) else { return vec![] };
    let mut all: Vec<(f32, u32)> = (first.step.max(20)..(last.step + 2).saturating_sub(len)).step_by(10).filter_map(|s| Some((worth(beats, (s, s + len))?, s))).collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let best = all.first().map_or(0.0, |a| a.0);
    let mut out: Vec<(u32, u32)> = vec![];
    for (w, s) in all {
        if out.len() < most && w >= best * 0.55 && w > 0.05 && out.iter().all(|o| s >= o.1 + 60 || s + len + 60 <= o.0) {
            out.push((s, s + len));
        }
    }
    out.sort();
    out
}

// --- the maker's own play

/// A play as it is noted while it runs: how it began, its inputs, and how lively each picture was. No picture is kept.
#[derive(Clone)]
pub struct Take {
    seen: u64,
    start: Start,
    /// the inputs, from the step on in which they were others than what was held before
    inputs: Vec<(u32, Input)>,
    beats: Vec<Beat>,
    meter: Meter,
    step: u32,
    mouse: bool,
    presses: u32,
    /// how many of its steps were looked at when a clip was made of it last
    used: u32,
    /// what noting it took in all (measured)
    pub spent: std::time::Duration,
}

/// Three minutes: what comes later is not noted any more.
const NOTED: u32 = 3 * 60 * 60;

impl Take {
    fn new(seen: u64, start: Start) -> Take {
        Take { seen, start, inputs: vec![], beats: vec![], meter: Meter::default(), step: 0, mouse: false, presses: 0, used: 0, spent: Default::default() }
    }

    /// Whether there is enough of it, and more than at the last look.
    fn lively(&self) -> bool {
        self.presses >= 3 && self.step >= if self.used == 0 { CUT + 30 } else { self.used + 300 } && !pick(&self.beats, 1, CUT).is_empty()
    }

    /// The inputs as the next step gets them.
    fn before(&mut self, input: &Input) {
        if self.step >= NOTED {
            return;
        }
        let same = input.pressed.is_empty() && input.released.is_empty() && self.inputs.last().is_some_and(|(_, l)| l.pressed.is_empty() && l.released.is_empty() && l.mouse == input.mouse && l.mouse_down == input.mouse_down && l.down == input.down);
        if !same {
            self.presses += input.pressed.iter().filter(|p| p.contains(':')).count() as u32;
            self.mouse |= input.pressed.iter().any(|p| p.starts_with("mouse:"));
            // (what waits for its step is noted once, in the shape it has when the step comes)
            self.inputs.retain(|i| i.0 < self.step);
            self.inputs.push((self.step, input.clone()));
        }
    }

    /// The picture after `steps` steps, and the sounds they played.
    fn after(&mut self, steps: u32, input: &Input, picture: &Frame, sounds: usize) {
        if self.step >= NOTED || steps == 0 {
            return;
        }
        self.step += steps;
        let (moved, number) = self.meter.look(picture);
        let pressed = self.inputs.last().is_some_and(|(s, i)| *s + steps >= self.step && !i.pressed.is_empty());
        self.beats.push(Beat { step: self.step - 1, moved, picture: number, sounds: sounds.min(255) as u8, pressed, held: !input.down.is_empty() });
    }
}

impl Making {
    fn now(&mut self) -> Option<&mut Take> {
        self.next.as_mut().or(self.take.as_mut().filter(|_| self.running))
    }

    /// Before the running game's steps: what they are given.
    pub fn note_inputs(&mut self, input: &Input) {
        if let Some(t) = self.now() {
            let at = std::time::Instant::now();
            t.before(input);
            t.spent += at.elapsed();
        }
    }

    /// After them: what came of it.
    pub fn note_picture(&mut self, steps: u32, input: &Input, picture: &Frame, sounds: usize) {
        if let Some(t) = self.now() {
            let at = std::time::Instant::now();
            t.after(steps, input, picture, sounds);
            t.spent += at.elapsed();
            // (once a second: whether it has something to show by now)
            if self.next.as_ref().is_some_and(|t| t.step % 60 < steps && t.lively()) {
                self.take = self.next.take();
                self.running = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::View;
    use crate::builds::tests::{app, until, world};
    use serde_json::json;

    /// A dot that runs with the right key over a ground of many colours, and leaps to a place of chance with "x".
    const LUA: &str = "x = 0 r = 0\nfunction update() if input.down('right') then x = x + 1 end if input.pressed('key:x') then r = math.random(0, 40) sound.play('hop') end end\nfunction draw() for i = 0, 7 do gfx.rect((i * 9 - x) % 72 - 8, 0, 5, 40, i % 2 == 0 and '#336699' or '#993333') end gfx.rect(20, r, 6, 6, '#ffffff') end";

    fn game(card: serde_json::Value, lua: &str) -> MemSource {
        let def = json!({ "name": "T", "width": 64, "height": 40, "background": "#101020", "card": card });
        MemSource([("game.json".to_string(), serde_json::to_vec(&def).unwrap()), ("scripts/main.lua".to_string(), lua.as_bytes().to_vec())].into())
    }

    fn card() -> serde_json::Value {
        json!({ "preview": { "keys": [{ "key": "right", "from": 0, "to": 300 }, { "key": "x", "from": 90, "to": 95 }], "cuts": [{ "from": 60, "to": 160 }, { "from": 200, "to": 290 }] } })
    }

    fn made(files: MemSource, take: Option<Take>, now: &str) -> (String, Option<Clip>, bool) {
        make(files, take, None, None, "p", now, &AtomicBool::new(false))
    }

    #[test]
    fn the_cards_run_is_filmed_and_only_again_when_the_run_changes() {
        let (state, clip, same) = made(game(card(), LUA), None, "");
        let clip = clip.unwrap();
        assert!(!same && clip.lengths() == [100, 90] && clip.every() == 1 && clip.keys() == ["right", "x"] && clip.size() == (64, 40), "{clip:?}");
        // (what the card says about the game is no part of its run, and neither are the pages)
        let mut other = card();
        other["about"] = json!("Another sentence.");
        let mut files = game(other, LUA);
        files.0.insert("design/story.json".into(), b"{}".to_vec());
        assert!(made(files, None, &state).2);
        // a changed script is another state; one that does not run any more has no clip and does no harm
        let (next, clip, same) = made(game(card(), &LUA.replace("#ffffff", "#ffff00")), None, &state);
        assert!(next != state && clip.is_some() && !same);
        assert!(made(game(card(), "function update() error('half written') end"), None, &state).1.is_none());
        assert!(made(game(card(), "func"), None, &state).1.is_none());
        assert!(made(MemSource::default(), None, &state).1.is_none());
    }

    // Without a word on the card: the way to the cover with the seconds round it, else what moves by itself, and
    // nothing of a game that stands still.
    #[test]
    fn a_game_without_a_preview_is_looked_through() {
        let shot = json!({ "shot": { "at": 300, "keys": [{ "key": "right", "from": 60, "to": 390 }] } });
        let clip = made(game(shot, LUA), None, "").1.unwrap();
        assert_eq!(clip.keys(), ["right"]);
        let alone = "t = 0\nfunction update() t = t + 1 end\nfunction draw() gfx.rect(t % 64, 0, 9, 40, '#ff0000') end";
        let clip = made(game(json!({}), alone), None, "").1.unwrap();
        assert!(clip.keys().is_empty(), "a key nobody told it to press is not shown");
        assert!(made(game(json!({}), "function draw() gfx.rect(3, 3, 9, 9, '#ff0000') end"), None, "").1.is_none());
    }

    /// Two seconds and a half of nothing, then six of play, noted as the Play page does it.
    fn played(files: &MemSource) -> Take {
        let mut m = Making { next: Some(Take::new(1, Start { seed: 77, save: None })), ..Default::default() };
        let mut rt = pxs_runtime::Runtime::load_seeded(Rc::new(MemSource(files.0.clone())), Some(77)).unwrap();
        let (mut input, mut f) = (Input::default(), Frame::new(64, 40));
        for i in 0..260 {
            match i {
                75 => input.key_down("right"),
                i if i > 80 && i % 20 == 0 && i < 240 => input.key_down("x"),
                i if i > 80 && i % 20 == 3 => input.key_up("x"),
                _ => {}
            }
            m.note_inputs(&input);
            // (every frame two steps: a screen of 30 pictures a second)
            let steps = rt.frame(1.0 / 30.0, &mut input);
            let sounds = rt.take_sounds().len();
            rt.render(&mut f);
            m.note_picture(steps, &input, &f, sounds);
        }
        assert!(m.running && m.next.is_none(), "it has something to show");
        m.take.unwrap()
    }

    #[test]
    fn the_makers_play_is_played_again() {
        let files = game(json!({}), LUA);
        let take = played(&files);
        let cuts = pick(&take.beats, 4, CUT);
        assert!(!cuts.is_empty() && cuts.iter().all(|c| c.0 >= 120), "a cut of the standstill: {cuts:?}");
        let (state, clip, _) = made(MemSource(files.0.clone()), Some(take.clone()), "");
        let clip = clip.unwrap();
        assert!(clip.keys().contains(&"right".to_string()) && clip.keys().contains(&"x".to_string()), "{clip:?}");
        // (another game than the one that was played: its run shows something else, and is not taken for the play)
        let stop = AtomicBool::new(false);
        let other = game(json!({}), &LUA.replace("x + 1", "x + 2"));
        let def: GameDef = serde_json::from_slice(&other.0["game.json"]).unwrap();
        assert!(again(&(Rc::new(other) as Rc<dyn pxs_runtime::Source>), &def, &take, &stop).is_none());
        // (a play that gives nothing leaves what is there)
        let mut dull = take;
        dull.beats.iter_mut().for_each(|b| b.moved = 0.0);
        assert!(made(files, Some(dull), &state).2);
    }

    // The clip of a game is there after it was opened, stays while its files change under it, and gives way to one of
    // the files as they are now; a game that is broken for a while keeps what it had.
    #[test]
    fn a_clip_stays_while_the_files_change() {
        let f = world();
        let mut h = app(&f);
        let put = |h: &mut egui_kittest::Harness<'_, Editor>, g: MemSource| {
            for (k, v) in g.0 {
                h.state_mut().set_file(&k, v);
            }
        };
        put(&mut h, game(card(), LUA));
        h.state_mut().view = View::Play;
        until(&mut h, "a clip", |e| e.show.clip().is_some_and(|c| c.lengths() == [100, 90]));
        let first = h.state().show.clip().unwrap().clone();
        assert_eq!(h.state().clip_for_file(), first.bytes());
        h.state_mut().set_file("scripts/main.lua", b"func".to_vec());
        h.run_steps(3);
        assert!(h.state().show.clip() == Some(&first), "it plays on");
        let seen = h.state().preview.seen;
        until(&mut h, "it was looked for", |e| e.preview.seen != seen && e.preview.stop.is_none());
        assert!(h.state().show.clip() == Some(&first), "nothing took its place");
        put(&mut h, game(card(), &LUA.replace("#ffffff", "#ffff00")));
        until(&mut h, "the new clip", |e| e.show.clip().is_some_and(|c| *c != first));
        // paused is paused, for the next game too
        h.state_mut().show.paused = true;
        h.run_steps(2);
        let at = h.state().show.pictures;
        h.run_steps(20);
        assert_eq!(h.state().show.pictures, at);
        h.state_mut().open_project("sun".into());
        h.run_steps(3);
        assert!(h.state().show.paused);
    }

    // What noting a play costs, and what the Engine finds in it, for one of the games in examples/ (its script of inputs
    // as card.preview has it): `PXS_MEASURE=matchbox-rally cargo test --release -p pxs-editor what_noting_costs -- --nocapture`.
    #[test]
    fn what_noting_costs() {
        let Ok(name) = std::env::var("PXS_MEASURE") else { return };
        let mut files = MemSource::default();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(name);
        let mut todo = vec![root.clone()];
        while let Some(d) = todo.pop() {
            for e in std::fs::read_dir(d).unwrap().map(|e| e.unwrap().path()) {
                if e.is_dir() {
                    todo.push(e);
                } else {
                    files.0.insert(e.strip_prefix(&root).unwrap().to_str().unwrap().into(), std::fs::read(&e).unwrap());
                }
            }
        }
        let mut def: GameDef = serde_json::from_slice(&files.0["game.json"]).unwrap();
        let p = def.preview().unwrap().unwrap();
        let mut m = Making { next: Some(Take::new(1, Start { seed: 5, save: None })), ..Default::default() };
        let mut rt = pxs_runtime::Runtime::load_seeded(Rc::new(MemSource(files.0.clone())), Some(5)).unwrap();
        let (mut input, mut f, all) = (Input::default(), Frame::new(def.width, def.height), std::time::Instant::now());
        for step in 0..p.end() + 600 {
            p.feed(step, &mut input);
            m.note_inputs(&input);
            let steps = rt.frame(1.0 / 60.0, &mut input);
            let sounds = rt.take_sounds().len();
            rt.render(&mut f);
            m.note_picture(steps, &input, &f, sounds);
        }
        let (all, take) = (all.elapsed(), m.take.or(m.next).unwrap());
        println!("{} steps in {all:?}, noting them {:?}: {:?} a step", take.step, take.spent, take.spent / take.step);
        println!("its cuts: {:?}", pick(&take.beats, 4, CUT));
        def.card = None;
        files.0.insert("game.json".into(), serde_json::to_vec(&def).unwrap());
        let at = std::time::Instant::now();
        println!("played again: {:?} in {:?}", again(&(Rc::new(MemSource(files.0.clone())) as Rc<dyn pxs_runtime::Source>), &def, &take, &AtomicBool::new(false)), at.elapsed());
        let at = std::time::Instant::now();
        println!("without a play: {:?} in {:?}", made(files, None, "").1, at.elapsed());
    }
}
