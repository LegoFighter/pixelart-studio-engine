//! The running game: its sprites, camera and input, and the Lua that moves them.

use crate::hands::{self, Ground, Job};
use crate::game::{GameDef, Source};
use crate::gfx::{self, Blend, Frame, Look, Op, Pen, Picture, Rgba, Src};
use crate::glide::{self, Glide};
use crate::guard;
use crate::controls::Window;
use crate::input::Input;
use crate::lua_api;
use crate::made;
use crate::zoom::Lens;
use crate::sheet::{Pictures, Sheet, ANIMS_MOST, PIXELS_MOST};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// A sound the game asked for; the host plays it. `pitch` is the speed to play it at (1: as recorded, 2: an octave
/// up and half as long), its random jitter already in it.
#[derive(Clone, Debug, PartialEq)]
pub enum SoundEvent {
    /// `side`: where it comes from, -1 left to 1 right (`synth::ears`); 0, the middle, unless the game says otherwise.
    Play { name: String, file: Option<String>, volume: f32, pitch: f32, side: f32 },
    Loop { name: String, file: Option<String> },
    Stop { name: String },
    /// A cue the game made in code (`sound.synth`, `sound.sfx`), rendered by the runtime (synth.rs): the host plays
    /// these samples once at `volume`, which never takes them past full scale, from `side` as above. `name`: what
    /// `sound.sfx` called it, "cue" for one described where it is played.
    Cue { name: String, pcm: Rc<crate::synth::Pcm>, volume: f32, side: f32 },
    /// The game holds a sound (`sound.hold`). `held` is the same for all of them: the host keeps it, asks it for samples
    /// (`Holds::pull`) until there are none, and again from the next such event on, and plays them at the level of
    /// `Volume`.
    Hold { held: crate::hold::Held },
    /// How loud everything the game plays is from now on, files and cues alike: 0 to 1 (`sound.volume`; 0 while
    /// `sound.mute(true)` holds). A game that never asks is at 1 and sends none.
    Volume { volume: f32 },
    /// A song the game began or asked for (`music.play`; `name`: what it calls it). `music` is the same for all songs
    /// of a game: the host keeps it, asks it for samples for as long as the game runs (`Player::pull`) and plays them
    /// at the level of `Volume`. A host that plays no music leaves it, and the bars pass by the time of the game.
    Music { name: String, music: crate::music::Music },
}

/// An asset: its animations by name; "default" is the sheet the server draws first.
pub struct Asset {
    pub anims: HashMap<String, Sheet>,
    pub first: String,
}

#[derive(Clone, Debug)]
pub struct Sprite {
    /// where in the scripts it was made, last moved, last given an animation (for a marked place: which code it is)
    pub made: Option<Rc<Origin>>,
    pub moved: Option<Rc<Origin>>,
    pub played: Option<Rc<Origin>>,
    pub asset: String,
    pub name: Option<String>,
    pub anim: String,
    pub t: f32,
    pub fps: Option<f32>,
    pub playing: bool,
    pub x: f32,
    pub y: f32,
    pub dir: u32,
    pub flip: bool,
    pub visible: bool,
    pub layer: i32,
    pub scale: u32,
    /// where it faces, in degrees (0 towards the viewer, then round as the sheet's rows go): the nearest of however many
    /// directions its sheet was drawn in; none: `dir`, one of eight
    pub angle: Option<f32>,
    /// a turn in the picture's own plane, in degrees clockwise (a turret, a shot, a ship seen from the side)
    pub spin: f32,
    /// drawn all in one colour while set (`sprite.tint = "#ffffff"`: the flash of a hit; nil: its own colours)
    pub tint: Option<u32>,
    /// squash and stretch on top of `scale` (1: none; 1.3 and 0.7 a landing)
    pub sx: f32,
    pub sy: f32,
    /// a 1 px outline round what is drawn, in screen pixels (pixel-core's sprite outline)
    pub outline: Option<Rgba>,
    /// how much of it shows, 0..1
    pub alpha: f32,
    /// drawn upside down
    pub flipy: bool,
}

