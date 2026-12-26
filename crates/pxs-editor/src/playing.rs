//! `play` of the local MCP: the maker's AI plays the open game itself, live, move by move (docs/lua.md, "An AI plays the
//! game"), and the maker watches (play.rs, `beside`).
//!
//! - The run is a `Runtime` of its own that stays between the calls and stands still meanwhile. A runtime cannot go from one
//!   thread to another, so it lives on a thread that begins with the first call and ends with the server. One call is played
//!   after the other.
//! - It begins from the game's files as they are then, with the same chances every time, as `shot` does. It asks for no
//!   sound, and what it saves goes with it: nothing of the maker's own game is touched. With another game open it is gone.
//! - It plays as fast as this computer can, so the AI waits for no show. What it did goes into a film (`Film`), which the
//!   window shows at a natural pace while the AI thinks about its next move.

use crate::mcp::{Begins, Day, Out, Wake, fit, goes, int, key_of, larger, only, said_back};
use crate::play::{error_said, state_of};
use pxs_runtime::agent::Hands;
use pxs_runtime::runtime::STEP;
use pxs_runtime::{Frame, Input, MemSource, Runtime};
use serde_json::{Map, Value, json};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::time::{Duration, Instant};

/// The most a call takes: steps, keys held in one of them, pictures beside the last.
const STEPS_MOST: usize = 200;
const KEYS_MOST: usize = 8;
const PICTURES_MOST: usize = 3;
/// The most of the game in one call, and how long a move goes on where nothing else is said, in steps of 1/60 s.
const LONGEST: u32 = 60 * 60;
const MOVE: u32 = 10 * 60;
/// How long one call may work on this machine, and how long its answer is waited for.
const WORK: Duration = Duration::from_secs(8);
const WAIT: Duration = Duration::from_secs(45);
/// The newest lines of the log an answer has.
const LINES: usize = 60;

/// After how long the maker has seen all of a call, and how long its last picture stays.
const SHOWN: Duration = Duration::from_secs(3);
const STAYS: Duration = Duration::from_secs(60);
/// The most a film holds: pictures (at their own pace those of three seconds), and bytes of them.
const PICTURES: usize = 180;
const BYTES: usize = 64 << 20;

const NO_EYES: &str = "It has no eyes and hands for you yet. If pictures come too late for this game, give yourself some: game.agent (guide, topic agent).";
const WATCHED: &str = "Your person sees this run small beside their own game: tell them that they can watch, if you have not.";
const BROKE: &str = "It stopped with an error. Mend it, then begin again.";
const QUIT: &str = "The game ended itself (game.quit()), and this run with it: the next call begins anew.";
const GO_ON: &str = "The game waits for you. Go on, or when you are through, tell your person what a player would say.";

// --- what a call asks for

/// A call of `play`, read.
pub struct Play {
    steps: Vec<Step>,
    begin: bool,
    seed: i64,
    pub save: Begins,
    date: String,
    picture: bool,
    /// what it says of the beginning of a run
    of_the_begin: Vec<&'static str>,
}

struct Step {
    does: Does,
    /// so long, in steps of 1/60 s; a move at most
    long: u32,
    picture: bool,
}

enum Does {
    Keys(Held),
    Move { name: String, with: Value },
}

/// What is held in a step.
#[derive(Default)]
struct Held {
    keys: Vec<String>,
    mouse: Option<(f32, f32)>,
    /// how a gamepad's stick leans, the gamepad's number first
    stick: Option<(usize, f32, f32)>,
}

/// A number from JSON, also when it came as its text.
fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.trim().parse().ok()).filter(|n| n.is_finite())
}

/// What some clients send as its text, read.
fn read(v: &Value) -> Value {
    v.as_str().and_then(|t| serde_json::from_str(t).ok()).unwrap_or_else(|| v.clone())
}

fn yes(o: &Map<String, Value>, at: &str, name: &str) -> Result<Option<bool>, String> {
    match o.get(name).filter(|v| !v.is_null()).map(read) {
        None => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(b)),
        Some(_) => Err(format!("{at}: {name} is true or false.")),
    }
}

impl Play {
    pub fn from_args(args: &Map<String, Value>) -> Result<Play, String> {
        only(args, "play", &["steps", "begin", "seed", "save", "date", "picture"])?;
        let list = match args.get("steps").filter(|s| !s.is_null()).map(read) {
            None => vec![],
            Some(Value::Array(l)) => l,
            Some(_) => return Err("steps is a list, one after the other: [{\"keys\": [\"right\"], \"for\": 0.5}, {\"move\": \"jump_gap\", \"for\": 4}].".into()),
        };
        if list.len() > STEPS_MOST {
            return Err(format!("steps: {} of them, and {STEPS_MOST} are the most of one call.", list.len()));
        }
        let steps = list.iter().enumerate().map(|(i, s)| Step::of(s, &format!("Step {}", i + 1))).collect::<Result<Vec<_>, _>>()?;
        let long: u32 = steps.iter().filter(|s| matches!(s.does, Does::Keys(_))).map(|s| s.long).sum();
        if long > LONGEST {
            return Err(format!("steps: {} seconds of the game, and {} are the most of one call. The run stays: go on with the next one.", long / 60, LONGEST / 60));
        }
        let pictures = steps.iter().filter(|s| s.picture).count();
        if pictures > PICTURES_MOST {
            return Err(format!("steps: {pictures} of them ask for a picture, and {PICTURES_MOST} are the most beside the last one, which is always there."));
        }
        let given = |k: &str| args.get(k).filter(|v| !v.is_null());
        let seed = given("seed").map(|s| int(Some(s)).ok_or("seed is a whole number.")).transpose()?.unwrap_or(0);
        let date = given("date").map(|d| d.as_str().unwrap_or("?").trim().to_string()).unwrap_or_default();
        drop(Day::is(Some(&date))?);
        Ok(Play {
            steps,
            begin: yes(args, "play", "begin")?.unwrap_or(false),
            seed,
            save: Begins::of(args)?,
            date,
            picture: yes(args, "play", "picture")?.unwrap_or(true),
            of_the_begin: ["seed", "save", "date"].into_iter().filter(|k| given(k).is_some()).collect(),
        })
    }
}

