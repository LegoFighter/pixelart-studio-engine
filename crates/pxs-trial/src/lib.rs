//! The trial start of a game (since 2026-12-27: a broken game is found before its maker sees it). An AI saves, the
//! site hands the files over, the game runs here for ten seconds of its own time with a few keys pressed, and the answer
//! says whether it runs, and if not, where it stopped. See `main.rs` for how a stranger's game is shut in.
//!
//! What goes in: `PXT1`, then for each file the length of its name, the name, the length of its data and the data (lengths
//! are four bytes, little end first), and a length of nought. What comes out: one line of JSON, and behind it the last
//! picture as a PNG when the game ran. No answer means that nothing is known: never that the game is broken.
//!
//! `PXT2` is a game to be played: before the files stand the length of the steps and the steps, in the JSON the site's page
//! is told of an AI's run too (`trialAsk` there, `tryIt` in its frame.js). They are played from the game's beginning, and
//! the picture is of the moment they come to (`played`).
//!
//! What it says of the sounds of a game that ran is in `ears.rs`, and what of its words in `words.rs`.

mod ears;
mod words;

use pxs_runtime::runtime::STEP;
use pxs_runtime::{Frame, Input, MemSource, Runtime};
use serde_json::Value as Json;
use std::collections::BTreeSet;
use std::io::{self, Read, Write};
use std::rc::Rc;
use std::time::{Duration, Instant};

pub const MAGIC: &[u8; 4] = b"PXT1";
pub const PLAYS: &[u8; 4] = b"PXT2";
/// The most bytes a game may have to be tried, and the most files.
pub const MOST: usize = 48 << 20;
const FILES_MOST: usize = 4096;
const NAME_MOST: usize = 512;
/// How long a game runs: in its own time, by the clock from its second step on, and by the clock in all. (In the first one
/// is its init(), in which a large game draws its world: five seconds of that on the server.) `shut::PATIENCE` ends what is
/// not done then.
pub const STEPS: u32 = 600;
pub const LONGEST: Duration = Duration::from_millis(3000);
pub const IN_ALL: Duration = Duration::from_millis(6500);
/// The same for one that is played: a minute of its own time, and longer by the clock, for somebody wants that moment.
pub const PLAYED: u32 = 3600;
pub const PLAYED_IN: Duration = Duration::from_millis(12500);
const ASKED_MOST: usize = 256 << 10;
/// Of so many steps one is drawn: drawing costs most, and what is wrong in it shows in any picture. The first ones are all.
const DRAWN: u32 = 6;
/// The last lines a game printed, and how long one may be.
const LOG_MOST: usize = 20;
const LINE_MOST: usize = 300;
/// So many flaws of the game's states are named.
const LOGIC_MOST: usize = 8;

/// What is pressed, one after the other from the first second on, each for a third of the half second it has: what most
/// games begin with, then what they are played with.
const PRESSED: [&str; 10] = ["enter", "space", "click", "right", "space", "left", "z", "up", "x", "down"];
const EACH: u32 = 30;

pub struct Outcome {
    pub answer: serde_json::Value,
    pub picture: Vec<u8>,
}

