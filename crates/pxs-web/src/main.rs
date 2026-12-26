//! The web player: the game's runtime (`pxs-runtime`, the same as in the editor and the desktop player) compiled with
//! emscripten, behind a few C functions. JavaScript (`player.js` of the web export) hands it the game's files and its
//! save, sends keys and the mouse, calls `pxs_run` from each animation frame with the real time passed (the runtime
//! runs the game's fixed steps), copies the RGBA frame to a canvas, plays the sounds the game asked for and keeps the
//! save. Sounds are the game's own files, or cues the game makes in code (`sound.synth`, `sound.sfx`): those are
//! rendered here, by the runtime, so a cue is the same samples in the browser as on the desktop, and the page only
//! fetches them (`pxs_cue`) and plays them.
//!
//! The same module shows a game's slides (slides.rs, docs/decks.md).

mod slides;

use pxs_runtime::{Frame, Glide, Input, MemSource, Runtime, SoundEvent};
use std::cell::RefCell;
use std::rc::Rc;

struct Web {
    files: MemSource,
    rt: Option<Runtime>,
    frame: Frame,
    rgba: Vec<u8>,
    /// the picture for a page that can show parts of a pixel (`pxs_glides`), while the game's camera glides
    glide: Glide,
    glides: bool,
    input: Input,
    out: Vec<u8>,
    /// the save as the game last kept it (and as the page gave it): a restart starts from it
    save: String,
    /// a save the page has not been given yet (taken from a game that was restarted)
    unsent: Option<String>,
    /// the next `pxs_run` makes a picture even without a step (a start, a restart)
    fresh: bool,
    /// the cues of the last `pxs_events`, for the page to fetch their samples by number (`pxs_cue`)
    cues: Vec<Rc<pxs_runtime::synth::Pcm>>,
    /// the game's music once it has begun a song, and the samples the page asked for last (`pxs_music`)
    music: Option<pxs_runtime::music::Music>,
    tune: Vec<f32>,
    /// the sounds the game holds, once it has held one, and the samples the page asked for last (`pxs_held`)
    held: Option<pxs_runtime::hold::Held>,
    both: Vec<[f32; 2]>,
    ears: Vec<f32>,
    /// the sprites the page asked for last (`pxs_sprites`)
    sprites: Vec<u8>,
}

impl Web {
    fn gliding(&self) -> bool {
        self.glides && self.rt.as_ref().is_some_and(|rt| rt.glides())
    }
}

thread_local! {
    static WEB: RefCell<Web> = RefCell::new(Web { files: MemSource::default(), rt: None, frame: Frame::new(1, 1), rgba: vec![], glide: Glide::new(1, 1), glides: false, input: Input::default(), out: vec![], save: String::new(), unsent: None, fresh: true, cues: vec![], music: None, tune: vec![], held: None, both: vec![], ears: vec![], sprites: vec![] });
}

fn main() {}

unsafe fn text(ptr: *const u8, len: usize) -> String {
    String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(ptr, len) }).into_owned()
}

/// Memory for JavaScript to write into.
#[unsafe(no_mangle)]
pub extern "C" fn pxs_alloc(len: usize) -> *mut u8 {
    let mut v = vec![0u8; len.max(1)];
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

/// # Safety
/// `ptr` and `len` from `pxs_alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pxs_free(ptr: *mut u8, len: usize) {
    drop(unsafe { Vec::from_raw_parts(ptr, len.max(1), len.max(1)) });
}

/// One of the game's files (game.json, atlas/…, scripts/…, sounds/…).
///
/// # Safety
/// Both ranges are valid memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pxs_file(path: *const u8, path_len: usize, data: *const u8, data_len: usize) {
    let path = unsafe { text(path, path_len) };
    let data = unsafe { std::slice::from_raw_parts(data, data_len) }.to_vec();
    WEB.with(|w| w.borrow_mut().files.0.insert(path, data));
}

