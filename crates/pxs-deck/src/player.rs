//! A slide while it is shown: its picture at every moment, and its words with their boxes. Whoever shows it calls
//! `run` with the time that passed and lays the texts of `spots` over the picture, in type of its own.

use crate::facts::{self, Files};
use crate::living::Living;
use crate::look::{Colours, Look};
use crate::pixels::{H, Pal, Paper, Rgb, W, bayer, hex_of, lab, mixed};
use crate::scenes::Scene;
use crate::talk::Talk;
use crate::{Facts, Show, Slide, Tr, scenes};
use pxs_runtime::sheet::Image;
use serde::Serialize;

/// The contrast every word on a slide has at least to what is behind it.
pub const READS: f32 = 4.5;

/// How bright a colour is on a screen, 0 to 1 (WCAG's relative luminance).
pub fn bright(rgb: [u8; 3]) -> f32 {
    let line = |c: u8| {
        let c = c as f32 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * line(rgb[0]) + 0.7152 * line(rgb[1]) + 0.0722 * line(rgb[2])
}

/// How bright the picture is in the brightest places of a box, each four pixels wide and high: an eye sees a dither as
/// its mean, and one star behind a word does no harm.
pub fn lightest(rgba: &[u8], (w, h): (i32, i32), (x0, y0, x1, y1): (i32, i32, i32, i32)) -> f32 {
    let mut all = vec![];
    for by in (y0.max(0)..y1.min(h)).step_by(4) {
        for bx in (x0.max(0)..x1.min(w)).step_by(4) {
            let (mut sum, mut n) = (0.0, 0.0);
            for y in by..(by + 4).min(h) {
                for x in bx..(bx + 4).min(w) {
                    let i = ((y * w + x) * 4) as usize;
                    sum += bright([rgba[i], rgba[i + 1], rgba[i + 2]]);
                    n += 1.0;
                }
            }
            all.push(sum / n);
        }
    }
    all.sort_by(f32::total_cmp);
    all.get((all.len() * 19 / 20).min(all.len().saturating_sub(1))).copied().unwrap_or(0.0)
}

/// How long a slide's picture takes to come in over the one before.
pub const FADE: f32 = 0.5;
/// The most of a slide a window shows.
pub const MOST: (i32, i32) = (W + 160, H + 90);

/// A text and its box, in the slide's pixels (docs/decks.md).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Spot {
    pub role: &'static str,
    pub text: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// the height of the type
    pub size: f32,
    pub align: &'static str,
    /// it stands on the lower edge of its box
    pub up: bool,
    pub strong: bool,
    pub colour: String,
    /// it has its turn
    pub on: bool,
    /// which one of its kind
    pub n: usize,
    /// how many of its letters are there yet; none: all
    #[serde(skip_serializing_if = "Option::is_none")]
    pub out: Option<usize>,
}

/// About how wide a text is in letters as high as 1.
fn wide(s: &Spot) -> f32 {
    let letter = if s.strong { 0.44 } else { 0.42 };
    s.text.chars().map(|c| if c as u32 >= 0x2e80 { 1.0 } else { letter }).sum::<f32>() * s.size
}

/// Where words stand on the picture, in the slide's pixels, and the colour that is read the hardest there. (About:
/// whoever lays the letters has the last word on their places.) The slide's own words are one block, as they are laid
/// one under the other; a word on a ground of its own is not among them.
pub fn grounds(spots: &[Spot]) -> Vec<((i32, i32, i32, i32), String, f32)> {
    let mut out: Vec<((i32, i32, i32, i32), String, f32)> = vec![];
    let high = |s: &Spot| (wide(s) / (s.w as f32 * 0.94)).ceil().max(1.0) * s.size * 1.24;
    let own: Vec<&Spot> = spots.iter().take_while(|s| matches!(s.role, "label" | "title" | "words")).collect();
    let own: Vec<&Spot> = own.iter().copied().filter(|s| (s.x, s.y) == (own[0].x, own[0].y)).collect();
    if let Some(first) = own.first() {
        let w = own.iter().map(|s| (wide(s) as i32 + 2).min(s.w)).max().unwrap_or(0);
        let h = (own.iter().map(|s| high(s) + 2.6).sum::<f32>() as i32).min(first.h);
        let x = if first.align == "center" { first.x + (first.w - w) / 2 } else { first.x };
        let y = if first.up { first.y + first.h - h } else { first.y };
        let colour = own.iter().map(|s| &s.colour).min_by(|a, b| bright(hex_of(a)).total_cmp(&bright(hex_of(b)))).unwrap();
        out.push(((x, y, x + w, y + h), colour.clone(), 34.0));
    }
    for s in spots.iter().skip(own.len()).filter(|s| !s.text.is_empty() && !matches!(s.role, "picture" | "key")) {
        let (w, h) = ((wide(s) as i32 + 2).min(s.w), (high(s) as i32 + 1).min(s.h.max(s.size as i32)));
        let x = match s.align {
            "center" => s.x + (s.w - w) / 2,
            "right" => s.x + s.w - w,
            _ => s.x,
        };
        let y = match s.role {
            _ if s.up => s.y + s.h - h,
            "note" => s.y + (s.h - h) / 2,
            _ => s.y,
        };
        out.push(((x, y, x + w, y + h), s.colour.clone(), 7.0));
    }
    out
}

