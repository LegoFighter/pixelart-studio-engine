//! The way to a game's preview (`card.preview` of game.json): one run from the start with its inputs, and the few
//! seconds of it that show what one does in the game. It is written like the way to the cover (`card.shot`), by
//! whoever writes the game. `Preview::read` takes nothing that would not play as it stands and says what is wrong in
//! words that name the part; `play` runs a game that way without a window and hands out every picture of the cuts.

use crate::input::BUTTONS;
use crate::{Frame, GameDef, Input, Runtime, ShotKey, Source};
use serde_json::{Map, Value};
use std::rc::Rc;

/// One run of a game from its first step, and the parts of it that are shown.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Preview {
    /// what is held from one step to another: a key by its name, or a button of the mouse or of a touch screen
    pub keys: Vec<ShotKey>,
    /// where the mouse is, in the game's pixels, at these steps; between two of them it moves in a straight line
    pub mouse: Vec<(u32, i32, i32)>,
    /// the cuts, first step and last step (not in it), one after the other
    pub cuts: Vec<(u32, u32)>,
}

/// The keys that have a name of more than one character. (Every other key is named by what it types.)
pub const NAMED: [&str; 13] = ["left", "right", "up", "down", "space", "enter", "escape", "backspace", "tab", "shift", "ctrl", "alt", "delete"];

/// Whether a run can hold this: a key by the Engine's name of it, or a button that is no key.
pub fn key_ok(name: &str) -> bool {
    let mut chars = name.chars();
    let one = matches!((chars.next(), chars.next()), (Some(c), None) if c.is_ascii_lowercase() || c.is_ascii_digit() || ",.-+#/;'".contains(c));
    one || NAMED.contains(&name) || BUTTONS.contains(&name)
}

impl Preview {
    /// How many cuts there are at most, and how many steps (1/60 s) one of them has.
    pub const CUTS: usize = 5;
    pub const SHORTEST: u32 = 60;
    pub const LONGEST: u32 = 240;
    /// all cuts together: fifteen seconds
    pub const ALL: u32 = 900;
    /// the step the last cut ends by: the run is at most a minute long
    pub const LAST: u32 = 3600;
    pub const KEYS: usize = 400;
    pub const MOUSE: usize = 400;

    /// Reads `card.preview`: `{"keys": [{"key", "from", "to"}], "cuts": [{"from", "to"}]}`, for a game played with
    /// the mouse also `"mouse": [[step, x, y]]`. Nothing else may stand in it, so a misspelt part is said and not
    /// passed over. `w`, `h`: the game's picture, for the mouse.
    pub fn read(v: &Value, w: u32, h: u32) -> Result<Preview, String> {
        let o = v.as_object().ok_or("card.preview is an object: keys and cuts")?;
        only(o, "card.preview", &["keys", "cuts", "mouse"])?;
        let list = |name: &str, most: usize| match o.get(name) {
            None => Ok([].as_slice()),
            Some(Value::Array(a)) if a.len() <= most => Ok(a.as_slice()),
            Some(_) => Err(format!("card.preview.{name} is a list of at most {most}")),
        };
        let mut p = Preview::default();
        for (i, c) in list("cuts", Preview::CUTS)?.iter().enumerate() {
            let at = format!("card.preview.cuts[{i}]");
            let (from, to) = span(c, &at, &["from", "to"])?;
            if !(Preview::SHORTEST..=Preview::LONGEST).contains(&(to - from)) {
                return Err(format!("{at} is {} steps long; a cut has {} to {} (1 to 4 seconds)", to - from, Preview::SHORTEST, Preview::LONGEST));
            }
            if p.cuts.last().is_some_and(|l| l.1 > from) {
                return Err(format!("{at} begins before the one before it ends: the cuts follow each other in the run"));
            }
            p.cuts.push((from, to));
        }
        if p.cuts.is_empty() {
            return Err(format!("card.preview.cuts names one to {} cuts of the run, each {{\"from\", \"to\"}} in steps", Preview::CUTS));
        }
        if p.length() > Preview::ALL {
            return Err(format!("card.preview.cuts come to {} steps; all together have at most {} (15 seconds)", p.length(), Preview::ALL));
        }
        let end = p.end();
        for (i, k) in list("keys", Preview::KEYS)?.iter().enumerate() {
            let at = format!("card.preview.keys[{i}]");
            let (from, to) = span(k, &at, &["key", "from", "to"])?;
            let key = k.get("key").and_then(Value::as_str).unwrap_or("").to_string();
            if !key_ok(&key) {
                return Err(format!("{at}: \"{}\" is no key the Engine names (left, right, up, down, space, enter, shift, a letter, a digit, mouse:left, touch:a …)", key.chars().take(20).collect::<String>()));
            }
            if from >= end {
                return Err(format!("{at} is pressed at step {from}, after the last cut ended ({end})"));
            }
            p.keys.push(ShotKey { key, from, to });
        }
        for (i, m) in list("mouse", Preview::MOUSE)?.iter().enumerate() {
            let at = format!("card.preview.mouse[{i}]");
            let n: Option<Vec<i64>> = m.as_array().filter(|a| a.len() == 3).map(|a| a.iter().filter_map(Value::as_i64).collect());
            let Some([step, x, y]) = n.as_deref() else { return Err(format!("{at} is [step, x, y], three whole numbers")) };
            if !(0..=Preview::LAST as i64).contains(step) || !(0..w as i64).contains(x) || !(0..h as i64).contains(y) {
                return Err(format!("{at}: the step is 0 to {}, the place inside the picture ({w} by {h})", Preview::LAST));
            }
            if p.mouse.last().is_some_and(|l| l.0 as i64 >= *step) {
                return Err(format!("{at}: the steps go up from one place to the next"));
            }
            p.mouse.push((*step as u32, *x as i32, *y as i32));
        }
        if p.mouse.is_empty() && p.keys.iter().any(|k| k.key.starts_with("mouse:")) {
            return Err("card.preview.keys holds a button of the mouse, and card.preview.mouse does not say where the mouse is".into());
        }
        Ok(p)
    }

