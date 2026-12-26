//! What the player presses. The host fills it in each frame with names: the game's buttons ("left", "right", "up",
//! "down", "action", "back", "start"), every physical key as "key:<name>" ("key:w", "key:space", "key:f1"), and the
//! buttons that are no keys under names of their own: the mouse's ("mouse:left", "mouse:right", "mouse:middle"), the two
//! a touch screen shows ("touch:a", "touch:b") and those of up to four gamepads ("pad1:a", "pad2:left").

use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Default, Clone, Debug)]
pub struct Input {
    pub down: HashSet<String>,
    pub pressed: HashSet<String>,
    /// what went up since the last step: a key, and a button once no other held key stands for it
    pub released: HashSet<String>,
    pub mouse: (f32, f32),
    pub mouse_down: bool,
    /// how a thumb holds the round stick of a touch screen: each way from -1 to 1 (right and down are more), and
    /// (0, 0) while nobody does (set with `Input::stick`, read with `Input::lean`)
    pub stick: (f32, f32),
    /// the fingers on the picture, in the order they came: which one, and where it is in the game's own pixels (set
    /// with `Input::finger`). The first of them is the mouse as well
    pub touches: Vec<(i32, f32, f32)>,
    /// how far the wheel was turned since the last step, in notches; away from the hand is more
    pub wheel: f32,
    /// what was typed since the last step, as it was written: large letters, signs, and a key that is held again and again
    pub typed: String,
    /// the gamepads by their numbers: how each one's stick leans; none: it is not there (set with `Input::pad`)
    pub pads: [Option<(f32, f32)>; PADS],
    /// what the player made of the keys and buttons (`Runtime::frame` sets it from the game's save)
    pub binds: Binds,
    /// what the runtime keeps for itself
    pub own: Own,
}