impl Default for Sprite {
    fn default() -> Sprite {
        Sprite {
            made: None,
            moved: None,
            played: None,
            asset: String::new(),
            name: None,
            anim: String::new(),
            t: 0.0,
            fps: None,
            playing: true,
            x: 0.0,
            y: 0.0,
            dir: 0,
            flip: false,
            visible: true,
            layer: 0,
            scale: 1,
            angle: None,
            spin: 0.0,
            tint: None,
            sx: 1.0,
            sy: 1.0,
            outline: None,
            alpha: 1.0,
            flipy: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Camera {
    pub x: f32,
    pub y: f32,
    pub follow: Option<SpriteId>,
    pub shake: f32,
    pub shake_left: f32,
    /// the world is shown where the camera is to a part of a pixel, not on the nearest whole one (glide.rs)
    pub glide: bool,
    /// how large the world is shown (zoom.rs): 1 as it is drawn
    pub zoom: f32,
}

impl Default for Camera {
    fn default() -> Camera {
        Camera { x: 0.0, y: 0.0, follow: None, shake: 0.0, shake_left: 0.0, glide: false, zoom: 1.0 }
    }
}

/// A place in the game's scripts: the file, the line, and the functions that led there (outermost first, up to
/// three: "update › move_ghouls").
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Origin {
    pub file: String,
    pub line: usize,
    pub funcs: Vec<String>,
}

impl Origin {
    pub fn said(&self) -> String {
        if self.funcs.is_empty() {
            format!("{}:{}", self.file, self.line)
        } else {
            format!("{}:{} in {}", self.file, self.line, self.funcs.join(" › "))
        }
    }
}

/// A draw on the game's screen: asked for by gfx, recorded, and composed with the sprites by `render()`.
pub(crate) struct Draw {
    /// its layer; None: over every sprite (the default: the HUD)
    pub layer: Option<i32>,
    /// in world coordinates, moving with the camera and its shake like the sprites; else screen pixels
    pub world: bool,
    pub blend: Blend,
    pub op: Op,
}

impl Draw {
    /// Where it comes in the order of layers (the top after every sprite's).
    fn depth(&self) -> i64 {
        self.layer.map_or(i64::MAX, i64::from)
    }

    /// Part of the game's own screen (the HUD, menus, banners): on the top layer, in screen pixels.
    fn ui(&self) -> bool {
        self.layer.is_none() && !self.world
    }
}

/// One of the things a picture is made of.
#[derive(Clone, Copy)]
pub(crate) enum Item<'a> {
    Sprite(&'a Sprite),
    Draw(&'a Draw),
}

impl Item<'_> {
    /// It moves with the camera.
    fn world(&self) -> bool {
        match self {
            Item::Sprite(_) => true,
            Item::Draw(d) => d.world,
        }
    }
}

/// Where the following gfx calls go (gfx.layer, gfx.world, gfx.blend, gfx.target).
#[derive(Clone, Default)]
pub(crate) struct DrawState {
    pub layer: Option<i32>,
    pub world: bool,
    pub blend: Blend,
    /// an image drawn into at once instead of the screen
    pub target: Option<Rc<Picture>>,
}

/// The screen draws of this frame, and where the following ones go. Clearing them (a new frame) puts that back to
/// the defaults too: the top layer, screen pixels, normal blending, the screen.
#[derive(Default)]
pub(crate) struct Draws {
    list: Vec<Draw>,
    pub now: DrawState,
    /// what the list holds, in bytes (`DRAWS_MOST`)
    held: usize,
    /// the draw that wiped the top layer (`gfx.clear` without a layer): whatever goes to a lower one after it is not seen
    pub wiped: Option<usize>,
    /// what stands for the screen while a frame of `sprite.sheet` is drawn (lua_sheet.rs)
    pub page: Option<Rc<Picture>>,
}

impl Draws {
    pub fn clear(&mut self) {
        self.list.clear();
        self.now = DrawState::default();
        self.held = 0;
        self.wiped = None;
    }

    pub fn push(&mut self, d: Draw) {
        self.list.push(d);
    }

    /// Counts `bytes` more held by this picture's draws; false when that is more than `DRAWS_MOST`.
    pub fn hold(&mut self, bytes: usize) -> bool {
        let held = self.held.saturating_add(bytes);
        if held > DRAWS_MOST {
            return false;
        }
        self.held = held;
        true
    }
}

impl std::ops::Deref for Draws {
    type Target = [Draw];

    fn deref(&self) -> &[Draw] {
        &self.list
    }
}

/// A sprite's number: its slot in the low 32 bits and the slot's generation in the high 32. A slot is used again
/// once its sprite is removed, under a new generation, so a number Lua kept from a removed sprite never reaches the
/// sprite that took its slot (it answers "removed").
pub type SpriteId = u64;

/// What Lua and the host share.
pub struct State {
    pub def: GameDef,
    pub assets: HashMap<String, Asset>,
    /// the assets drawn from their compiled models, in the game's light and palette (models.rs)
    pub models: crate::models::Models,
    pub sprites: Vec<Option<Sprite>>,
    /// the generation of each slot of `sprites`
    pub(crate) gens: Vec<u32>,
    /// no slot of `sprites` before this one is free
    pub(crate) free: usize,
    pub camera: Camera,
    pub input: Input,
    /// the game time each name was last pressed at, until `input.buffered` takes that press
    pub(crate) presses: HashMap<String, f64>,
    /// what the game keeps between runs (`save.*`)
    pub(crate) save: crate::lua_save::Save,
    /// the state of the random pitch offsets of `sound.play` (xorshift; never 0)
    pub(crate) jitter_seed: u64,
    /// the cues the game defined and rendered, those sounding, its volume and mute (lua_sound.rs)
    pub(crate) synth: crate::lua_sound::Synth,
    /// the songs the game defined, and the one that plays (lua_music.rs)
    pub(crate) score: crate::lua_music::Score,
    pub time: f64,
    pub sounds: Vec<SoundEvent>,
    pub log: Vec<String>,
    pub quit: bool,
    /// what the last finished round came to, in the player's words, until the host asks (game.share); empty: taken back
    pub share: Option<String>,
    /// the game reads the wheel: a page leaves it to the game (`Runtime::wheels`)
    pub wheel_asked: bool,
    /// the game asks for the second gamepad: each one is a player's own (`Runtime::pads_apart`)
    pub pads_apart: bool,
    /// the names the game asks the input for, and those its scripts have written in them (controls.rs)
    pub(crate) asked: std::collections::HashSet<String>,
    pub(crate) written: std::collections::HashSet<String>,
    /// what the player made of the keys and the gamepad's buttons, kept with the save
    pub(crate) binds: crate::input::Binds,
    /// the game asked for the window that assigns them (`input.controls()`)
    pub(crate) assign: bool,
    /// what the log has been told and is not told again (`once`)
    said: std::collections::HashSet<String>,
    /// the game's rules as a state machine, and how the running game holds to them (rules.rs)
    pub rules: crate::rules::Rules,
    pub(crate) draws: Draws,
    /// where each of `draws` was asked for, in the same order
    pub(crate) draw_at: Vec<Option<Rc<Origin>>>,
    /// the places in the scripts looked up so far
    pub(crate) places: lua_api::Places,
    /// the game's palette (game.json "palette"), every name resolved to its colour
    pub palette: gfx::Palette,
    /// the images the game made (gfx.art, gfx.canvas, sprite.art, sprite.sheet) and the pixels they hold together
    pub images: gfx::Images,
    /// the assets the scripts made, in the order in which each was made first (made.rs)
    pub(crate) made: Vec<String>,
    /// scripts/sprites.lua makes some that are not there yet, since main.lua still runs
    pub(crate) made_later: bool,
    /// the game's function the host is calling (init, update, draw)
    pub(crate) calling: String,
    /// how many turns and calls one call may take: `FRAME_BUDGET`, or fewer (`Runtime::load_within`)
    pub(crate) most: u64,
    /// the most of its budget a call has used so far (`Runtime::busiest`)
    pub(crate) busiest: u64,
    /// what the frames of `sprite.sheet` may take before the call that runs is over (lua_sheet.rs)
    pub(crate) sheets_left: u64,
    /// why the script was stopped for good: it ran too long in one frame, or its memory is full
    pub(crate) stopped: Option<String>,
}

/// `s` cut to `most` bytes at most, between two characters.
pub(crate) fn cut(s: &mut String, most: usize) {
    if s.len() > most {
        let end = (0..=most).rev().find(|i| s.is_char_boundary(*i)).unwrap_or(0);
        s.truncate(end);
    }
}

impl State {
    /// The place in the world that lies at the screen's top left: the camera with its shake.
    fn corner(&self) -> (f32, f32) {
        let mut shake = (0.0, 0.0);
        if self.camera.shake_left > 0.0 {
            let t = self.time as f32 * 60.0;
            shake = ((t * 12.9898).sin() * self.camera.shake, (t * 78.233).cos() * self.camera.shake);
        }
        let z = self.camera.zoom;
        (self.camera.x - self.def.width as f32 / 2.0 / z + shake.0 / z, self.camera.y - self.def.height as f32 / 2.0 / z + shake.1 / z)
    }

    /// The place in the world that is shown at this place of the screen.
    pub fn world_at(&self, x: f32, y: f32) -> (f32, f32) {
        let ((left, top), z) = (self.corner(), self.camera.zoom);
        if z == 1.0 { (left.round() + x, top.round() + y) } else { (left + x / z, top + y / z) }
    }

    /// The pixel of the world a pixel of the picture shows.
    pub fn pixel_at(&self, x: i32, y: i32) -> (i32, i32) {
        if self.camera.zoom == 1.0 {
            let (left, top) = self.view();
            return (left.saturating_add(x), top.saturating_add(y));
        }
        let (x, y) = self.world_at(x as f32 + 0.5, y as f32 + 0.5);
        (x.floor() as i32, y.floor() as i32)
    }

    /// The place on the screen where this place in the world is shown.
    pub fn screen_at(&self, x: f32, y: f32) -> (f32, f32) {
        let ((left, top), z) = (self.corner(), self.camera.zoom);
        if z == 1.0 { (x - left.round(), y - top.round()) } else { ((x - left) * z, (y - top) * z) }
    }

    /// The pixel of the world at the top left of the picture `render` draws: the camera on whole pixels. (Of a camera that
    /// zooms ask `world_at`.)
    pub fn view(&self) -> (i32, i32) {
        let (left, top) = self.corner();
        (left.round() as i32, top.round() as i32)
    }

    /// The sprites that show, the lowest first: by layer, and in a layer by y (the same y: by slot).
    fn in_order(&self) -> Vec<&Sprite> {
        let mut sprites: Vec<&Sprite> = self.sprites.iter().flatten().filter(|s| s.visible).collect();
        sprites.sort_by(|a, b| a.layer.cmp(&b.layer).then(a.y.total_cmp(&b.y)));
        sprites
    }

    /// The slot of the sprite one sees at a pixel of the picture: the highest that leaves something there. Where its
    /// sheet is empty, one sees what lies under it.
    pub fn sprite_at(&self, x: i32, y: i32) -> Option<usize> {
        let (x, y) = self.pixel_at(x, y);
        let mut one = Frame::new(1, 1);
        // (that one pixel is drawn as `render` draws it, on black and on white: what is empty changes neither)
        let mut shows = |s: &Sprite| {
            [0x000000, 0xffffff].into_iter().any(|ground| {
                one.clear(ground);
                self.lay(Item::Sprite(s), &mut one, (x, y), (0, 0));
                one.px[0] != ground
            })
        };
        let hit = self.in_order().into_iter().rev().find(|s| shows(s))?;
        self.sprites.iter().position(|s| s.as_ref().is_some_and(|s| std::ptr::eq(s, hit)))
    }

    /// Everything the picture is made of, the lowest first.
    fn items(&self) -> Vec<Item<'_>> {
        let sprites = self.in_order();
        let mut draws: Vec<&Draw> = self.draws.iter().collect();
        draws.sort_by_key(|d| d.depth()); // (stable: the order asked for stays within a layer)
        let mut items = Vec::with_capacity(sprites.len() + draws.len());
        let (mut si, mut di) = (0, 0);
        while si < sprites.len() || di < draws.len() {
            if si < sprites.len() && (di == draws.len() || sprites[si].layer as i64 <= draws[di].depth()) {
                items.push(Item::Sprite(sprites[si]));
                si += 1;
            } else {
                items.push(Item::Draw(draws[di]));
                di += 1;
            }
        }
        items
    }

    /// Lays one of them on a frame: `world` is the place in the world at the frame's top left, `screen` where the
    /// screen's top left lies in the frame.
    fn lay(&self, item: Item<'_>, frame: &mut Frame, camera: (i32, i32), screen: (i32, i32)) {
        let all = (0, 0, frame.w, frame.h);
        self.lay_in(item, frame, all, camera, screen);
    }

    /// The same on a band of a picture `high` rows high, `above` of them above it: camera and screen are the picture's.
    pub(crate) fn lay_band(&self, item: Item<'_>, band: &mut Frame, (above, high): (u32, u32), camera: (i32, i32), screen: (i32, i32)) {
        let all = (0, 0, band.w, band.h);
        self.lay_on(item, band, all, (above, high), (camera.0, camera.1 + above as i32), (screen.0, screen.1 - above as i32));
    }

    /// The same, where the picture is only this part (x, y, w, h) of the frame.
    fn lay_in(&self, item: Item<'_>, frame: &mut Frame, part: (u32, u32, u32, u32), camera: (i32, i32), screen: (i32, i32)) {
        self.lay_on(item, frame, part, (0, part.3), camera, screen);
    }

    fn lay_on(&self, item: Item<'_>, frame: &mut Frame, part: (u32, u32, u32, u32), (above, high): (u32, u32), (cx, cy): (i32, i32), screen: (i32, i32)) {
        match item {
            Item::Sprite(s) => {
                if let Some(sh) = self.sheet_of(s) {
                    let src = Src::cell(sh, side_of(s, sh.sides), sh.frame_at(s.t, s.fps));
                    let look = Look { scale: s.scale.max(1) as f32, sx: s.sx, sy: s.sy, spin: s.spin, flip: s.flip, flipy: s.flipy, tint: s.tint, outline: s.outline, alpha: s.alpha as f64 };
                    // (floored, as gfx's shapes are, so a glow or a shape drawn at a sprite's place meets it exactly)
                    Pen::part(frame, part, -cx, -cy, Blend::Normal).on_band(above, high).image(&src, s.x.floor() as i32, s.y.floor() as i32, &look);
                }
            }
            Item::Draw(d) => {
                let (ox, oy) = if d.world { (-cx, -cy) } else { screen };
                d.op.run(&mut Pen::part(frame, part, ox, oy, d.blend).on_band(above, high));
            }
        }
    }

    /// A colour as a script writes it (`Palette::color`). One that cannot be read is magenta, and the log says which.
    pub(crate) fn colour(&mut self, s: &str) -> Rgba {
        self.palette.get(s).or_else(|| gfx::parse_hex(s)).unwrap_or_else(|| {
            let mut name = s.to_string();
            cut(&mut name, 60);
            self.once(format!("the colour “{name}” is neither in the palette of game.json nor a \"#rrggbb\": drawn magenta"));
            Rgba::MAGENTA
        })
    }

    /// A line for the game's log that is said once, however often it is true.
    pub(crate) fn once(&mut self, line: String) {
        if self.said.len() < 100 && self.said.insert(line.clone()) {
            self.note(line);
        }
    }

    /// A line for the game's log. A line longer than `LOG_LINE` is cut; past `LOG_LINES` lines that no host has taken
    /// yet the rest is left out, with a line that says so.
    pub(crate) fn note(&mut self, mut line: String) {
        if line.len() > LOG_LINE {
            cut(&mut line, LOG_LINE);
            line.push('…');
        }
        match self.log.len() {
            n if n < LOG_LINES => self.log.push(line),
            LOG_LINES => self.log.push(format!("(more than {LOG_LINES} lines at once: the rest is left out)")),
            _ => {}
        }
    }

    /// A sound for the host to play. Past `SOUNDS_MOST` that no host has taken yet it is left out.
    pub(crate) fn ask(&mut self, mut sound: SoundEvent) {
        if let SoundEvent::Play { name, .. } | SoundEvent::Loop { name, .. } | SoundEvent::Stop { name } = &mut sound {
            cut(name, NAME_MOST);
        }
        if self.sounds.len() < SOUNDS_MOST {
            self.sounds.push(sound);
        }
    }

    /// Remembers that the scripts made this asset.
    pub(crate) fn keep_made(&mut self, name: String) {
        if !self.made.contains(&name) {
            self.made.push(name);
        }
    }

    pub fn spawn(&mut self, asset: &str, x: f32, y: f32) -> Result<SpriteId, String> {
        let a = self.assets.get(asset).ok_or_else(|| {
            let later = if self.made_later && self.made.is_empty() { ": scripts/sprites.lua makes its sprites when main.lua has run through, for init() to use them. To have them sooner, write require(\"sprites\") at the head of main.lua" } else { "" };
            format!("there is no asset “{asset}” in this game{later}")
        })?;
        let s = Sprite { asset: asset.into(), anim: a.first.clone(), x, y, ..Sprite::default() };
        // (the first free slot)
        self.free = (self.free..self.sprites.len()).find(|&i| self.sprites[i].is_none()).unwrap_or(self.sprites.len());
        if self.free < self.sprites.len() {
            let i = self.free;
            self.sprites[i] = Some(s);
            self.gens[i] = self.gens[i].wrapping_add(1);
            return Ok(self.id_of(i));
        }
        if self.sprites.len() >= SPRITES_MOST {
            return Err(format!("the game has {SPRITES_MOST} sprites, as many as it may; take away the ones it no longer needs (s:remove())"));
        }
        self.sprites.push(Some(s));
        self.gens.push(0);
        Ok(self.id_of(self.sprites.len() - 1))
    }

    /// The number of the sprite in slot i now.
    pub fn id_of(&self, i: usize) -> SpriteId {
        (self.gens[i] as u64) << 32 | i as u64
    }

    /// The slot of a sprite, if that sprite is still there.
    fn slot(&self, id: SpriteId) -> Option<usize> {
        let i = (id & 0xffff_ffff) as usize;
        (self.gens.get(i) == Some(&((id >> 32) as u32)) && self.sprites.get(i).is_some_and(|s| s.is_some())).then_some(i)
    }

    pub fn sprite(&self, id: SpriteId) -> Option<&Sprite> {
        self.slot(id).and_then(|i| self.sprites[i].as_ref())
    }

    pub fn sprite_mut(&mut self, id: SpriteId) -> Option<&mut Sprite> {
        self.slot(id).and_then(|i| self.sprites[i].as_mut())
    }

    /// Takes a sprite out; false if it was gone already.
    pub fn remove(&mut self, id: SpriteId) -> bool {
        match self.slot(id) {
            Some(i) => {
                self.sprites[i] = None;
                self.free = self.free.min(i);
                if self.camera.follow == Some(id) {
                    self.camera.follow = None;
                }
                true
            }
            None => false,
        }
    }

    pub fn sheet_of(&self, s: &Sprite) -> Option<&Sheet> {
        // (an asset with a model is drawn from it, each animation the first time it is shown)
        if let Some(sh) = self.models.sheet(&s.asset, &s.anim) {
            return Some(sh);
        }
        let a = self.assets.get(&s.asset)?;
        a.anims.get(&s.anim).or_else(|| a.anims.get(&a.first))
    }

    /// The box a sprite covers in the world: x, y, w, h.
    pub fn bounds(&self, id: SpriteId) -> Option<(f32, f32, f32, f32)> {
        let s = self.sprite(id)?;
        let sh = self.sheet_of(s)?;
        let k = s.scale.max(1) as f32;
        Some((
            s.x - sh.anchor[0] as f32 * k,
            s.y - sh.anchor[1] as f32 * k,
            sh.cell[0] as f32 * k,
            sh.cell[1] as f32 * k,
        ))
    }
}

/// What a running game takes: the bytes of its Lua, the draws of its last picture, its sprites.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Held {
    pub lua: usize,
    pub draws: usize,
    pub sprites: usize,
}

impl Held {
    /// The larger of the two, number by number.
    pub fn most(self, other: Held) -> Held {
        Held { lua: self.lua.max(other.lua), draws: self.draws.max(other.draws), sprites: self.sprites.max(other.sprites) }
    }
}

/// What came of a call into the game's Lua, in words when it did not run through: why the script was stopped, whatever
/// the script made of it on the way out, else its error.
fn ran_through(state: &RefCell<State>, ran: mlua::Result<()>) -> Result<(), String> {
    match (state.borrow().stopped.clone(), ran) {
        (Some(why), _) => Err(why),
        (None, ran) => ran.map_err(lua_api::says),
    }
}

/// A game, loaded and running.
pub struct Runtime {
    pub state: Rc<RefCell<State>>,
    lua: mlua::Lua,
    started: bool,
    pub error: Option<String>,
    /// real time `frame` was given and has not run as steps yet (less than one step after each frame)
    acc: f64,
    /// a picture was drawn: the very first `frame` draws even when no step is due yet
    drawn: bool,
    paused: bool,
    /// how many processors draw a picture (`set_hands`)
    hands: usize,
    /// what a camera that zooms draws in (zoom.rs): the world, and what was there before it
    lens: RefCell<(Frame, Frame)>,
    /// the window that assigns the keys is open: the game stands still
    window: RefCell<Option<Window>>,
}

/// The turns of loops and calls of functions one call into a game's Lua may take before it is stopped (a loop that
/// never ends must not hang the player). What takes longer counts for more: 1 for each 16 instructions of a loop or of
/// a function written in Lua, 1 for each new table, text or function, 100 for a new coroutine (`vendor/lua-src`).
///
/// Chosen with a town whose streets are painted in Lua while one walks: its busiest step takes 8 million,
/// its loading 17 million in one call. An endless loop is over in 0.3 s when it does nothing, and in a few seconds
/// when it makes tables and texts.
pub const FRAME_BUDGET: u64 = 100_000_000;

/// The memory a game's Lua may take: its tables, texts and functions. Past it the game is stopped. Our own games take
/// 1 to 2 MB (`examples/measure.rs`; 18,000 steps each), so this is more than a hundred times what they do.
pub const LUA_MEMORY: usize = 256 << 20;
/// What the draws of one picture may take in the runtime: about 300,000 draws, where Cablecar Otter, which draws all
/// of its picture in code, asks for 24,000 at most.
pub const DRAWS_MOST: usize = 128 << 20;
/// The most sprites a game has at a time.
pub const SPRITES_MOST: usize = 100_000;
/// The most lines and sounds that wait for the host, and the most bytes of one line and of one name.
pub const LOG_LINES: usize = 1_000;
pub const LOG_LINE: usize = 2_000;
pub const SOUNDS_MOST: usize = 10_000;
pub const NAME_MOST: usize = 200;
/// The most characters of a sentence offered for sharing (game.share).
pub const SHARE_MOST: usize = 200;

/// The game's step: `update` always gets this dt (a fixed 60 Hz, as pixel-core runs its games, so a
/// game moves the same on a 60 Hz, a 144 Hz and a slow screen).
pub const STEP: f32 = 1.0 / 60.0;
/// The most real time one `frame` counts: after a stall (a hidden tab, a breakpoint, a slow machine) the game goes on
/// a little later instead of racing to catch up (pixel-core's 0.1 s).
pub const MAX_ELAPSED: f32 = 0.1;
/// The most steps one `frame` runs.
pub const MAX_STEPS: u32 = 6;

impl Runtime {
    /// Loads `game.json`, every model or sheet and the entry script.
    pub fn load(src: Rc<dyn Source>) -> Result<Runtime, String> {
        Runtime::load_as(src, FRAME_BUDGET, None)
    }