/// What the game kept on this browser before (the page's storage), before `pxs_start`.
///
/// # Safety
/// The range is valid memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pxs_load_save(ptr: *const u8, len: usize) {
    let s = unsafe { text(ptr, len) };
    WEB.with(|w| {
        let mut w = w.borrow_mut();
        if let Some(rt) = &w.rt {
            rt.load_save(&s);
        }
        w.save = s;
    });
}

/// The language of whoever plays, as the browser names it ("de-AT"): `game.language` is "de" then.
///
/// # Safety
/// The range is valid memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pxs_language(ptr: *const u8, len: usize) {
    pxs_runtime::tongue::set(&unsafe { text(ptr, len) });
}

/// Which day it is for the game, "2026-12-27" or "2026-12-27 07:30", for somebody who tries another than today
/// (`day::pretend`).
///
/// # Safety
/// The range is valid memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pxs_day(ptr: *const u8, len: usize) {
    pxs_runtime::day::pretend(&unsafe { text(ptr, len) });
}

/// Loads the game from the files given, with its save. 0: it runs; 1: it could not start, the reason in `pxs_events`.
fn load(w: &mut Web) -> i32 {
    let files = MemSource(w.files.0.clone());
    match Runtime::load(Rc::new(files)) {
        Ok(rt) => {
            if !w.save.is_empty() {
                rt.load_save(&w.save);
            }
            let (fw, fh, _) = rt.size();
            w.frame = Frame::new(fw, fh);
            w.rgba = vec![0; (fw * fh * 4) as usize];
            w.rt = Some(rt);
            // (the page's touch screen is the same after a start as before it)
            let touch = w.input.touches_shown();
            w.input = Input::default();
            w.input.touch(touch);
            w.fresh = true;
            0
        }
        Err(e) => {
            w.out = serde_json::json!({ "error": e }).to_string().into_bytes();
            1
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn pxs_start() -> i32 {
    WEB.with(|w| load(&mut w.borrow_mut()))
}

/// The game from its start again, from the same files and with what it saved (the page's Restart).
#[unsafe(no_mangle)]
pub extern "C" fn pxs_restart() -> i32 {
    WEB.with(|w| {
        let w = &mut *w.borrow_mut();
        if let Some(s) = w.rt.take().and_then(|rt| rt.take_save()) {
            w.save = s.clone();
            w.unsent = Some(s);
        }
        w.cues.clear();
        w.music = None;
        w.held = None;
        load(w)
    })
}

fn size(i: usize) -> u32 {
    WEB.with(|w| w.borrow().rt.as_ref().map(|r| [r.size().0, r.size().1, r.size().2][i]).unwrap_or(0))
}

#[unsafe(no_mangle)]
pub extern "C" fn pxs_width() -> u32 {
    size(0)
}

#[unsafe(no_mangle)]
pub extern "C" fn pxs_height() -> u32 {
    size(1)
}

/// How many screen pixels the game wants for one of its own.
#[unsafe(no_mangle)]
pub extern "C" fn pxs_scale() -> u32 {
    size(2)
}

/// A key went down (1) or up (0), by its name as the desktop player names it ("left", "a", "space", "enter").
///
/// # Safety
/// The range is valid memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pxs_key(name: *const u8, len: usize, down: i32) {
    let name = unsafe { text(name, len) };
    WEB.with(|w| {
        let mut w = w.borrow_mut();
        if down != 0 {
            w.input.key_down(&name);
        } else {
            w.input.key_up(&name);
        }
    });
}

/// The mouse in the game's own pixels, and whether its left button is held (a finger on the picture counts as it):
/// the game's `input.mouse()`, and the button "mouse:left".
#[unsafe(no_mangle)]
pub extern "C" fn pxs_mouse(x: f32, y: f32, down: i32) {
    WEB.with(|w| {
        let mut w = w.borrow_mut();
        w.input.mouse = (x, y);
        w.input.button("mouse:left", down != 0);
    });
}

/// The round stick of a touch screen leans this far, each way from -1 to 1; 0, 0 lets go of it (`Input::stick`).
#[unsafe(no_mangle)]
pub extern "C" fn pxs_stick(x: f32, y: f32) {
    WEB.with(|w| w.borrow_mut().input.stick(x, y));
}

/// The wheel was turned this many notches, away from the hand (up) more (`Input::turn`). 1: the game reads it
/// (`input.wheel`), so the page does not scroll.
#[unsafe(no_mangle)]
pub extern "C" fn pxs_wheel(by: f32) -> i32 {
    WEB.with(|w| {
        let w = &mut *w.borrow_mut();
        w.input.turn(by);
        w.rt.as_ref().is_some_and(|rt| rt.wheels()) as i32
    })
}

/// The gamepad `n` (from 1) is there and its left stick is this far out, as the device says it, or it is gone (there 0)
/// (`Input::pad`). Its buttons come through `pxs_button`, "pad1:a".
#[unsafe(no_mangle)]
pub extern "C" fn pxs_pad(n: usize, x: f32, y: f32, there: i32) {
    WEB.with(|w| w.borrow_mut().input.pad(n, (there != 0).then_some((x, y))));
}

/// Whether the page shows the two round buttons of a touch screen now (`Input::touch`).
#[unsafe(no_mangle)]
pub extern "C" fn pxs_touch(shown: i32) {
    WEB.with(|w| w.borrow_mut().input.touch(shown != 0));
}

/// Opens the window in which the player assigns the keys and the gamepad's buttons (`Runtime::open_controls`).
#[unsafe(no_mangle)]
pub extern "C" fn pxs_controls() {
    WEB.with(|w| {
        if let Some(rt) = &mut w.borrow_mut().rt {
            rt.open_controls();
        }
    });
}

/// Somebody typed this: the sign as it is written, large or small (`Input::type_text`).
///
/// # Safety
/// `text` points at `len` bytes of UTF-8 that the page allocated with `pxs_alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pxs_typed(signs: *const u8, len: usize) {
    let signs = unsafe { text(signs, len) };
    WEB.with(|w| w.borrow_mut().input.type_text(&signs));
}

/// A finger is on the picture, in the game's own pixels, or left it (down 0): the game's `input.touches()`
/// (`Input::finger`). The page sends the first finger as the mouse too.
#[unsafe(no_mangle)]
pub extern "C" fn pxs_finger(id: i32, x: f32, y: f32, down: i32) {
    WEB.with(|w| w.borrow_mut().input.finger(id, (down != 0).then_some((x, y))));
}

/// A button that is no key went down or up, by its name: "mouse:left", "mouse:right", "mouse:middle", "touch:a",
/// "touch:b", and a touch screen's pad, "touch:left" … "touch:down" (`Input::button`).
///
/// # Safety
/// `name` points at `len` bytes of UTF-8 that the page allocated with `pxs_alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pxs_button(name: *const u8, len: usize, down: i32) {
    let name = unsafe { text(name, len) };
    WEB.with(|w| w.borrow_mut().input.button(&name, down != 0));
}

