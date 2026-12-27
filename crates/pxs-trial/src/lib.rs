//! The trial start of a game (since 2026-12-27: a broken game is found before its maker sees it). An AI saves, the
//! site hands the files over, the game runs here for ten seconds of its own time with a few keys pressed, and the answer
//! says whether it runs, and if not, where it stopped. See `main.rs` for how a stranger's game is shut in.
//!
//! What goes in: `PXT1`, then for each file the length of its name, the name, the length of its data and the data (lengths
//! are four bytes, little end first), and a length of nought. What comes out: one line of JSON, and behind it the last
//! picture as a PNG when the game ran. No answer means that nothing is known: never that the game is broken.

use pxs_runtime::runtime::STEP;
use pxs_runtime::{Frame, Input, MemSource, Runtime};
use std::io::{self, Read, Write};
use std::rc::Rc;
use std::time::{Duration, Instant};

pub const MAGIC: &[u8; 4] = b"PXT1";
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
/// Of so many steps one is drawn: drawing costs most, and what is wrong in it shows in any picture. The first ones are all.
const DRAWN: u32 = 6;
/// The last lines a game printed, and how long one may be.
const LOG_MOST: usize = 20;
const LINE_MOST: usize = 300;

/// What is pressed, one after the other from the first second on, each for a third of the half second it has: what most
/// games begin with, then what they are played with.
const PRESSED: [&str; 10] = ["enter", "space", "click", "right", "space", "left", "z", "up", "x", "down"];
const EACH: u32 = 30;

pub struct Outcome {
    pub answer: serde_json::Value,
    pub picture: Vec<u8>,
}

/// The files of a game as they come over the line.
pub fn files(from: &mut impl Read) -> io::Result<MemSource> {
    let bad = |why: &str| io::Error::new(io::ErrorKind::InvalidData, why.to_string());
    let mut magic = [0; 4];
    from.read_exact(&mut magic)?;
    if &magic != MAGIC {
        return Err(bad("not a game to try"));
    }
    let length = |from: &mut dyn Read| -> io::Result<usize> {
        let mut n = [0; 4];
        from.read_exact(&mut n)?;
        Ok(u32::from_le_bytes(n) as usize)
    };
    let (mut out, mut all) = (MemSource::default(), 0);
    loop {
        let n = length(from)?;
        if n == 0 {
            return Ok(out);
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

/// Runs the game and says how it went.
pub fn attempt(game: MemSource, engine: &str) -> Outcome {
    let (mut log, mut steps, mut pressed) = (Vec::new(), 0, None);
    let (begun, mut loading) = (Instant::now(), Duration::ZERO);
    let (error, picture) = match Runtime::load_seeded(Rc::new(game), Some(1)) {
        Err(e) => (Some(e), Vec::new()),
        Ok(mut rt) => {
            let mut input = Input::default();
            let (w, h, _) = rt.size();
            let mut going = Instant::now();
            while steps < STEPS && going.elapsed() < LONGEST && begun.elapsed() < IN_ALL && rt.error.is_none() && !rt.quit() {
                pressed = press(&mut input, steps, (w, h)).or(pressed);
                // (a frame of exactly one step each: the same run on every computer)
                if steps < DRAWN || steps % DRAWN == 0 {
                    rt.frame(STEP, &mut input);
                } else {
                    rt.ahead(&mut input);
                }
                rt.take_sounds();
                log.extend(rt.take_log());
                log.drain(..log.len().saturating_sub(LOG_MOST));
                steps += 1;
                if steps == 1 {
                    going = Instant::now();
                    loading = begun.elapsed();
                }
            }
            rt.redraw();
            match &rt.error {
                Some(e) => (Some(e.clone()), Vec::new()),
                None => {
                    let mut f = Frame::new(w, h);
                    rt.render(&mut f);
                    (None, f.image().to_png())
                }
            }
        }
    };
    let log: Vec<String> = log.iter().map(|l| l.chars().take(LINE_MOST).collect()).collect();
    let answer = serde_json::json!({
        "engine": engine,
        "runs": error.is_none(),
        "error": error.unwrap_or_default(),
        "seconds": (steps as f64 / 6.0).round() / 10.0,
        "pressed": pressed.unwrap_or_default(),
        "loading": (loading.as_secs_f64() * 100.0).round() / 100.0,
        "log": log,
    });
    Outcome { answer, picture }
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
        assert_eq!(files(&mut &good[..]).unwrap().0.len(), 2);
        assert!(files(&mut &good[..good.len() - 1]).is_err(), "a line that breaks off");
        assert!(files(&mut &b"GET / HTTP/1.1\r\n"[..]).is_err());
        let mut large = line(&[("a", b"")]);
        large[9..13].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(files(&mut &large[..]).is_err(), "a length nobody sends");
        assert!(files(&mut &line(&[(&"n".repeat(600), b"")])[..]).is_err());
    }
}