    /// The same, with at most `budget` turns of loops and calls of functions in one call: for a script that must not hold up the window
    /// it is a small part of (a slide). Its chances are the same every time.
    pub fn load_within(src: Rc<dyn Source>, budget: u64) -> Result<Runtime, String> {
        Runtime::load_as(src, budget, Some(0))
    }

    /// The same, with what `math.random` begins with given (as `math.randomseed(seed)` at the head of the script would
    /// do it): the same game with the same inputs is the same run again then. Without one, every start is another.
    pub fn load_seeded(src: Rc<dyn Source>, seed: Option<i64>) -> Result<Runtime, String> {
        Runtime::load_as(src, FRAME_BUDGET, seed)
    }

    fn load_as(src: Rc<dyn Source>, budget: u64, seed: Option<i64>) -> Result<Runtime, String> {
        let own = src.read(made::SCRIPT).ok();
        // (whoever only wants sprites writes sprites.lua and nothing else)
        let raw = match src.read("game.json") {
            Err(_) if own.is_some() && src.read("scripts/main.lua").is_err() => made::GAME.into(),
            raw => raw?,
        };
        let def: GameDef = serde_json::from_slice(&raw).map_err(|e| format!("game.json: {e}"))?;
        let screen = 1..=crate::game::SCREEN_MOST;
        if !screen.contains(&def.width) || !screen.contains(&def.height) {
            return Err(format!("the game's screen is {} × {} pixels in game.json, and each side is 1 to {} at most", def.width, def.height, screen.end()));
        }
        let mut assets = HashMap::new();
        let mut models = crate::models::Models::new(&def.light, &def.palette).map_err(|e| format!("game.json: {e}"))?;
        let mut notes: Vec<String> = def.unread().into_iter().chain(crate::game::misread(&raw)).collect();
        let anims: usize = def.assets.iter().map(|a| 1 + a.anims.len()).sum();
        if anims > ANIMS_MOST {
            return Err(format!("the game has {anims} assets and animations, and {ANIMS_MOST} are the most the Engine takes"));
        }
        // (a file is read once, however many assets and animations name it)
        let mut pictures = Pictures::default();
        let mut read: HashMap<&str, Result<Rc<pxs_model::Model>, String>> = HashMap::new();
        for a in &def.assets {
            // an asset with a model is drawn from it and needs no sheet; one that does not read falls back to its
            // sheets (it may be newer than this runtime), and is an error only without them
            if let Some(path) = &a.model {
                match read.entry(path).or_insert_with(|| src.read(path).and_then(|b| pxs_model::Model::read(&b).map(Rc::new).map_err(|e| format!("{path}: {e}")))).clone() {
                    Ok(m) => {
                        models.insert(&a.name, m);
                        let first = a.anims.first().map_or_else(|| "default".to_string(), |x| x.name.clone());
                        assets.insert(a.name.clone(), Asset { anims: HashMap::new(), first });
                        continue;
                    }
                    Err(e) if !a.anims.is_empty() => notes.push(format!("{e}: {} is drawn from its sheets", a.name)),
                    Err(e) => return Err(e),
                }
            }
            let mut anims = HashMap::new();
            for an in &a.anims {
                let img = pictures.image(&an.image, &*src)?;
                let meta = pictures.meta(&an.meta, &*src)?;
                anims.insert(an.name.clone(), Sheet::new(img, &meta).map_err(|e| format!("{}: {e}", an.meta))?);
            }
            let first = a.anims.first().map(|x| x.name.clone()).ok_or_else(|| format!("asset {} has no sheet", a.name))?;
            assets.insert(a.name.clone(), Asset { anims, first });
        }
        models.beside(pictures.pixels);
        let state = Rc::new(RefCell::new(State {
            def: def.clone(),
            assets,
            models,
            sprites: vec![],
            gens: vec![],
            free: 0,
            camera: Camera { x: def.width as f32 / 2.0, y: def.height as f32 / 2.0, ..Default::default() },
            input: Input::default(),
            presses: HashMap::new(),
            save: Default::default(),
            jitter_seed: 0x9e37_79b9_7f4a_7c15,
            synth: Default::default(),
            score: Default::default(),
            time: 0.0,
            sounds: vec![],
            log: vec![],
            quit: false,
            share: None,
            wheel_asked: false,
            pads_apart: false,
            asked: Default::default(),
            written: Default::default(),
            binds: crate::input::Binds::default().of(crate::controls::named(&def)),
            assign: false,
            said: Default::default(),
            rules: src.read(crate::rules::FILE).map(|b| crate::rules::Rules::read(&b)).unwrap_or_default(),
            draws: Draws::default(),
            draw_at: vec![],
            places: Default::default(),
            palette: gfx::Palette::new(&def.palette),
            images: gfx::Images::default(),
            made: vec![],
            made_later: false,
            calling: String::new(),
            most: budget.min(FRAME_BUDGET),
            busiest: 0,
            sheets_left: budget.min(FRAME_BUDGET) * crate::lua_sheet::TIMES,
            stopped: None,
        }));
        {
            let mut st = state.borrow_mut();
            let flaws: Vec<String> = st.rules.flaws.iter().map(|f| format!("rules: {f}")).collect();
            for line in notes.into_iter().chain(flaws) {
                st.note(line);
            }
            for p in &def.scene {
                let id = st.spawn(&p.asset, p.x, p.y)?;
                let s = st.sprite_mut(id).unwrap();
                s.name = p.name.clone();
                s.layer = p.layer;
                s.dir = p.dir;
                s.flip = p.flip;
                if let Some(an) = &p.anim {
                    s.anim = an.clone();
                }
            }
        }
        let lua = lua_api::new_lua(state.clone(), src.clone()).map_err(|e| format!("lua: {e}"))?;
        if let Some(seed) = seed {
            let set = lua.globals().get::<mlua::Table>("math").and_then(|m| m.get::<mlua::Function>("randomseed")).and_then(|f| f.call::<()>(seed));
            set.map_err(|e| format!("lua: {e}"))?;
        }
        let entry = format!("scripts/{}", def.entry);
        let code = src.read(&entry);
        let ran = if own.is_some() && code.as_ref().map_or(true, |c| made::empty(c)) {
            made::show(&lua)
        } else {
            let code = code?;
            let own = own.is_some_and(|own| entry != made::SCRIPT && made::draws(&own));
            state.borrow_mut().made_later = own;
            let ran = lua_api::script(&lua, &code, &entry).exec();
            state.borrow_mut().made_later = false;
            if own { ran.and_then(|_| made::require(&lua)) } else { ran }
        };
        ran_through(&state, ran)?;
        // (the scripts have loaded: from here on the save is the host's to fill, and the game's to read from init on)
        state.borrow_mut().save.open = true;
        Ok(Runtime { state, lua, started: false, hands: 1, error: None, acc: 0.0, drawn: false, paused: false, lens: RefCell::new((Frame::new(0, 0), Frame::new(0, 0))), window: RefCell::new(None) })
    }

