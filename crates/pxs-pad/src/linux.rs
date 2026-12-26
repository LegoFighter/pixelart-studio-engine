//! The gamepads as Linux hands them out: a file for each input device, /dev/input/event*, which the kernel's drivers keep in
//! one layout for all of them (Documentation/input/gamepad.rst). Only what says it is a gamepad is opened, and only the
//! state is asked for; the events in the file are not read. One that may not be opened is passed over.

use crate::{LOOK, Pad, TRIGGER};
use std::ffi::{c_int, c_ulong};
use std::fs::{self, File};
use std::os::fd::AsRawFd;
use std::path::Path;
use std::time::{Instant, SystemTime};

const FILES: &str = "/dev/input";

/// The kernel's numbers of the buttons, in the order of `input::PAD` (linux/input-event-codes.h: BTN_SOUTH, BTN_EAST …).
const BUTTONS: [usize; 14] = [0x130, 0x131, X, Y, 0x136, 0x137, 0x138, 0x139, 0x13a, 0x13b, 0x220, 0x221, 0x222, 0x223];
/// BTN_X and BTN_Y are the numbers of BTN_NORTH and BTN_WEST too. Drivers go by the letters (Xbox and what is made after
/// it: X is the left one), but those of Sony and Nintendo go by the places.
const X: usize = 0x133;
const Y: usize = 0x134;
const BY_PLACE: [u16; 2] = [0x054c, 0x057e];
/// Where in `BUTTONS` the left trigger stands (the right one after it), and the cross.
const LT: usize = 6;
const UP: usize = 10;

const KEY_SPACE: usize = 57;
const ABS_X: usize = 0;
const ABS_Y: usize = 1;
const ABS_RX: usize = 3;
const ABS_HAT0X: usize = 16;
const ABS_HAT0Y: usize = 17;
/// Where the triggers are, left and right: as the kernel wants it, as Xbox has it over Bluetooth, and as most have it.
const TRIGGERS: [(usize, usize); 3] = [(21, 20), (10, 9), (2, 5)];

unsafe extern "C" {
    fn ioctl(file: c_int, request: c_ulong, ...) -> c_int;
}

/// Asks a device one of the questions of linux/input.h (EVIOCG…, by its number); the answer fills `to`.
fn ask(file: &File, what: usize, to: &mut [u8]) -> Option<()> {
    let request = 2 << 30 | to.len() << 16 | (b'E' as usize) << 8 | what;
    loop {
        // SAFETY: the request carries the length of `to`, and the kernel writes no more than that
        if unsafe { ioctl(file.as_raw_fd(), request as c_ulong, to.as_mut_ptr()) } >= 0 {
            return Some(());
        }
        if std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
            return None;
        }
    }
}

/// Where an axis stands between its two ends, from 0 to 1 (none: there is no such axis).
fn axis(file: &File, code: usize) -> Option<f32> {
    let mut b = [0; 24]; // (struct input_absinfo: value, minimum, maximum, …)
    ask(file, 0x40 + code, &mut b)?;
    let [value, min, max] = [0, 4, 8].map(|i| i32::from_ne_bytes(b[i..i + 4].try_into().unwrap()) as f32);
    (max > min).then(|| ((value - min) / (max - min)).clamp(0.0, 1.0))
}

/// Whether a list of bits in /sys has this one: words of 64 in hex, the last one first.
fn has(bits: &str, code: usize) -> bool {
    bits.split_whitespace().rev().nth(code / 64).and_then(|w| u64::from_str_radix(w, 16).ok()).is_some_and(|w| w >> (code % 64) & 1 == 1)
}

/// Whether a device that has these buttons is a gamepad. (Some keyboards say that they have every button there is.)
fn is_gamepad(buttons: &str) -> bool {
    has(buttons, BUTTONS[0]) && !has(buttons, KEY_SPACE)
}

/// What is different from one gamepad to another.
#[derive(Clone, Copy, Default)]
struct Kind {
    by_place: bool,
    triggers: Option<(usize, usize)>,
}