impl Step {
    fn of(v: &Value, at: &str) -> Result<Step, String> {
        let Value::Object(o) = read(v) else { return Err(format!("{at} is an object: {{\"keys\": [\"right\"], \"for\": 0.5}}, or a move of the game: {{\"move\": \"jump_gap\"}}.")) };
        only(&o, at, &["keys", "for", "mouse", "stick", "picture", "move", "with"])?;
        let given = |k: &str| o.get(k).filter(|v| !v.is_null());
        let long = match given("for") {
            None => None,
            Some(v) => Some(number(v).filter(|n| *n > 0.0).ok_or_else(|| format!("{at}: for is how many seconds of the game it lasts, more than 0."))?),
        };
        let long = long.map(|n| ((n * 60.0).round() as u32).max(1));
        let picture = yes(&o, at, "picture")?.unwrap_or(false);
        if let Some(name) = given("move") {
            let name = name.as_str().map(str::trim).filter(|n| !n.is_empty()).ok_or_else(|| format!("{at}: move is the name of a move the game has for you (moves lists them)."))?;
            if let Some(k) = ["keys", "mouse", "stick"].into_iter().find(|k| given(k).is_some()) {
                return Err(format!("{at}: a move says itself what is held, {k} does not go with it."));
            }
            let with = given("with").map_or_else(|| json!({}), read);
            if !with.is_object() {
                return Err(format!("{at}: with is an object, what the move is asked for: {{\"x\": 120}}."));
            }
            return Ok(Step { does: Does::Move { name: said_back(name, 60), with }, long: long.unwrap_or(MOVE), picture });
        }
        if given("with").is_some() {
            return Err(format!("{at}: with goes with a move, and there is none."));
        }
        let long = long.ok_or_else(|| format!("{at}: for says how many seconds of the game it lasts, more than 0."))?;
        let list = match given("keys").map(read) {
            None => vec![],
            Some(Value::Array(l)) => l,
            Some(one @ Value::String(_)) => vec![one],
            Some(_) => return Err(format!("{at}: keys is a list of the keys that are held: [\"right\", \"action\"].")),
        };
        if list.len() > KEYS_MOST {
            return Err(format!("{at}: {} keys, and {KEYS_MOST} are the most that are held at a time.", list.len()));
        }
        let mut keys: Vec<String> = vec![];
        for k in &list {
            let k = key_of(k.as_str().unwrap_or("")).map_err(|e| format!("{at}, {e}"))?;
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
        let numbers = |k: &str| given(k).map(|v| read(v).as_array().and_then(|a| a.iter().map(number).collect::<Option<Vec<f64>>>()).unwrap_or_default());
        let mouse = match numbers("mouse").as_deref() {
            None => None,
            Some([x, y]) => Some((*x as f32, *y as f32)),
            Some(_) => return Err(format!("{at}: mouse is [x, y], in the game's own pixels.")),
        };
        let leans = |v: &f64| (-1.0..=1.0).contains(v);
        let stick = match numbers("stick").as_deref() {
            None => None,
            Some([x, y]) if leans(x) && leans(y) => Some((1, *x as f32, *y as f32)),
            Some([x, y, pad]) if leans(x) && leans(y) && (1..=4).any(|n| n as f64 == *pad) => Some((*pad as usize, *x as f32, *y as f32)),
            Some(_) => return Err(format!("{at}: stick is [x, y], each from -1 to 1 (right and down are more), or [x, y, 2] for the second gamepad.")),
        };
        Ok(Step { does: Does::Keys(Held { keys, mouse, stick }), long, picture })
    }
}

// --- the way to the run

/// A call on its way to the run's thread, with the game's files and save as they are now.
struct Order {
    play: Play,
    src: MemSource,
    project: String,
    save: Option<String>,
}

type Answered = Result<Vec<Out>, String>;

enum Turn {
    Play(Box<Order>, mpsc::Sender<Answered>),
    /// another game is open: the run goes
    Leave,
}

/// Where the AI sits and plays: the server's threads bring its calls, the window looks what there is to see.
#[derive(Clone, Default)]
pub struct Seat {
    turns: Arc<Mutex<Option<mpsc::Sender<Turn>>>>,
    stage: Stage,
}

type Stage = Arc<Mutex<Option<Shown>>>;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// What the window shows of the run.
struct Shown {
    project: String,
    run: u64,
    size: (u32, u32),
    film: Film,
    /// when the AI made its last move
    last: Instant,
    /// the maker put it away
    away: bool,
}

/// What the window draws now.
pub struct Look {
    pub size: (u32, u32),
    /// a new picture, 0xRRGGBB a pixel; none: the one before stays
    pub picture: Option<Vec<u32>>,
    /// there are more to come
    pub moving: bool,
    /// how long it stays if nothing more happens
    pub stays: Duration,
}

impl Seat {
    /// Plays a call and gives its answer. The thread of the run begins with the first one.
    pub fn play(&self, play: Play, src: MemSource, project: String, save: Option<String>, wake: &Wake) -> Answered {
        let gone = || "The run broke off. The next call begins a new one.".to_string();
        let (reply, answer) = mpsc::channel();
        {
            let mut turns = lock(&self.turns);
            if turns.is_none() {
                let (tx, rx) = mpsc::channel();
                let (stage, wake) = (self.stage.clone(), wake.clone());
                std::thread::Builder::new().name("mcp-play".into()).spawn(move || sit(rx, stage, wake)).map_err(|e| format!("The run could not begin: {e}"))?;
                *turns = Some(tx);
            }
            let order = Box::new(Order { play, src, project, save });
            if turns.as_ref().is_some_and(|t| t.send(Turn::Play(order, reply)).is_err()) {
                *turns = None;
                return Err(gone());
            }
        }
        answer.recv_timeout(WAIT).unwrap_or_else(|_| {
            *lock(&self.turns) = None;
            Err(gone())
        })
    }

    /// Every frame of the window: only a run of the open game stays, and what nobody sees (`seen`) is not kept for later.
    pub fn only(&self, project: &str, seen: bool) {
        let mut stage = lock(&self.stage);
        let Some(s) = stage.as_mut() else { return };
        if s.project != project {
            *stage = None;
            if let Some(t) = &*lock(&self.turns) {
                let _ = t.send(Turn::Leave);
            }
        } else if !seen {
            s.film.settle();
        }
    }