    /// The game's Lua itself, for tools that measure a game or hold a port to its original (a game's own
    /// checks): what they add to it is theirs, a player never does.
    pub fn lua(&self) -> &mlua::Lua {
        &self.lua
    }

    /// The most turns and calls one call of the game's functions took since this was asked last: how near a game comes
    /// to `FRAME_BUDGET`.
    pub fn busiest(&self) -> u64 {
        let mut st = self.state.borrow_mut();
        std::mem::take(&mut st.busiest)
    }

    fn call(&mut self, name: &str, dt: Option<f32>) -> Result<(), String> {
        let most = {
            let mut st = self.state.borrow_mut();
            st.calling = name.to_string(); // (a function the host calls has no name on Lua's stack)
            st.sheets_left = st.most * crate::lua_sheet::TIMES;
            st.places.calling = name.bytes().fold(0u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
            st.most
        };
        guard::grant(&self.lua, most).map_err(lua_api::says)?;
        let f: Option<mlua::Function> = self.lua.globals().get(name).ok();
        if let Some(f) = f {
            let ran = match dt {
                Some(dt) => f.call::<()>(dt),
                None => f.call::<()>(()),
            };
            let used = guard::used(&self.lua, most);
            {
                let mut st = self.state.borrow_mut();
                st.busiest = st.busiest.max(used);
            }
            if let Err(e) = ran_through(&self.state, ran) {
                // (a function that is not there: misspelt, or of another Engine than this one)
                if e.contains("attempt to call a nil value") {
                    self.state.borrow_mut().note("A function was called that is not there. If it is one of the Engine's: the reference has them all, and its part Changes says what became of older ones.".into());
                }
                return Err(e);
            }
        }
        Ok(())
    }

    /// Calls a function the game gave the host, with what a call of the host's own functions may take. An error of it is
    /// said and stops nothing, unless the script had to be stopped (guard.rs): then the game is over, as it would be there.
    pub(crate) fn ask<R: mlua::FromLuaMulti>(&mut self, calling: &str, f: &mlua::Function, args: impl mlua::IntoLuaMulti) -> Result<R, String> {
        let most = {
            let mut st = self.state.borrow_mut();
            st.calling = calling.to_string();
            st.sheets_left = st.most * crate::lua_sheet::TIMES;
            st.most
        };
        guard::grant(&self.lua, most).map_err(lua_api::says)?;
        let mut out = None;
        let ran = f.call::<R>(args).map(|r| out = Some(r));
        let ran = ran_through(&self.state, ran);
        if self.state.borrow().stopped.is_some() {
            self.error = ran.clone().err();
        }
        ran.map(|_| out.unwrap())
    }

    /// Runs the game for `elapsed` seconds of real time, the way pixel-core does: the time (at most
    /// 0.1 s of it) goes into an accumulator, `update(1/60)` runs while that holds a whole step (at most six), then
    /// `draw()` once if a step ran. The very first frame runs a step however little time passed, so `draw()` never sees
    /// a game that was set up and not yet updated. After each step the host's `input.pressed` and `input.released` are
    /// cleared; a frame that runs no step leaves them, so a press between two steps (a 144 Hz screen) is never lost.
    /// Returns the steps run; while paused it runs nothing. A script error stops the game's logic and is kept in `error`.
    pub fn frame(&mut self, elapsed: f32, input: &mut Input) -> u32 {
        if self.paused {
            return 0;
        }
        // (nothing for a clock that went back or is not a number)
        if elapsed > 0.0 {
            self.acc += elapsed.min(MAX_ELAPSED) as f64;
        }
        let step = STEP as f64;
        let mut steps = 0;
        if self.assigning(input) {
            while self.acc + 1e-6 >= step {
                self.acc -= step;
                steps += 1;
            }
            if steps > 0 {
                let closed = self.window.get_mut().as_mut().is_some_and(|w| w.step(&mut self.state.borrow_mut(), input));
                if closed {
                    *self.window.get_mut() = None;
                }
            }
            return steps;
        }
        // (a microsecond of slack: 0.1 s in f32 is a hair over six steps, 1/60 in f32 a hair over one)
        // (a screen of about 60 pictures a second gets one step a picture, though its clock says 16 ms now and 17 then,
        // or a picture came a little late: with a step now and none then, whatever moves would stutter. What the clock
        // says stays in the accumulator, so the game is never more than three quarters of a step off it.)
        let mut one = (0.75 * step..=1.25 * step).contains(&(elapsed as f64)) && (0.25 * step..step - 1e-6).contains(&self.acc);
        while steps < MAX_STEPS && (self.acc + 1e-6 >= step || std::mem::take(&mut one)) {
            self.acc -= step;
            self.update_step(STEP, input);
            input.end_frame();
            steps += 1;
        }
        if steps == 0 && !self.started {
            // (the step before the first picture; what is pressed stays for the next one, which the clock asks for)
            let mut still = input.clone();
            still.end_frame();
            self.update_step(STEP, &still);
            steps = 1;
        }
        if steps > 0 || !self.drawn {
            self.draw_step();
        }
        steps
    }

    /// Whether the window that assigns keys and buttons is open (controls.rs); it opens when somebody asked for it. What the
    /// player chose, and whether the gamepads are apart, is told to the input here.
    fn assigning(&mut self, input: &mut Input) -> bool {
        let mut st = self.state.borrow_mut();
        let window = self.window.get_mut();
        if input.binds != st.binds {
            input.binds = st.binds.clone();
        }
        input.own.apart = st.pads_apart;
        input.pads_now();
        let asked = input.asks_for_window(!st.asked.contains("key:f1") && !st.written.contains("key:f1"));
        if (std::mem::take(&mut st.assign) || asked) && window.is_none() && self.started && self.error.is_none() {
            *window = Some(Window::open(&st, input));
        }
        window.is_some()
    }

    /// Opens the window in which the player assigns the keys and the gamepad's buttons (a page's button for it).
    pub fn open_controls(&mut self) {
        self.state.borrow_mut().assign = true;
    }

    /// Whether that window is open: the game stands still, and Escape is the window's.
    pub fn controls_open(&self) -> bool {
        self.window.borrow().is_some()
    }

    /// `init()` and the picture it leaves, before any step: for a tool that holds a game against another one whose first
    /// picture is that. The players and the editor do not show it (`frame`).
    pub fn set_up(&mut self, input: &Input) {
        self.begin(input);
        self.start_once();
        self.draw_step();
    }

    /// One step of `dt` and a picture: init the first time, update(dt), the camera, the animations, draw(). For tests
    /// and hosts that keep their own time; the players and the editor call `frame`. A script error stops the game's
    /// logic and is kept in `error` (the frame still draws, with the error on it).
    pub fn step(&mut self, dt: f32, input: &Input) {
        self.update_step(dt, input);
        self.draw_step();
    }

    /// One of `frame`'s steps without its picture, whatever the clock says: for a run nobody watches, which is over
    /// sooner that way (an agent tries a game in the browser). What it came to is drawn with the next step of
    /// `frame`. Nothing happens once the game stopped with an error, quit or is paused.
    pub fn ahead(&mut self, input: &mut Input) {
        if self.paused || self.error.is_some() || self.quit() {
            return;
        }
        self.update_step(STEP, input);
        input.end_frame();
    }

    /// The picture of the moment without another step: after `ahead`, for whoever wants to see what that came to.
    pub fn redraw(&mut self) {
        if self.started && self.error.is_none() {
            self.draw_step();
        }
    }

    /// Seconds of real time until `frame` has a step to run (a host can sleep that long).
    pub fn due(&self) -> f32 {
        (STEP as f64 - self.acc).max(0.0) as f32
    }

    /// How many processors draw a picture (`hands.rs`): 1 until the host says that it has more to give.
    pub fn set_hands(&mut self, n: usize) {
        self.hands = n.max(1);
        hands::set(n);
    }

    /// Holds the game (the window lost the focus, the player paused it): while paused `frame` runs nothing and
    /// `render` lays a dim veil with "PAUSED" over the picture. The host releases what is held
    /// (`Input::release_all`), holds its sounds and, going on, starts its clock afresh.
    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    pub fn paused(&self) -> bool {
        self.paused
    }

    /// A step's input goes to the game and its presses are noted for `input.buffered`. The step starts with the
    /// default pen (the top layer, screen pixels, normal blending, the screen), whatever the last draw() left.
    fn begin(&mut self, input: &Input) {
        let mut st = self.state.borrow_mut();
        let now = st.time;
        for k in &input.pressed {
            st.presses.insert(k.clone(), now);
        }
        if !input.pressed.is_empty() {
            st.presses.insert("any".into(), now);
        }
        st.input = input.clone();
        st.draws.clear();
        st.draw_at.clear();
    }

    /// init(), once, before the first update or the first picture.
    fn start_once(&mut self) {
        if !self.started {
            self.started = true;
            if let Err(e) = self.call("init", None) {
                self.error = Some(e);
            }
        }
    }

    /// The logic of one step: init the first time, update(dt), then the clock, the animations and the camera.
    fn update_step(&mut self, dt: f32, input: &Input) {
        self.begin(input);
        if self.error.is_none() {
            self.start_once();
        }
        if self.error.is_none() {
            if let Err(e) = self.call("update", Some(dt)) {
                self.error = Some(e);
            }
        }
        let mut st = self.state.borrow_mut();
        st.time += dt as f64;
        crate::lua_music::step(&mut st, dt);
        for s in st.sprites.iter_mut().flatten() {
            if s.playing {
                s.t += dt;
            }
        }
        if self.error.is_some() {
            crate::lua_sound::end_held(&mut st);
        }
        if let Some(id) = st.camera.follow {
            if let Some((x, y)) = st.sprite(id).map(|s| (s.x, s.y)) {
                st.camera.x = x;
                st.camera.y = y;
            }
        }
        if st.camera.shake_left > 0.0 {
            st.camera.shake_left = (st.camera.shake_left - dt).max(0.0);
        }
        // (draw() sees what is held, not what went down or up: that belonged to the step)
        st.input.end_frame();
    }

    /// draw(), whose draws `render` composes with the sprites. The screen is what draw() draws: the draws are
    /// cleared and the pen put back to its defaults right before it, so screen draws made in init() or update() are
    /// not shown (draws into an image happen at once and stay, wherever they are made).
    fn draw_step(&mut self) {
        {
            let mut st = self.state.borrow_mut();
            st.draws.clear();
            st.draw_at.clear();
            if st.models.left_out() {
                st.note(format!("a model is not shown: with it the game's pictures would have more than {} million pixels", PIXELS_MOST / 1_000_000));
            }
        }
        if self.error.is_none() {
            if let Err(e) = self.call("draw", None) {
                self.error = Some(e);
                crate::lua_sound::end_held(&mut self.state.borrow_mut());
            }
        }
        self.drawn = true;
    }

    /// Draws the current state, layer by layer, the lowest first: in each layer its sprites (by y), then the game's
    /// draws of that layer in the order they were asked for; draws given no layer (the default) come over every
    /// sprite. World draws and sprites move with the camera and its shake; screen draws stay. The error comes last.
    pub fn render(&self, frame: &mut Frame) {
        self.render_at(frame, 0, 0);
    }

    /// The same into a frame larger than the game's screen, the screen's top left at `x`, `y` in it: what is drawn
    /// beyond the screen's edges shows round it (the Engine's slides).
    pub fn render_at(&self, frame: &mut Frame, x: i32, y: i32) {
        let st = self.state.borrow();
        if self.hands <= 1 {
            frame.clear(st.palette.color(&st.def.background).rgb);
        }
        let (left, top) = st.view();
        let world = (left - x, top - y);
        if st.camera.zoom != 1.0 {
            self.render_zoomed(&st, frame, (x, y));
        } else if self.hands > 1 {
            let job = Job { at: (0, 0), size: (frame.w, frame.h), camera: world, screen: (x, y), from: (0, 0) };
            hands::paint(&st, &st.items(), &[job], &Ground::Colour(st.palette.color(&st.def.background).rgb), frame, self.hands);
        } else {
            for item in st.items() {
                st.lay(item, frame, world, (x, y));
            }
        }
        if let Some(w) = self.window.borrow_mut().as_mut() {
            w.draw(&st.binds, frame);
        }
        if self.paused {
            veil(frame);
        }
        if let Some(e) = &self.error {
            frame.rect(0, 0, frame.w as i32, 8 + 6 * e.lines().count().min(6) as i32, 0x161924);
            let short: String = e.lines().take(6).collect::<Vec<_>>().join("\n");
            frame.text(4, 4, &short, 0xff6b6b);
        }
    }

    /// The picture of a camera that zooms: the world through the lens (zoom.rs), everything else as ever.
    fn render_zoomed(&self, st: &State, frame: &mut Frame, screen: (i32, i32)) {
        let ground = st.palette.color(&st.def.background).rgb;
        let ((left, top), z) = (st.corner(), st.camera.zoom as f64);
        let lens = Lens::new((frame.w, frame.h), (left as f64 - screen.0 as f64 / z, top as f64 - screen.1 as f64 / z), z);
        let (new, was) = &mut *self.lens.borrow_mut();
        let items = st.items();
        if self.hands > 1 {
            frame.clear(ground);
        }
        let mut bare = true; // (nothing lies on the ground yet: all of the lens is the picture)
        for some in items.chunk_by(|a, b| a.world() == b.world()) {
            if !some[0].world() {
                some.iter().for_each(|i| st.lay(*i, frame, (0, 0), screen));
                bare = false;
                continue;
            }
            if !bare {
                lens.look(frame, was);
            }
            new.size_to(lens.size.0, lens.size.1);
            let under = if bare { Ground::Colour(ground) } else { Ground::Picture(was) };
            if self.hands > 1 {
                hands::paint(st, some, &[Job { at: (0, 0), size: lens.size, camera: lens.at, screen: (0, 0), from: (0, 0) }], &under, new, self.hands);
            } else {
                match under {
                    Ground::Colour(c) => new.clear(c),
                    Ground::Picture(p) => new.px.copy_from_slice(&p.px),
                }
                some.iter().for_each(|i| st.lay(*i, new, lens.at, (0, 0)));
            }
            lens.lay(new, (!bare).then_some(was), frame);
            bare = false;
        }
    }

    /// Whether the game's camera glides (`camera.glide`): a host that can show parts of a pixel then takes its
    /// pictures from `render_glide`.
    pub fn glides(&self) -> bool {
        self.state.borrow().camera.glide
    }

    /// Whether the game reads the wheel (`input.wheel`): a page then does not scroll with it.
    pub fn wheels(&self) -> bool {
        self.state.borrow().wheel_asked
    }

    /// Whether the game tells the gamepads apart (`input.stick(2)`, "pad2:a"): only the first one's buttons are then keys too.
    pub fn pads_apart(&self) -> bool {
        self.state.borrow().pads_apart
    }

    /// The picture for a host whose screen has several pixels for each of the game's: as `render`, but with the world
    /// where the camera is to a part of a pixel, if the game's camera glides (glide.rs). A game that does not ask for
    /// it, is paused or has stopped gives the picture of `render`.
    pub fn render_glide(&self, g: &mut Glide) {
        let st = self.state.borrow();
        let (w, h) = (st.def.width, st.def.height);
        let (left, top) = st.corner();
        (g.w, g.h) = (w, h);
        g.part = (left - left.floor(), top - top.floor());
        if !st.camera.glide || st.camera.zoom != 1.0 || self.paused || self.window.borrow().is_some() || self.error.is_some() || g.part == (0.0, 0.0) {
            (g.part, g.step) = ((0.0, 0.0), (0, 0));
            g.frame.size_to(w, h);
            return self.render(&mut g.frame);
        }
        let (cx, cy) = (left.floor() as i32, top.floor() as i32);
        let items = st.items();
        // the world as far as it lies under everything else: once, one pixel wider and higher
        let under = items.iter().take_while(|i| i.world()).count();
        let alone = under == items.len();
        let wide = if alone { &mut g.frame } else { &mut g.world };
        wide.size_to(w + 1, h + 1);
        let ground = st.palette.color(&st.def.background).rgb;
        if self.hands > 1 {
            let job = Job { at: (0, 0), size: (w + 1, h + 1), camera: (cx, cy), screen: (0, 0), from: (0, 0) };
            hands::paint(&st, &items[..under], &[job], &Ground::Colour(ground), wide, self.hands);
        } else {
            wide.clear(ground);
            for item in &items[..under] {
                st.lay(*item, wide, (cx, cy), (0, 0));
            }
        }
        if alone {
            g.step = (1, 1);
            return;
        }
        // the rest once for each of the four
        g.step = (w, h);
        g.frame.size_to(2 * w, 2 * h);
        // (one that is never picked is left out)
        let four = [(0, 0), (1, 0), (0, 1), (1, 1)].into_iter().filter(|(a, b)| !((*a == 1 && g.part.0 == 0.0) || (*b == 1 && g.part.1 == 0.0)));
        if self.hands > 1 {
            let jobs: Vec<Job> = four.map(|(a, b)| Job { at: (a * w, b * h), size: (w, h), camera: (cx + a as i32, cy + b as i32), screen: (0, 0), from: (a, b) }).collect();
            return hands::paint(&st, &items[under..], &jobs, &Ground::Picture(&g.world), &mut g.frame, self.hands);
        }
        for (a, b) in four {
            glide::copy(&g.world, (a, b), &mut g.frame, (a * w, b * h), (w, h));
            for item in &items[under..] {
                st.lay_in(*item, &mut g.frame, (a * w, b * h, w, h), (cx + a as i32, cy + b as i32), (0, 0));
            }
        }
    }

    /// What the game's own screen drawing (`draw()`: the HUD, menus, banners) shows at a screen pixel, if anything:
    /// the text there, or the panel with the text inside it. None: the place is the world.
    pub fn ui_at(&self, x: i32, y: i32) -> Option<String> {
        self.ui_hit(x, y).map(|(w, _)| w)
    }

    /// Where in the scripts what `ui_at` names was drawn: each place once, the topmost first.
    pub fn ui_origins_at(&self, x: i32, y: i32) -> Vec<Origin> {
        let Some((_, hit)) = self.ui_hit(x, y) else { return vec![] };
        let st = self.state.borrow();
        let mut out: Vec<Origin> = vec![];
        for i in hit {
            if let Some(Some(o)) = st.draw_at.get(i) {
                if !out.contains(o) {
                    out.push(Origin::clone(o));
                }
            }
        }
        out.truncate(4);
        out
    }

    /// The game's own screen is what it draws on the top layer in screen pixels: rect, panel and frame are panels,
    /// text is text, clear the whole screen. World draws and draws on lower layers are the world.
    fn ui_hit(&self, x: i32, y: i32) -> Option<(String, Vec<usize>)> {
        let st = self.state.borrow();
        let inside = |px: i32, py: i32, w: i32, h: i32| x >= px && x < px + w && y >= py && y < py + h;
        let panel = |d: &Draw| d.ui().then(|| d.op.panel_box()).flatten();
        // text first, the last drawn on top
        for (i, d) in st.draws.iter().enumerate().rev() {
            if let (true, Op::Text { x: tx, y: ty, text, style, .. }) = (d.ui(), &d.op) {
                let (bx, by, bw, bh) = gfx::text_box(*tx, *ty, text, style);
                if inside(bx - 1, by - 1, bw + 2, bh + 2) {
                    // (and the panel under it, if one was drawn before)
                    let mut hit = vec![i];
                    hit.extend(st.draws[..i].iter().enumerate().rev().filter_map(|(j, e)| panel(e).is_some_and(|(rx, ry, rw, rh)| inside(rx, ry, rw, rh)).then_some(j)).take(1));
                    return Some((format!("the text \"{}\"", text.replace('\n', " ").trim()), hit));
                }
            }
        }
        for (i, d) in st.draws.iter().enumerate().rev() {
            if let Some((rx, ry, rw, rh)) = panel(d).filter(|&(rx, ry, rw, rh)| inside(rx, ry, rw, rh)) {
                // a panel: name it by the text drawn on it
                let mut hit = vec![i];
                let mut words: Vec<String> = vec![];
                for (j, e) in st.draws.iter().enumerate().skip(i) {
                    if let (true, Op::Text { x: tx, y: ty, text, style, .. }) = (e.ui(), &e.op) {
                        let (tx, ty, _, _) = gfx::text_box(*tx, *ty, text, style);
                        if tx >= rx && ty >= ry && tx < rx + rw && ty < ry + rh && words.len() < 3 {
                            words.push(text.replace('\n', " "));
                            hit.push(j);
                        }
                    }
                }
                let what = if words.is_empty() { format!("a panel at {rx},{ry} ({rw}x{rh})") } else { format!("the panel with \"{}\"", words.join(" / ").trim()) };
                return Some((what, hit));
            }
            // (a game that draws its whole picture itself begins with a clear: that names nothing that stands there)
            if d.ui() && matches!(d.op, Op::Clear(_)) {
                return None;
            }
        }
        None
    }

    /// Takes the sounds asked for since the last call.
    pub fn take_sounds(&self) -> Vec<SoundEvent> {
        std::mem::take(&mut self.state.borrow_mut().sounds)
    }

    /// The game's rules and how it has held to them so far.
    pub fn rules(&self) -> crate::rules::Rules {
        self.state.borrow().rules.clone()
    }

    /// Takes what the game printed.
    pub fn take_log(&self) -> Vec<String> {
        std::mem::take(&mut self.state.borrow_mut().log)
    }

    pub fn quit(&self) -> bool {
        self.state.borrow().quit
    }

    /// The sentence the game offered for sharing since the last call (game.share), "" when it took it back; None when it
    /// said nothing. What belongs to it is the picture as it stands now.
    pub fn take_share(&self) -> Option<String> {
        self.state.borrow_mut().share.take()
    }

    /// What the game takes right now (the `measure` example prints it for a game).
    pub fn held(&self) -> Held {
        let st = self.state.borrow();
        Held { lua: self.lua.used_memory(), draws: st.draws.len(), sprites: st.sprites.iter().flatten().count() }
    }

    pub fn size(&self) -> (u32, u32, u32) {
        let st = self.state.borrow();
        (st.def.width, st.def.height, st.def.scale.clamp(1, crate::game::SCALE_MOST))
    }
}

/// The veil over a paused game: the picture dimmed, "PAUSED" in the middle (twice the size on a screen of 200 pixels
/// and more), with a shadow.
fn veil(frame: &mut Frame) {
    let (w, h) = (frame.w as i32, frame.h as i32);
    frame.rect_alpha(0, 0, w, h, 0x05060b, 150);
    let k = if w >= 200 && h >= 100 { 2 } else { 1 };
    let word = "PAUSED";
    let (x, y) = ((w - crate::font::width(word) * k) / 2, (h - 5 * k) / 2);
    frame.text_scaled(x + k, y + k, word, 0x05060b, k);
    frame.text_scaled(x, y, word, 0xf4f7ff, k);
}

/// The row of a sheet a sprite is drawn from: its angle, the nearest of the sheet's directions,
/// however many it has, or its `dir`, one of eight, spread over the rows there are.
pub fn side_of(s: &Sprite, sides: u32) -> u32 {
    let sides = sides.max(1);
    match s.angle {
        // (two sides are right and left, and what faces neither is shown from the right)
        Some(a) if sides == 2 => (a.rem_euclid(360.0) > 180.0) as u32,
        Some(a) => ((a.rem_euclid(360.0) / (360.0 / sides as f32)).round() as u32) % sides,
        None if sides > 8 => s.dir % 8 * sides / 8,
        None => s.dir,
    }
}