/// The files of a game as they come over the line, and what is to be played of it; None: it is only started.
pub fn files(from: &mut impl Read) -> io::Result<(MemSource, Option<Json>)> {
    let bad = |why: &str| io::Error::new(io::ErrorKind::InvalidData, why.to_string());
    let mut magic = [0; 4];
    from.read_exact(&mut magic)?;
    if &magic != MAGIC && &magic != PLAYS {
        return Err(bad("not a game to try"));
    }
    let length = |from: &mut dyn Read| -> io::Result<usize> {
        let mut n = [0; 4];
        from.read_exact(&mut n)?;
        Ok(u32::from_le_bytes(n) as usize)
    };
    let mut asked = None;
    if &magic == PLAYS {
        let n = length(from)?;
        if n > ASKED_MOST {
            return Err(bad("too many steps"));
        }
        let mut raw = vec![0; n];
        from.read_exact(&mut raw)?;
        asked = Some(serde_json::from_slice(&raw).map_err(|_| bad("steps that are no JSON"))?);
    }
    let (mut out, mut all) = (MemSource::default(), 0);
    loop {
        let n = length(from)?;
        if n == 0 {
            return Ok((out, asked));
        }
        if n > NAME_MOST || out.0.len() == FILES_MOST {
            return Err(bad("too many files, or too long a name"));
        }
        let mut name = vec![0; n];
        from.read_exact(&mut name)?;
        let size = length(from)?;
        all += size;
        if all > MOST {
            return Err(bad("too large"));
        }
        let mut data = vec![0; size];
        from.read_exact(&mut data)?;
        out.0.insert(String::from_utf8(name).map_err(|_| bad("a name that is no text"))?, data);
    }
}

/// The files of a game that lies in a folder, for the tests and `examples/ears.rs`: nobody else may open one here.
pub fn folder(dir: &std::path::Path, under: &str, into: &mut MemSource) -> io::Result<()> {
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let name = format!("{under}{}", e.file_name().to_string_lossy());
        if e.file_type()?.is_dir() {
            folder(&e.path(), &format!("{name}/"), into)?;
        } else {
            into.0.insert(name, std::fs::read(e.path())?);
        }
    }
    Ok(())
}

/// Runs the game and says how it went.
pub fn attempt(game: MemSource, engine: &str) -> Outcome {
    attempt_for(game, engine, STEPS)
}

/// The same for so many steps at the most: `examples/words.rs` looks at a moment of the run.
pub fn attempt_for(game: MemSource, engine: &str, most: u32) -> Outcome {
    let (mut log, mut steps, mut pressed) = (Vec::new(), 0, None);
    let (begun, mut loading) = (Instant::now(), Duration::ZERO);
    let (scripts, mut ears, mut sound) = (scripts(&game), ears::Ears::default(), Json::Null);
    let mut logic = story(&game);
    let (game, mut said) = (Rc::new(game), Json::Null);
    let (error, picture) = match Runtime::load_seeded(game.clone(), Some(1)) {
        Err(e) => (Some(e), Vec::new()),
        Ok(mut rt) => {
            let mut words = words::Words::of(&rt, &scripts, game.0.contains_key(OWN_LIBRARY));
            let mut input = Input::default();
            let (w, h, _) = rt.size();
            let mut going = Instant::now();
            while steps < most && going.elapsed() < LONGEST && begun.elapsed() < IN_ALL && rt.error.is_none() && !rt.quit() {
                pressed = press(&mut input, steps, (w, h)).or(pressed);
                // (a frame of exactly one step each: the same run on every computer)
                if steps < DRAWN || steps % DRAWN == 0 {
                    drawn(&mut rt, &mut input, &mut words, steps);
                } else {
                    rt.ahead(&mut input);
                }
                ears.hear(&rt, steps);
                log.extend(rt.take_log());
                log.drain(..log.len().saturating_sub(LOG_MOST));
                steps += 1;
                if steps == 1 {
                    going = Instant::now();
                    loading = begun.elapsed();
                }
            }
            logic.extend(states(&rt));
            rt.redraw();
            match &rt.error {
                Some(e) => (Some(e.clone()), Vec::new()),
                None => {
                    let mut f = Frame::new(w, h);
                    rt.render(&mut f);
                    let picture = f.image().to_png();
                    said = words.map_or(Json::Null, |w| w.says());
                    // (last, for it has the game play sounds; and not of one that took all the time there is)
                    if begun.elapsed() < IN_ALL {
                        sound = ears.says(&rt, &scripts);
                    }
                    (None, picture)
                }
            }
        }
    };
    if let Some(empty) = said.get_mut("empty").and_then(Json::as_array_mut).filter(|e| e.is_empty()) {
        *empty = words::elsewhere(&game, &scripts, begun + IN_ALL.saturating_sub(loading * 2) / 2);
    }
    let answer = serde_json::json!({
        "engine": engine,
        "runs": error.is_none(),
        "error": error.unwrap_or_default(),
        "seconds": (steps as f64 / 6.0).round() / 10.0,
        "pressed": pressed.unwrap_or_default(),
        "loading": (loading.as_secs_f64() * 100.0).round() / 100.0,
        "log": last(&without(log, &logic)),
        "logic": logic,
        "sound": sound,
        "words": said,
    });
    Outcome { answer, picture }
}