    /// What there is to see of the run now; none: nothing, or it was put away, or it is a while since its last move.
    pub fn look(&self, now: Instant) -> Option<Look> {
        let mut stage = lock(&self.stage);
        let s = stage.as_mut().filter(|s| !s.away)?;
        let stays = STAYS.checked_sub(now.saturating_duration_since(s.last)).filter(|d| !d.is_zero())?;
        Some(Look { size: s.size, picture: s.film.next(now), moving: !s.film.waits.is_empty(), stays })
    }

    /// Whether the AI has played the open game at all.
    pub fn played(&self) -> bool {
        lock(&self.stage).is_some()
    }

    /// The maker does not want to see this run.
    pub fn put_away(&self) {
        if let Some(s) = lock(&self.stage).as_mut() {
            s.away = true;
            s.film.waits.clear();
        }
    }

    /// As if its last move were so long ago.
    #[cfg(test)]
    pub fn older(&self, by: Duration) {
        if let Some(s) = lock(&self.stage).as_mut() {
            s.last -= by;
        }
    }
}

// --- the film of it

/// What the AI's moves looked like, on its way to the maker. A run is over sooner than anybody could watch it, so its
/// pictures wait here: they are shown at the game's own pace, and faster where the call would not be over after `SHOWN`.
struct Film {
    /// each with the step it was made after
    waits: VecDeque<(u64, Vec<u32>)>,
    most: usize,
    /// one step of so many is kept
    every: u64,
    /// how far it was shown, in steps, and when
    at: f64,
    seen: Instant,
    /// by when all of it is shown
    due: Instant,
}

impl Film {
    fn new(size: (u32, u32), now: Instant) -> Film {
        let most = (BYTES / (size.0 as usize * size.1 as usize * 4).max(1)).clamp(2, PICTURES);
        Film { waits: VecDeque::new(), most, every: 1, at: 0.0, seen: now, due: now + SHOWN }
    }

    /// A call begins.
    fn call(&mut self, now: Instant) {
        (self.every, self.due) = (1, now + SHOWN);
        if self.waits.is_empty() {
            self.seen = now;
        }
    }

    fn keep(&mut self, step: u64, px: Vec<u32>) {
        self.waits.push_back((step, px));
        if self.waits.len() > self.most {
            // (a long call: every second one is enough, of what is there and of what comes. The newest stays)
            self.every *= 2;
            let mut n = self.waits.len();
            self.waits.retain(|_| {
                n -= 1;
                n % 2 == 0
            });
        }
    }

    /// The picture that is to be seen now, if it is another one than before.
    fn next(&mut self, now: Instant) -> Option<Vec<u32>> {
        let dt = now.saturating_duration_since(self.seen).as_secs_f64();
        self.seen = now;
        let last = self.waits.back()?.0 as f64;
        if dt > 0.0 {
            // (as fast as it takes to be through in time, counted from the last look)
            let left = self.due.saturating_duration_since(now).as_secs_f64() + dt;
            let pace = ((last - self.at) / left).max(1.0 / STEP as f64);
            self.at = (self.at + pace * dt).min(last);
        }
        let mut out = None;
        while self.waits.front().is_some_and(|(step, _)| *step as f64 <= self.at) {
            out = self.waits.pop_front().map(|(_, px)| px);
        }
        out
    }

    /// Nobody looks: the newest picture is enough for when they come back.
    fn settle(&mut self) {
        self.waits.drain(..self.waits.len().saturating_sub(1));
        self.at = self.waits.back().map_or(self.at, |(step, _)| *step as f64);
    }
}

// --- the run

/// The thread a run lives on: call after call, until nobody can ask any more.
fn sit(turns: mpsc::Receiver<Turn>, stage: Stage, wake: Wake) {
    let mut own = None;
    for t in turns {
        match t {
            Turn::Leave => own = None,
            Turn::Play(o, reply) => {
                let _ = reply.send(turn(&mut own, *o, &stage, &wake));
                if let Some(s) = lock(&stage).as_mut() {
                    s.last = Instant::now();
                }
                wake();
            }
        }
    }
}

/// The AI's run of the game.
struct Run {
    n: u64,
    rt: Runtime,
    input: Input,
    src: Rc<MemSource>,
    project: String,
    /// what is held, and how many gamepads were ever used in it
    held: Vec<String>,
    pads: usize,
    /// it was said where the mouse is
    placed: bool,
    steps: u64,
    frame: Frame,
    stage: Stage,
    wake: Wake,
}

/// What came of a call so far.
struct Came {
    began: Instant,
    steps: u32,
    log: VecDeque<String>,
    /// lines of it that are left out
    left: usize,
    did: Vec<Value>,
    /// after which step, as PNG
    pictures: Vec<(u64, Vec<u8>)>,
}

impl Came {
    /// Whether another step may be played.
    fn goes_on(&self, run: &Run) -> bool {
        !run.over() && self.steps < LONGEST && self.began.elapsed() < WORK
    }
}

/// Seconds of the game, with two places behind the point.
fn seconds(steps: u64) -> f64 {
    (steps as f64 / 60.0 * 100.0).round() / 100.0
}

impl Run {
    fn begin(o: &Order, stage: &Stage, wake: &Wake) -> Result<Run, String> {
        static RUNS: AtomicU64 = AtomicU64::new(0);
        let n = RUNS.fetch_add(1, Ordering::Relaxed);
        // (the day stays this thread's, and with it the run's, until another one begins)
        pxs_runtime::day::pretend(&o.play.date);
        let src = Rc::new(MemSource(o.src.0.clone()));
        let rt = Runtime::load_seeded(src.clone(), Some(o.play.seed))?;
        if let Some(save) = &o.save {
            rt.load_save(save);
        }
        let (w, h, _) = rt.size();
        Ok(Run { n, rt, input: Input::default(), src, project: o.project.clone(), held: vec![], pads: 0, placed: false, steps: 0, frame: Frame::new(w, h), stage: stage.clone(), wake: wake.clone() })
    }

    fn over(&self) -> bool {
        self.rt.error.is_some() || self.rt.quit()
    }

