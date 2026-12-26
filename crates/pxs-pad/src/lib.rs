//! The gamepads of this computer, for the player and the editor. The system says which there are and how each is held:
//! Linux by its own files (`linux.rs`), Windows through XInput (`windows.rs`); elsewhere there are none. Here each gets
//! its number, and what changed on it goes to the game's `Input`. What that means in a game (the still middle of a
//! stick, the keys the buttons stand for) the runtime knows, `Input::pad` and `Input::pad_button`, as in the browser.
//!
//! No library has to be there for it. Before a picture each gamepad is asked how it is held, which takes a few µs, and once a
//! second somebody looks whether another one was plugged in.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(any(windows, test))]
mod windows;

use pxs_runtime::input::{PAD, PADS};
use pxs_runtime::Input;
use std::time::Duration;

/// How often a paused game asks the gamepads there are (`Pads::woken`): no window is told that a button went down.
pub const PAUSED: Duration = Duration::from_millis(50);

/// How often somebody looks for new gamepads.
#[cfg(any(windows, target_os = "linux"))]
const LOOK: Duration = Duration::from_secs(1);

/// A trigger is down from here on, of 1: where the browsers and XInput have it.
#[cfg(any(windows, target_os = "linux", test))]
const TRIGGER: f32 = 30.0 / 255.0;

/// How a gamepad is held.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pad {
    /// a bit for each button that is down, in the order of `pxs_runtime::input::PAD`
    pub down: u16,
    /// how the left stick leans, each way from -1 to 1 (right and down are more)
    pub stick: (f32, f32),
}

/// The buttons whose bits are set.
fn names(down: u16) -> impl Iterator<Item = &'static str> {
    PAD.into_iter().enumerate().filter(move |(b, _)| down >> b & 1 == 1).map(|(_, name)| name)
}

/// The gamepads there are now, each with a mark that no other has while it is there.
type Now = Box<dyn FnMut() -> Vec<(u32, Pad)>>;

/// The gamepads with their numbers.
pub struct Pads {
    now: Now,
    places: [Option<Place>; PADS],
    /// nobody looked for a while: what is down at the next look went down for somebody else
    away: bool,
}

/// A gamepad that has a number: how its stick was told to the game, and what was down when it was looked at last.
struct Place {
    mark: u32,
    pad: Pad,
}

impl Pads {
    /// Those of this computer.
    pub fn open() -> Pads {
        #[cfg(target_os = "linux")]
        let mut devices = linux::Devices::open();
        #[cfg(windows)]
        let mut devices = windows::Devices::open();
        #[cfg(any(windows, target_os = "linux"))]
        return Pads::from(move || devices.now());
        #[cfg(not(any(windows, target_os = "linux")))]
        Pads::from(Vec::new)
    }

    /// Those that this says, at every look (tests).
    pub fn from(now: impl FnMut() -> Vec<(u32, Pad)> + 'static) -> Pads {
        Pads { now: Box::new(now), places: Default::default(), away: false }
    }

    /// Whether there is one (as of the last look).
    pub fn any(&self) -> bool {
        self.places.iter().any(|p| p.is_some())
    }

    /// Who is there, by number. A number stays a player's as long as the gamepad is there; the next one takes the lowest
    /// that is free.
    fn look(&mut self, input: &mut Input) -> [Option<Pad>; PADS] {
        let now = (self.now)();
        for (i, place) in self.places.iter_mut().enumerate() {
            if place.as_ref().is_some_and(|p| now.iter().all(|(mark, _)| *mark != p.mark)) {
                *place = None;
                input.pad(i + 1, None);
            }
        }
        let mut pads = [None; PADS];
        for (mark, pad) in now {
            let known = self.places.iter().position(|p| p.as_ref().is_some_and(|p| p.mark == mark));
            let Some(i) = known.or_else(|| self.places.iter().position(|p| p.is_none())) else { continue };
            self.places[i].get_or_insert(Place { mark, pad: Pad::default() });
            pads[i] = Some(pad);
        }
        pads
    }