/// A step with its picture, whose words are read.
fn drawn(rt: &mut Runtime, input: &mut Input, words: &mut Option<words::Words>, step: u32) {
    if let Some(w) = words {
        w.opens(step);
    }
    rt.frame(STEP, input);
    if let Some(w) = words {
        w.looks(rt, step);
    }
}

/// A game may have a script of its own by the name of the Engine's library for pixel games.
const OWN_LIBRARY: &str = "scripts/pixelcore.lua";

/// The scripts of a game, to be read.
fn scripts(game: &MemSource) -> Vec<String> {
    game.0.iter().filter(|(name, _)| name.ends_with(".lua")).map(|(_, data)| String::from_utf8_lossy(data).into_owned()).collect()
}

/// What an AI holds of a game's keys, mouse and gamepads, from step to step.
#[derive(Default)]
struct Held {
    keys: BTreeSet<String>,
    pads: usize,
    /// what it is played on, when that is a phone: which place of its glass a key stands for (`thumbs`), and whether it has
    /// a round stick (`round`)
    phone: Json,
}

impl Held {
    /// From now on exactly this is held (`Run.hold` of the page).
    fn hold(&mut self, input: &mut Input, step: &Json) {
        let mut now: BTreeSet<String> = step["keys"].as_array().into_iter().flatten().filter_map(|k| Some(k.as_str()?.to_string())).collect();
        let number = |v: &Json| v.as_f64().unwrap_or(0.0) as f32;
        let turn = |input: &mut Input, name: &str, on: bool| match (name.contains(':'), on) {
            (true, _) => input.button(name, on),
            (false, true) => input.key_down(name),
            (false, false) => input.key_up(name),
        };
        // ([its number, right, down]; of a move only the two, and the first gamepad's)
        let stick = step["stick"].as_array().map(|s| if s.len() == 3 { (number(&s[0]) as usize, number(&s[1]), number(&s[2])) } else { (1, number(&step["stick"][0]), number(&step["stick"][1])) });
        if self.phone.is_object() {
            now = self.thumbs(input, now, stick.map(|s| (s.1, s.2)));
        }
        for name in self.keys.difference(&now) {
            turn(input, name, false);
        }
        if self.phone.is_null() {
            self.pads = self.pads.max(stick.map_or(0, |s| s.0));
        }
        for n in 1..=self.pads {
            input.pad(n, Some(stick.filter(|s| s.0 == n).map_or((0.0, 0.0), |s| (s.1, s.2))));
        }
        if step["mouse"].is_array() {
            input.mouse = (number(&step["mouse"][0]), number(&step["mouse"][1]));
        }
        for name in now.difference(&self.keys) {
            turn(input, name, true);
        }
        if self.phone.is_object() {
            // (a finger is one of the game's `input.touches()` and its mouse, as in the player)
            input.finger(1, now.contains("mouse:left").then_some(input.mouse));
        }
        self.keys = now;
    }