    /// What is held from now on: what is held already stays down, the rest of it goes up.
    fn hold(&mut self, h: &Held) {
        for k in self.held.iter().filter(|k| !h.keys.contains(k)) {
            goes(&mut self.input, k, false);
        }
        if let Some(at) = h.mouse {
            (self.input.mouse, self.placed) = (at, true);
        }
        let used = h.keys.iter().filter_map(|k| k.strip_prefix("pad")?.split_once(':')?.0.parse().ok()).chain(h.stick.map(|s| s.0)).max();
        self.pads = self.pads.max(used.unwrap_or(0));
        for n in 1..=self.pads {
            self.input.pad(n, Some(h.stick.filter(|s| s.0 == n).map_or((0.0, 0.0), |s| (s.1, s.2))));
        }
        for k in h.keys.iter().filter(|k| !self.held.contains(k)) {
            goes(&mut self.input, k, true);
        }
        self.held = h.keys.clone();
    }

    /// One step of the game, drawn as a player has it (as `shot` runs it).
    fn step(&mut self, came: &mut Came) {
        self.rt.frame(STEP, &mut self.input);
        self.steps += 1;
        came.steps += 1;
        self.heard(came);
        self.film(false);
    }

    /// What it printed; the sounds it asked for are nobody's.
    fn heard(&mut self, came: &mut Came) {
        self.rt.take_sounds();
        for l in self.rt.take_log() {
            came.log.push_back(format!("{:.1} s: {l}", self.steps as f64 / 60.0));
        }
        let past = came.log.len().saturating_sub(LINES);
        came.log.drain(..past);
        came.left += past;
    }

    /// The moment goes into the film, if it is one of those that do (the last one of a call always does).
    fn film(&mut self, always: bool) {
        // (what the maker sees of a run that breaks is its last good picture)
        if self.rt.error.is_some() {
            return;
        }
        let wanted = |s: &Shown, run: &Run| s.run == run.n && !s.away && if always { s.film.waits.back().is_none_or(|w| w.0 != run.steps) } else { run.steps % s.film.every == 0 };
        if !lock(&self.stage).as_ref().is_some_and(|s| wanted(s, self)) {
            return;
        }
        self.rt.render(&mut self.frame);
        let mut stage = lock(&self.stage);
        let Some(s) = stage.as_mut().filter(|s| s.run == self.n && !s.away) else { return };
        let asleep = s.film.waits.is_empty();
        s.film.keep(self.steps, self.frame.px.clone());
        drop(stage);
        if asleep {
            (self.wake)();
        }
    }

    fn picture(&mut self, came: &mut Came) {
        if came.pictures.last().is_none_or(|p| p.0 != self.steps) {
            self.rt.render(&mut self.frame);
            let k = fit(self.frame.w, self.frame.h);
            came.pictures.push((self.steps, larger(&self.frame.image(), k).to_png()));
        }
    }

    /// Whether the game was changed since this run began: anything a run reads of it.
    fn is_old(&self, now: &MemSource) -> bool {
        self.src.0 != now.0 && state_of(&self.src.0) != state_of(&now.0)
    }

    /// What of a call this game cannot do: a mouse that is outside its picture, or pressed nowhere.
    fn can(&self, play: &Play) -> Result<(), String> {
        let (w, h) = (self.frame.w, self.frame.h);
        let mut placed = self.placed;
        for (i, s) in play.steps.iter().enumerate() {
            let Does::Keys(held) = &s.does else { continue };
            if let Some((x, y)) = held.mouse {
                if !(0.0..w as f32).contains(&x) || !(0.0..h as f32).contains(&y) {
                    return Err(format!("Step {}: the mouse cannot be at {x}, {y}. The game's picture is {w} by {h} pixels, from 0, 0 in its upper left corner.", i + 1));
                }
                placed = true;
            }
            if !placed && held.keys.iter().any(|k| k.starts_with("mouse:")) {
                return Err(format!("Step {} presses a button of the mouse: say where with mouse: [x, y].", i + 1));
            }
        }
        Ok(())
    }

