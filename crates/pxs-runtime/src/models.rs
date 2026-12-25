//! Compiled models in a game: assets drawn from their math, not from pictures.
//!
//! So an animation has as many frames as it needs, and the light of the hour can change a picture. An asset whose game.json entry names a `model` (`models/<asset>.pxm`,
//! compiled by the server, read by `pxs-model`) is drawn from it: each animation into a sheet the first time a sprite
//! shows it, kept, and drawn again when the game's light (`game.light`) or palette changes. The sheet is laid out as
//! the server lays out the asset's own sheet (as many
//! frames, the cell holding every frame, the same frame rate, once or looping), so sprites play, overlap, tint and spin
//! on it as on a sheet from the server. One thing differs: the cell reaches as far left of the model's origin as
//! right of it, so a sprite turned with `flip` turns about its origin instead of sliding aside.

use crate::sheet::{Image, Sheet, PIXELS_MOST};
use pxs_model::{Model, RenderOpts};
use std::cell::{Cell, OnceCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

/// The lights a game is drawn in (`game.light`); lamps, engines and windows glow at dusk and at night.
pub const LIGHTS: [&str; 3] = ["day", "dusk", "night"];

/// A light as the game names it, in any case; an error says which there are.
pub fn light_of(word: &str) -> Result<&'static str, String> {
    let w = word.trim();
    let found = LIGHTS.iter().find(|l| l.eq_ignore_ascii_case(w)).copied();
    found.ok_or_else(|| format!("the light is “day”, “dusk” or “night”, not “{w}”"))
}

/// The game's models by asset, with the light and palette they are drawn in.
pub struct Models {
    light: &'static str,
    /// the game's palette, every name with its colour (`colours`)
    palette: Vec<(String, String)>,
    assets: HashMap<String, Drawn>,
    /// the pixels of the game's pictures, which count toward `PIXELS_MOST` with the sheets drawn here
    beside: u64,
    /// the pixels of the sheets drawn
    drawn: Cell<u64>,
    /// a model was left undrawn, as its sheet would have gone past `PIXELS_MOST`
    left_out: Cell<bool>,
}

struct Drawn {
    model: Rc<Model>,
    /// a sheet for each animation of the model, in its order, drawn when a sprite first shows it; None: there was no
    /// room for it
    sheets: Vec<OnceCell<Option<Sheet>>>,
}

impl Default for Models {
    fn default() -> Models {
        Models { light: LIGHTS[0], palette: vec![], assets: HashMap::new(), beside: 0, drawn: Cell::new(0), left_out: Cell::new(false) }
    }
}

impl Models {
    /// No models yet, in a light and a palette (game.json's `light` and `palette`).
    pub fn new(light: &str, palette: &BTreeMap<String, String>) -> Result<Models, String> {
        Ok(Models { light: light_of(light)?, palette: colours(palette), ..Models::default() })
    }

    /// Draws `asset` from `model` from now on.
    pub fn insert(&mut self, asset: &str, model: impl Into<Rc<Model>>) {
        let model = model.into();
        let sheets = (0..model.anims().len().max(1)).map(|_| OnceCell::new()).collect();
        self.assets.insert(asset.to_string(), Drawn { model, sheets });
    }

    /// The pixels the game's pictures have, beside which the models are drawn.
    pub fn beside(&mut self, pixels: u64) {
        self.beside = pixels;
    }

    /// Whether a model was left undrawn since this was asked last, for want of room (`PIXELS_MOST`).
    pub fn left_out(&self) -> bool {
        self.left_out.take()
    }

    pub fn contains(&self, asset: &str) -> bool {
        self.assets.contains_key(asset)
    }

    /// Draws `asset` from its model no more (a script made it anew, `sprite.art`): its own sheets show from now on.
    pub fn remove(&mut self, asset: &str) -> bool {
        self.assets.remove(asset).is_some()
    }

