//! The player for a small computer at a television: `pxs-tv <game's folder or .pxge>`. The whole screen, a gamepad (or
//! keys), and nothing to click. The runtime is the one of every other player; the picture is made large by the
//! graphics card (picture.rs), for which a small processor has no time.
//!
//! The pad: the left stick and the cross move, A (below) acts, B (right) goes back, X and Y are Z and C, Start is
//! Enter, Select is Escape, the shoulders are Tab and Shift, the triggers Q and E. Select and Start together, or the
//! button in the middle, end the game.
//!
//! `--try <seconds>` plays by itself for that long and says what a picture cost (for whoever makes the player faster).

mod picture;
mod sdl;

use pxs_runtime::saves::{self, SaveFile};
use pxs_runtime::{DirSource, Glide, Input, Runtime};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// The mark of a game's save, as pxs-player has it.
fn save_id(game: &Path, head: Option<&pxs_pxge::Header>) -> String {
    if let Some(h) = head {
        return saves::id(&h.game_id());
    }
    let marked = std::fs::read(game.join(saves::ID_FILE)).ok().and_then(|b| saves::read_id(&b));
    marked.unwrap_or_else(|| saves::id(&game.canonicalize().unwrap_or_else(|_| game.to_path_buf()).to_string_lossy()))
}

fn key_name(sym: i32) -> Option<String> {
    Some(match sym {
        0x4000_004F => "right".into(),
        0x4000_0050 => "left".into(),
        0x4000_0051 => "down".into(),
        0x4000_0052 => "up".into(),
        0x4000_00E0 | 0x4000_00E4 => "ctrl".into(),
        0x4000_00E1 | 0x4000_00E5 => "shift".into(),
        13 | 0x4000_0058 => "enter".into(),
        27 => "escape".into(),
        8 => "backspace".into(),
        9 => "tab".into(),
        32 => "space".into(),
        33..=126 => (sym as u8 as char).to_string(),
        s if (0x4000_003A..=0x4000_0045).contains(&s) => format!("f{}", s - 0x4000_0039),
        _ => return None,
    })
}

/// The keys a pad's buttons stand for, by SDL's numbers.
fn button_key(b: u8) -> Option<&'static str> {
    Some(match b {
        0 => "space",
        1 => "x",
        2 => "z",
        3 => "c",
        4 => "escape",
        6 => "enter",
        9 => "tab",
        10 => "shift",
        11 => "up",
        12 => "down",
        13 => "left",
        14 => "right",
        _ => return None,
    })
}

/// The stick has to lean this far before it counts (worn ones never come back to the middle).
const STILL: f32 = 0.28;

#[derive(Default)]
struct Pad {
    stick: (f32, f32),
    /// the directions and triggers that are held down as keys
    held: Vec<&'static str>,
    select: bool,
    start: bool,
}

impl Pad {
    fn hold(&mut self, input: &mut Input, key: &'static str, down: bool) {
        let at = self.held.iter().position(|k| *k == key);
        match (at, down) {
            (None, true) => {
                self.held.push(key);
                input.key_down(key);
            }
            (Some(i), false) => {
                self.held.swap_remove(i);
                input.key_up(key);
            }
            _ => {}
        }
    }

    fn axis(&mut self, input: &mut Input, axis: u8, value: i16) {
        let v = value as f32 / 32767.0;
        match axis {
            0 => self.stick.0 = v,
            1 => self.stick.1 = v,
            4 => return self.hold(input, "q", v > 0.4),
            5 => return self.hold(input, "e", v > 0.4),
            _ => return,
        }
        let (x, y) = self.stick;
        let far = x.hypot(y);
        // (as far as it leans beyond the dead middle)
        let by = if far < STILL { 0.0 } else { ((far - STILL) / (0.95 - STILL)).min(1.0) / far };
        let (x, y) = (x * by, y * by);
        input.stick(x, y);
        for (key, on) in [("left", x < -0.45), ("right", x > 0.45), ("up", y < -0.45), ("down", y > 0.45)] {
            self.hold(input, key, on);
        }
    }
}

/// What the last pictures cost, in thousandths of a second.
#[derive(Default)]
struct Costs {
    game: Vec<f32>,
    picture: Vec<f32>,
    card: Vec<f32>,
}

fn mid(v: &[f32], part: f32) -> f32 {
    let mut v = v.to_vec();
    v.sort_by(f32::total_cmp);
    v.get(((v.len().max(1) - 1) as f32 * part) as usize).copied().unwrap_or(0.0)
}

