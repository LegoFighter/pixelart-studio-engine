//! The player: a window around the runtime. It finds the game in `data/` next to itself (on macOS in the app's
//! `Resources/data`), or in the folder given as the first argument, or in the save file (`.pxge`) given there: a save
//! file is read as one from a stranger (`pxs_pxge::read`) and played from memory, nothing of it is unpacked to disk.
//!
//! The game runs at its fixed step (`Runtime::frame`, 60 a second), drawn at the largest whole scale that fits the
//! window, in its middle. When the window loses the focus the game pauses until a key, a click or a gamepad's button. What
//! the game saves is kept in the system's data folder (`pixelart-studio/saves/<game>-<mark>.json`, `pxs_runtime::saves::of_game`).
//!
//! `pxs-player [dir] --shot out.png [--frames 60] [--keys right,action]` runs the game without a window, one step a
//! frame and without its save, and writes the last frame as a PNG (tests, store screenshots).
//!
//! `pxs-player [dir] --sprites <folder>` writes the sprites the game's scripts drew (`sprite.sheet`, `sprite.art`) as sheets,
//! without a window too (`pxs_runtime::made`).

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use pxs_pad::Pads;
use pxs_runtime::runtime::STEP;
use pxs_runtime::saves::{self, SaveFile};
use pxs_runtime::{DirSource, Frame, Glide, Input, Runtime};
use std::collections::HashMap;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

/// The mark of a game's save (`saves::id`), from what stays the same for it: the number a save file carries, the mark
/// an export has with it, else the folder it lies in.
fn save_id(game: &std::path::Path, head: Option<&pxs_pxge::Header>) -> String {
    if let Some(h) = head {
        return saves::id(&h.game_id());
    }
    let marked = std::fs::read(game.join(saves::ID_FILE)).ok().and_then(|b| saves::read_id(&b));
    marked.unwrap_or_else(|| saves::id(&game.canonicalize().unwrap_or_else(|_| game.to_path_buf()).to_string_lossy()))
}

/// Around the picture, where the window is wider or taller than a whole scale of it.
const LETTERBOX: u32 = 0x0f1119;

fn game_dir(arg: Option<&String>) -> PathBuf {
    if let Some(a) = arg {
        return PathBuf::from(a);
    }
    let exe = std::env::current_exe().unwrap_or_default();
    let here = exe.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    for c in [here.join("data"), here.join("../Resources/data")] {
        if c.join("game.json").exists() {
            return c;
        }
    }
    here.join("data")
}

fn key_name(k: KeyCode) -> Option<String> {
    let dbg = format!("{k:?}");
    let name = match k {
        KeyCode::ArrowLeft => "left".into(),
        KeyCode::ArrowRight => "right".into(),
        KeyCode::ArrowUp => "up".into(),
        KeyCode::ArrowDown => "down".into(),
        KeyCode::Space => "space".into(),
        KeyCode::Enter | KeyCode::NumpadEnter => "enter".into(),
        KeyCode::Escape => "escape".into(),
        KeyCode::Backspace => "backspace".into(),
        KeyCode::Tab => "tab".into(),
        KeyCode::ShiftLeft | KeyCode::ShiftRight => "shift".into(),
        KeyCode::ControlLeft | KeyCode::ControlRight => "ctrl".into(),
        _ if dbg.starts_with("Key") && dbg.len() == 4 => dbg[3..].to_ascii_lowercase(),
        _ if dbg.starts_with("Digit") => dbg[5..].to_string(),
        _ if dbg.starts_with('F') && dbg[1..].parse::<u8>().is_ok() => dbg.to_ascii_lowercase(),
        _ => return None,
    };
    Some(name)
}

/// The keys that have no name of their own and are named by the sign they type: "?", "+", ",". Which sign a key
/// types depends on what else is held, so a key comes up under the name it went down with.
#[derive(Default)]
struct Typed(HashMap<KeyCode, String>);