/// How the picture on a slide lies there: whether there is one, whether it plays, and which part of it is shown.
type View = (bool, bool, usize);

pub struct Player {
    pub slide: Slide,
    pub facts: Facts,
    pal: Pal,
    /// how long it has been shown
    pub t: f32,
    paper: Paper,
    /// the picture before, while it goes, and since when it does
    old: Option<(Paper, f32)>,
    drawing: Option<Living>,
    /// why the agent's drawing is not shown
    pub stopped: Option<String>,
    talk: Talk,
    /// the pictures of the people on it, where the game has one
    people: Vec<Option<Image>>,
    /// the game's own picture, what there is to see in it, and whether it is one of a clip that plays (taken to be so once
    /// it became another one while the slide is shown; who knows better says it)
    back: Option<Image>,
    look: Option<Look>,
    pub plays: bool,
    /// the colours on the slide of the palette
    colours: Colours,
    /// what `paper` shows (none: nothing yet)
    view: Option<View>,
    fresh: bool,
}

impl Player {
    /// The slide of that name. `lua`: whether the game's Lua may run (docs/decks.md: not in a game of somebody else's
    /// before its maker pressed Play).
    pub fn open(files: &Files, facts: &Facts, id: &str, lua: bool, tr: Tr) -> Option<Player> {
        let slide = facts.slide(id, tr)?;
        Some(Player::show(files, facts, slide, lua))
    }

    pub fn show(files: &Files, facts: &Facts, slide: Slide, lua: bool) -> Player {
        let (mut drawing, mut stopped) = (None, None);
        if slide.drawn && lua {
            match Living::open(files, &slide.id) {
                Ok(l) => drawing = Some(l),
                Err(e) => stopped = Some(e),
            }
        }
        let people = match &slide.show {
            Show::Cast(p) => p.iter().map(|p| shown(files, &p.shown)).collect(),
            Show::Talk(_) => facts.story.characters.iter().map(|c| shown(files, &c.shown)).collect(),
            _ => vec![],
        };
        let talk = match &slide.show {
            Show::Talk(id) => Talk::begin(id, 0.6),
            _ => Talk::default(),
        };
        let own = facts.palette();
        Player { pal: Pal::new(&own), colours: Colours::of(&own, None), facts: facts.clone(), slide, t: 0.0, paper: Paper::default(), old: None, drawing, stopped, talk, people, back: None, look: None, plays: false, view: None, fresh: true }
    }

    /// Comes in over the picture that `was` shown before.
    pub fn after(mut self, was: Player) -> Player {
        if was.view.is_some() {
            self.old = Some((was.paper, 0.0));
        }
        if self.back.is_none() {
            self.back = was.back;
        }
        self
    }

    /// The game's own picture, which every slide shows that has no drawing of the agent's. (Another one while the slide
    /// is shown is the next picture of a clip.)
    pub fn back(&mut self, img: Option<Image>) {
        let size = |i: &Image| (i.w, i.h);
        let (was, now) = (self.back.as_ref(), img.as_ref());
        if was.map(|b| &b.rgba) == now.map(|b| &b.rgba) && was.map(size) == now.map(size) {
            return;
        }
        self.plays = was.is_some() && now.is_some();
        if was.map(size) != now.map(size) {
            self.look = None;
        }
        (self.back, self.fresh) = (img, true);
    }

    /// How much of the change from the picture before is through: 1 once it is over.
    pub fn arrived(&self) -> f32 {
        self.old.as_ref().map_or(1.0, |(_, since)| ((self.t - since) / FADE).min(1.0))
    }

    /// Whether the slide's own drawing runs. If not, the Engine's picture is shown.
    pub fn draws(&self) -> bool {
        self.drawing.is_some()
    }

