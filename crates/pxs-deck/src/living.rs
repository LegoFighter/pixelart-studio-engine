//! A slide the agent drew: `design/<slide>.lua`, run by the game's own runtime (docs/decks.md). It has the game's
//! colours, pictures and scripts, a picture of 320 × 180, a twentieth of a game's budget, and no sound, no
//! input and nothing it could keep.

use crate::facts::Files;
use crate::pixels::{H, W};
use pxs_runtime::{Frame, Input, MemSource, Runtime};
use std::rc::Rc;

/// How long one step and its picture may take on this computer, on average, before the agent is told: a slide moves
/// sixty times a second, beside all else the window does.
const SMOOTH: f32 = 0.008;
/// How long a drawing is tried at the most.
const PATIENCE: std::time::Duration = std::time::Duration::from_secs(4);

/// The turns of loops and calls one call may take (`pxs_runtime::runtime::FRAME_BUDGET` counts them), a twentieth of what
/// a game has: a slide must not hold up the window it is shown in.
///
/// Measured with `examples/measure.rs`: our busiest drawing, a whole scene in fog, takes 73,000 in a step and
/// 65,000 to begin. An endless loop is over in 0.02 s when it does nothing, in 0.26 s at the worst, when it makes texts.
pub const BUDGET: u64 = 5_000_000;

pub struct Living {
    rt: Runtime,
    input: Input,
    frame: Frame,
}

/// An error as the agent knows its file: `design/ring.lua:12`.
fn plainly(e: String) -> String {
    e.replace("scripts/design/", "design/")
}

impl Living {
    pub fn open(files: &Files, id: &str) -> Result<Living, String> {
        let code = files.get(&crate::drawing(id)).ok_or("there is no such drawing")?;
        // (a game may have slides before it has a game.json: they are drawn as in one that says nothing yet)
        let mut def: serde_json::Value = match files.get("game.json") {
            Some(b) => serde_json::from_slice(b).ok().filter(serde_json::Value::is_object).ok_or("game.json does not read just now")?,
            None => serde_json::json!({ "name": "" }),
        };
        let entry = format!("design/{id}.lua");
        for (k, v) in [("width", W.into()), ("height", H.into()), ("scale", 1.into()), ("scene", serde_json::json!([])), ("entry", entry.clone().into())] {
            def[k] = v;
        }
        // (the game's rules are about the running game: a slide is none)
        let mut src: Files = files.iter().filter(|(p, _)| !p.starts_with("design/") && !p.starts_with("logic/") && *p != "game.json").map(|(p, d)| (p.clone(), d.clone())).collect();
        src.insert("game.json".into(), def.to_string().into_bytes());
        src.insert(format!("scripts/{entry}"), code.clone());
        let rt = Runtime::load_within(Rc::new(MemSource(src)), BUDGET).map_err(plainly)?;
        let mut l = Living { rt, input: Input::default(), frame: Frame::new(1, 1) };
        l.run(0.0)?;
        Ok(l)
    }

    /// `elapsed` seconds go by. The steps that ran, or why the drawing stopped.
    pub fn run(&mut self, elapsed: f32) -> Result<u32, String> {
        let steps = self.rt.frame(elapsed, &mut self.input);
        // (what it plays, prints and keeps goes nowhere)
        self.rt.take_sounds();
        self.rt.take_log();
        self.rt.take_save();
        match &self.rt.error {
            Some(e) => Err(plainly(e.clone())),
            None => Ok(steps),
        }
    }

    /// The picture as it stands, `w` × `h` with the slide in its middle.
    pub fn picture(&mut self, w: i32, h: i32) -> &Frame {
        if (self.frame.w, self.frame.h) != (w as u32, h as u32) {
            self.frame = Frame::new(w as u32, h as u32);
        }
        self.rt.render_at(&mut self.frame, (w - W).div_euclid(2), (h - H).div_euclid(2));
        &self.frame
    }

    /// Runs a drawing for `secs` seconds without showing it, as the agent's tool does before it writes one. Gives what
    /// it could do better: a drawing that ends at the slide's edge where a larger window shows more, or a slow one.
    pub fn trial(files: &Files, id: &str, secs: f32) -> Result<Vec<String>, String> {
        let mut l = Living::open(files, id)?;
        let (began, all) = (std::time::Instant::now(), ((secs * 60.0) as u32).max(1));
        let mut steps = 0;
        while steps < all && began.elapsed() < PATIENCE {
            l.run(pxs_runtime::runtime::STEP)?;
            l.picture(W, H);
            steps += 1;
        }
        let each = began.elapsed().as_secs_f32() / steps.max(1) as f32;
        let mut better = vec![];
        if each > SMOOTH {
            better.push(format!("one picture of it takes {:.0} ms here: below {:.0} it moves smoothly (draw what stands still once, into a gfx.canvas)", each * 1000.0, SMOOTH * 1000.0));
        }
        let ground = l.rt.state.borrow();
        let empty = ground.palette.color(&ground.def.background).rgb;
        drop(ground);
        let f = l.picture(W + 160, H + 90);
        let at = |x: i32, y: i32| f.px[(y * f.w as i32 + x) as usize];
        let column = |x: i32| (45..45 + H).all(|y| at(x, y) == empty);
        let row = |y: i32| (80..80 + W).all(|x| at(x, y) == empty);
        let bare = [(column(40), column(81)), (column(440), column(398)), (row(20), row(46)), (row(250), row(223))].iter().any(|(out, inside)| *out && !inside);
        if bare {
            better.push("it ends at the slide's edge: some windows show up to 80 pixels more left and right and 45 above and below, so let sky and ground run from -80, -45 to 400, 225".into());
        }
        Ok(better)
    }
}