impl Kind {
    fn of(vendor: u16, axis: impl Fn(usize) -> Option<f32>) -> Kind {
        let there = |a: usize| axis(a).is_some();
        // (without a right stick on ABS_RX the last two are that stick)
        let triggers = TRIGGERS.into_iter().find(|(l, r)| there(*l) && there(*r) && (*l != 2 || there(ABS_RX)));
        Kind { by_place: BY_PLACE.contains(&vendor), triggers }
    }

    fn pad(self, on: impl Fn(usize) -> bool, axis: impl Fn(usize) -> Option<f32>) -> Pad {
        let mut down = [false; BUTTONS.len()];
        for (d, code) in down.iter_mut().zip(BUTTONS) {
            *d = on(match code {
                X if self.by_place => Y,
                Y if self.by_place => X,
                _ => code,
            });
        }
        if let Some((l, r)) = self.triggers {
            (down[LT], down[LT + 1]) = (axis(l) > Some(TRIGGER), axis(r) > Some(TRIGGER));
        }
        // (the cross is four buttons on some and two axes on the others)
        let lean = |a: usize| axis(a).map_or(0.0, |v| v * 2.0 - 1.0);
        let (x, y) = (lean(ABS_HAT0X), lean(ABS_HAT0Y));
        for (d, is) in down[UP..].iter_mut().zip([y < -0.5, y > 0.5, x < -0.5, x > 0.5]) {
            *d |= is;
        }
        Pad { down: down.iter().enumerate().fold(0, |all, (i, d)| all | (*d as u16) << i), stick: (lean(ABS_X), lean(ABS_Y)) }
    }
}

struct Device {
    mark: u32,
    /// the number of its file
    event: u32,
    file: File,
    kind: Kind,
}

impl Device {
    /// None: it is gone.
    fn now(&self) -> Option<Pad> {
        let mut keys = [0u8; 0x300 / 8];
        ask(&self.file, 0x18, &mut keys)?;
        Some(self.kind.pad(|b| keys[b / 8] >> (b % 8) & 1 == 1, |a| axis(&self.file, a)))
    }
}

pub struct Devices {
    open: Vec<Device>,
    /// the gamepads that could not be opened yet
    shut: Vec<u32>,
    marks: u32,
    looked: Instant,
    /// when a file came or went last
    changed: Option<SystemTime>,
}

impl Devices {
    pub fn open() -> Devices {
        let mut all = Devices { open: vec![], shut: vec![], marks: 0, looked: Instant::now(), changed: None };
        all.look();
        all
    }

    pub fn now(&mut self) -> Vec<(u32, Pad)> {
        let mut pads = vec![];
        self.open.retain(|d| d.now().map(|p| pads.push((d.mark, p))).is_some());
        if self.looked.elapsed() >= LOOK {
            self.look();
        }
        pads
    }

    /// Opens what was plugged in since the last time (it is asked with the next picture).
    fn look(&mut self) {
        self.looked = Instant::now();
        let changed = fs::metadata(FILES).and_then(|m| m.modified()).ok();
        if self.changed != changed {
            self.changed = changed;
            let files = fs::read_dir(FILES).into_iter().flatten().flatten();
            self.shut = files.filter_map(|f| f.file_name().to_str()?.strip_prefix("event")?.parse().ok()).collect();
            self.shut.retain(|e| self.open.iter().all(|d| d.event != *e) && is_gamepad(&about(*e, "capabilities/key")));
            self.shut.sort();
        }
        // (a new one may be read a moment after it is there: when the system has given it to whoever sits at the computer)
        for event in std::mem::take(&mut self.shut) {
            let Ok(file) = File::open(Path::new(FILES).join(format!("event{event}"))) else {
                self.shut.push(event);
                continue;
            };
            let kind = Kind::of(u16::from_str_radix(about(event, "id/vendor").trim(), 16).unwrap_or(0), |a| axis(&file, a));
            self.marks += 1;
            self.open.push(Device { mark: self.marks, event, file, kind });
        }
    }
}