    /// Which cut of the game's clip belongs to what is shown now (`Slide::cut`).
    pub fn cut(&self) -> Option<usize> {
        self.slide.cut(self.t)
    }

    /// `elapsed` seconds go by on a picture of `w` × `h`; none hold it. True: there is a new picture.
    pub fn run(&mut self, elapsed: f32, w: i32, h: i32) -> bool {
        let (w, h) = (w.clamp(16, MOST.0), h.clamp(9, MOST.1));
        let grown = (self.paper.w, self.paper.h) != (w, h);
        if elapsed <= 0.0 && !grown && !self.fresh {
            return false;
        }
        self.fresh = false;
        self.go(elapsed.clamp(0.0, 0.1));
        let view = (self.back.is_some(), self.plays, self.slide.part(self.t));
        // (another part of the picture comes in over the one before, as a slide does)
        if self.view.is_some_and(|v| v != view) && elapsed > 0.0 && self.t > 0.3 && self.old.is_none() && self.drawing.is_none() {
            self.old = Some((self.paper.clone(), self.t));
        }
        self.view = Some(view);
        if grown {
            self.paper = Paper::new(w, h);
        }
        self.paint();
        true
    }

    fn go(&mut self, elapsed: f32) {
        self.t += elapsed;
        if let Show::Talk(_) = self.slide.show {
            self.talk.run(&self.facts.story, self.t as f64);
        }
        if let Some(l) = &mut self.drawing
            && let Err(e) = l.run(elapsed)
        {
            (self.drawing, self.stopped) = (None, Some(e));
        }
    }

    /// The slide as it is `t` seconds after it opened, for a still picture.
    pub fn seek(&mut self, t: f32) {
        while self.t + 0.05 < t {
            self.go(0.05);
        }
        (self.old, self.view, self.fresh) = (None, None, true);
    }

    /// The picture as `run` left it, and its size.
    pub fn picture(&self) -> (&[u8], i32, i32) {
        (&self.paper.px, self.paper.w, self.paper.h)
    }

    /// An answer is pressed.
    pub fn press(&mut self, n: usize) {
        let t = self.t as f64;
        if let Some(a) = self.talk.answers(&self.facts.story, t).get(n).cloned() {
            self.talk.answer(&self.facts.story, &a, t);
            self.fresh = true;
        }
    }