    /// Before the game's next frame: tells it what changed. (What it let go of itself, `Input::release_all`, is not told
    /// again: a button held through a pause counts once it is pressed anew.)
    pub fn read(&mut self, input: &mut Input) {
        let pads = self.look(input);
        let away = std::mem::take(&mut self.away);
        for (i, (place, pad)) in self.places.iter_mut().zip(pads).enumerate() {
            let (Some(place), Some(pad)) = (place, pad) else { continue };
            // (a game that begins has an `Input` that knows of no gamepad)
            if input.pads[i].is_none() || place.pad.stick != pad.stick {
                input.pad(i + 1, Some(pad.stick));
            }
            let was = if away { pad.down } else { place.pad.down };
            names(was & !pad.down).for_each(|b| input.pad_button(i + 1, b, false));
            names(pad.down & !was).for_each(|b| input.pad_button(i + 1, b, true));
            place.pad = pad;
        }
    }

    /// While the game is paused, instead of `read`: whether a button went down since the last look. The game goes on with
    /// it, and the press is not the game's.
    pub fn woken(&mut self, input: &mut Input) -> bool {
        let pads = self.look(input);
        let away = std::mem::take(&mut self.away);
        let mut woken = false;
        for (place, pad) in self.places.iter_mut().zip(pads) {
            let (Some(place), Some(pad)) = (place, pad) else { continue };
            woken |= !away && pad.down & !place.pad.down != 0;
            place.pad.down = pad.down;
        }
        woken
    }