/// What `Input` needs to know from step to step to say what is down.
#[derive(Default, Clone, Debug)]
pub struct Own {
    /// the game tells the gamepads apart (`Runtime::pads_apart`): only the first one's buttons are keys too
    pub(crate) apart: bool,
    /// what went down since the last step as the hand pressed it, before `binds`: for the window that assigns keys
    pub(crate) hands: Vec<Hand>,
    /// the last thing pressed was a gamepad's
    pub(crate) by_pad: bool,
    /// a touch screen shows its two buttons now (`Input::touch`)
    pub(crate) touch: bool,
    /// who holds each key: the keyboard (1), the gamepads (2, 4, 8, 16) and what lies on the glass (32)
    held_by: HashMap<String, u8>,
    /// the buttons held on each gamepad, by their own names
    pad_held: [Vec<&'static str>; PADS],
}

/// One press as it came from the hand.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Hand {
    Key(String),
    Pad(&'static str),
    /// a gamepad's stick was pushed that way
    Stick(&'static str),
    /// the pad or a button of a touch screen, by the key it is
    Glass(&'static str),
}

/// What lies on the glass of a touch screen, and the key each is.
const GLASS: [(&str, &str); 6] = [("touch:a", "space"), ("touch:b", "escape"), ("touch:left", "left"), ("touch:right", "right"), ("touch:up", "up"), ("touch:down", "down")];

/// What the player's keys and buttons stand for, where that is another one than their own: "j" for "space" says that J
/// does what Space does. Whoever gives a key a new meaning takes it from the one that had it, and that one gets the
/// other's: so no key is ever left without a meaning. A gamepad's button may stand for a key as well ("key:i"), and one
/// that no button had before leaves what the button did without any: the window shows a dash there.
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Binds {
    keys: BTreeMap<String, String>,
    pad: BTreeMap<String, String>,
    /// what the gamepad's buttons are in this game before the player gives them anything ("pad" in game.json's controls)
    pub(crate) game: BTreeMap<String, String>,
}

impl Binds {
    fn side(&self, pad: bool) -> &BTreeMap<String, String> {
        if pad { &self.pad } else { &self.keys }
    }

    /// The same for a game that gives out the gamepad's buttons itself (controls.rs).
    pub(crate) fn of(self, game: BTreeMap<String, String>) -> Binds {
        Binds { game, ..self }
    }

    /// What this key or button stands for.
    pub fn means<'a>(&'a self, pad: bool, hand: &'a str) -> &'a str {
        self.side(pad).get(hand).map_or_else(|| self.first(pad, hand), |m| m)
    }

    /// What it stands for as long as the player has given it nothing.
    fn first<'a>(&'a self, pad: bool, hand: &'a str) -> &'a str {
        self.game.get(hand).filter(|_| pad).map_or(hand, |m| m)
    }

    /// The key or button that stands for this; none: no button does.
    pub fn held_as<'a>(&'a self, pad: bool, meaning: &'a str) -> Option<&'a str> {
        let map = self.side(pad);
        let game = self.game.iter().filter(|(h, _)| pad && !map.contains_key(*h));
        match map.iter().chain(game).find(|(_, m)| *m == meaning) {
            Some((hand, _)) => Some(hand),
            None => (!map.contains_key(meaning) && (!pad || PAD.contains(&meaning) && !self.game.contains_key(meaning))).then_some(meaning),
        }
    }

    /// From now on `hand` stands for `meaning`, and what stood for that before for what `hand` did.
    pub fn give(&mut self, pad: bool, hand: &str, meaning: &str) {
        let (was, other) = (self.means(pad, hand).to_string(), self.held_as(pad, meaning).map(str::to_string));
        for (h, m) in [(Some(hand.to_string()), meaning.to_string()), (other.filter(|o| o != hand), was)] {
            let Some(h) = h else { continue };
            let own = self.first(pad, &h) == m;
            let map = if pad { &mut self.pad } else { &mut self.keys };
            if own { map.remove(&h) } else { map.insert(h, m) };
        }
    }

    pub fn none(&self) -> bool {
        self.keys.is_empty() && self.pad.is_empty()
    }

    pub(crate) fn to_json(&self) -> serde_json::Value {
        serde_json::json!({ "keys": self.keys, "pad": self.pad })
    }

    /// What `to_json` gave; what does not hold together (two keys for one meaning, a key there is not) is left out whole.
    pub(crate) fn from_json(v: &serde_json::Value) -> Binds {
        let read = |side: &str, good: &dyn Fn(&str, &str) -> bool| -> BTreeMap<String, String> {
            let Some(map) = v.get(side).and_then(|m| serde_json::from_value::<BTreeMap<String, String>>(m.clone()).ok()) else { return BTreeMap::new() };
            let one_each = map.values().collect::<HashSet<_>>().len() == map.len();
            if one_each && map.len() <= 100 && map.iter().all(|(h, m)| good(h, m)) { map } else { BTreeMap::new() }
        };
        let key = |k: &str| is_name(&format!("key:{k}"));
        Binds { keys: read("keys", &|h, m| key(h) && key(m)), pad: read("pad", &|h, m| PAD.contains(&h) && (PAD.contains(&m) || m.starts_with("key:") && is_name(m))), ..Default::default() }
    }
}

/// The key a gamepad's button is as well, so that every game that is played with keys is played with a gamepad.
pub fn key_of_pad(button: &str) -> &str {
    match button {
        "a" => "space",
        "b" => "x",
        "x" => "z",
        "y" => "c",
        "l" => "tab",
        "r" => "shift",
        "lt" => "q",
        "rt" => "e",
        "select" => "escape",
        "start" => "enter",
        other => other.strip_prefix("key:").unwrap_or(other), // (the cross; a key the player gave it)
    }
}

/// A worn stick never comes back to the middle: this near it, it rests; and this far out it is all the way.
const STILL: f32 = 0.28;
const FAR: f32 = 0.95;
/// From here on a stick is pushed that way, as the cross is.
const PUSHED: f32 = 0.45;

/// The game's buttons a physical key stands for (arrows and WASD move, Z/Space/Enter act, X/Escape go back).
pub fn buttons_of(key: &str) -> &'static [&'static str] {
    match key {
        "left" | "a" => &["left"],
        "right" | "d" => &["right"],
        "up" | "w" => &["up"],
        "down" | "s" => &["down"],
        "z" | "space" => &["action"],
        "enter" => &["action", "start"],
        "x" | "escape" | "backspace" => &["back"],
        _ => &[],
    }
}

/// The buttons that are no keys, by the names a game asks for them with (`Input::button`).
pub const BUTTONS: [&str; 5] = ["mouse:left", "mouse:right", "mouse:middle", "touch:a", "touch:b"];

/// The buttons of a gamepad, "pad1:a" for the first one's: the lower, right, left and upper one, the shoulders and the
/// triggers, the two in the middle, and the cross (the stick held far stands for it too).
pub const PAD: [&str; 14] = ["a", "b", "x", "y", "l", "r", "lt", "rt", "select", "start", "up", "down", "left", "right"];
/// How many gamepads there are at most.
pub const PADS: usize = 4;
const PAD_NAMES: [&str; PADS] = ["pad1:", "pad2:", "pad3:", "pad4:"];

/// Whether a key or a button can have this name. ("key:Q" and "key:Space" can not: the names of keys are small.)
pub fn is_name(name: &str) -> bool {
    match name.split_once(':') {
        None => matches!(name, "left" | "right" | "up" | "down" | "action" | "back" | "start" | "any"),
        Some(("key", k)) => {
            let one = k.chars().count() == 1 && k.chars().all(|c| c.to_lowercase().eq([c]) && !c.is_whitespace());
            let far = k.strip_prefix('f').is_some_and(|n| n.parse::<u8>().is_ok());
            one || far || matches!(k, "left" | "right" | "up" | "down" | "space" | "enter" | "escape" | "backspace" | "tab" | "shift" | "ctrl")
        }
        Some((pad, b)) if pad.starts_with("pad") => pad[3..].parse::<usize>().is_ok_and(|n| (1..=PADS).contains(&n)) && PAD.contains(&b),
        _ => BUTTONS.contains(&name),
    }
}

/// The most letters one step takes, and the most notches.
const TYPED: usize = 64;
const TURNED: f32 = 100.0;

/// No hand has more, and no page can make the list longer.
pub const FINGERS: usize = 10;

impl Input {
    /// A physical key went down (once per press).
    pub fn key_down(&mut self, key: &str) {
        let key = key.to_ascii_lowercase();
        self.own.by_pad = false;
        self.hand(Hand::Key(key.clone()));
        self.hold(self.binds.means(false, &key).to_string(), 1, true);
    }

    pub fn key_up(&mut self, key: &str) {
        let key = key.to_ascii_lowercase();
        self.hold(self.binds.means(false, &key).to_string(), 1, false);
    }

    /// F1 (unless that key is the game's), or Select and Start together on a gamepad.
    pub(crate) fn asks_for_window(&self, f1: bool) -> bool {
        f1 && self.own.hands.contains(&Hand::Key("f1".into())) || self.own.hands.iter().any(|h| matches!(h, Hand::Pad("select" | "start"))) && self.own.pad_held.iter().any(|p| p.contains(&"select") && p.contains(&"start"))
    }

    fn hand(&mut self, h: Hand) {
        if self.own.hands.len() < 32 {
            self.own.hands.push(h);
        }
    }

    /// The keyboard or a gamepad (`who`) holds the key that means this, or lets go of it. It is down as long as one of
    /// them holds it.
    fn hold(&mut self, key: String, who: u8, down: bool) {
        let by = self.own.held_by.get(&key).copied().unwrap_or(0);
        let now = if down { by | who } else { by & !who };
        if now == by {
            return;
        }
        if now == 0 {
            self.own.held_by.remove(&key);
        } else {
            self.own.held_by.insert(key.clone(), now);
        }
        let name = format!("key:{key}");
        if down && by == 0 {
            for n in std::iter::once(name).chain(buttons_of(&key).iter().map(|s| s.to_string())) {
                if self.down.insert(n.clone()) {
                    self.pressed.insert(n);
                }
            }
        } else if now == 0 {
            if self.down.remove(&name) {
                self.released.insert(name);
            }
            for b in buttons_of(&key) {
                // (a button stays down while another key that means it is held)
                let held = self.down.iter().any(|d| d.strip_prefix("key:").is_some_and(|k| buttons_of(k).contains(b)));
                if !held && self.down.remove(*b) {
                    self.released.insert(b.to_string());
                }
            }
        }
    }

    /// A button that is no key went down or up: one of the mouse ("mouse:left", "mouse:right", "mouse:middle"; a
    /// finger on the picture is the left one) or one of the two a touch screen shows ("touch:a", "touch:b"). It is
    /// an input like a key, under that name: held, pressed in exactly one step (a click shorter than a step
    /// included) and released in one. Those of the touch screen hold a key as well, A the space bar and B Escape, and its pad
    /// ("touch:left", …) the arrows. The left button of the mouse is also `mouse_down`, the third value of
    /// `input.mouse()`. Another name is no button, and nothing happens.
    pub fn button(&mut self, name: &str, down: bool) {
        if let Some((pad, b)) = name.split_once(':').filter(|(p, _)| p.starts_with("pad")) {
            return self.pad_button(pad[3..].parse().unwrap_or(0), b, down);
        }
        if BUTTONS.contains(&name) {
            self.set(name, down);
        }
        // (they are where they are, whatever the player made of the keys of a keyboard)
        if let Some((_, key)) = GLASS.iter().find(|(n, _)| *n == name) {
            if down {
                self.own.by_pad = false;
                self.hand(Hand::Glass(key));
            }
            self.hold(key.to_string(), 32, down);
        }
    }

    /// Whether a touch screen shows its two buttons now: A holds the space bar and B Escape, so that is what a game
    /// calls them (`input.name`).
    pub fn touch(&mut self, shown: bool) {
        self.own.touch = shown;
    }

    pub fn touches_shown(&self) -> bool {
        self.own.touch
    }

    fn set(&mut self, name: &str, down: bool) {
        if down {
            if self.down.insert(name.to_string()) {
                self.pressed.insert(name.to_string());
            }
        } else if self.down.remove(name) {
            self.released.insert(name.to_string());
        }
        if name == "mouse:left" {
            self.mouse_down = down;
        }
    }

    /// The round stick of a touch screen leans this far; (0, 0) lets go of it. What is further than 1 from the middle
    /// counts as 1 that way, and what is no number as nothing.
    pub fn stick(&mut self, x: f32, y: f32) {
        let far = x.hypot(y);
        self.stick = if !far.is_finite() { (0.0, 0.0) } else if far > 1.0 { (x / far, y / far) } else { (x, y) };
    }

    /// A finger is on the picture at this place, or left it (None). Its number says which one it is as long as it stays.
    pub fn finger(&mut self, id: i32, at: Option<(f32, f32)>) {
        let known = self.touches.iter().position(|t| t.0 == id);
        match (at.filter(|(x, y)| x.is_finite() && y.is_finite()), known) {
            (Some((x, y)), Some(i)) => self.touches[i] = (id, x, y),
            (Some((x, y)), None) if self.touches.len() < FINGERS => self.touches.push((id, x, y)),
            (None, Some(i)) => {
                self.touches.remove(i);
            }
            _ => {}
        }
    }

    /// The gamepad `n` (from 1) is there and its left stick is this far out, each way -1 to 1 as the device says it, or it
    /// is gone (none: its buttons go up). Any gamepad plays any game: its buttons are keys as well (`key_of_pad`), until
    /// the game wants them apart (`Runtime::pads_apart`); then only the first one's are.
    pub fn pad(&mut self, n: usize, at: Option<(f32, f32)>) {
        let Some(i) = n.checked_sub(1).filter(|i| *i < PADS) else { return };
        self.pads[i] = at.map(|(x, y)| {
            let far = x.hypot(y);
            if !far.is_finite() || far <= STILL {
                return (0.0, 0.0);
            }
            let by = ((far - STILL) / (FAR - STILL)).min(1.0) / far;
            (x * by, y * by)
        });
        if at.is_none() {
            self.own.pad_held[i].clear();
        }
        self.pads_now();
    }

    /// A button of the gamepad `n` went down or up, by its name in `PAD`.
    pub fn pad_button(&mut self, n: usize, button: &str, down: bool) {
        let (Some(i), Some(b)) = (n.checked_sub(1).filter(|i| *i < PADS), PAD.iter().find(|b| **b == button)) else { return };
        self.pads[i].get_or_insert((0.0, 0.0));
        let had = self.own.pad_held[i].contains(b);
        if down && !had {
            self.own.pad_held[i].push(b);
            self.own.by_pad = true;
            self.hand(Hand::Pad(b));
            // (it may go up again before anyone looks: it was pressed all the same)
            self.pads_now();
        } else if !down && had {
            self.own.pad_held[i].retain(|h| h != b);
            self.pads_now();
        }
    }

    /// What the gamepads hold becomes what the game is told: "pad1:a" and the keys the buttons stand for. (`Runtime::frame`
    /// asks for it too: the game may want them apart from now on.)
    pub(crate) fn pads_now(&mut self) {
        for i in 0..PADS {
            let who = 2 << i;
            if self.pads[i].is_none() && !self.own.held_by.values().any(|by| by & who != 0) && !self.down.iter().any(|d| d.starts_with(PAD_NAMES[i])) {
                continue;
            }
            let mut on: Vec<String> = self.own.pad_held[i].iter().map(|b| self.binds.means(true, b).to_string()).collect();
            let (x, y) = self.pads[i].unwrap_or_default();
            for (way, is) in [("left", x < -PUSHED), ("right", x > PUSHED), ("up", y < -PUSHED), ("down", y > PUSHED)] {
                if is {
                    if !self.down.contains(&format!("{}{way}", PAD_NAMES[i])) {
                        self.own.by_pad = true;
                        self.hand(Hand::Stick(way));
                    }
                    on.push(way.to_string());
                }
            }
            for b in PAD {
                let name = format!("{}{b}", PAD_NAMES[i]);
                let is = on.iter().any(|o| o == b);
                if self.down.contains(&name) != is {
                    self.set(&name, is);
                }
            }
            let keys: HashSet<&str> = if i > 0 && self.own.apart { HashSet::new() } else { on.iter().map(|b| key_of_pad(b)).collect() };
            let gone: Vec<String> = self.own.held_by.iter().filter(|(k, by)| *by & who != 0 && !keys.contains(k.as_str())).map(|(k, _)| k.clone()).collect();
            for k in gone {
                self.hold(k, who, false);
            }
            for k in keys {
                self.hold(k.to_string(), who, true);
            }
        }
    }

    /// `input.stick(2)`: how the stick of this gamepad leans, or its cross, all the way; and whether it is there.
    pub fn pad_lean(&self, n: usize) -> (f32, f32, bool) {
        let Some(Some((x, y))) = self.pads.get(n.wrapping_sub(1)) else { return (0.0, 0.0, false) };
        if (*x, *y) != (0.0, 0.0) {
            return (*x, *y, true);
        }
        let on = |k: &str| if self.down.contains(&format!("pad{n}:{k}")) { 1.0 } else { 0.0 };
        let (x, y): (f32, f32) = (on("right") - on("left"), on("down") - on("up"));
        let far = x.hypot(y).max(1.0);
        (x / far, y / far, true)
    }

    /// The wheel was turned this many notches.
    pub fn turn(&mut self, by: f32) {
        if by.is_finite() {
            self.wheel = (self.wheel + by).clamp(-TURNED, TURNED);
        }
    }

    /// Somebody typed this (what is no sign, as Enter or Backspace, is a key only).
    pub fn type_text(&mut self, text: &str) {
        let room = TYPED.saturating_sub(self.typed.chars().count());
        self.typed.extend(text.chars().filter(|c| !c.is_control()).take(room));
    }

    /// Where the player wants to go, `input.stick()`: as the stick leans, and without one as the held direction
    /// buttons say, all the way (a slanting one is as long as a straight one). The third value: a thumb holds the stick on
    /// the glass. A gamepad's is none of that: a game that shows what a thumb needs, where it is true, plays with a
    /// gamepad as it does with keys.
    pub fn lean(&self) -> (f32, f32, bool) {
        if self.stick != (0.0, 0.0) {
            return (self.stick.0, self.stick.1, true);
        }
        let far = |p: &(f32, f32)| p.0.hypot(p.1);
        let all = if self.own.apart { &self.pads[..1] } else { &self.pads[..] };
        if let Some((x, y)) = all.iter().flatten().filter(|p| far(p) > 0.0).max_by(|a, b| far(a).total_cmp(&far(b))) {
            return (*x, *y, false);
        }
        let on = |k: &str| if self.down.contains(k) { 1.0 } else { 0.0 };
        let (x, y): (f32, f32) = (on("right") - on("left"), on("down") - on("up"));
        let far = x.hypot(y).max(1.0);
        (x / far, y / far, false)
    }

    /// Everything held goes up at once: the window lost the focus, and the key-ups that belong to what is held will
    /// never come (pixel-core's blur). Each name that was down counts as released, so a game that waits for a release
    /// (a charged shot, a jump cut short) is not left waiting.
    pub fn release_all(&mut self) {
        self.released.extend(self.down.drain());
        self.mouse_down = false;
        self.stick = (0.0, 0.0);
        self.touches.clear();
        self.wheel = 0.0;
        self.typed.clear();
        // (a button of a gamepad counts again once it is pressed anew, its stick as soon as the game goes on)
        self.own.held_by.clear();
        self.own.pad_held.iter_mut().for_each(|h| h.clear());
        self.own.hands.clear();
    }

    /// Clears what holds for one step only ("pressed", "released"). `Runtime::frame` does it after each step it runs;
    /// a host that drives `Runtime::step` itself calls it after each step.
    pub fn end_frame(&mut self) {
        self.pressed.clear();
        self.released.clear();
        self.wheel = 0.0;
        self.typed.clear();
        self.own.hands.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The stick leans as far as the thumb holds it, never further than 1; without one the direction buttons are it, a
    // slanting one no faster than a straight one; losing the focus lets go of it.
    #[test]
    fn the_stick_leans_and_the_buttons_stand_in_for_it() {
        let mut i = Input::default();
        assert_eq!(i.lean(), (0.0, 0.0, false));
        i.stick(0.5, -0.25);
        assert_eq!(i.lean(), (0.5, -0.25, true));
        i.stick(3.0, 4.0);
        let (x, y, real) = i.lean();
        assert!(real && (x - 0.6).abs() < 1e-6 && (y - 0.8).abs() < 1e-6);
        i.key_down("a");
        assert!(i.lean().2, "the stick goes before the keys");
        i.stick(f32::NAN, 0.0);
        assert_eq!(i.lean(), (-1.0, 0.0, false));
        i.key_down("w");
        let (x, y, real) = i.lean();
        assert!(!real && (x + 0.5f32.sqrt()).abs() < 1e-6 && (y + 0.5f32.sqrt()).abs() < 1e-6);
        i.key_down("d");
        assert_eq!(i.lean(), (0.0, -1.0, false), "left and right at once are neither");
        i.stick(1.0, 0.0);
        i.release_all();
        assert_eq!(i.lean(), (0.0, 0.0, false));
    }

    // Several fingers at once keep apart, each under its number and in the order they came; one that leaves takes only
    // itself away, and losing the focus lets go of all.
    #[test]
    fn fingers_keep_apart() {
        let mut i = Input::default();
        i.finger(3, Some((10.0, 20.0)));
        i.finger(7, Some((30.0, 40.0)));
        i.finger(3, Some((11.0, 21.0)));
        assert_eq!(i.touches, [(3, 11.0, 21.0), (7, 30.0, 40.0)]);
        i.finger(3, None);
        i.finger(9, None);
        assert_eq!(i.touches, [(7, 30.0, 40.0)]);
        i.finger(7, Some((f32::NAN, 0.0)));
        assert!(i.touches.is_empty(), "a place that is none is no finger");
        for n in 0..20 {
            i.finger(n, Some((0.0, 0.0)));
        }
        assert_eq!(i.touches.len(), FINGERS);
        i.release_all();
        assert!(i.touches.is_empty());
    }

    // The buttons of the mouse and of a touch screen are inputs like keys: held, pressed for one step, released for
    // one step; a click shorter than a step is still a press; the left button of the mouse is also what
    // `input.mouse()` reports; losing the focus lets go of them.
    #[test]
    fn the_buttons_that_are_no_keys_are_inputs_by_name() {
        let mut i = Input::default();
        i.button("mouse:right", true);
        assert!(i.down.contains("mouse:right") && i.pressed.contains("mouse:right") && !i.mouse_down);
        i.end_frame();
        assert!(i.down.contains("mouse:right") && !i.pressed.contains("mouse:right"), "pressed holds for one step");
        // (a second "down" of a held button is not a second press)
        i.button("mouse:right", true);
        assert!(!i.pressed.contains("mouse:right"));
        i.button("mouse:right", false);
        assert!(!i.down.contains("mouse:right") && i.released.contains("mouse:right"));
        i.end_frame();

        // a click that begins and ends between two steps
        i.button("mouse:left", true);
        i.button("mouse:left", false);
        assert!(i.pressed.contains("mouse:left") && i.released.contains("mouse:left") && !i.down.contains("mouse:left") && !i.mouse_down);
        i.end_frame();

        i.button("mouse:left", true);
        i.button("mouse:middle", true);
        i.button("touch:b", true);
        assert!(i.mouse_down && i.down.contains("mouse:middle") && i.pressed.contains("touch:b"));
        i.end_frame();
        i.release_all();
        assert!(!i.mouse_down && i.down.is_empty());
        for name in ["mouse:left", "mouse:middle", "touch:b"] {
            assert!(i.released.contains(name), "{name}");
        }

        // a touch button holds its key as well, and has its own name: the game can tell it from the key
        let mut t = Input::default();
        t.button("touch:a", true);
        assert!(t.pressed.contains("touch:a") && t.pressed.contains("action") && t.pressed.contains("key:space"));
        t.key_down("space");
        t.button("touch:a", false);
        assert!(t.down.contains("key:space") && !t.down.contains("touch:a"), "the keyboard still holds it");
        let mut k = Input::default();
        k.key_down("space");
        assert!(k.pressed.contains("action") && !k.pressed.contains("touch:a"));

        // no such button, and a key's name: nothing
        let mut none = Input::default();
        none.button("mouse:fourth", true);
        none.button("key:x", true);
        none.button("left", true);
        assert!(none.down.is_empty() && none.pressed.is_empty());
    }
}