/// What the kernel says about a device, without opening it.
fn about(event: u32, what: &str) -> String {
    fs::read_to_string(format!("/sys/class/input/event{event}/device/{what}")).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pxs_runtime::input::PAD;

    /// The names of what is down on a gamepad of this vendor, with these buttons down and these axes.
    fn down(vendor: u16, on: &[usize], axes: &[(usize, f32)]) -> Vec<&'static str> {
        let axis = |a: usize| axes.iter().find(|(n, _)| *n == a).map(|(_, v)| *v);
        let pad = Kind::of(vendor, axis).pad(|b| on.contains(&b), axis);
        PAD.iter().enumerate().filter(|(i, _)| pad.down >> i & 1 == 1).map(|(_, n)| *n).collect()
    }

    #[test]
    fn a_gamepad_is_told_from_a_keyboard_and_a_mouse() {
        // (as /sys has them: an Xbox gamepad, a laptop's touchpad and keyboard, and one that says it has everything)
        assert!(is_gamepad("7cdb000000000000 0 0 0 0\n"));
        assert!(!is_gamepad("e520 10000 0 0 0 0"));
        assert!(!is_gamepad("10000 0 0 0 101007b02011007 ff9f217ac14057ff ffbeffdfffefffff fffffffffffffffe"));
        assert!(!is_gamepad(&["ffffffffffffffff"; 12].join(" ")));
        assert!(!is_gamepad(""));
    }

    #[test]
    fn the_buttons_have_their_places_whoever_made_them() {
        assert_eq!(down(0x045e, &[0x130, 0x131, 0x136, 0x137, 0x13a, 0x13b], &[]), ["a", "b", "l", "r", "select", "start"]);
        // the left and the upper one: Xbox's X and Y, Sony's square and triangle
        assert_eq!(down(0x045e, &[0x133], &[]), ["x"]);
        assert_eq!(down(0x045e, &[0x134], &[]), ["y"]);
        assert_eq!(down(0x054c, &[0x134], &[]), ["x"]);
        assert_eq!(down(0x054c, &[0x133], &[]), ["y"]);
        // the cross as buttons, and as axes
        assert_eq!(down(0x057e, &[0x220, 0x223], &[]), ["up", "right"]);
        assert_eq!(down(0x045e, &[], &[(16, 0.0), (17, 1.0)]), ["down", "left"]);
        assert!(down(0x045e, &[], &[(16, 0.5), (17, 0.5)]).is_empty());
        // (what no game has a name for: the middle one, and the sticks pressed)
        assert!(down(0x045e, &[0x13c, 0x13d, 0x13e], &[]).is_empty());
    }

    #[test]
    fn the_triggers_are_found_on_every_axis_they_lie_on() {
        let sticks = [(0, 0.5), (1, 0.5), (3, 0.5), (4, 0.5)];
        let with = |more: &[(usize, f32)]| [&sticks[..], more].concat();
        assert_eq!(down(0x045e, &[], &with(&[(2, 0.2), (5, 0.1)])), ["lt"]);
        // over Bluetooth the right stick lies where the triggers are else
        assert!(down(0x045e, &[], &[(0, 0.5), (1, 0.5), (2, 0.5), (5, 0.5), (9, 0.0), (10, 0.0)]).is_empty());
        assert_eq!(down(0x045e, &[], &[(0, 0.5), (1, 0.5), (2, 0.5), (5, 0.5), (9, 1.0), (10, 0.0)]), ["rt"]);
        assert!(down(0x0079, &[], &[(0, 0.5), (1, 0.5), (2, 0.5), (5, 0.5)]).is_empty());
        assert_eq!(down(0x28de, &[], &with(&[(20, 0.0), (21, 1.0)])), ["lt"]);
        // those that are buttons only, and a button that is down before its axis is
        assert_eq!(down(0x057e, &[0x138, 0x139], &sticks), ["lt", "rt"]);
        assert!(down(0x054c, &[0x138], &with(&[(2, 0.02), (5, 0.0)])).is_empty());
    }

    #[test]
    fn the_stick_leans_to_the_ends_of_its_axes() {
        let lean = |x, y| Kind::default().pad(|_| false, |a| [x, y].get(a).copied()).stick;
        assert_eq!(lean(0.5, 0.5), (0.0, 0.0));
        assert_eq!(lean(1.0, 0.0), (1.0, -1.0));
        assert_eq!(Kind::default().pad(|_| false, |_| None), Pad::default(), "one without a stick rests");
    }
}