    pub fn light(&self) -> &'static str {
        self.light
    }

    /// Sets the light; a change throws the drawn sheets away, to be drawn again in it.
    pub fn set_light(&mut self, light: &str) -> Result<(), String> {
        let l = light_of(light)?;
        if l != self.light {
            self.light = l;
            self.forget();
        }
        Ok(())
    }

    /// Sets the palette; a change throws the drawn sheets away, to be drawn again in it.
    pub fn set_palette(&mut self, palette: &BTreeMap<String, String>) {
        let p = colours(palette);
        if p != self.palette {
            self.palette = p;
            self.forget();
        }
    }

    /// The sheet of an animation of an asset's model, drawn now if it is not yet: "default", a name the model does
    /// not have, or none is its first animation (as an asset's first sheet stands in for a missing one). None: the
    /// asset has no model.
    pub fn sheet(&self, asset: &str, anim: &str) -> Option<&Sheet> {
        let d = self.assets.get(asset)?;
        let anims = d.model.anims();
        let i = anims.iter().position(|a| a.eq_ignore_ascii_case(anim)).unwrap_or(0);
        let name = anims.get(i).map_or("", |a| a.as_str());
        let sheet = d.sheets.get(i)?.get_or_init(|| {
            let sheet = draw_within(&d.model, name, self.light, &self.palette, PIXELS_MOST.saturating_sub(self.beside + self.drawn.get()));
            match &sheet {
                Some(s) => self.drawn.set(self.drawn.get() + s.image.w as u64 * s.image.h as u64),
                None => self.left_out.set(true),
            }
            sheet
        });
        sheet.as_ref()
    }

    fn forget(&mut self) {
        self.drawn.set(0);
        for d in self.assets.values_mut() {
            for s in &mut d.sheets {
                s.take();
            }
        }
    }
}

/// Draws one animation of a model, in a light and a palette, into a sheet of one row.
pub fn draw(model: &Model, anim: &str, light: &str, palette: &[(String, String)]) -> Sheet {
    draw_within(model, anim, light, palette, u64::MAX).expect("there is room for any sheet")
}

/// The same, or None when its frames or its sheet have more than `room` pixels.
fn draw_within(model: &Model, anim: &str, light: &str, palette: &[(String, String)], room: u64) -> Option<Sheet> {
    let explicit = model.is_once(anim);
    let frames = frames_of(model, explicit);
    let scene = model.is_scene();
    let base = RenderOpts {
        anim: anim.to_string(),
        time: light.to_string(),
        // (a thing stands on no ground of its own in a game; a scene keeps its own)
        ground: if scene { String::new() } else { "none".into() },
        crop: !scene,
        pad: 2,
        palette: palette.to_vec(),
        ..Default::default()
    };
    // every frame, then a cell that holds each of them with the origin in one place, at least 8 pixels round it
    // (4 below), as the server's sheet has
    let (mut left, mut right, mut up, mut down) = (8, 8, 8, 4);
    let mut drawn = Vec::with_capacity(frames as usize);
    let mut pixels = 0;
    for fi in 0..frames {
        // (a declared one-shot ends on its last pose; a loop comes round to its first)
        let t = if explicit && frames > 1 { fi as f64 / (frames - 1) as f64 } else { fi as f64 / frames as f64 };
        let r = model.render(&RenderOpts { t, ..base.clone() });
        pixels += r.image.w as u64 * r.image.h as u64;
        if pixels > room {
            return None;
        }
        left = left.max(r.anchor_x);
        right = right.max(r.image.w as i32 - r.anchor_x);
        up = up.max(r.anchor_y);
        down = down.max(r.image.h as i32 - r.anchor_y);
        drawn.push(r);
    }
    // (the origin's column counts on the right: as wide on both sides, flip mirrors the cell onto itself)
    left = left.max(right - 1);
    right = left + 1;
    let (cw, ch) = ((left + right) as usize, (up + down) as usize);
    let w = cw * frames as usize;
    if w as u64 * ch as u64 > room {
        return None;
    }
    let mut rgba = vec![0u8; w * ch * 4];
    for (fi, r) in drawn.iter().enumerate() {
        let (dx, dy) = (fi * cw + (left - r.anchor_x) as usize, (up - r.anchor_y) as usize);
        let row = r.image.w as usize * 4;
        for y in 0..r.image.h as usize {
            let at = ((dy + y) * w + dx) * 4;
            rgba[at..at + row].copy_from_slice(&r.image.rgba[y * row..(y + 1) * row]);
        }
    }
    Some(Sheet {
        image: Image { w: w as u32, h: ch as u32, rgba }.into(),
        cell: [cw as u32, ch as u32],
        anchor: [left, up],
        sides: 1,
        frames,
        fps: if model.fps() > 0 { model.fps() as f32 } else { 8.0 },
        looped: !plays_once(model, anim),
    })
}