    /// What of it a thumb can hold on a phone, as the player there gives it to the game (`aim` in player.js): a key without
    /// a place on the glass is not held, and a round stick leans with its directions and holds them where it leans.
    fn thumbs(&self, input: &mut Input, keys: BTreeSet<String>, stick: Option<(f32, f32)>) -> BTreeSet<String> {
        let mut now: BTreeSet<String> = keys.iter().filter_map(|k| Some(self.phone["thumbs"][k].as_str()?.to_string())).collect();
        if self.phone["round"] == true {
            let on = |d: &str| now.contains(d) as i32 as f32;
            let (x, y) = stick.unwrap_or((on("touch:right") - on("touch:left"), on("touch:down") - on("touch:up")));
            // (it leans no further than its rim, and is read there: so the page has it)
            let far = x.hypot(y).max(1.0);
            let (x, y) = (x / far, y / far);
            for (way, name) in [(-x, "touch:left"), (x, "touch:right"), (-y, "touch:up"), (y, "touch:down")] {
                if way > 0.38 {
                    now.insert(name.into());
                }
            }
            input.stick(x, y);
        }
        now
    }
}

/// Plays what is asked for from the game's beginning on, and gives the picture of where that comes to. A step it does not
/// come to, or not to the end of, is one of those left over (`undone`).
pub fn played(mut game: MemSource, ask: &Json, engine: &str) -> Outcome {
    let begun = Instant::now();
    let (mut log, mut steps, mut undone, mut small) = (Vec::new(), 0, 0, None);
    let (mut did, mut eyes) = (Vec::new(), Json::Null);
    let (mut picture, mut quit) = (Vec::new(), false);
    if let Some(day) = ask["day"].as_str() {
        pxs_runtime::day::pretend(day);
    }
    if let Some(head) = ask["phone"]["head"].as_str() {
        begins_with(&mut game, head);
    }
    let (scripts, own_library, mut said) = (scripts(&game), game.0.contains_key(OWN_LIBRARY), Json::Null);
    let mut logic = vec![];
    let error = match Runtime::load_seeded(Rc::new(game), Some(ask["seed"].as_i64().unwrap_or(1))) {
        Err(e) => Some(e),
        Ok(mut rt) => {
            let mut words = words::Words::of(&rt, &scripts, own_library);
            if let Some(save) = ask["save"].as_str() {
                rt.load_save(save);
            }
            let (mut input, mut held) = (Input::default(), Held::default());
            held.pads = ask["pads"].as_u64().unwrap_or(0).min(4) as usize;
            held.phone = ask["phone"].clone();
            input.touch(held.phone["pad"] == true);
            let (w, h, _) = rt.size();
            let on = |rt: &Runtime, steps: u32| rt.error.is_none() && !rt.quit() && steps < PLAYED && begun.elapsed() < PLAYED_IN;
            // (its init and first picture are there before the first key, as they are for whoever plays)
            rt.frame(0.0, &mut input);
            let mut step = |rt: &mut Runtime, input: &mut Input, steps: &mut u32| {
                if *steps < DRAWN || *steps % DRAWN == 0 {
                    drawn(rt, input, &mut words, *steps);
                } else {
                    rt.ahead(input);
                }
                rt.take_sounds();
                hears(rt.take_log(), &mut log, &mut small);
                log.drain(..log.len().saturating_sub(LOG_MOST));
                *steps += 1;
            };
            for s in ask["steps"].as_array().into_iter().flatten() {
                if did.last().is_some_and(|d: &Json| d["error"].is_string()) || !on(&rt, steps) {
                    undone += 1;
                    continue;
                }
                let most = s["steps"].as_u64().unwrap_or(1).min(PLAYED as u64) as u32;
                let Some(name) = s["move"].as_str() else {
                    held.hold(&mut input, s);
                    let mut left = most;
                    while left > 0 && on(&rt, steps) {
                        step(&mut rt, &mut input, &mut steps);
                        left -= 1;
                    }
                    undone += (left > 0) as u32;
                    continue;
                };
                let (mut n, mut over) = (0, None);
                while n < most && on(&rt, steps) {
                    let hands = rt.agent(&serde_json::json!({ "move": name, "with": s["with"], "t": n as f64 / 60.0 }));
                    if hands["over"].is_boolean() || hands["error"].is_string() {
                        over = Some(hands);
                        break;
                    }
                    held.hold(&mut input, &hands);
                    step(&mut rt, &mut input, &mut steps);
                    n += 1;
                }
                held.hold(&mut input, &Json::Null);
                undone += (over.is_none() && n < most) as u32;
                let mut done = serde_json::json!({ "move": name, "seconds": (n as f64 / 6.0).round() / 10.0 });
                match over {
                    Some(o) if o["error"].is_string() => done["error"] = o["error"].clone(),
                    Some(o) => done["said"] = o["said"].clone(),
                    None => done["open"] = true.into(),
                }
                did.push(done);
            }
            if rt.error.is_none() {
                eyes = rt.agent(&serde_json::json!({ "see": true }));
            }
            rt.redraw();
            hears(rt.take_log(), &mut log, &mut small);
            // (played through, it has been where the few keys of a trial start do not lead)
            logic = states(&rt);
            quit = rt.quit();
            said = words.map_or(Json::Null, |w| w.says());
            if rt.error.is_none() {
                let mut f = Frame::new(w, h);
                rt.render(&mut f);
                picture = f.image().to_png();
            }
            rt.error.clone()
        }
    };
    let answer = serde_json::json!({
        "engine": engine,
        "played": true,
        "phone": ask["phone"].is_object(),
        "runs": error.is_none(),
        "error": error.unwrap_or_default(),
        "seconds": (steps as f64 / 6.0).round() / 10.0,
        "undone": undone,
        "quit": quit,
        "did": did,
        "eyes": eyes,
        "log": last(&without(log, &logic)),
        "logic": logic,
        "small": small,
        "words": said,
    });
    Outcome { answer, picture }
}