    fn paint(&mut self) {
        let (w, h) = (self.paper.w, self.paper.h);
        if let Some(l) = &mut self.drawing {
            let f = l.picture(w, h);
            self.paper.px = f.px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]).collect();
            darken(&mut self.paper, self.pal.dark, &self.slide, true);
        } else {
            if let (Some(img), None) = (&self.back, &self.look) {
                self.look = Some(Look::at(img));
                if self.slide.show == Show::Palette {
                    self.colours = Colours::of(&self.facts.palette(), Some(img));
                }
            }
            let back = self.back.as_ref().zip(self.look.as_ref());
            let scene = Scene { slide: &self.slide, pal: &self.pal, t: self.t, back, plays: self.plays };
            scenes::paint(&mut self.paper, &scene, &mut self.colours);
            darken(&mut self.paper, self.pal.dark, &self.slide, false);
            scenes::things(&mut self.paper, &scene, &self.colours);
            for (i, x, y, on) in scenes::people(&self.slide, &self.facts, &self.talk, self.t) {
                if let Some(Some(img)) = self.people.get(i) {
                    stand(&mut self.paper, img, x, y, if on { None } else { Some(self.pal.dark) });
                }
            }
            if let Show::Controls(lines) = &self.slide.show {
                let f = scenes::caps(lines, self.t);
                self.paper.each(0, 0, W, H, |x, y, was| match f.px[(y * W + x) as usize] {
                    crate::keys::CLEAR => was,
                    p => [(p >> 16) as u8, (p >> 8) as u8, p as u8],
                });
            }
        }
        self.ground();
        let arrived = self.arrived();
        if arrived >= 1.0 {
            self.old = None;
        }
        if let Some((old, _)) = &self.old {
            let k = pxs_pxge::show::ease(arrived);
            for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))) {
                // (a wave from the left, broken up by the dither: as a game's clip changes from cut to cut)
                if !pxs_pxge::show::turned(x as usize, y as usize, w as usize, k) {
                    // (it stays where it was on the screen, also where this slide has larger or smaller pixels)
                    let (to, from) = (((y * w + x) * 4) as usize, ((y * old.h / h * old.w + x * old.w / w) * 4) as usize);
                    self.paper.px[to..to + 4].copy_from_slice(&old.px[from..from + 4]);
                }
            }
        }
    }

    /// Darker behind the words, softly and only as far as they need it to be read on this picture (`READS`).
    fn ground(&mut self) {
        let (w, h, ox, oy, dark) = (self.paper.w, self.paper.h, self.paper.ox, self.paper.oy, self.pal.dark);
        for ((x0, y0, x1, y1), colour, soft) in grounds(&self.spots(&|s| s.to_string())) {
            // (how light a ground these letters bear)
            let most = (bright(hex_of(&colour)) + 0.05) / READS - 0.05;
            let (x0, y0, x1, y1) = (x0 + ox, y0 + oy, x1 + ox, y1 + oy);
            // (one try is nearly always enough; a second where a few bright pixels made the light)
            for _ in 0..4 {
                let light = lightest(&self.paper.px, (w, h), (x0, y0, x1, y1));
                if light <= most {
                    break;
                }
                let grey = (0..=255u8).find(|g| bright([*g; 3]) >= light).unwrap_or(255) as f32;
                let mixed = |k: f32| bright(dark.map(|d| (grey + (d as f32 - grey) * k) as u8));
                let k = (1..=24).map(|k| k as f32 / 25.0).find(|k| mixed(*k) <= most * 0.85).unwrap_or(0.96);
                self.shade((x0, y0, x1, y1), soft as i32, dark, k);
            }
        }
    }

    /// `k` of the way to `dark` in a box, less and less over `soft` pixels around it: in eight steps, broken up by the
    /// dither.
    fn shade(&mut self, (x0, y0, x1, y1): (i32, i32, i32, i32), soft: i32, dark: Rgb, k: f32) {
        let (w, h, ox, oy) = (self.paper.w, self.paper.h, self.paper.ox, self.paper.oy);
        // (a large one comes in from the edges of the slide it is near: dusk, not a box)
        let (x0, x1) = (if soft > 20 && x0 < w / 5 { -soft } else { x0 }, if soft > 20 && x1 > w * 4 / 5 { w + soft } else { x1 });
        let (y0, y1) = (if soft > 20 && y0 < h / 4 { -soft } else { y0 }, if soft > 20 && y1 > h * 3 / 4 { h + soft } else { y1 });
        self.paper.each(x0 - soft - ox, y0 - soft - oy, x1 - x0 + 2 * soft, y1 - y0 + 2 * soft, |x, y, was| {
            let (x, y) = (x + ox, y + oy);
            let (dx, dy) = ((x0 - x).max(x - x1 + 1).max(0) as f32, (y0 - y).max(y - y1 + 1).max(0) as f32);
            let edge = 1.0 - dx.hypot(dy) / soft as f32;
            let edge = if edge >= 1.0 { 1.0 } else { ((edge.max(0.0) * 8.0 + bayer(x, y)).floor() / 8.0).min(1.0) };
            std::array::from_fn(|i| (was[i] as f32 + (dark[i] as f32 - was[i] as f32) * k * edge) as u8)
        });
    }

    /// The texts of this moment.
    pub fn spots(&self, tr: Tr) -> Vec<Spot> {
        // (the game's own light colours, where they are light enough for letters)
        let or = |c: Rgb, least: f32, else_: &str| if lab(c)[0] > least { format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]) } else { else_.to_string() };
        let (bright, warm) = (or(self.pal.bright, 0.86, "#eceef5"), or(self.pal.glow, 0.66, "#ffd75e"));
        let quiet = "#c8cee0".to_string();
        let blank = Spot { role: "name", text: String::new(), x: 0, y: 0, w: 0, h: 0, size: 7.0, align: "left", up: false, strong: false, colour: bright.clone(), on: false, n: 0, out: None };
        let mut out = vec![];
        // the slide's own words: one block
        let s = &self.slide;
        let (x, y, w, h, up, align) = match s.at {
            "bottom" => (18, 96, 284, 70, true, "left"),
            "left" => (18, 24, 132, 132, false, "left"),
            "right" => (170, 24, 132, 132, false, "left"),
            "middle" => (40, 40, 240, 100, false, "center"),
            _ => (18, 14, 236, 62, false, "left"),
        };
        let long = s.title.chars().count();
        let size = match long {
            0..=26 => 16.0,
            27..=60 => 12.5,
            61..=120 => 10.5,
            _ => 9.0,
        };
        let block = Spot { x, y, w, h, up, align, ..blank.clone() };
        let title = scenes::title(s, &self.facts, &self.colours, tr);
        for (role, text, size, strong, colour) in [("label", &s.label, 6.6, true, &warm), ("title", &title, size, true, &bright), ("words", &s.words, 7.4, false, &quiet)] {
            if !text.is_empty() {
                out.push(Spot { role, text: text.clone(), size, strong, colour: colour.clone(), ..block.clone() });
            }
        }
        // (the words in a picture belong to the Engine's picture: a drawing of the agent's has its own)
        if self.drawing.is_some() {
            return out;
        }
        scenes::words(&mut out, &blank, (&warm, &quiet), s, &self.facts, &self.talk, &self.colours, self.t, tr);
        out
    }
}