/// Pauses the game (1: the page is hidden or lost the focus; what is held goes up) or lets it go on (0).
#[unsafe(no_mangle)]
pub extern "C" fn pxs_pause(on: i32) {
    WEB.with(|w| {
        let w = &mut *w.borrow_mut();
        if let Some(rt) = w.rt.as_mut() {
            rt.set_paused(on != 0);
            if on != 0 {
                w.input.release_all();
            }
        }
    });
}

/// Makes the picture `pxs_glide` has, if the game's camera glides and the page can show that.
fn glide(w: &mut Web) -> bool {
    let on = w.gliding();
    if let Some(rt) = w.rt.as_ref().filter(|_| on) {
        rt.render_glide(&mut w.glide);
    }
    on
}

fn picture(w: &mut Web) -> *const u8 {
    let Some(rt) = w.rt.as_ref() else { return std::ptr::null() };
    rt.render(&mut w.frame);
    for (i, p) in w.frame.px.iter().enumerate() {
        w.rgba[i * 4..i * 4 + 4].copy_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]);
    }
    w.rgba.as_ptr()
}

/// The page can show a world that lies between two pixels (1). The pictures of a game whose camera glides are then in
/// `pxs_glide`, and what `pxs_run` returns only says that there is a new one.
#[unsafe(no_mangle)]
pub extern "C" fn pxs_glides(on: i32) {
    WEB.with(|w| w.borrow_mut().glides = on != 0);
}