impl Typed {
    /// The name of a key that goes down or comes up: its own (`key_name`), else the sign it types.
    fn name(&mut self, code: KeyCode, own: Option<String>, types: &str, down: bool) -> Option<String> {
        if own.is_some() {
            return own;
        }
        if !down {
            return self.0.remove(&code);
        }
        let mut signs = types.chars();
        let sign = signs.next().filter(|c| c.is_ascii_punctuation() && signs.next().is_none())?;
        self.0.insert(code, sign.to_string());
        Some(sign.to_string())
    }
}

struct Player {
    rt: Runtime,
    sound: pxs_sound::Sound,
    /// where the game's save is kept (none: the system has no data folder)
    save: Option<SaveFile>,
    glide: Glide,
    input: Input,
    typed: Typed,
    pads: Pads,
    window: Option<Rc<Window>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    last: Instant,
    view: (u32, u32, u32, i32, i32), // window w, h, scale, offset x, y
    title: String,
    /// the window has had the keyboard: losing it pauses (a window that never had it, some window managers report
    /// so at the start, does not)
    focused: bool,
    /// no picture of the game's own drawing yet
    fresh: bool,
}

impl ApplicationHandler for Player {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let (w, h, s) = self.rt.size();
        let attrs = Window::default_attributes().with_title(self.title.clone()).with_inner_size(LogicalSize::new(w * s, h * s));
        let window = Rc::new(el.create_window(attrs).expect("a window"));
        let ctx = softbuffer::Context::new(window.clone()).expect("softbuffer");
        self.surface = Some(softbuffer::Surface::new(&ctx, window.clone()).expect("a surface"));
        window.request_redraw();
        self.window = Some(window);
        self.last = Instant::now();
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                self.keep_save();
                el.exit();
            }
            WindowEvent::Focused(true) => self.focused = true,
            // (another window took the keyboard: what is held would never come up, and the player is elsewhere)
            WindowEvent::Focused(false) => {
                if std::mem::take(&mut self.focused) {
                    self.pause();
                }
            }
            // (F11 fills the screen, in every game, and gives it back)
            WindowEvent::KeyboardInput { event, .. } if event.physical_key == PhysicalKey::Code(KeyCode::F11) => {
                if let Some(w) = self.window.as_ref().filter(|_| event.state == ElementState::Pressed && !event.repeat) {
                    w.set_fullscreen(if w.fullscreen().is_some() { None } else { Some(winit::window::Fullscreen::Borderless(None)) });
                }
            }
            WindowEvent::KeyboardInput { event, is_synthetic, .. } => {
                let name = match event.physical_key {
                    PhysicalKey::Code(code) => {
                        let typed = match &event.logical_key {
                            winit::keyboard::Key::Character(c) => c.as_str(),
                            _ => "",
                        };
                        self.typed.name(code, key_name(code), typed, event.state == ElementState::Pressed)
                    }
                    _ => None,
                };
                match event.state {
                    ElementState::Pressed if event.repeat => self.input.type_text(event.text.as_deref().unwrap_or_default()),
                    // (a paused game goes on with the first key, which is not the game's; the keys winit reports as
                    // held when the focus comes back, alt of alt-tab, do not count)
                    ElementState::Pressed if self.rt.paused() => {
                        if !is_synthetic {
                            self.go_on();
                        }
                    }
                    ElementState::Pressed => {
                        self.input.type_text(event.text.as_deref().unwrap_or_default());
                        if let Some(n) = name {
                            self.input.key_down(&n);
                        }
                    }
                    ElementState::Released => {
                        if let Some(n) = name {
                            self.input.key_up(&n);
                        }
                    }
                }
            }
            WindowEvent::CursorMoved { position: PhysicalPosition { x, y }, .. } => {
                let (_, _, s, ox, oy) = self.view;
                self.input.mouse = (((x as i32 - ox) / s.max(1) as i32) as f32, ((y as i32 - oy) / s.max(1) as i32) as f32);
            }
            WindowEvent::MouseWheel { delta, .. } => self.input.turn(match delta {
                MouseScrollDelta::LineDelta(_, y) => y,
                MouseScrollDelta::PixelDelta(p) => p.y as f32 / 100.0,
            }),
            WindowEvent::MouseInput { state, button, .. } => {
                let name = match button {
                    MouseButton::Left => "mouse:left",
                    MouseButton::Right => "mouse:right",
                    MouseButton::Middle => "mouse:middle",
                    _ => return,
                };
                // (a paused game goes on with a click of the left button, which is not the game's)
                if state == ElementState::Pressed && self.rt.paused() {
                    if button == MouseButton::Left {
                        self.go_on();
                    }
                } else {
                    self.input.button(name, state == ElementState::Pressed);
                }
            }
            WindowEvent::Resized(_) => {
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => self.redraw(),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let Some(window) = self.window.clone() else { return };
        if self.rt.paused() {
            if self.focused && self.pads.woken(&mut self.input) {
                self.go_on();
            } else {
                // (nothing moves: the loop sleeps until something happens to the window, or until the gamepads there are
                // are asked again whether one of them lets the game go on)
                let asks = self.focused && self.pads.any();
                el.set_control_flow(if asks { ControlFlow::WaitUntil(Instant::now() + pxs_pad::PAUSED) } else { ControlFlow::Wait });
                return;
            }
        }
        self.pads.read(&mut self.input);
        let now = Instant::now();
        let steps = self.rt.frame((now - self.last).as_secs_f32(), &mut self.input);
        self.last = now;
        self.sound.handle(self.rt.take_sounds());
        for line in self.rt.take_log() {
            println!("{line}");
        }
        if let Some(f) = &mut self.save {
            let was = f.unsaved();
            if let Err(e) = f.offer(self.rt.take_save()) {
                eprintln!("{e}");
            }
            // (said where the player sees it: progress is not kept just now)
            if was != f.unsaved() {
                window.set_title(&if f.unsaved() { format!("{} (progress is not saved: no room on the disk?)", self.title) } else { self.title.clone() });
            }
        }
        if self.rt.quit() {
            self.keep_save();
            el.exit();
            return;
        }
        if steps > 0 || std::mem::take(&mut self.fresh) {
            window.request_redraw();
        }
        // (asleep until the next step is due: a loop that asks again at once keeps a core busy for nothing)
        el.set_control_flow(ControlFlow::WaitUntil(now + Duration::from_secs_f32(self.rt.due())));
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.keep_save();
    }
}

