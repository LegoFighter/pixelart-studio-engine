//! What the player presses. The host fills it in each frame with names: the game's buttons ("left", "right", "up",
//! "down", "action", "back", "start"), every physical key as "key:<name>" ("key:w", "key:space", "key:f1"), and the
//! buttons that are no keys under names of their own: the mouse's ("mouse:left", "mouse:right", "mouse:middle") and
//! the two a touch screen shows ("touch:a", "touch:b").

use std::collections::HashSet;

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
}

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

/// No hand has more, and no page can make the list longer.
pub const FINGERS: usize = 10;

impl Input {
    /// A physical key went down (once per press).
    pub fn key_down(&mut self, key: &str) {
        let key = key.to_ascii_lowercase();
        let mut names = vec![format!("key:{key}")];
        names.extend(buttons_of(&key).iter().map(|s| s.to_string()));
        for n in names {
            if self.down.insert(n.clone()) {
                self.pressed.insert(n);
            }
        }
    }

    pub fn key_up(&mut self, key: &str) {
        let key = key.to_ascii_lowercase();
        let name = format!("key:{key}");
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

    /// A button that is no key went down or up: one of the mouse ("mouse:left", "mouse:right", "mouse:middle"; a
    /// finger on the picture is the left one) or one of the two a touch screen shows ("touch:a", "touch:b"). It is
    /// an input like a key, under that name: held, pressed in exactly one step (a click shorter than a step
    /// included) and released in one. The left button of the mouse is also `mouse_down`, the third value of
    /// `input.mouse()`. Another name is no button, and nothing happens.
    pub fn button(&mut self, name: &str, down: bool) {
        if !BUTTONS.contains(&name) {
            return;
        }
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

    /// Where the player wants to go, `input.stick()`: as the stick leans, and without one as the held direction
    /// buttons say, all the way (a slanting one is as long as a straight one). The third value: it is a real stick.
    pub fn lean(&self) -> (f32, f32, bool) {
        if self.stick != (0.0, 0.0) {
            return (self.stick.0, self.stick.1, true);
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
    }

    /// Clears what holds for one step only ("pressed", "released"). `Runtime::frame` does it after each step it runs;
    /// a host that drives `Runtime::step` itself calls it after each step.
    pub fn end_frame(&mut self) {
        self.pressed.clear();
        self.released.clear();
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

        // a touch button is not the key it stands beside: the game can tell the two apart
        let mut t = Input::default();
        t.button("touch:a", true);
        assert!(t.pressed.contains("touch:a") && !t.pressed.contains("action") && !t.pressed.contains("key:space"));

        // no such button, and a key's name: nothing
        let mut none = Input::default();
        none.button("mouse:fourth", true);
        none.button("key:x", true);
        none.button("left", true);
        assert!(none.down.is_empty() && none.pressed.is_empty());
    }
}