/// The newest picture of a game whose camera glides, for a page that said it can show it; null: it is the one
/// `pxs_run` returned. Its pixels are four bytes each (blue, green, red, nothing); how it is to be shown is in
/// `pxs_glide_at` (pxs-runtime's glide.rs).
#[unsafe(no_mangle)]
pub extern "C" fn pxs_glide() -> *const u32 {
    WEB.with(|w| {
        let w = w.borrow();
        if w.gliding() { w.glide.frame.px.as_ptr() } else { std::ptr::null() }
    })
}

/// About that picture: 0 and 1 its width and height, 2 and 3 where in it the picture for the next pixel begins, 4 and
/// 5 how much of a pixel the world is moved to the left and up.
#[unsafe(no_mangle)]
pub extern "C" fn pxs_glide_at(i: usize) -> f32 {
    WEB.with(|w| {
        let g = &w.borrow().glide;
        [g.frame.w as f32, g.frame.h as f32, g.step.0 as f32, g.step.1 as f32, g.part.0, g.part.1].get(i).copied().unwrap_or(0.0)
    })
}

/// `elapsed` seconds of real time (since the last call): the game runs the steps that holds. Returns the RGBA pixels
/// of a new picture (width × height × 4), or null when nothing changed.
#[unsafe(no_mangle)]
pub extern "C" fn pxs_run(elapsed: f32) -> *const u8 {
    WEB.with(|w| {
        let w = &mut *w.borrow_mut();
        let Some(rt) = w.rt.as_mut() else { return std::ptr::null() };
        let steps = rt.frame(elapsed, &mut w.input);
        if steps == 0 && !std::mem::take(&mut w.fresh) {
            return std::ptr::null();
        }
        w.fresh = false;
        if glide(w) { w.rgba.as_ptr() } else { picture(w) }
    })
}

/// One step of the game without a picture, for a run that nobody watches (`Runtime::ahead`). The next `pxs_run` that
/// has a step draws what it came to; what it logged, saved or stopped with is in `pxs_events` as ever.
#[unsafe(no_mangle)]
pub extern "C" fn pxs_ahead() {
    WEB.with(|w| {
        let w = &mut *w.borrow_mut();
        if let Some(rt) = w.rt.as_mut() {
            rt.ahead(&mut w.input);
        }
    });
}

/// The picture as it stands now (paused: with its veil), on whole pixels; `pxs_glide` has it too then, if it glides.
#[unsafe(no_mangle)]
pub extern "C" fn pxs_frame() -> *const u8 {
    WEB.with(|w| {
        let w = &mut *w.borrow_mut();
        glide(w);
        picture(w)
    })
}

/// One event of the game's sound as the page reads it. A cue goes by its number, how many samples it has and how loud
/// it plays; its samples wait in `cues` until the next `pxs_events`.
fn sound_json(s: SoundEvent, cues: &mut Vec<Rc<pxs_runtime::synth::Pcm>>) -> serde_json::Value {
    match s {
        SoundEvent::Play { name, file, volume, pitch, side } => sided(serde_json::json!({"play": name, "file": file, "volume": volume, "pitch": pitch}), side),
        SoundEvent::Loop { name, file } => serde_json::json!({"loop": name, "file": file}),
        SoundEvent::Stop { name } => serde_json::json!({"stop": name}),
        SoundEvent::Cue { name, pcm, volume, side } => {
            let v = serde_json::json!({"cue": pcm.id, "name": name, "samples": pcm.samples.len(), "rate": pcm.rate, "volume": volume});
            cues.push(pcm);
            sided(v, side)
        }
        SoundEvent::Volume { volume } => serde_json::json!({"level": volume}),
        // (from now on the page asks for the music's samples: pxs_music)
        SoundEvent::Music { name, .. } => serde_json::json!({"music": name}),
        // (and here for those of what is held: pxs_held)
        SoundEvent::Hold { .. } => serde_json::json!({"hold": true}),
    }
}