    /// Plays the steps one after the other, as far as the call reaches: how many it did not come to, or not to the end of.
    fn plays(&mut self, steps: &[Step], pictures: bool, came: &mut Came) -> usize {
        for (i, s) in steps.iter().enumerate() {
            if !came.goes_on(self) {
                return steps.len() - i;
            }
            let mut n = 0;
            let done = match &s.does {
                Does::Keys(held) => {
                    self.hold(held);
                    while n < s.long && came.goes_on(self) {
                        self.step(came);
                        n += 1;
                    }
                    n == s.long
                }
                Does::Move { name, with } => {
                    let mut end = None;
                    while n < s.long && came.goes_on(self) {
                        match self.rt.agent_move(name, with, n as f64 / 60.0) {
                            Ok(Hands::Hold { keys, mouse, stick }) => self.hold(&Held { keys, mouse, stick: stick.map(|(x, y)| (1, x, y)) }),
                            Ok(Hands::Over { said }) => {
                                end = Some(Ok(said));
                                break;
                            }
                            Err(e) => {
                                end = Some(Err(e));
                                break;
                            }
                        }
                        self.step(came);
                        n += 1;
                    }
                    let mut did = json!({ "move": name, "seconds": seconds(n as u64) });
                    match &end {
                        Some(Ok(said)) if said.is_empty() => {}
                        Some(Ok(said)) => did["said"] = json!(said),
                        Some(Err(e)) => did["error"] = json!(e),
                        None if self.over() => {}
                        None => did["not_over"] = json!(true),
                    }
                    came.did.push(did);
                    if end.is_some() {
                        self.hold(&Held::default());
                    }
                    if matches!(end, Some(Err(_))) {
                        return 0; // (it is said, and the call ends there)
                    }
                    end.is_some() || n == s.long
                }
            };
            if !done || self.over() {
                return if self.over() { 0 } else { steps.len() - i };
            }
            if s.picture && pictures {
                self.picture(came);
            }
        }
        0
    }
}

/// Plays one call: in the run that is there, or in one that begins with it.
fn turn(own: &mut Option<Run>, o: Order, stage: &Stage, wake: &Wake) -> Answered {
    if o.play.begin || own.as_ref().is_some_and(|r| r.project != o.project) {
        *own = None;
    }
    let mut came = Came { began: Instant::now(), steps: 0, log: VecDeque::new(), left: 0, did: vec![], pictures: vec![] };
    let begun = own.is_none();
    let run = match own {
        Some(run) => {
            run.can(&o.play)?;
            if let Some(s) = lock(stage).as_mut() {
                s.film.call(Instant::now());
                s.last = Instant::now();
            }
            run
        }
        None => {
            let mut run = match Run::begin(&o, stage, wake) {
                Ok(run) => run,
                Err(e) => return Ok(vec![Out::Text(json!({ "run": { "error": error_said(&e) }, "next": BROKE }).to_string())]),
            };
            run.can(&o.play)?;
            // (init, and the first picture: a move may be what the game says in init, and is asked before the first step)
            run.rt.frame(0.0, &mut run.input);
            came.began = Instant::now();
            let size = (run.frame.w, run.frame.h);
            *lock(stage) = Some(Shown { project: o.project.clone(), run: run.n, size, film: Film::new(size, came.began), last: came.began, away: false });
            run.film(true);
            own.insert(run)
        }
    };
    let from = run.steps;
    let undone = run.plays(&o.play.steps, o.play.picture, &mut came);

    let mut out = Map::new();
    if begun {
        out.insert("begun".into(), json!(true));
    }
    let mut eyes = false;
    if run.rt.error.is_none() {
        match run.rt.agent_sees() {
            Ok(None) => {}
            Ok(Some(sees)) => (eyes, _) = (true, out.insert("sees".into(), sees)),
            Err(e) => (eyes, _) = (true, out.insert("sees_error".into(), json!(e))),
        }
        let moves = run.rt.agent_moves();
        if !moves.is_empty() {
            eyes = true;
            out.insert("moves".into(), json!(moves));
        }
    }
    run.heard(&mut came);
    run.film(true);
    if o.play.picture {
        run.picture(&mut came);
    }
    out.insert("at_seconds".into(), json!(seconds(run.steps)));
    out.insert("played_seconds".into(), json!(seconds(run.steps - from)));
    if !came.did.is_empty() {
        out.insert("did".into(), json!(came.did));
    }
    if came.left > 0 {
        came.log.push_front(format!("({} lines before these are left out)", came.left));
    }
    if !came.log.is_empty() {
        out.insert("log".into(), json!(came.log));
    }
    if !begun && run.is_old(&o.src) {
        out.insert("newer_version".into(), json!(true));
    }
    let mut next = vec![];
    if !begun && !o.play.of_the_begin.is_empty() {
        next.push(format!("This run went on as it was: {} only a run that begins takes (begin: true).", o.play.of_the_begin.join(", ")));
    }
    if undone > 0 {
        next.push(format!("The call was over before its steps were, {undone} of them are not done: {} seconds of the game are the most of one, and about {} of work here.", LONGEST / 60, WORK.as_secs()));
    }
    next.push(match (&run.rt.error, run.rt.quit()) {
        (Some(e), _) => {
            out.insert("error".into(), error_said(e));
            BROKE.into()
        }
        (None, true) => {
            out.insert("quit".into(), json!(true));
            QUIT.into()
        }
        _ if begun && !eyes => format!("{WATCHED} {NO_EYES}"),
        _ if begun => format!("{WATCHED} {GO_ON}"),
        _ => GO_ON.into(),
    });
    let mut said = vec![Out::Text(json!({ "run": out, "next": next.join(" ") }).to_string())];
    said.extend(came.pictures.into_iter().map(|(_, png)| Out::Png(png)));
    if run.over() {
        *own = None;
    }
    Ok(said)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::View;
    use crate::builds::tests::{Harness, app, world};
    use crate::mcp::Link;
    use crate::mcp::tests::{fake_ui, pictures, scripted, texts, tiny, tool_call};
    use crate::tour::{shot, tool};
    use egui_kittest::kittest::Queryable;

    /// Somebody walks to the right; what the game tells of itself, and a few moves, good ones and bad ones.
    const WALKS: &str = r##"
local x, pressed = 0, 0
function init()
  print("begins with", save.get("level", 0), game.date)
  game.agent {
    see = function() local mx, my = input.mouse() return { x = x, pressed = pressed, mouse = { mx, my }, lean = input.stick() } end,
    moves = {
      walk_to = function(how, t) if x >= how.x then return nil, "it is there" end return "right" end,
      waits = function() return {} end,
      falls = function() local a = nil; return a.b end,
      breaks = function() return "f9" end,
    },
  }
end
function update()
  if input.pressed("right") then pressed = pressed + 1 print("pressed", pressed) end
  if input.down("right") then x = x + 1 end
  if input.down("key:q") then game.quit() end
  if input.down("key:f9") then error("it broke") end
end
function draw() gfx.clear("#102030") gfx.rect(x % 32, 4, 2, 2, "#ff0000") end
"##;

    fn run(r: &Value) -> Value {
        assert!(r["isError"] != true, "{r}");
        serde_json::from_str::<Value>(&texts(r)).unwrap()
    }

    fn plays(link: &Link, args: Value) -> Value {
        run(&tool_call(link, "play", args))
    }

    // A run stays between the calls: its time goes on, and what is held in the last step of one is still held in the first
    // of the next, without being pressed anew. begin: true begins anew, and before that a change of the game is told.
    #[test]
    fn a_run_goes_on_from_call_to_call() {
        let (link, _ui) = fake_ui(scripted(WALKS));
        let r = tool_call(&link, "play", json!({ "steps": [{ "for": 0.5 }, { "keys": ["right"], "for": 0.5, "picture": true }, { "keys": ["right"], "for": 0.25 }] }));
        let a = run(&r);
        assert_eq!((&a["run"]["begun"], &a["run"]["at_seconds"], &a["run"]["played_seconds"]), (&json!(true), &json!(1.25), &json!(1.25)));
        assert_eq!((&a["run"]["sees"]["x"], &a["run"]["sees"]["pressed"], &a["run"]["moves"]), (&json!(45), &json!(1), &json!(["breaks", "falls", "waits", "walk_to"])));
        assert_eq!(a["run"]["log"][1], "0.5 s: pressed\t1");
        assert_eq!(a["next"], format!("{WATCHED} {GO_ON}"), "a run that begins says that it is watched");
        let p = pictures(&r);
        assert_eq!((p.len(), p[0].w, p[0].h), (2, 256, 128), "the one asked for, and the last");
        assert_ne!(p[0].rgba, p[1].rgba);

        let b = plays(&link, json!({ "steps": [{ "keys": ["right"], "for": 0.5 }], "seed": 4 }));
        assert_eq!((&b["run"]["at_seconds"], &b["run"]["played_seconds"], &b["run"]["sees"]["x"], &b["run"]["sees"]["pressed"]), (&json!(1.75), &json!(0.5), &json!(75), &json!(1)));
        assert!(b["run"].get("begun").is_none() && b["run"].get("newer_version").is_none() && b["run"].get("log").is_none(), "{b}");
        assert!(b["next"].as_str().unwrap().starts_with("This run went on as it was: seed only a run that begins takes"), "{b}");
        // (let go of in between, it is pressed anew)
        let c = plays(&link, json!({ "steps": [{ "for": 0.1 }, { "keys": ["right"], "for": 0.1 }], "picture": false }));
        assert_eq!(c["run"]["sees"]["pressed"], 2);
        // the words alone, and nothing but a look
        assert!(pictures(&tool_call(&link, "play", json!({ "steps": [{ "for": 0.1 }], "picture": false }))).is_empty());
        let still = tool_call(&link, "play", json!({}));
        assert_eq!((pictures(&still).len(), &run(&still)["run"]["played_seconds"]), (1, &json!(0.0)));

        // what maker and agent agree on is not the game; its script is
        tool_call(&link, "design", json!({ "part": "art", "with": { "mood": "Dusk over cold water." } }));
        assert!(plays(&link, json!({ "steps": [{ "for": 0.1 }] }))["run"].get("newer_version").is_none());
        tool_call(&link, "write", json!({ "path": "scripts/main.lua", "text": WALKS.replace("local x, pressed = 0", "local x, pressed = 7") }));
        let old = plays(&link, json!({ "steps": [{ "for": 0.1 }] }));
        assert_eq!((&old["run"]["newer_version"], &old["run"]["sees"]["x"]), (&json!(true), &json!(81)));
        let new = plays(&link, json!({ "begin": true, "save": { "level": 3 }, "date": "2027-03-01", "steps": [{ "for": 0.1 }] }));
        assert_eq!((&new["run"]["begun"], &new["run"]["sees"]["x"], &new["run"]["at_seconds"]), (&json!(true), &json!(7), &json!(0.1)));
        assert!(new["run"].get("newer_version").is_none() && new["run"]["log"][0] == "0.0 s: begins with\t3\t2027-03-01", "{new}");
    }

    // A move presses keys until it says that it is over; one whose time is up is not over, and one that fails ends the
    // call, not the run. What a call does not come to is said.
    #[test]
    fn moves_end_fail_or_go_on() {
        let (link, _ui) = fake_ui(scripted(WALKS));
        let a = plays(&link, json!({ "steps": [{ "move": "walk_to", "with": { "x": 30 }, "for": 4 }, { "move": "waits", "for": 0.5 }, { "move": "walk_to", "with": { "x": 60 }, "for": 0.25 }] }));
        assert_eq!(a["run"]["did"], json!([{ "move": "walk_to", "seconds": 0.5, "said": "it is there" }, { "move": "waits", "seconds": 0.5, "not_over": true }, { "move": "walk_to", "seconds": 0.25, "not_over": true }]));
        assert_eq!(a["run"]["sees"]["x"], 45);
        for (name, why) in [("falls", "main.lua:"), ("fly", "no move “fly”, it has: breaks, falls")] {
            let r = plays(&link, json!({ "steps": [{ "for": 0.1 }, { "move": name }, { "keys": ["right"], "for": 1 }] }));
            assert!(r["run"]["did"][0]["error"].as_str().unwrap().contains(why) && r["run"].get("error").is_none(), "{r}");
            assert_eq!((&r["run"]["played_seconds"], &r["run"]["sees"]["x"], &r["next"]), (&json!(0.1), &json!(45), &json!(GO_ON)));
        }
        // (seven moves of ten seconds: a minute is the most, and one of them was not begun)
        let long: Vec<Value> = (0..7).map(|_| json!({ "move": "waits" })).collect();
        let r = plays(&link, json!({ "steps": long, "picture": false }));
        assert_eq!((r["run"]["did"].as_array().unwrap().len(), &r["run"]["played_seconds"]), (6, &json!(60.0)));
        assert!(r["next"].as_str().unwrap().starts_with("The call was over before its steps were, 1 of them"), "{r}");
        assert_eq!(plays(&link, json!({ "steps": [{ "for": 0.5 }] }))["run"]["at_seconds"], 61.95);
    }

    // An error of the game ends the run, and so does its own end; the next call begins a new one. A game that does not
    // start at all says so in the same words.
    #[test]
    fn an_error_ends_the_run() {
        let (link, _ui) = fake_ui(scripted(WALKS));
        let r = plays(&link, json!({ "steps": [{ "keys": ["right"], "for": 0.5 }, { "move": "breaks" }, { "for": 1 }] }));
        let e = &r["run"]["error"];
        assert!(e["message"].as_str().unwrap().contains("it broke") && e["file"] == "scripts/main.lua" && e["line"].is_number(), "{r}");
        assert!(r["next"] == BROKE && r["run"].get("sees").is_none() && r["run"]["did"][0].get("not_over").is_none(), "{r}");
        let r = plays(&link, json!({ "steps": [{ "keys": ["q"], "for": 1 }] }));
        assert_eq!((&r["run"]["begun"], &r["run"]["quit"], &r["run"]["played_seconds"], &r["next"]), (&json!(true), &json!(true), &json!(0.02), &json!(QUIT)));
        assert_eq!(plays(&link, json!({}))["run"]["begun"], true);
        tool_call(&link, "write", json!({ "path": "scripts/main.lua", "text": "function init( end" }));
        let r = plays(&link, json!({ "begin": true }));
        assert!(r["run"]["error"]["line"] == 1 && r["run"].get("begun").is_none() && r["next"] == BROKE, "{r}");
    }

    // The mouse and a gamepad's stick; and what a call has wrong is named, with the step it stands in, before anything of
    // it is played.
    #[test]
    fn a_call_is_read_whole() {
        let (link, _ui) = fake_ui(scripted(WALKS));
        let a = plays(&link, json!({ "steps": [{ "mouse": [9, 4.5], "keys": ["mouse:left"], "stick": [1, 0], "for": 0.1 }] }));
        assert_eq!((&a["run"]["sees"]["mouse"], &a["run"]["sees"]["lean"]), (&json!([9, 4.5]), &json!(1)));
        // (the mouse stays where it is, the stick does not)
        let a = plays(&link, json!({ "steps": "[{\"keys\": [\"mouse:left\"], \"for\": \"0.1\"}]" }));
        assert_eq!((&a["run"]["sees"]["mouse"], &a["run"]["sees"]["lean"]), (&json!([9, 4.5]), &json!(0)));
        let many = |n: usize, s: Value| json!({ "steps": vec![s; n] });
        for (args, why) in [
            (json!({ "step": [] }), "play knows no “step”: it takes steps, begin"),
            (json!({ "steps": { "for": 1 } }), "steps is a list"),
            (json!({ "steps": [{ "for": 1 }, 7] }), "Step 2 is an object"),
            (json!({ "steps": [{ "keys": ["right"] }] }), "Step 1: for says how many seconds"),
            (json!({ "steps": [{ "for": 0 }] }), "Step 1: for is how many seconds of the game it lasts, more than 0"),
            (json!({ "steps": [{ "for": 1, "key": "z" }] }), "Step 1 knows no “key”: it takes keys, for"),
            (json!({ "steps": [{ "for": 1, "keys": ["jump"] }] }), "Step 1, keys: the Engine knows no key “jump”"),
            (json!({ "steps": [{ "for": 1, "keys": ["a", "b", "c", "d", "e", "f", "g", "h", "i"] }] }), "9 keys, and 8 are the most"),
            (json!({ "steps": [{ "move": "waits", "keys": ["z"] }] }), "keys does not go with it"),
            (json!({ "steps": [{ "move": "waits", "with": 3 }] }), "with is an object"),
            (json!({ "steps": [{ "for": 1, "with": {} }] }), "with goes with a move"),
            (json!({ "steps": [{ "for": 1, "mouse": [40, 2] }] }), "Step 1: the mouse cannot be at 40, 2. The game's picture is 32 by 16"),
            (json!({ "steps": [{ "for": 1, "mouse": "left" }] }), "mouse is [x, y]"),
            (json!({ "steps": [{ "for": 1, "stick": [2, 0] }] }), "stick is [x, y]"),
            (json!({ "steps": [{ "for": 1, "picture": 3 }] }), "Step 1: picture is true or false"),
            (many(201, json!({ "for": 0.1 })), "201 of them, and 200"),
            (many(4, json!({ "for": 20 })), "80 seconds of the game, and 60"),
            (many(4, json!({ "for": 1, "picture": true })), "4 of them ask for a picture, and 3"),
            (json!({ "seed": "many" }), "seed is a whole number"),
            (json!({ "save": "yours" }), "save is \"mine\""),
            (json!({ "date": "tomorrow" }), "date is a day"),
            (json!({ "begin": true, "steps": [{ "for": 1, "keys": ["mouse:left"] }] }), "say where with mouse"),
        ] {
            let r = tool_call(&link, "play", args.clone());
            assert!(r["isError"] == true && texts(&r).contains(why), "{args}: {}", texts(&r));
        }
        // (a game without eyes and hands says once how it gets them)
        let (link, _ui) = fake_ui(tiny());
        assert_eq!(plays(&link, json!({ "steps": [{ "for": 0.1 }] }))["next"], format!("{WATCHED} {NO_EYES}"));
        for word in ["agent", "playing", "ai plays", "bot"] {
            assert!(texts(&tool_call(&link, "guide", json!({ "topic": word }))).contains("game.agent"), "{word}");
        }
        assert_eq!(plays(&link, json!({ "steps": [{ "for": 0.1 }] }))["next"], GO_ON);
    }

    // The film: a short call as it was played, a long one within three seconds, evenly, and never more pictures than a
    // film holds; the last one is always the newest.
    #[test]
    fn the_film_has_its_pace() {
        let began = Instant::now();
        let ms = |n: u64| began + Duration::from_millis(n);
        let mut film = Film::new((4, 4), began);
        let mut kept = 0;
        for (from, long, half, most) in [(0, 60, 28..=32, 60), (60, 1200, 590..=610, 180)] {
            // (the second one comes five seconds after the first)
            let at = from * 1000 / 12;
            film.call(ms(at));
            for step in (from + 1..=from + long).filter(|s| *s > 0) {
                if step % film.every == 0 || step == from + long {
                    film.keep(step, vec![step as u32]);
                    kept = kept.max(film.waits.len());
                }
            }
            assert!(film.waits.len() <= most, "{}", film.waits.len());
            let (mut last, mut middle, mut over) = (0, 0, 0);
            for n in 1..=200 {
                let t = n * 16;
                if let Some(px) = film.next(ms(at + t)) {
                    assert!(px[0] > last);
                    (last, over) = (px[0], t);
                    if t <= if long == 60 { 500 } else { 1500 } {
                        middle = last as u64 - from;
                    }
                }
            }
            assert!(half.contains(&middle), "half of its time, {middle} of {long} steps");
            assert_eq!(last as u64, from + long);
            assert!(if long == 60 { (980..=1020).contains(&over) } else { (2900..=3020).contains(&over) }, "{over} ms");
        }
        assert!(kept <= PICTURES);
        // nobody looked: only the newest is there when they come back
        film.call(ms(9000));
        (1261..1300).for_each(|s| film.keep(s, vec![s as u32]));
        film.settle();
        assert_eq!((film.next(ms(9001)), film.next(ms(9100))), (Some(vec![1299]), None));
    }

    /// The Play page with a game that counts its steps and says what is pressed, running.
    fn playing() -> (crate::builds::tests::Fake, Harness) {
        let f = world();
        let mut h = app(&f);
        let main = r##"
local n, x = 0, 4
function init() save.set("mine", 1) game.agent { moves = { walks = function() return "right" end } } end
function update()
  n = n + 1
  if input.down("right") then x = x + 0.25 end
  for _, b in ipairs { "mouse:left", "mouse:right", "action" } do if input.pressed(b) then print("heard " .. b) end end
end
function draw() gfx.clear("#203040") gfx.rect(x, 12, 6, 6, "#ffd75e") gfx.rect(0, 26, 64, 6, "#4b7f52") end
function steps() return n end
"##;
        let e = h.state_mut();
        e.work.files.insert("scripts/main.lua".into(), main.into());
        e.script_text = main.into();
        e.start_mcp();
        e.view = View::Play;
        e.start_play();
        h.run_steps(3);
        (f, h)
    }

    fn mine(h: &Harness) -> i64 {
        h.state().play.as_ref().unwrap().rt.lua().load("return steps()").eval().unwrap()
    }

    fn until_shown(h: &mut Harness) {
        for _ in 0..400 {
            h.run_steps(1);
            if h.state().mcp.seat().unwrap().look(Instant::now()).is_none_or(|l| !l.moving) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the film does not end");
    }

    // The maker sees the AI's run small in a corner, beside their own, which goes on and hears nothing of what is pressed
    // there. A press makes it large, another one small; the cross puts it away until a new run begins; it goes by itself a
    // minute after the last move; and on another page, or with another game open, there is nothing of it.
    #[test]
    fn the_maker_watches() {
        let (_f, mut h) = playing();
        assert_eq!(h.state().beside.at, None);
        let (before, save) = (mine(&h), h.state().play.as_ref().unwrap().save.read());
        let r = tool(&mut h, "play", json!({ "steps": [{ "move": "walks", "for": 1.5 }, { "keys": ["action"], "for": 0.1 }] }));
        assert_eq!(run(&r)["run"]["begun"], true);
        until_shown(&mut h);
        let (small, stage) = (h.state().beside.at.expect("it is there"), h.state().stage_rect().unwrap());
        assert!(small.width() < stage.width() * 0.5 && h.query_by_label("Claude is playing your game.").is_some(), "{small:?}");
        let seen = shot(&h, "play-small");
        let there = |i: &pxs_runtime::sheet::Image, x: f32, y: f32| { let k = ((y as u32 * i.w + x as u32) * 4) as usize; [i.rgba[k], i.rgba[k + 1], i.rgba[k + 2]] };
        // (their figure stands where it began, the AI's has walked 22 pixels)
        let place = |r: egui::Rect, x: f32, y: f32| (r.min.x + r.width() * x / 64.0, r.min.y + r.height() * y / 32.0);
        let (gold, ground) = ([0xff, 0xd7, 0x5e], [0x20, 0x30, 0x40]);
        for (rect, x, want) in [(stage, 6.0, gold), (stage, 29.0, ground), (small, 6.0, ground), (small, 29.0, gold)] {
            let (px, py) = place(rect, x, 15.0);
            assert_eq!(there(&seen, px, py), want, "{rect:?} {x}");
        }
        // theirs went on, unheard and unsaved
        let e = h.state();
        assert!(mine(&h) > before && !e.play.as_ref().unwrap().rt.paused() && !e.console.iter().any(|l| l.contains("heard")), "{:?}", e.console);
        assert_eq!(e.play.as_ref().unwrap().save.read(), save);

        // pressed with each button of the mouse: the maker's game hears none of it, and keeps the keyboard
        let c = small.center();
        for b in [egui::PointerButton::Secondary, egui::PointerButton::Primary] {
            h.input_mut().events.push(egui::Event::PointerMoved(c));
            h.run_steps(2);
            for pressed in [true, false] {
                h.input_mut().events.push(egui::Event::PointerButton { pos: c, button: b, pressed, modifiers: Default::default() });
                h.run_steps(2);
            }
        }
        let large = h.state().beside.at.unwrap();
        assert!(large.width() > small.width() * 1.9, "{small:?} {large:?}");
        shot(&h, "play-large");
        h.key_press(egui::Key::Z);
        h.run_steps(3);
        let heard: Vec<&String> = h.state().console.iter().filter(|l| l.contains("heard")).collect();
        assert!(heard.len() == 1 && heard[0].contains("action"), "{heard:?}");
        h.get_by_label("Make it small again").click_accesskit();
        h.run_steps(3);
        assert_eq!(h.state().beside.at, Some(small));

        // another page has nothing of it, and nothing jumps there; back on Play it stands as before
        h.state_mut().view = View::Settings;
        tool(&mut h, "play", json!({ "steps": [{ "for": 0.5 }] }));
        assert_eq!(h.state().view, View::Settings);
        h.state_mut().view = View::Play;
        h.run_steps(3);
        assert_eq!(h.state().beside.at, Some(small));
        // while a place is marked it is out of the way
        h.state_mut().begin_showing();
        h.run_steps(2);
        assert_eq!(h.state().beside.at, None);
        h.state_mut().end_showing();
        h.run_steps(2);

        // a minute after its last move it goes, and the next move brings it back
        h.state().mcp.seat().unwrap().older(STAYS);
        h.run_steps(2);
        assert_eq!(h.state().beside.at, None);
        let r = tool(&mut h, "play", json!({ "steps": [{ "for": 0.1 }] }));
        assert!(run(&r)["run"].get("begun").is_none() && h.state().beside.at == Some(small));
        // put away, it stays away for this run
        h.get_by_label("Close").click_accesskit();
        h.run_steps(3);
        tool(&mut h, "play", json!({ "steps": [{ "for": 0.1 }] }));
        assert_eq!(h.state().beside.at, None);
        tool(&mut h, "play", json!({ "begin": true, "steps": [{ "for": 0.1 }] }));
        assert_eq!(h.state().beside.at, Some(small));

        // with another game open the run is gone: back in the first one, the next call begins anew
        let id = std::mem::replace(&mut h.state_mut().work.project, "sun".into());
        h.state().mcp.seat().unwrap().only("sun", true);
        h.state_mut().work.project = id;
        h.run_steps(2);
        assert_eq!(h.state().beside.at, None);
        assert_eq!(run(&tool(&mut h, "play", json!({ "steps": [{ "for": 0.1 }] })))["run"]["begun"], true);
    }
}