impl Player {
    fn pause(&mut self) {
        if self.rt.paused() {
            return;
        }
        self.rt.set_paused(true);
        self.pads.let_go(&mut self.input);
        self.input.release_all();
        self.sound.pause(true);
        self.keep_save();
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }

    fn go_on(&mut self) {
        self.rt.set_paused(false);
        self.sound.pause(false);
        // (the time paused is not the game's)
        self.last = Instant::now();
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }

    /// Writes the save that still waits (the game stops or pauses).
    fn keep_save(&mut self) {
        if let Some(f) = &mut self.save {
            if let Err(e) = f.flush() {
                eprintln!("{e}");
            }
        }
    }

    fn redraw(&mut self) {
        self.rt.render_glide(&mut self.glide);
        let (fw, fh) = (self.glide.w, self.glide.h);
        if self.rt.paused() {
            // (under the veil's PAUSED: how to go on)
            let k = if fw >= 200 && fh >= 100 { 2 } else { 1 };
            let hint = "CLICK OR PRESS A KEY";
            let y = (fh as i32 - 5 * k) / 2 + 5 * k + 4 * k;
            self.glide.frame.text((fw as i32 - pxs_runtime::font::width(hint)) / 2, y, hint, 0x9aa0b4);
        }
        let (Some(window), Some(surface)) = (&self.window, &mut self.surface) else { return };
        let size = window.inner_size();
        let (Some(ww), Some(wh)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else { return };
        surface.resize(ww, wh).ok();
        // the largest whole scale that fits, in the middle of the window
        let s = (size.width / fw).min(size.height / fh).max(1);
        let (ox, oy) = ((size.width as i32 - (fw * s) as i32) / 2, (size.height as i32 - (fh * s) as i32) / 2);
        self.view = (size.width, size.height, s, ox, oy);
        let Ok(mut buf) = surface.buffer_mut() else { return };
        buf.fill(LETTERBOX);
        // (which column and row of the picture each of the window's shows, once per picture; a window smaller than the
        // game shows its middle)
        let (cols, rows) = (self.glide.columns(s), self.glide.rows(s));
        let (left, top) = ((-ox).max(0) as usize, (-oy).max(0) as usize);
        let from = &self.glide.frame;
        for (y, fy) in rows.iter().enumerate().skip(top).take(size.height as usize) {
            let row = &from.px[fy * from.w as usize..][..from.w as usize];
            let out = &mut buf[(y as i32 + oy) as usize * size.width as usize..][..size.width as usize];
            for (p, fx) in out[ox.max(0) as usize..].iter_mut().zip(&cols[left..]) {
                *p = row[*fx];
            }
        }
        buf.present().ok();
    }
}

fn shot(rt: &mut Runtime, out: &str, frames: u32, keys: &[String]) -> Result<(), String> {
    let mut input = Input::default();
    for k in keys {
        input.key_down(k);
    }
    // (a frame of exactly one step each: the same picture on every machine)
    for _ in 0..frames.max(1) {
        rt.frame(STEP, &mut input);
        rt.take_sounds();
        for l in rt.take_log() {
            println!("{l}");
        }
    }
    let (w, h, _) = rt.size();
    let mut f = Frame::new(w, h);
    rt.render(&mut f);
    std::fs::write(out, f.image().to_png()).map_err(|e| e.to_string())?;
    if let Some(e) = &rt.error {
        return Err(format!("the game stopped: {e}"));
    }
    Ok(())
}

/// Writes the sprites the scripts made into a folder: once they have loaded and `init` and a first step ran.
fn sprites(rt: &mut Runtime, folder: &std::path::Path) -> Result<(), String> {
    rt.frame(STEP, &mut Input::default());
    for l in rt.take_log() {
        println!("{l}");
    }
    let made = rt.sprites();
    if made.is_empty() {
        return Err(match &rt.error {
            Some(e) => format!("the game stopped: {e}"),
            None => "The game's scripts make no sprites (sprite.sheet, in scripts/sprites.lua).".into(),
        });
    }
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    for (name, data) in pxs_runtime::made::files(&made) {
        let file = folder.join(name);
        std::fs::write(&file, data).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    for m in &made {
        let anims: Vec<String> = m.anims.iter().map(|a| format!("{} ({})", a.name, a.frames)).collect();
        println!("{}: {} × {}, {} side{}: {}", m.name, m.cell[0], m.cell[1], m.dirs, if m.dirs == 1 { "" } else { "s" }, anims.join(", "));
    }
    match &rt.error {
        Some(e) => Err(format!("the game stopped: {e}")),
        None => Ok(()),
    }
}

const HELP: &str = "\
Plays a game of the pixelart.studio Engine.

  pxs-player                    the game in the folder data beside this program
  pxs-player <folder>           the game in a folder with a game.json
  pxs-player <file.pxge>        a game in one file
  pxs-player <game> --shot <picture.png> [--frames <n>] [--keys <right,space>]
                                no window: plays n pictures (60) with these keys held, prints what the game prints and
                                saves the last picture
  pxs-player <game> --sprites <folder>
                                no window: saves the sprites the game's scripts draw (sprite.sheet, sprite.art) as
                                sprites.json and a picture for every animation, a row a side, a column a frame
  pxs-player --version

F1 opens the window for keys and gamepad buttons, F11 fills the screen.";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{HELP}");
        return;
    }
    if args.iter().any(|a| a == "--version") {
        println!("pixelart.studio Engine player {} (Alpha)", pxs_runtime::VERSION);
        return;
    }
    let flag = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let positional = args.iter().enumerate().find(|(i, a)| !a.starts_with("--") && (*i == 0 || !args[i - 1].starts_with("--"))).map(|(_, a)| a);
    let dir = game_dir(positional);
    let mut head = None;
    let src: Rc<dyn pxs_runtime::Source> = if dir.is_file() {
        match pxs_pxge::read_file(&dir) {
            Ok(game) => {
                head = Some(game.header);
                Rc::new(pxs_runtime::MemSource(game.files))
            }
            Err(e) => {
                eprintln!("{}: {e}", dir.display());
                std::process::exit(1);
            }
        }
    } else {
        Rc::new(DirSource(dir.clone()))
    };
    let rt = match Runtime::load(src.clone()) {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("The game in {} could not be loaded: {e}", dir.display());
            std::process::exit(1);
        }
    };
    let mut rt = rt;
    rt.set_hands(std::thread::available_parallelism().map_or(1, |n| n.get()).min(4));
    if let Some(out) = flag("--shot") {
        let frames = flag("--frames").and_then(|f| f.parse().ok()).unwrap_or(60);
        let keys: Vec<String> = flag("--keys").map(|k| k.split(',').map(String::from).collect()).unwrap_or_default();
        if let Err(e) = shot(&mut rt, &out, frames, &keys) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    if let Some(folder) = flag("--sprites") {
        if let Err(e) = sprites(&mut rt, std::path::Path::new(&folder)) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    let (w, h, _) = rt.size();
    let title = rt.state.borrow().def.name.clone();
    let (save, start) = saves::folder().map(|d| saves::of_game(&d, &title, &save_id(&dir, head.as_ref()))).unzip();
    if let Some(text) = start.flatten() {
        rt.load_save(&text);
    }
    let mut player = Player { rt, sound: pxs_sound::Sound::new(src), save, glide: Glide::new(w, h), input: Input::default(), typed: Typed::default(), pads: Pads::open(), window: None, surface: None, last: Instant::now(), view: (0, 0, 1, 0, 0), title, focused: false, fresh: true };
    let el = EventLoop::new().expect("an event loop");
    el.set_control_flow(ControlFlow::Poll);
    el.run_app(&mut player).expect("the game ran");
}

#[cfg(test)]
mod tests {
    use super::*;

    // The mark a game's save goes by: a save file's project (or the moment it was made), the mark an export carries,
    // and for any other folder the folder itself.
    #[test]
    fn a_games_save_goes_by_what_stays_the_same_for_it() {
        let dir = std::env::temp_dir().join(format!("pxs-player-id-{}", std::process::id()));
        let (one, two) = (dir.join("one"), dir.join("two"));
        for d in [&one, &two] {
            std::fs::create_dir_all(d).unwrap();
        }
        let head = |project: &str, created| pxs_pxge::Header { project: project.into(), created, ..Default::default() };
        let file = |h: &pxs_pxge::Header| save_id(&dir.join("any.pxge"), Some(h));
        assert_eq!(file(&head("p1", 1)), file(&head("p1", 2)));
        assert_ne!(file(&head("p1", 1)), file(&head("p2", 1)));
        assert_ne!(file(&head("", 1)), file(&head("", 2)));
        assert_ne!(save_id(&one, None), save_id(&two, None));
        // (an export of the project, wherever it is unpacked, is the same game as its save file)
        for d in [&one, &two] {
            std::fs::write(d.join(saves::ID_FILE), saves::id("p1")).unwrap();
            assert_eq!(save_id(d, None), file(&head("p1", 9)));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    // A key without a name of its own is named by the sign it types, and comes up under the name it went down with.
    #[test]
    fn a_key_without_a_name_is_the_sign_it_types() {
        let mut t = Typed::default();
        // a key with a name keeps it, whatever it types
        assert_eq!(t.name(KeyCode::KeyH, key_name(KeyCode::KeyH), "H", true), Some("h".into()));
        assert_eq!(key_name(KeyCode::Slash), None);
        // (F1 opens the window for the player's own keys)
        assert_eq!(key_name(KeyCode::F1), Some("f1".into()));
        // shift and the key beside it type "?": the key is "?" until it comes up, though shift came up first
        assert_eq!(t.name(KeyCode::Slash, None, "?", true), Some("?".into()));
        assert_eq!(t.name(KeyCode::Slash, None, "/", false), Some("?".into()));
        assert_eq!(t.name(KeyCode::Slash, None, "/", false), None, "it came up once");
        assert_eq!(t.name(KeyCode::Slash, None, "/", true), Some("/".into()));
        // what types a letter of another alphabet, more than one sign or nothing has no name
        for types in ["", "ß", "..", "a"] {
            assert_eq!(t.name(KeyCode::Minus, None, types, true), None, "{types:?}");
        }
    }
}