/// With a sound that comes from a side goes how loud it is in each ear; one from the middle has no such field.
fn sided(mut v: serde_json::Value, side: f32) -> serde_json::Value {
    if side != 0.0 {
        let (l, r) = pxs_runtime::synth::ears(side as f64);
        (v["left"], v["right"]) = (l.into(), r.into());
    }
    v
}

/// The next `n` samples of the game's music (32-bit floats, mono at 44.1 kHz), made now, or null while no song plays.
/// `ahead`: how many of those the page was given before are still to be heard; it asks for none (`n` 0) to say only
/// that. The samples stay where they are until the next call.
#[unsafe(no_mangle)]
pub extern "C" fn pxs_music(n: usize, ahead: usize) -> *const f32 {
    WEB.with(|w| {
        let w = &mut *w.borrow_mut();
        let Some(music) = &w.music else { return std::ptr::null() };
        w.tune.resize(n.min(pxs_runtime::synth::RATE as usize), 0.0);
        if music.lock().pull(&mut w.tune, ahead) { w.tune.as_ptr() } else { std::ptr::null() }
    })
}

/// The next `n` samples (4096 at most) of the sounds the game holds, made now: `n` 32-bit floats for the left ear, and
/// behind them `n` for the right; or null when nothing is held and nothing fades any more. They stay where they are
/// until the next call.
#[unsafe(no_mangle)]
pub extern "C" fn pxs_held(n: usize) -> *const f32 {
    WEB.with(|w| {
        let w = &mut *w.borrow_mut();
        let Some(held) = &w.held else { return std::ptr::null() };
        let n = n.min(4096);
        w.both.resize(n, [0.0; 2]);
        if !held.lock().pull(&mut w.both) {
            return std::ptr::null();
        }
        w.ears.clear();
        w.ears.extend(w.both.iter().map(|s| s[0]));
        w.ears.extend(w.both.iter().map(|s| s[1]));
        w.ears.as_ptr()
    })
}

/// The samples of a cue named in the last `pxs_events`: `samples` 32-bit floats (mono, each within -1..1), or null
/// for a number that was not in it. They stay where they are until the next `pxs_events` or restart.
#[unsafe(no_mangle)]
pub extern "C" fn pxs_cue(id: u32) -> *const f32 {
    WEB.with(|w| w.borrow().cues.iter().find(|c| c.id == id).map_or(std::ptr::null(), |c| c.samples.as_ptr()))
}

/// What happened since the last call, as JSON: {"sounds": [...], "log": [...], "error": ..., "quit": bool, "save":
/// the save when it changed, else null, "share": what the game offers for sharing ("": no longer), else null}. Its length in `pxs_out_len`.
#[unsafe(no_mangle)]
pub extern "C" fn pxs_events() -> *const u8 {
    WEB.with(|w| {
        let w = &mut *w.borrow_mut();
        if let Some(rt) = &w.rt {
            w.cues.clear();
            let asked = rt.take_sounds();
            for s in &asked {
                match s {
                    SoundEvent::Music { music, .. } => w.music = Some(music.clone()),
                    SoundEvent::Hold { held } => w.held = Some(held.clone()),
                    _ => {}
                }
            }
            let sounds: Vec<serde_json::Value> = asked.into_iter().map(|s| sound_json(s, &mut w.cues)).collect();
            let save = match rt.take_save() {
                Some(s) => {
                    w.unsent = None;
                    Some(s)
                }
                None => w.unsent.take(),
            };
            if let Some(s) = &save {
                w.save = s.clone();
            }
            w.out = serde_json::json!({ "sounds": sounds, "log": rt.take_log(), "error": rt.error, "quit": rt.quit(), "save": save, "share": rt.take_share() }).to_string().into_bytes();
        }
        w.out.as_ptr()
    })
}

/// The sprites the game's scripts made (`sprite.sheet`, `sprite.art`), as `pxs_runtime::made::block` lays them out: the
/// length of all that follows, the length of the JSON, the JSON, the PNGs. Never null; a game without any has an empty list.
/// The PNGs are made anew each time, so a page asks once for a game that runs and not in every frame.
#[unsafe(no_mangle)]
pub extern "C" fn pxs_sprites() -> *const u8 {
    WEB.with(|w| {
        let w = &mut *w.borrow_mut();
        w.sprites = pxs_runtime::made::block(&w.rt.as_ref().map(|rt| rt.sprites()).unwrap_or_default());
        w.sprites.as_ptr()
    })
}