/// Puts words of the site's before the first of the game's first script, on the same line, so that every line keeps its
/// number (`seeded` of the page).
fn begins_with(game: &mut MemSource, head: &str) {
    let entry = game.0.get("game.json").and_then(|d| serde_json::from_slice::<Json>(d).ok()).and_then(|d| Some(d["entry"].as_str()?.to_string()));
    if let Some(main) = game.0.get_mut(&format!("scripts/{}", entry.as_deref().unwrap_or("main.lua"))) {
        main.splice(0..0, head.bytes());
    }
}

/// What a game printed, but for the lines of those words: they begin with a sign no game prints, and say how small a text
/// it drew.
fn hears(lines: Vec<String>, log: &mut Vec<String>, small: &mut Option<u32>) {
    for l in lines {
        match l.strip_prefix('\u{1}') {
            Some(n) => *small = n.trim().parse().ok().or(*small),
            None => log.push(l),
        }
    }
}

/// What is wrong with the story, every way through it (plot.rs of pxs-deck).
fn story(game: &MemSource) -> Vec<String> {
    pxs_deck::plot::of(&game.0).into_iter().map(|f| format!("story: {f}")).collect()
}

/// What is wrong with the game's states as `logic/game.machine.json` has them, and where the running game left them.
fn states(rt: &Runtime) -> Vec<String> {
    let rules = rt.rules();
    let found: Vec<String> = rules.flaws.into_iter().chain(rules.broken).map(|f| format!("rules: {f}")).collect();
    let more = found.len().saturating_sub(LOGIC_MOST);
    let mut out: Vec<String> = found.into_iter().take(LOGIC_MOST).collect();
    out.extend((more > 0).then(|| format!("rules: and {more} more like these")));
    out
}

/// The log without the lines that say the same.
fn without(log: Vec<String>, logic: &[String]) -> Vec<String> {
    log.into_iter().filter(|l| !logic.iter().any(|f| l.ends_with(f.trim_start_matches("rules: ")))).collect()
}

/// The last lines, none of them endless.
fn last(log: &[String]) -> Vec<String> {
    log[log.len().saturating_sub(LOG_MOST)..].iter().map(|l| l.chars().take(LINE_MOST).collect()).collect()
}