    /// All cuts together, in steps.
    pub fn length(&self) -> u32 {
        self.cuts.iter().map(|c| c.1 - c.0).sum()
    }

    /// The step the run ends at.
    pub fn end(&self) -> u32 {
        self.cuts.iter().map(|c| c.1).max().unwrap_or(0)
    }

    /// Presses and lets go what this step begins and ends, and moves the mouse.
    pub fn feed(&self, step: u32, input: &mut Input) {
        // (what lets go first: a key tapped again right after is down again in this step)
        for k in self.keys.iter().filter(|k| k.to == step) {
            press(input, &k.key, false);
        }
        for k in self.keys.iter().filter(|k| k.from == step) {
            press(input, &k.key, true);
        }
        if let Some((x, y)) = self.mouse_at(step) {
            input.mouse = (x, y);
        }
    }

    /// Where the mouse is at a step: on the line between the two places around it.
    pub fn mouse_at(&self, step: u32) -> Option<(f32, f32)> {
        let next = self.mouse.iter().position(|m| m.0 > step);
        match next {
            Some(0) => None,
            None => self.mouse.last().map(|m| (m.1 as f32, m.2 as f32)),
            Some(i) => {
                let (a, b) = (self.mouse[i - 1], self.mouse[i]);
                let t = (step - a.0) as f32 / (b.0 - a.0) as f32;
                Some((a.1 as f32 + (b.1 - a.1) as f32 * t, a.2 as f32 + (b.2 - a.2) as f32 * t))
            }
        }
    }
}

/// A key or a button by its name, down or up.
pub fn press(input: &mut Input, name: &str, down: bool) {
    match (BUTTONS.contains(&name), down) {
        (true, _) => input.button(name, down),
        (false, true) => input.key_down(name),
        (false, false) => input.key_up(name),
    }
}

/// What is held now, by the names a run writes it with: the keys, and the buttons that are no keys.
pub fn held(input: &Input) -> impl Iterator<Item = &str> {
    input.down.iter().filter_map(|n| n.strip_prefix("key:").or_else(|| BUTTONS.contains(&n.as_str()).then_some(n.as_str())))
}

/// Nothing but these parts stands in an object.
fn only(o: &Map<String, Value>, at: &str, parts: &[&str]) -> Result<(), String> {
    match o.keys().find(|k| !parts.contains(&k.as_str())) {
        Some(k) => Err(format!("{at} has no part \"{}\": it has {}", k.chars().take(40).collect::<String>(), parts.join(", "))),
        None => Ok(()),
    }
}

/// `from` and `to` of a key or a cut: whole steps of the run, the second after the first.
fn span(v: &Value, at: &str, parts: &[&str]) -> Result<(u32, u32), String> {
    let o = v.as_object().ok_or_else(|| format!("{at} is an object: {}", parts.join(", ")))?;
    only(o, at, parts)?;
    let step = |name: &str| o.get(name).and_then(Value::as_u64).filter(|n| *n <= Preview::LAST as u64).map(|n| n as u32).ok_or_else(|| format!("{at}.{name} is a step of the run, a whole number from 0 to {}", Preview::LAST));
    let (from, to) = (step("from")?, step("to")?);
    if to <= from { Err(format!("{at} ends ({to}) before it begins ({from})")) } else { Ok((from, to)) }
}