/// Darkness where the words of a slide stand, in steps, dithered. `drawn`: on a drawing of the agent's.
fn darken(p: &mut Paper, dark: Rgb, s: &Slide, drawn: bool) {
    let at = match &s.show {
        Show::Loop(_) | Show::End(..) | Show::Cast(_) | Show::Quests(_) if !drawn => "bottom",
        _ if s.title.is_empty() && s.words.is_empty() && s.label.is_empty() => return,
        _ => s.at,
    };
    p.toward(dark, |x, y, _| {
        let (x, y) = (x as f32 / W as f32, y as f32 / H as f32);
        let k = match at {
            "bottom" => (y - 0.45) * 1.9,
            "left" => (0.62 - x) * 1.6,
            "right" => (x - 0.38) * 1.6,
            "middle" => 0.5,
            // (small words under the large ones reach further down)
            _ => (if s.words.is_empty() { 0.5 } else { 0.62 } - y) * 1.7 * (1.15 - x * 0.4),
        };
        k.min(0.8)
    });
}

/// Somebody's own picture with its feet at `x`, `y`; `dim`: in the shadow, somebody else has the word.
fn stand(p: &mut Paper, img: &Image, x: i32, y: i32, dim: Option<Rgb>) {
    let (w, h) = (img.w as i32, img.h as i32);
    let (x, y) = (x - w / 2, y - h);
    p.each(x, y, w, h, |px, py, was| {
        let i = (((py - y) * w + px - x) * 4) as usize;
        let c = [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2]];
        if img.rgba[i + 3] < 128 { was } else { dim.map_or(c, |d| mixed(c, d, 0.5)) }
    });
}

/// The first picture of an asset of the game, cut to what is painted, and at most 48 × 64. None of the game's Lua
/// runs for it.
fn shown(files: &Files, asset: &str) -> Option<Image> {
    if asset.is_empty() {
        return None;
    }
    let mut def: pxs_runtime::GameDef = facts::def(files)?;
    def.assets.retain(|a| a.name == asset);
    if def.assets.is_empty() {
        return None;
    }
    (def.scene, def.entry) = (vec![], "main.lua".into());
    let mut src: Files = files.iter().filter(|(p, _)| !["scripts/", "design/", "logic/", "data/"].iter().any(|d| p.starts_with(d))).map(|(p, d)| (p.clone(), d.clone())).collect();
    src.insert("game.json".into(), facts::write(&def));
    src.insert("scripts/main.lua".into(), vec![]);
    let rt = pxs_runtime::Runtime::load_within(std::rc::Rc::new(pxs_runtime::MemSource(src)), 10_000).ok()?;
    let id = rt.state.borrow_mut().spawn(asset, 0.0, 0.0).ok()?;
    let st = rt.state.borrow();
    let sheet = st.sheet_of(st.sprite(id)?)?;
    let [cw, ch] = sheet.cell;
    let px = |x: u32, y: u32| ((y * sheet.image.w + x) * 4) as usize;
    let on = |x: u32, y: u32| sheet.image.rgba.get(px(x, y) + 3).is_some_and(|a| *a > 127);
    let (xs, ys): (Vec<u32>, Vec<u32>) = (0..ch).flat_map(|y| (0..cw).map(move |x| (x, y))).filter(|(x, y)| on(*x, *y)).unzip();
    let (x0, x1, y0, y1) = (*xs.iter().min()?, *xs.iter().max()?, *ys.iter().min()?, *ys.iter().max()?);
    let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
    let less = w.div_ceil(48).max(h.div_ceil(64)).max(1);
    let (w, h) = (w.div_ceil(less), h.div_ceil(less));
    let rgba = (0..h).flat_map(|y| (0..w).map(move |x| (x0 + x * less, y0 + y * less))).flat_map(|(x, y)| sheet.image.rgba[px(x, y)..][..4].to_vec()).collect();
    Some(Image { w, h, rgba })
}
