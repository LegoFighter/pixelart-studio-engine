//! The gamepads as Windows hands them out through XInput: up to four, of Xbox's kind or acting like one. The library is a
//! part of Windows and is loaded as the program runs; without it there are no gamepads.

use crate::{Pad, TRIGGER};

/// XINPUT_STATE.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct State {
    changed: u32,
    buttons: u16,
    triggers: [u8; 2],
    left: [i16; 2],
    right: [i16; 2],
}

/// XINPUT_GAMEPAD_A …, in the order of `input::PAD` (0: the triggers, which are no buttons there).
const BUTTONS: [u16; 14] = [0x1000, 0x2000, 0x4000, 0x8000, 0x100, 0x200, 0, 0, 0x20, 0x10, 1, 2, 4, 8];

fn pad(s: State) -> Pad {
    let trigger = |i: usize| s.triggers[i] as f32 / 255.0 > TRIGGER;
    let button = |(i, b): (usize, &u16)| ((s.buttons & b != 0) as u16) << i;
    let down = BUTTONS.iter().enumerate().map(button).sum::<u16>() | (trigger(0) as u16) << 6 | (trigger(1) as u16) << 7;
    // (up is more there)
    let lean = |v: i16| (v as f32 / 32767.0).max(-1.0);
    Pad { down, stick: (lean(s.left[0]), -lean(s.left[1])) }
}

#[cfg(windows)]
pub use system::Devices;

#[cfg(windows)]
mod system {
    use super::{Pad, State, pad};
    use crate::LOOK;
    use std::ffi::{CStr, c_char, c_void};
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    use std::sync::{Arc, OnceLock};

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryExW(name: *const u16, none: *mut c_void, flags: u32) -> *mut c_void;
        fn GetProcAddress(library: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    /// Windows' own folder and no other.
    const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x800;
    const NAME: &CStr = c"XInputGetState";

    type Get = unsafe extern "system" fn(u32, *mut State) -> u32;

    fn load() -> Option<Get> {
        let name: Vec<u16> = "xinput1_4.dll\0".encode_utf16().collect();
        // SAFETY: both names end with a 0, and the function is the one xinput.h declares under this name
        unsafe {
            let library = LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            if library.is_null() {
                return None;
            }
            let f = GetProcAddress(library, NAME.as_ptr());
            (!f.is_null()).then(|| std::mem::transmute::<*mut c_void, Get>(f))
        }
    }

    fn ask(get: Get, i: usize) -> Option<Pad> {
        let mut s = State::default();
        // SAFETY: it fills in the state it is given
        (unsafe { get(i as u32, &mut s) } == 0).then(|| pad(s))
    }

    #[derive(Default)]
    struct Found {
        get: OnceLock<Get>,
        there: [AtomicBool; 4],
    }

    pub struct Devices(Arc<Found>);

    impl Devices {
        /// To ask for a gamepad that is not there takes Windows long, too long for a game's picture: a thread of its own
        /// does it, once a second.
        pub fn open() -> Devices {
            let found = Arc::new(Found::default());
            let of = Arc::downgrade(&found);
            let look = move || {
                let Some(get) = load() else { return };
                while let Some(found) = of.upgrade() {
                    let get = *found.get.get_or_init(|| get);
                    for (i, there) in found.there.iter().enumerate().filter(|(_, t)| !t.load(Relaxed)) {
                        there.store(ask(get, i).is_some(), Relaxed);
                    }
                    drop(found);
                    std::thread::sleep(LOOK);
                }
            };
            if let Err(e) = std::thread::Builder::new().name("gamepads".into()).spawn(look) {
                eprintln!("gamepads: {e}");
            }
            Devices(found)
        }

        pub fn now(&mut self) -> Vec<(u32, Pad)> {
            let Some(&get) = self.0.get.get() else { return vec![] };
            let mut pads = vec![];
            for (i, there) in self.0.there.iter().enumerate().filter(|(_, t)| t.load(Relaxed)) {
                match ask(get, i) {
                    Some(p) => pads.push((i as u32, p)),
                    None => there.store(false, Relaxed),
                }
            }
            pads
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pxs_runtime::input::PAD;

    #[test]
    fn a_state_of_xinput_is_a_gamepad() {
        assert_eq!(size_of::<State>(), 16);
        assert_eq!(pad(State::default()), Pad::default());
        let names = |s: State| PAD.iter().enumerate().filter(|(i, _)| pad(s).down >> i & 1 == 1).map(|(_, n)| *n).collect::<Vec<_>>();
        for (bit, name) in [(0x1000, "a"), (0x2000, "b"), (0x4000, "x"), (0x8000, "y"), (0x100, "l"), (0x200, "r"), (0x20, "select"), (0x10, "start"), (1, "up"), (2, "down"), (4, "left"), (8, "right")] {
            assert_eq!(names(State { buttons: bit, ..Default::default() }), [name]);
        }
        assert!(names(State { buttons: 0x40 | 0x80, ..Default::default() }).is_empty(), "the sticks pressed have no name");
        assert_eq!(names(State { triggers: [31, 30], ..Default::default() }), ["lt"]);
        assert_eq!(names(State { triggers: [0, 255], ..Default::default() }), ["rt"]);
        // the whole way each way, and up is less
        assert_eq!(pad(State { left: [-32768, 32767], right: [32767, 0], ..Default::default() }).stick, (-1.0, -1.0));
        assert_eq!(pad(State { left: [32767, -32768], ..Default::default() }).stick, (1.0, 1.0));
    }
}