/// What the game tells an AI that plays it, or what is held in the next step of a move of its (`Runtime::agent`): one
/// question in JSON, answered in JSON.
///
/// # Safety
/// The range is valid memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pxs_agent(ptr: *const u8, len: usize) -> *const u8 {
    let ask = serde_json::from_str(&unsafe { text(ptr, len) }).unwrap_or_default();
    WEB.with(|w| {
        let w = &mut *w.borrow_mut();
        w.out = w.rt.as_mut().map(|rt| rt.agent(&ask)).unwrap_or_default().to_string().into_bytes();
        w.out.as_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn pxs_out_len() -> usize {
    WEB.with(|w| w.borrow().out.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    // What the page sends of the mouse and of the buttons reaches the game under their names: the left button with
    // the pointer's place (pxs_mouse), every other by its name (pxs_button).
    #[test]
    fn the_pages_mouse_and_buttons_are_the_games_inputs() {
        let seen = |name: &str| WEB.with(|w| (w.borrow().input.down.contains(name), w.borrow().input.pressed.contains(name)));
        pxs_mouse(12.0, 34.0, 1);
        assert_eq!(seen("mouse:left"), (true, true));
        assert!(WEB.with(|w| w.borrow().input.mouse == (12.0, 34.0) && w.borrow().input.mouse_down));
        // (the pointer moving with the button held is no second press)
        WEB.with(|w| w.borrow_mut().input.end_frame());
        pxs_mouse(13.0, 34.0, 1);
        assert_eq!(seen("mouse:left"), (true, false));
        pxs_mouse(13.0, 34.0, 0);
        assert_eq!(seen("mouse:left"), (false, false));
        assert!(WEB.with(|w| w.borrow().input.released.contains("mouse:left") && !w.borrow().input.mouse_down));
        for name in ["mouse:right", "touch:b"] {
            unsafe { pxs_button(name.as_ptr(), name.len(), 1) };
            assert_eq!(seen(name), (true, true), "{name}");
            unsafe { pxs_button(name.as_ptr(), name.len(), 0) };
            assert_eq!(seen(name).0, false, "{name}");
        }
    }

    // A run nobody watches: steps without a picture come to the same as steps with one, a press holds for one of them,
    // the next step with a picture draws where they came to, and an error stops them where it happened.
    #[test]
    fn steps_without_a_picture_come_to_the_same() {
        let game = |more: &str| {
            let mut files = MemSource::default();
            files.0.insert("game.json".into(), br##"{"name":"T","width":8,"height":4,"background":"#000000"}"##.to_vec());
            let lua = "n, hits = 0, 0\nfunction update(dt)\n n = n + dt\n if input.pressed('key:x') then hits = hits + 1 end\n MORE\nend\nfunction draw() drawn = (drawn or 0) + 1; gfx.rect(hits, 0, 1, 1, '#ffffff') end";
            files.0.insert("scripts/main.lua".into(), lua.replace("MORE", more).into_bytes());
            Runtime::load(Rc::new(files)).unwrap()
        };
        let of = |rt: &Runtime, name: &str| rt.lua().globals().get::<f64>(name).unwrap();
        let (mut seen, mut unseen) = (game(""), game(""));
        let (mut a, mut b) = (Input::default(), Input::default());
        for step in 0..30 {
            if step == 7 {
                a.key_down("x");
                b.key_down("x");
            }
            seen.frame(pxs_runtime::runtime::STEP, &mut a);
            if step < 29 { unseen.ahead(&mut b) } else { assert_eq!(unseen.frame(pxs_runtime::runtime::STEP, &mut b), 1) }
        }
        assert_eq!((of(&seen, "n"), of(&seen, "hits"), of(&seen, "drawn")), (of(&unseen, "n"), 1.0, 30.0));
        assert_eq!((of(&unseen, "hits"), of(&unseen, "drawn")), (1.0, 1.0));
        let (mut x, mut y) = (Frame::new(8, 4), Frame::new(8, 4));
        seen.render(&mut x);
        unseen.render(&mut y);
        assert!(x.px == y.px && y.px[1] == 0xffffff);

        let mut stops = game("if n > 0.1 then local x = nil + 1 end");
        for _ in 0..30 {
            stops.ahead(&mut b);
        }
        assert!(stops.error.as_ref().unwrap().contains("main.lua:5") && (0.1..0.13).contains(&of(&stops, "n")), "{:?}", stops.error);
    }

    // What the page reads of a game's sound: files as before, a cue by its number with its samples kept for
    // `pxs_cue`, the game's own volume.
    #[test]
    fn the_page_reads_cues_by_number_and_the_games_volume() {
        let mut files = MemSource::default();
        files.0.insert("game.json".into(), br#"{"name":"T","sounds":{"hit":"sounds/hit.wav"}}"#.to_vec());
        files.0.insert("scripts/main.lua".into(), b"function init() sound.play('hit', 0.5); sound.sfx('jump'); sound.sfx('jump'); sound.volume(0.25) end".to_vec());
        let mut rt = Runtime::load(Rc::new(files)).unwrap();
        rt.frame(0.0, &mut Input::default());
        assert_eq!(rt.error, None);
        let mut cues = vec![];
        let read: Vec<serde_json::Value> = rt.take_sounds().into_iter().map(|s| sound_json(s, &mut cues)).collect();
        assert_eq!(read[0], serde_json::json!({"play": "hit", "file": "sounds/hit.wav", "volume": 0.5, "pitch": 1.0}));
        assert_eq!(read[1], serde_json::json!({"cue": cues[0].id, "name": "jump", "samples": 5733, "rate": 44100, "volume": 1.0}));
        assert_eq!(read[2], read[1], "the same cue again is the same number: the page keeps what it made of it");
        assert_eq!(read[3], serde_json::json!({"level": 0.25}));
        assert_eq!(cues[0].samples.len(), 5733);
    }

    // The music: the page hears of a song by its name, asks for its samples, and gets the song's; before the first
    // song and once it is over there are none.
    #[test]
    fn the_page_asks_for_the_musics_samples() {
        let file = |path: &str, data: &[u8]| unsafe { pxs_file(path.as_ptr(), path.len(), data.as_ptr(), data.len()) };
        file("game.json", br#"{"name":"T"}"#);
        file(
            "scripts/main.lua",
            br#"music.define("a", { tempo = 120, instruments = { lead = {} }, patterns = { a = { lead = "A3:16" } } })
            n = 0
            function update() n = n + 1; if n == 3 then music.play("a") end; if n == 6 then music.stop() end end"#,
        );
        assert_eq!(pxs_start(), 0);
        let step = || {
            pxs_run(1.0 / 60.0);
            pxs_events();
            WEB.with(|w| String::from_utf8(w.borrow().out.clone()).unwrap())
        };
        step();
        assert!(pxs_music(735, 0).is_null(), "no song yet");
        step();
        let said = step();
        assert!(said.contains(r#"{"music":"a"}"#), "{said}");
        let p = pxs_music(735, 0);
        assert!(!p.is_null());
        let got = unsafe { std::slice::from_raw_parts(p, 735) }.to_vec();
        let song = WEB.with(|w| w.borrow().rt.as_ref().unwrap().songs()[0].1.clone());
        assert!(got == song.render(1, false)[..735] && got.iter().any(|x| *x != 0.0));
        assert!(!pxs_music(0, 735).is_null(), "none asked for: only told how many wait");
        for _ in 0..3 {
            step();
        }
        // (stopped: it fades out, and then there is nothing more to ask for)
        assert!(!pxs_music(4096, 0).is_null());
        assert!(pxs_music(735, 0).is_null());
        assert_eq!(pxs_restart(), 0);
        assert!(pxs_music(735, 0).is_null(), "a game started again has no song yet");
    }
}