impl GameDef {
    /// The card's way to the preview: none when the card names none, else the run, or why it does not hold.
    pub fn preview(&self) -> Option<Result<Preview, String>> {
        self.card.as_ref()?.get("preview").filter(|v| !v.is_null()).map(|v| Preview::read(v, self.width, self.height))
    }
}

/// One picture of a cut as `play` hands it out.
pub struct Moment<'a> {
    pub step: u32,
    pub cut: usize,
    pub picture: &'a Frame,
    pub input: &'a Input,
    /// whether the run says where the mouse is
    pub mouse: bool,
    /// how many sounds this step played
    pub sounds: usize,
}

/// How a run begins: what `math.random` starts with, and what the game had saved.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Start {
    pub seed: i64,
    pub save: Option<String>,
}

/// Runs a game as `p` says, without a window and without sound, and hands out the picture after every step of the
/// cuts. It ends early, with what was handed out, when `each` says so; a game that does not load, stops with an error
/// or quits on the way is said. The run is the same every time: `math.random` starts with the same number.
pub fn play(src: Rc<dyn Source>, p: &Preview, each: impl FnMut(Moment) -> bool) -> Result<(), String> {
    let feed = |step: u32, input: &mut Input| {
        p.feed(step, input);
        true
    };
    run(src, &Start::default(), &p.cuts, !p.mouse.is_empty(), feed, each)
}