fn play(dir: &Path, trying: Option<f32>) -> Result<(), String> {
    let mut head = None;
    let src: Rc<dyn pxs_runtime::Source> = if dir.is_file() {
        let game = pxs_pxge::read_file(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        head = Some(game.header);
        Rc::new(pxs_runtime::MemSource(game.files))
    } else {
        Rc::new(DirSource(dir.to_path_buf()))
    };
    let mut rt = Runtime::load(src.clone()).map_err(|e| format!("The game in {} could not be loaded: {e}", dir.display()))?;
    rt.set_hands(std::thread::available_parallelism().map_or(1, |n| n.get()).min(4));
    let (w, h, _) = rt.size();
    let title = rt.state.borrow().def.name.clone();
    let mut save: Option<SaveFile> = None;
    if trying.is_none() {
        let (file, start) = saves::folder().map(|d| saves::of_game(&d, &title, &save_id(dir, head.as_ref()))).unzip();
        save = file;
        if let Some(text) = start.flatten() {
            rt.load_save(&text);
        }
    }
    let screen = sdl::Screen::open(&title)?;
    let mut picture = picture::Picture::new(&screen.gl)?;
    let mut sound = pxs_sound::Sound::new(src);
    let (mut glide, mut input, mut pad, mut event) = (Glide::new(w, h), Input::default(), Pad::default(), sdl::Event::new());
    let (mut last, begun, mut fresh, mut costs, mut whole) = (Instant::now(), Instant::now(), true, Costs::default(), false);
    let mut own = 0;
    'game: loop {
        while screen.event(&mut event) {
            match event.kind() {
                0x100 => break 'game,                             // the box wants it to end
                0x200 if event.byte(12) == 14 => break 'game,     // the window was closed
                0x300 | 0x301 if event.byte(13) == 0 => {
                    if let Some(k) = key_name(event.int(20)) {
                        if event.kind() == 0x300 { input.key_down(&k) } else { input.key_up(&k) }
                    }
                }
                0x650 => pad.axis(&mut input, event.byte(12), event.short(16)),
                0x651 | 0x652 => {
                    let (b, down) = (event.byte(12), event.kind() == 0x651);
                    match b {
                        4 => pad.select = down,
                        6 => pad.start = down,
                        5 if down => break 'game,
                        _ => {}
                    }
                    if pad.select && pad.start {
                        break 'game;
                    }
                    if let Some(k) = button_key(b) {
                        if down { input.key_down(k) } else { input.key_up(k) }
                    }
                }
                0x653 => unsafe {
                    (screen.sdl.pad_open)(event.int(8));
                },
                0x654 => {
                    pad = Pad::default();
                    input.release_all();
                }
                _ => {}
            }
        }
        if let Some(seconds) = trying {
            let t = begun.elapsed().as_secs_f32();
            if t > seconds {
                break;
            }
            // (through the titles, then to the right)
            let want = (t * 4.0) as i32;
            if want != own {
                own = want;
                match want {
                    1..=24 if want % 2 == 1 => input.key_down("space"),
                    1..=24 => input.key_up("space"),
                    25 => {
                        input.key_down("right");
                        costs = Costs::default();
                    }
                    _ => {}
                }
            }
        }
        let now = Instant::now();
        let steps = rt.frame((now - last).as_secs_f32(), &mut input);
        last = now;
        sound.handle(rt.take_sounds());
        for line in rt.take_log() {
            println!("{line}");
        }
        if let Some(f) = &mut save {
            if let Err(e) = f.offer(rt.take_save()) {
                eprintln!("{e}");
            }
        }
        if rt.quit() {
            break;
        }
        if steps == 0 && !std::mem::take(&mut fresh) {
            std::thread::sleep(Duration::from_secs_f32(rt.due().clamp(0.0005, 0.008)));
            continue;
        }
        let a = Instant::now();
        if whole {
            rt.render(&mut glide.frame);
            (glide.step, glide.part) = ((0, 0), (0.0, 0.0));
        } else {
            rt.render_glide(&mut glide);
        }
        let b = Instant::now();
        picture.draw(&screen, &glide);
        let c = Instant::now();
        screen.show();
        costs.game.push((a - now).as_secs_f32() * 1e3);
        costs.picture.push((b - a).as_secs_f32() * 1e3);
        costs.card.push((c - b).as_secs_f32() * 1e3);
        // A camera that glides costs a game with a HUD up to four pictures for one. Where there is no time for them the
        // camera goes from pixel to pixel, and everything moves more smoothly for it.
        if !whole && costs.game.len() % 90 == 0 {
            let n = costs.game.len() - 90;
            if glide.step.0 > 1 && mid(&costs.game[n..], 0.5) + mid(&costs.picture[n..], 0.5) > 14.0 {
                whole = true;
                glide.frame = pxs_runtime::Frame::new(w, h);
                eprintln!("the camera goes by whole pixels");
            }
        }
        if trying.is_none() && costs.game.len() > 5000 {
            costs = Costs::default();
        }
    }
    if let Some(f) = &mut save {
        f.flush()?;
    }
    if trying.is_some() {
        let n = costs.game.len();
        let t = begun.elapsed().as_secs_f32() - 6.25;
        println!("{title}: {:.1} pictures a second; the game {:.1} ms (95 of 100 under {:.1}), its picture {:.1} ms ({:.1}), handing it over {:.1} ms; {} × {} on {:?}", n as f32 / t, mid(&costs.game, 0.5), mid(&costs.game, 0.95), mid(&costs.picture, 0.5), mid(&costs.picture, 0.95), mid(&costs.card, 0.5), glide.frame.w, glide.frame.h, screen.size());
        if let Some(e) = &rt.error {
            println!("the game stopped: {e}");
        }
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let trying = args.iter().position(|a| a == "--try").and_then(|i| args.get(i + 1)).and_then(|s| s.parse().ok());
    let Some(game) = args.first().filter(|a| !a.starts_with("--")).map(PathBuf::from) else {
        eprintln!("pxs-tv <the game's folder, or its .pxge> [--try <seconds>]");
        std::process::exit(2);
    };
    if let Err(e) = play(&game, trying) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