/// Presses what the moment has to press and lets go of it again; what it pressed.
fn press(input: &mut Input, step: u32, (w, h): (u32, u32)) -> Option<&'static str> {
    let (turn, at) = (step / EACH, step % EACH);
    if turn < 2 {
        return None; // (the first second it runs by itself)
    }
    let key = PRESSED[(turn as usize - 2) % PRESSED.len()];
    match (key, at) {
        ("click", 0) => {
            input.mouse = (w as f32 / 2.0, h as f32 / 2.0);
            input.button("mouse:left", true);
        }
        ("click", a) if a == EACH / 3 => input.button("mouse:left", false),
        (k, 0) => input.key_down(k),
        (k, a) if a == EACH / 3 => input.key_up(k),
        _ => return None,
    }
    (at == 0).then_some(key)
}

/// Writes it as the other side reads it.
pub fn tell(to: &mut impl Write, o: &Outcome) -> io::Result<()> {
    writeln!(to, "{}", o.answer)?;
    to.write_all(&o.picture)?;
    to.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(main: &str) -> MemSource {
        let mut g = MemSource::default();
        g.0.insert("game.json".into(), br#"{"name": "T", "width": 160, "height": 90}"#.to_vec());
        g.0.insert("scripts/main.lua".into(), main.into());
        g
    }

    fn tried(main: &str) -> (serde_json::Value, usize) {
        let o = attempt(game(main), "e1");
        (o.answer, o.picture.len())
    }

    #[test]
    fn a_game_that_runs_shows_its_last_picture() {
        let (a, png) = tried("function draw() gfx.clear('#203050') end print('hello')");
        assert_eq!((a["runs"].as_bool(), a["error"].as_str(), a["seconds"].as_f64(), a["engine"].as_str()), (Some(true), Some(""), Some(10.0), Some("e1")));
        assert!(png > 60 && a["log"][0].as_str().unwrap().contains("hello"), "{a}");
    }

    // Where it stops, and what was pressed last: at its start, and in what comes behind its title.
    #[test]
    fn a_game_that_stops_says_where() {
        let (a, png) = tried("local lamp\nfunction draw() gfx.rect(lamp.x, 1, 2, 2, '#fff') end");
        assert!(a["runs"] == false && png == 0 && a["error"].as_str().unwrap().starts_with("scripts/main.lua:2: "), "{a}");
        let (a, _) = tried("local on\nfunction update()\n if input.pressed('start') then on = true end\n if on then on.x = 1 end\nend\nfunction draw() end");
        assert!(a["error"].as_str().unwrap().starts_with("scripts/main.lua:4: ") && a["pressed"] == "enter" && a["seconds"] == 1.0, "{a}");
        let (a, _) = tried("function draw(");
        assert!(a["error"].as_str().unwrap().starts_with("scripts/main.lua:1: "), "{a}");
        let (a, _) = tried("function update() while true do end end");
        assert!(a["error"].as_str().unwrap().contains("too long"), "{a}");
    }

    // What is wrong with the states and the story of a game that runs, once, and not in its log as well.
    #[test]
    fn a_trap_in_the_rules_or_the_story_is_found() {
        let main = "local story = require('recipes.story')
            function init() game.enter('title') end
            function update() if input.pressed('start') then game.enter('shop') print('in the shop') story.open('bell') end end
            function draw() end";
        let mut g = game(main);
        g.0.insert("logic/game.machine.json".into(), br#"{"initial":"title","states":{"title":{"start":"play"},"play":{}}}"#.to_vec());
        g.0.insert("data/story.json".into(), br#"{"quests":[{"id":"bell"}]}"#.to_vec());
        let a = attempt(g, "e1").answer;
        let logic: Vec<&str> = a["logic"].as_array().unwrap().iter().map(|l| l.as_str().unwrap()).collect();
        assert!(logic.len() == 3 && logic[0].starts_with("story: the quest “bell” opens and never ends") && logic[1].contains("“play” is a dead end") && logic[2].contains("from “title” to “shop”"), "{a}");
        assert!(a["runs"] == true && a["log"].as_array().unwrap().iter().all(|l| l == "in the shop"), "{a}");
        assert_eq!(tried("function draw() end").0["logic"], serde_json::json!([]));
    }

    // Everything that is pressed is let go of again, and a click is one in the middle of the picture.
    #[test]
    fn it_presses_and_lets_go() {
        let (a, _) = tried(
            "local n, clicks = 0, 0
             function update()
               for _, k in ipairs{'enter','space','z','x','left','right','up','down'} do if input.pressed('key:' .. k) then n = n + 1 end if input.released('key:' .. k) then n = n - 1 end end
               local x, y, down = input.mouse()
               if input.pressed('mouse:left') and x == 80 and y == 45 then clicks = clicks + 1 end
               print(n .. ' ' .. clicks)
             end
             function draw() end",
        );
        let last = a["log"].as_array().unwrap().last().unwrap().as_str().unwrap().to_string();
        assert!(last.ends_with("0 2") || last.ends_with("1 2"), "{last}");
    }

    #[test]
    fn what_is_no_game_is_refused() {
        let line = |parts: &[(&str, &[u8])]| {
            let mut b = MAGIC.to_vec();
            for (n, d) in parts {
                b.extend((n.len() as u32).to_le_bytes());
                b.extend(n.as_bytes());
                b.extend((d.len() as u32).to_le_bytes());
                b.extend(*d);
            }
            b.extend(0u32.to_le_bytes());
            b
        };
        let good = line(&[("game.json", b"{}"), ("scripts/main.lua", b"")]);
        let (game, asked) = files(&mut &good[..]).unwrap();
        assert!(game.0.len() == 2 && asked.is_none());
        assert!(files(&mut &good[..good.len() - 1]).is_err(), "a line that breaks off");
        assert!(files(&mut &b"GET / HTTP/1.1\r\n"[..]).is_err());
        let mut large = line(&[("a", b"")]);
        large[9..13].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(files(&mut &large[..]).is_err(), "a length nobody sends");
        assert!(files(&mut &line(&[(&"n".repeat(600), b"")])[..]).is_err());
        // one to be played says before its files what
        let asks = |steps: &[u8]| [&PLAYS[..], &(steps.len() as u32).to_le_bytes(), steps, &good[4..]].concat();
        let (game, asked) = files(&mut &asks(br#"{"steps":[]}"#)[..]).unwrap();
        assert!(game.0.len() == 2 && asked.unwrap()["steps"].is_array());
        assert!(files(&mut &asks(b"no")[..]).is_err());
    }

    // What an AI asks for is played as the page plays it: held as long as it says, the mouse where it says, one move of the
    // game's own until that is over, a save and a day it begins with; and the picture is of where that comes to.
    #[test]
    fn what_is_asked_for_is_played() {
        let play = |main: &str, ask: Json| {
            let o = played(game(main), &ask, "e1");
            (o.answer, o.picture)
        };
        let main = "local x, taps, held = 0, 0, 0
             function init() x = save.get('x', 0) end
             game.agent { see = function() return { x = x, taps = taps, held = held, day = game.date } end,
               moves = { walk = function(how, t) if x < how.to then return 'right' end return nil, 'there' end } }
             function update(dt)
               if input.down('right') then x = x + 1 end
               if input.down('key:z') then held = held + 1 end
               local mx, my = input.mouse()
               if input.pressed('mouse:left') and mx == 40 and my == 20 then taps = taps + 1 end
             end
             function draw() gfx.clear('#000000') gfx.rect(x, 0, 1, 1, '#ffffff') end";
        let tap = serde_json::json!({ "keys": ["mouse:left"], "mouse": [40, 20], "steps": 3 });
        let (a, png) = play(main, serde_json::json!({ "steps": [tap, { "steps": 3 }, tap, { "steps": 3 }, tap, { "keys": ["z"], "steps": 30 }, { "move": "walk", "with": { "to": 25 }, "steps": 600 }], "save": "{\"x\": 5}", "day": "2026-12-27" }));
        assert_eq!(a["eyes"]["sees"], serde_json::json!({ "x": 25, "taps": 3, "held": 30, "day": "2026-12-27" }), "{a}");
        assert!(a["played"] == true && a["runs"] == true && a["undone"] == 0 && a["did"][0]["said"] == "there" && !png.is_empty(), "{a}");
        // the same steps are the same picture, and others are another
        assert_eq!(play(main, serde_json::json!({ "steps": [{ "keys": ["right"], "steps": 9 }] })).1, play(main, serde_json::json!({ "steps": [{ "keys": ["right"], "steps": 9 }] })).1);
        assert_ne!(play(main, serde_json::json!({ "steps": [{ "keys": ["right"], "steps": 9 }] })).1, play(main, serde_json::json!({ "steps": [{ "keys": ["right"], "steps": 19 }] })).1);
        // nothing asked for: its first picture. A move it does not have, an error and too long a wish say so
        let (a, png) = play(main, serde_json::json!({}));
        assert!(a["runs"] == true && a["seconds"] == 0.0 && !png.is_empty(), "{a}");
        let (a, _) = play(main, serde_json::json!({ "steps": [{ "move": "fly", "steps": 60 }, { "steps": 60 }] }));
        assert!(a["did"][0]["error"].as_str().unwrap().contains("no move") && a["undone"] == 1, "{a}");
        let (a, png) = play("function update() if input.down('key:z') then nothing.x = 1 end end", serde_json::json!({ "steps": [{ "steps": 5 }, { "keys": ["z"], "steps": 5 }, { "steps": 5 }] }));
        assert!(a["runs"] == false && a["error"].as_str().unwrap().starts_with("scripts/main.lua:1: ") && a["undone"] == 2 && png.is_empty(), "{a}");
        let (a, _) = play(main, serde_json::json!({ "steps": [{ "steps": 3000 }, { "steps": 3000 }] }));
        assert!(a["seconds"] == 60.0 && a["undone"] == 1, "{a}");
    }

    // On a phone the game hears of its glass: a key stands for the place a thumb has for it, one without a place is not
    // held, a tap is a finger too, and words of the site's before the game's own say how small it writes.
    #[test]
    fn a_phone_has_thumbs() {
        let play = |round: bool, steps: Json| {
            let main = "local held, taps, far = 0, 0, 0
             game.agent { see = function() local x, y = input.stick() return { a = input.name('action'), held = held, taps = taps, far = far } end,
               moves = { leap = function(how, t) if t < 0.1 then return 'space', 'q' end end } }
             function update()
               if input.down('touch:a') then held = held + 1 end
               if input.down('key:q') then held = held + 1000 end
               if #input.touches() == 1 and input.pressed('mouse:left') then taps = taps + 1 end
               if input.down('right') then local x = input.stick() far = x end
             end
             function draw() gfx.text(1, 1, 'Go') end";
            let ask = serde_json::json!({ "phone": { "pad": true, "round": round, "head": "print('\\0015') ", "thumbs": { "space": "touch:a", "touch:right": "touch:right", "mouse:left": "mouse:left" } }, "steps": steps });
            played(game(main), &ask, "e1").answer
        };
        let a = play(false, serde_json::json!([{ "move": "leap", "steps": 60 }, { "keys": ["mouse:left"], "mouse": [9, 9], "steps": 3 }, { "steps": 3 }]));
        assert_eq!(a["eyes"]["sees"], serde_json::json!({ "a": "A", "held": 6, "taps": 1, "far": 0 }), "{a}");
        assert!(a["small"] == 5 && a["log"] == serde_json::json!([]), "{a}");
        let a = play(true, serde_json::json!([{ "stick": [1, 0.5, 0], "steps": 3 }]));
        assert_eq!(a["eyes"]["sees"]["far"], 0.5, "{a}");
        let a = play(true, serde_json::json!([{ "keys": ["touch:right"], "steps": 3 }]));
        assert_eq!(a["eyes"]["sees"]["far"], 1, "{a}");
    }
}