    /// The gamepads are somebody else's for now, as the keyboard is: what they hold comes up in the game, and what is down at
    /// the next look is not the game's either.
    pub fn let_go(&mut self, input: &mut Input) {
        self.away = true;
        for (i, place) in self.places.iter_mut().enumerate() {
            let Some(pad) = place.as_mut().map(|p| std::mem::take(&mut p.pad)).filter(|p| *p != Pad::default()) else { continue };
            input.pad(i + 1, Some((0.0, 0.0)));
            names(pad.down).for_each(|b| input.pad_button(i + 1, b, false));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// Gamepads that are plugged in and held as the test wants it, and the game's input.
    struct Hands {
        there: Rc<RefCell<Vec<(u32, Pad)>>>,
        pads: Pads,
        input: Input,
    }

    fn held(buttons: &[&str]) -> Pad {
        Pad { down: PAD.iter().enumerate().filter(|(_, n)| buttons.contains(n)).map(|(b, _)| 1 << b).sum(), stick: (0.0, 0.0) }
    }

    impl Hands {
        fn new() -> Hands {
            let there = Rc::new(RefCell::new(vec![]));
            let now = there.clone();
            Hands { there, pads: Pads::from(move || now.borrow().clone()), input: Input::default() }
        }

        fn hold(&self, now: &[(u32, &[&str])]) {
            *self.there.borrow_mut() = now.iter().map(|(mark, b)| (*mark, held(b))).collect();
        }

        /// One step of the game with these gamepads: what is down, went down and came up on them.
        fn step(&mut self, now: &[(u32, &[&str])]) -> [Vec<String>; 3] {
            self.hold(now);
            self.pads.read(&mut self.input);
            let of = |names: &std::collections::HashSet<String>| {
                let mut all: Vec<String> = names.iter().filter(|n| n.starts_with("pad")).cloned().collect();
                all.sort();
                all
            };
            let said = [of(&self.input.down), of(&self.input.pressed), of(&self.input.released)];
            self.input.end_frame();
            said
        }

        fn there(&self) -> [bool; PADS] {
            std::array::from_fn(|i| self.input.pads[i].is_some())
        }
    }

    // (the cases of crates/pxs-web/check-keys.mjs, as far as they are not the runtime's)
    #[test]
    fn a_number_stays_a_players_as_long_as_the_gamepad_is_there() {
        let mut h = Hands::new();
        assert!(h.step(&[]).iter().all(|s| s.is_empty()) && !h.pads.any());
        assert_eq!(h.step(&[(3, &["a"])]), [vec!["pad1:a"], vec!["pad1:a"], vec![]], "whatever mark it has, it is the first");
        assert!(h.pads.any() && h.there() == [true, false, false, false]);
        assert_eq!(h.step(&[(3, &["a"]), (5, &["b"])]), [vec!["pad1:a", "pad2:b"], vec!["pad2:b"], vec![]]);
        assert_eq!(h.step(&[(3, &[]), (5, &["b"])]), [vec!["pad2:b"], vec![], vec!["pad1:a"]]);
        assert_eq!(h.step(&[(3, &["x"]), (5, &["b"])])[1], ["pad1:x"]);
        // the first is gone: what it held comes up, and the second stays the second
        assert_eq!(h.step(&[(5, &["b"])]), [vec!["pad2:b"], vec![], vec!["pad1:x"]]);
        assert_eq!(h.there(), [false, true, false, false]);
        // who comes next takes the place that is free
        assert_eq!(h.step(&[(5, &[]), (9, &["start"])]), [vec!["pad1:start"], vec!["pad1:start"], vec!["pad2:b"]]);
        // a fifth has none until one leaves
        let five: [(u32, &[&str]); 5] = [(5, &[]), (9, &[]), (10, &[]), (11, &[]), (12, &["y"])];
        assert!(h.step(&five)[0].is_empty() && h.there() == [true; PADS]);
        assert_eq!(h.step(&five[1..])[1], ["pad2:y"]);
        assert!(h.step(&[])[0].is_empty() && !h.pads.any() && h.there() == [false; PADS]);
    }

    #[test]
    fn the_stick_goes_to_the_game_as_it_leans() {
        let mut h = Hands::new();
        *h.there.borrow_mut() = vec![(1, Pad { down: 0, stick: (1.0, 0.0) })];
        h.pads.read(&mut h.input);
        assert_eq!(h.input.pad_lean(1), (1.0, 0.0, true));
        assert!(h.input.down.contains("pad1:right"));
        h.step(&[(1, &[])]);
        assert_eq!(h.input.pad_lean(1), (0.0, 0.0, true));
    }

    // A pause lets go of everything in the runtime. What is held on through it is not told again.
    #[test]
    fn what_is_held_through_a_pause_counts_once_it_is_pressed_anew() {
        let mut h = Hands::new();
        h.step(&[(1, &["a"])]);
        h.input.release_all();
        h.input.end_frame();
        assert_eq!(h.step(&[(1, &["a"])])[1].len(), 0);
        assert_eq!(h.step(&[(1, &[])])[2].len(), 0);
        assert_eq!(h.step(&[(1, &["a"])])[1], ["pad1:a"]);
        // another game begins with an input of its own: the gamepad is there, and goes on being the first
        h.input = Input::default();
        assert_eq!(h.step(&[(1, &["a"])])[0].len(), 0);
        assert!(h.there()[0]);
        assert_eq!(h.step(&[(1, &["a", "b"])])[1], ["pad1:b"]);
        // somebody else has them for a while: what they hold comes up, and what is held as they come back is not the game's
        h.pads.let_go(&mut h.input);
        assert!(h.input.down.is_empty() && h.input.released.contains("pad1:b") && h.there()[0]);
        h.input.end_frame();
        assert_eq!(h.step(&[(1, &["y"])])[0].len(), 0);
        assert_eq!(h.step(&[(1, &["y", "x"])])[1], ["pad1:x"]);
    }

    // A paused game goes on with a button that goes down, and that press is not the game's.
    #[test]
    fn a_paused_game_goes_on_with_a_button() {
        let mut h = Hands::new();
        h.step(&[(1, &["right"])]);
        h.input.release_all();
        h.input.end_frame();
        let woken = |h: &mut Hands, now: &[(u32, &[&str])]| {
            h.hold(now);
            h.pads.woken(&mut h.input)
        };
        assert!(!woken(&mut h, &[(1, &["right"])]), "held as the pause began");
        assert!(!woken(&mut h, &[(1, &[])]));
        assert!(!woken(&mut h, &[]) && !h.there()[0]);
        assert!(!woken(&mut h, &[(2, &[])]));
        assert!(woken(&mut h, &[(2, &["b"])]));
        assert_eq!(h.step(&[(2, &["b"])])[0].len(), 0, "the press is not the game's");
        assert_eq!(h.step(&[(2, &["b", "y"])])[1], ["pad1:y"]);
        assert_eq!(h.step(&[(2, &["y"])])[2].len(), 0);
        assert_eq!(h.step(&[(2, &["b", "y"])])[1], ["pad1:b"], "it came up, and is a button like the others again");
        // the window was somebody else's: a button that is down as it comes back does not count
        h.input.release_all();
        h.pads.let_go(&mut h.input);
        assert!(!woken(&mut h, &[(2, &["x"])]));
        assert!(woken(&mut h, &[(2, &["x", "b"])]));
    }
}