/// How many frames an animation is drawn in: the model's own number (to a multiple of 4), else 16 for a declared
/// one-shot, 4 where there is more than one animation or a scene, 1 for a thing that stands still. The server's
/// compiler writes 4 into a character, enemy or vehicle of one animation (`engine.PXModel`): a model has no kind.
fn frames_of(model: &Model, explicit_once: bool) -> u32 {
    match model.frames() {
        n if n > 1 => (n.min(256) + 3) / 4 * 4,
        1 => 1,
        _ if explicit_once => 16,
        _ if model.anims().len() > 1 || model.is_scene() => 4,
        _ => 1,
    }
}

/// Whether an animation plays once and stays on its last frame: declared `once`, or named for something that
/// happens once (die, open, jump …) and not declared a loop. As the Go engine that compiles the models decides it.
pub fn plays_once(model: &Model, anim: &str) -> bool {
    if model.is_once(anim) {
        return true;
    }
    if model.loops().iter().any(|a| a.eq_ignore_ascii_case(anim)) {
        return false;
    }
    let low = anim.trim().to_lowercase();
    !low.is_empty() && (ONE_SHOT.contains(&low.as_str()) || low.split(['-', '_', ' ']).any(|w| ONE_SHOT.contains(&w)))
}

/// The names of animations that happen once: the same list as in the Go engine, so that sheet and model
/// agree.
const ONE_SHOT: [&str; 122] = [
    "fall", "falling", "topple", "collapse", "tip", "tumble", "drop", "knockdown", "knock", "break", "shatter",
    "smash", "crack", "destroy", "destruct", "crumble", "crush", "squash", "splat", "snap", "split", "explode",
    "explosion", "detonate", "boom", "burst", "disintegrate", "die", "death", "ko", "faint", "defeat", "vanish",
    "disappear", "despawn", "fade", "open", "close", "shut", "lock", "unlock", "deploy", "retract", "fold",
    "unfold", "activate", "deactivate", "trigger", "toggle", "spawn", "appear", "emerge", "hatch", "pop", "land",
    "landing", "takeoff", "liftoff", "launch", "impact", "crash", "sink", "submerge", "melt", "freeze", "ignite",
    "extinguish", "transform", "morph", "teleport", "warp", "abduct", "hit", "hurt", "damage", "stagger",
    "knockback", "attack", "slash", "strike", "stab", "punch", "kick", "stomp", "slam", "bash", "shoot", "fire",
    "cast", "throw", "toss", "jump", "hop", "leap", "dodge", "dash", "flip", "pickup", "grab", "collect", "reload",
    "draw", "sheathe", "sit", "stand", "getup", "wake", "bow", "salute", "fallen", "umfallen", "zerbrechen",
    "brechen", "kaputt", "sterben", "explodieren", "oeffnen", "schliessen", "springen", "landen", "angriff",
    "treffer",];

/// The game's palette as a model reads it: every name with its colour as "#rrggbb" (a model's colours are solid: an
/// alpha is left out), resolved as the game's own drawing resolves it (`gfx::Palette`: a name as written, then in any
/// case, names leading to names, magenta for what ends in no colour). The model's own palette and the project's look
/// still come first: the game's names colour only the materials neither defines.
fn colours(palette: &BTreeMap<String, String>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = crate::gfx::Palette::new(palette).entries().map(|(k, c)| (k.to_string(), c.hex())).collect();
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pal(kv: &[(&str, &str)]) -> BTreeMap<String, String> {
        kv.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn the_palette_is_followed_to_its_colours() {
        let mut p = pal(&[("sky", "#070717"), ("hull", "sky"), ("Cyan", "#6CE"), ("glass", "cyan")]);
        p.extend(pal(&[("lamp", "#ffd75e80"), ("loop", "loop"), ("bad", "#12"), ("lost", "nowhere")]));
        let got: BTreeMap<String, String> = colours(&p).into_iter().collect();
        assert_eq!(got["sky"], "#070717");
        assert_eq!(got["hull"], "#070717");
        assert_eq!(got["Cyan"], "#66ccee");
        assert_eq!(got["glass"], "#66ccee");
        assert_eq!(got["lamp"], "#ffd75e");
        for k in ["loop", "bad", "lost"] {
            assert_eq!(got[k], "#ff00ff", "{k}");
        }
    }

    #[test]
    fn lights_are_three_words() {
        assert_eq!(light_of(" Night "), Ok("night"));
        assert!(light_of("noon").unwrap_err().contains("“dusk”"));
    }
}