/// Runs a game from `start` to the end of the last cut: `feed` gives each step its inputs (false: stop here), `each`
/// gets the picture after every step of the cuts (false: stop here). `mouse`: the inputs say where the mouse is.
pub fn run(src: Rc<dyn Source>, start: &Start, cuts: &[(u32, u32)], mouse: bool, mut feed: impl FnMut(u32, &mut Input) -> bool, mut each: impl FnMut(Moment) -> bool) -> Result<(), String> {
    let mut rt = Runtime::load_seeded(src, Some(start.seed))?;
    if let Some(text) = &start.save {
        rt.load_save(text);
    }
    let (w, h, _) = rt.size();
    let (mut frame, mut input) = (Frame::new(w, h), Input::default());
    for step in 0..cuts.iter().map(|c| c.1).max().unwrap_or(0) {
        if !feed(step, &mut input) {
            return Ok(());
        }
        rt.frame(crate::runtime::STEP, &mut input);
        let sounds = rt.take_sounds().len();
        rt.take_log();
        rt.take_save();
        if let Some(e) = &rt.error {
            return Err(format!("the game stopped at step {step} of its preview: {e}"));
        }
        if rt.quit() {
            return Err(format!("the game quit at step {step} of its preview"));
        }
        if let Some(cut) = cuts.iter().position(|c| (c.0..c.1).contains(&step)) {
            rt.render(&mut frame);
            if !each(Moment { step, cut, picture: &frame, input: &input, mouse, sounds }) {
                return Ok(());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MemSource;
    use serde_json::json;

    fn read(v: Value) -> Result<Preview, String> {
        Preview::read(&v, 64, 32)
    }

    #[test]
    fn a_preview_is_read_as_it_is_written() {
        let p = read(json!({ "keys": [{ "key": "right", "from": 0, "to": 90 }, { "key": "mouse:left", "from": 20, "to": 30 }], "mouse": [[0, 0, 0], [10, 20, 10]], "cuts": [{ "from": 30, "to": 130 }, { "from": 130, "to": 200 }] })).unwrap();
        assert_eq!((p.keys.len(), p.length(), p.end()), (2, 170, 200));
        assert_eq!((p.mouse_at(5), p.mouse_at(10), p.mouse_at(300)), (Some((10.0, 5.0)), Some((20.0, 10.0)), Some((20.0, 10.0))));
        // (it is the card's, beside the way to the cover, and a card may be without one)
        let def = |card: Value| serde_json::from_value::<GameDef>(json!({ "name": "T", "width": 64, "height": 32, "card": card })).unwrap();
        assert!(def(json!({ "preview": { "cuts": [{ "from": 0, "to": 60 }] } })).preview().unwrap().is_ok());
        assert!(def(json!({ "category": "action" })).preview().is_none() && def(json!({ "preview": null })).preview().is_none());
        assert!(def(json!({ "preview": 3 })).preview().unwrap().is_err());
    }

    #[test]
    fn what_does_not_hold_is_said_by_its_part() {
        let cuts = json!([{ "from": 0, "to": 100 }]);
        for (bad, part) in [
            (json!([]), "card.preview is an object"),
            (json!({ "windows": cuts }), "no part \"windows\""),
            (json!({}), "cuts names one to 5"),
            (json!({ "cuts": [] }), "cuts names one to 5"),
            (json!({ "cuts": [1, 2, 3, 4, 5, 6] }), "a list of at most 5"),
            (json!({ "cuts": [[0, 100]] }), "cuts[0] is an object"),
            (json!({ "cuts": [{ "from": 0, "to": 59 }] }), "59 steps long"),
            (json!({ "cuts": [{ "from": 0, "to": 241 }] }), "241 steps long"),
            (json!({ "cuts": [{ "from": 100, "to": 100 }] }), "ends (100) before it begins (100)"),
            (json!({ "cuts": [{ "from": -1, "to": 100 }] }), "cuts[0].from"),
            (json!({ "cuts": [{ "from": 0.5, "to": 100 }] }), "cuts[0].from"),
            (json!({ "cuts": [{ "from": 3500, "to": 3601 }] }), "cuts[0].to"),
            (json!({ "cuts": [{ "from": 0, "to": 100, "at": 3 }] }), "cuts[0] has no part \"at\""),
            (json!({ "cuts": [{ "from": 100, "to": 200 }, { "from": 199, "to": 300 }] }), "cuts[1] begins before"),
            (json!({ "cuts": [{ "from": 0, "to": 240 }, { "from": 240, "to": 480 }, { "from": 480, "to": 720 }, { "from": 720, "to": 901 }] }), "come to 901 steps"),
            (json!({ "cuts": cuts, "keys": "right" }), "card.preview.keys is a list"),
            (json!({ "cuts": cuts, "keys": [{ "key": "ArrowRight", "from": 0, "to": 9 }] }), "\"ArrowRight\" is no key"),
            (json!({ "cuts": cuts, "keys": [{ "from": 0, "to": 9 }] }), "keys[0]: \"\" is no key"),
            (json!({ "cuts": cuts, "keys": [{ "key": "x", "from": 9, "to": 9 }] }), "keys[0] ends"),
            (json!({ "cuts": cuts, "keys": [{ "key": "x", "from": 100, "to": 120 }] }), "after the last cut"),
            (json!({ "cuts": cuts, "keys": [{ "key": "mouse:left", "from": 1, "to": 9 }] }), "where the mouse is"),
            (json!({ "cuts": cuts, "mouse": [[0, 64, 0]] }), "mouse[0]: the step"),
            (json!({ "cuts": cuts, "mouse": [[0, 1]] }), "mouse[0] is [step, x, y]"),
            (json!({ "cuts": cuts, "mouse": [[5, 1, 1], [5, 2, 2]] }), "mouse[1]: the steps go up"),
        ] {
            let said = read(bad.clone()).unwrap_err();
            assert!(said.contains(part), "{bad}: {said}");
        }
    }

    // The run is the one the player would see: the keys go down at their steps, the pictures of the cuts come out in
    // order, and a game that stops on the way says so.
    #[test]
    fn a_run_hands_out_the_pictures_of_its_cuts() {
        let game = |lua: &str| -> Rc<dyn Source> {
            Rc::new(MemSource([("game.json".to_string(), br##"{"name":"T","width":8,"height":4,"background":"#000000"}"##.to_vec()), ("scripts/main.lua".to_string(), lua.as_bytes().to_vec())].into()))
        };
        let lua = "n = 0\nfunction update() n = n + 1 end\nfunction draw() if input.down('key:x') then gfx.clear('#ffffff') end end";
        let p = read(json!({ "keys": [{ "key": "x", "from": 70, "to": 75 }], "cuts": [{ "from": 0, "to": 60 }, { "from": 65, "to": 125 }] })).unwrap();
        let mut seen = vec![];
        play(game(lua), &p, |m| {
            seen.push((m.cut, m.picture.px[0] == 0xffffff, held(m.input).count()));
            true
        })
        .unwrap();
        assert_eq!(seen.len(), 120);
        assert_eq!((seen[59], seen[60], seen[64], seen[65], seen[69], seen[70]), ((0, false, 0), (1, false, 0), (1, false, 0), (1, true, 1), (1, true, 1), (1, false, 0)));
        let mut n = 0;
        play(game(lua), &p, |_| {
            n += 1;
            n < 7
        })
        .unwrap();
        assert_eq!(n, 7, "it ends when it is told to");
        // (what the game rolls is the same in every run)
        let dice = || {
            let mut seen = vec![];
            play(game("c = 0\nfunction update() c = math.random(0, 255) end\nfunction draw() gfx.clear(string.format('#%02x0000', c)) end"), &p, |m| {
                seen.push(m.picture.px[0]);
                true
            })
            .unwrap();
            seen
        };
        assert_eq!(dice(), dice());
        assert!(play(game("function update() error('oh no') end"), &p, |_| true).unwrap_err().contains("oh no"));
    }
}
