//! The clip player: a few cuts of a game, moving, wherever a page wants them, and the keys they are played with. (What
//! a clip is and how it is played by anybody: docs/preview.md. Where the open game's clip comes from: preview.rs.)
//!
//! How to use it from a page or a slide, all in whole pixels of the screen:
//!
//! - `self.clip_in(ui, rect)` draws the open game's clip as large as it fits into `rect` and returns where it stands.
//!   It may be drawn in several places in one frame: the clock, the picture and the pause are one for the session.
//! - `self.caps_in(ui, rect)` draws the keys the clip uses, centred in `rect`: they go down as the clip presses them.
//! - `change(from, to, w, t, out)` lays the picture that comes over the one that goes, `t` from 0 to 1, in an ordered
//!   dither: the change from cut to cut, and from slide to slide (`pxs_pxge::show`, which knows no window; `turned`
//!   there says it for one pixel, `ease` gives `t` its slow beginning and end, `CHANGE` is how long it takes).

use crate::app::Editor;
use crate::i18n::tr;
use crate::scene::Scene;
use crate::theme;
use egui::{Rect, Response, Ui, Vec2, pos2, vec2};
use pxs_deck::keys::{ARROWS, CAP, CLEAR, Cap, WASD, meant, places};
use pxs_pxge::clip::{Clip, Held};
pub use pxs_pxge::show::change;
use pxs_pxge::show::{ease, Loop, CHANGE};
use pxs_runtime::Frame;

impl Editor {
    /// Draws the keys the clip uses into the middle of `rect`, each group over the word the maker's Controls have for
    /// it, and pressed in the moment the clip presses them. Nothing where there is no clip. `caps_height` is the
    /// height to give it.
    pub fn caps_in(&mut self, ui: &mut Ui, rect: Rect) {
        let mut said = pxs_deck::facts::mechanic(&self.work.files).0.controls;
        if said.is_empty() {
            said = pxs_deck::facts::def(&self.work.files).map(|d| pxs_deck::facts::named(&d, false)).unwrap_or_default();
        }
        let controls: Vec<(String, String)> = said.into_iter().map(|c| (c.key, c.does)).collect();
        let held = self.show.held();
        let Some(keys) = self.show.clip().map(|c| c.keys().to_vec()) else { return };
        let k = ((rect.height() - 24.0) * ui.ctx().pixels_per_point() / CAPS as f32).floor().max(1.0);
        caps(ui, &mut self.show.caps, rect, k as u32, &keys, &groups(&keys, &controls), held);
    }
}

// --- the player

/// A picture that stands: pixels as 0x00RRGGBB, row by row.
#[derive(Clone, Default, PartialEq)]
pub struct Still {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
}

impl Still {
    pub fn of(png: &[u8]) -> Option<Still> {
        let i = pxs_runtime::sheet::Image::from_png(png).ok()?;
        let px = i.rgba.chunks_exact(4).map(|p| (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32).collect();
        Some(Still { w: i.w as usize, h: i.h as usize, px })
    }
}

/// What stands in the player: nothing yet, a scene of our own that moves (scene.rs), a picture, or a clip.
#[derive(Default)]
enum Stage {
    #[default]
    Nothing,
    Scene(Box<Scene>),
    Still(Still),
    Clip(Loop),
}

/// How many pictures are due in a frame of the screen.
#[derive(Default)]
struct Beat {
    /// what of the time gone by is not yet a picture (a little less than none, where one was shown early)
    owed: f64,
    /// how long this screen's frames are, on the whole, against 1/60 s
    off: f64,
}

impl Beat {
    /// `past`: seconds since the last frame, `every`: steps of 1/60 s a picture lasts. Frames come a little early and a
    /// little late: on a screen of 60 pictures a second that is one picture for each, never none and never two. On any
    /// other the clip keeps its own time. After a stall it goes on, it does not race.
    fn due(&mut self, past: f64, every: u32) -> u32 {
        const ONE: f64 = 1.0 / 60.0;
        let past = past.min(0.1);
        self.off += (past.min(3.0 * ONE) / ONE - 1.0 - self.off) * 0.01;
        self.owed += if self.off.abs() < 0.03 && (past / ONE - 1.0).abs() < 0.6 { ONE } else { past };
        let mut n = 0;
        while self.owed + 0.003 >= every as f64 * ONE {
            self.owed -= every as f64 * ONE;
            n += 1;
        }
        n
    }
}

/// The player: what stands in it, its clock, and whether it is paused. One for the session, so that paused stays
/// paused, whatever game is opened and wherever it is drawn. What comes always dissolves out of what stood there.
#[derive(Default)]
pub struct Show {
    stage: Stage,
    pub paused: bool,
    /// the picture on the screen now, and the one it dissolves out of, with the steps of that change that are over
    shown: Vec<u32>,
    size: (usize, usize),
    before: Option<(Vec<u32>, u32)>,
    held: Held,
    /// the time of the frame it last went on in
    at: Option<f64>,
    beat: Beat,
    fresh: bool,
    tex: Option<egui::TextureHandle>,
    caps: Option<egui::TextureHandle>,
    rooms: [Vec<u32>; 3],
    /// pictures gone by, and how often some of them were never seen because a frame came late (for measuring)
    pub pictures: u64,
    pub late: u64,
}

impl Show {
    pub fn begin(paused: bool) -> Show {
        Show { paused, ..Default::default() }
    }

    /// Another game: nothing of the one before stands any more.
    pub fn clear(&mut self) {
        *self = Show { paused: self.paused, tex: self.tex.take(), caps: self.caps.take(), ..Default::default() };
    }

    pub fn empty(&self) -> bool {
        matches!(self.stage, Stage::Nothing)
    }

    /// Shows this picture until a clip comes. (A clip that plays goes on.)
    pub fn stand(&mut self, still: Still) {
        if still.w * still.h != still.px.len() || still.px.is_empty() || matches!(&self.stage, Stage::Clip(_)) || matches!(&self.stage, Stage::Still(s) if *s == still) {
            return;
        }
        self.enter((still.w, still.h), Stage::Still(still));
    }

    /// Shows a scene of our own until there is something of the game. (What there is of the game stays.)
    pub fn dream(&mut self, scene: Scene) {
        if matches!(self.stage, Stage::Nothing) {
            self.enter((scene.w, scene.h), Stage::Scene(Box::new(scene)));
        }
    }


    /// Plays this clip from now on.
    pub fn play(&mut self, clip: Clip) {
        if self.clip() == Some(&clip) {
            return;
        }
        let size = clip.size();
        if let Some(run) = Loop::begin(clip) {
            self.enter(size, Stage::Clip(run));
        }
    }

    /// Plays one cut of the clip from now on, or all of them (`Loop::only`). It comes in at once, also while it is paused.
    fn cut(&mut self, cut: Option<usize>) {
        if let Stage::Clip(run) = &mut self.stage
            && run.only(cut)
            && self.paused
        {
            (0..=CHANGE).for_each(|_| self.go());
        }
    }

    pub fn clip(&self) -> Option<&Clip> {
        if let Stage::Clip(r) = &self.stage { Some(r.clip()) } else { None }
    }

    /// How large the game's own picture is, where there is one (a scene of ours is none).
    pub fn game(&self) -> Option<(i32, i32)> {
        (matches!(self.stage, Stage::Clip(_) | Stage::Still(_)) && !self.shown.is_empty()).then_some((self.size.0 as i32, self.size.1 as i32))
    }

    /// That picture as it stands just now.
    pub fn picture(&self) -> Option<pxs_runtime::sheet::Image> {
        self.game()?;
        let rgba = self.shown.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]).collect();
        Some(pxs_runtime::sheet::Image { w: self.size.0 as u32, h: self.size.1 as u32, rgba })
    }

    /// The same for a slide that shows this cut of the clip.
    pub fn picture_of(&mut self, ctx: &egui::Context, cut: Option<usize>) -> Option<pxs_runtime::sheet::Image> {
        self.cut(cut);
        self.clock(ctx);
        self.picture()
    }

    /// What the clip holds down in the picture on the screen.
    pub fn held(&self) -> Held {
        self.held
    }

    /// Something else stands from now on, and comes out of what stood there (brought to its size, where that differs).
    fn enter(&mut self, (w, h): (usize, usize), stage: Stage) {
        let (ow, oh) = self.size;
        self.before = (!self.shown.is_empty()).then(|| {
            let was = std::mem::take(&mut self.shown);
            let fit = if (ow, oh) == (w, h) { was } else { (0..w * h).map(|i| was[i / w * oh / h * ow + i % w * ow / w]).collect() };
            (fit, 0)
        });
        (self.size, self.stage, self.held) = ((w, h), stage, Held::default());
        // (its first picture is there at once, also while it is paused)
        self.go();
    }

    /// The steps from one picture to the next. None: nothing moves.
    fn every(&self) -> Option<u32> {
        match &self.stage {
            Stage::Nothing => None,
            Stage::Still(_) => self.before.is_some().then_some(1),
            Stage::Scene(_) => Some(1),
            Stage::Clip(r) => Some(r.clip().every()),
        }
    }

    /// One picture on.
    fn go(&mut self) {
        let Some(every) = self.every().or(self.shown.is_empty().then_some(1)) else { return };
        let [one, two, out] = &mut self.rooms;
        match &mut self.stage {
            Stage::Nothing => return,
            Stage::Still(s) => out.clone_from(&s.px),
            Stage::Scene(s) => s.go(out),
            Stage::Clip(run) => {
                if run.go().is_none() {
                    // (bytes that do not hold: the last picture that did stands still)
                    let (w, h) = self.size;
                    self.held = Held::default();
                    self.before = None;
                    self.stage = if self.shown.is_empty() { Stage::Nothing } else { Stage::Still(Still { w, h, px: self.shown.clone() }) };
                    return;
                }
                run.paint(one, two, out);
                self.held = run.held();
                if let Some((x, y)) = self.held.pointer {
                    let press = run.clip().keys().iter().enumerate().any(|(i, k)| k.starts_with("mouse:") && self.held.keys >> i & 1 == 1);
                    pointer(out, self.size.0, x as i32, y as i32, press);
                }
            }
        }
        match &mut self.before {
            Some((before, turn)) => {
                *turn += every;
                change(before, out, self.size.0, ease((*turn as f32 / CHANGE as f32).min(1.0)), &mut self.shown);
                if *turn >= CHANGE {
                    self.before = None;
                }
            }
            None => std::mem::swap(&mut self.shown, out),
        }
        self.fresh = true;
        self.pictures += 1;
    }

    /// Goes on by the time that passed since it was last drawn. Drawn twice in one frame, it goes on once; not drawn
    /// for a while, it goes on where it stood.
    pub fn clock(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let past = self.at.replace(now).map_or(0.0, |at| now - at);
        let Some(every) = self.every().filter(|_| !self.paused) else {
            self.beat = Beat::default();
            return;
        };
        ctx.request_repaint();
        let n = self.beat.due(past, every);
        (0..n).for_each(|_| self.go());
        self.late += (n > 1) as u64;
    }

    /// Draws it so that it fills `rect`, whatever its shape: what is too much of it at two sides is not seen.
    pub fn cover(&mut self, ui: &mut Ui, rect: Rect) {
        self.cut(None);
        self.clock(ui.ctx());
        let (w, h) = self.size;
        if w == 0 || h == 0 || self.shown.len() != w * h {
            return;
        }
        let k = larger(ui.ctx(), rect, w, h);
        if std::mem::take(&mut self.fresh) || self.tex.as_ref().is_none_or(|t| t.resolution() != [w * k, h * k]) {
            let img = large(&self.shown, w, h, k);
            match &mut self.tex {
                Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                None => self.tex = Some(ui.ctx().load_texture("clip", img, egui::TextureOptions::LINEAR)),
            }
        }
        if let Some(t) = &self.tex {
            ui.painter().image(t.id(), rect, part(rect, w, h), egui::Color32::WHITE);
        }
    }

    /// The small button at the bottom right of a clip that stands in `at`: pauses it, and lets it go on.
    pub fn pause_button(&mut self, ui: &mut Ui, at: Rect) -> Option<Response> {
        self.every()?;
        // (its sign is drawn in pixels as large as two of the screen's, whatever the size of the game's)
        let one = 2.0 / ui.ctx().pixels_per_point();
        let size = Vec2::splat(15.0 * one);
        let rect = Rect::from_min_size(at.max - size - Vec2::splat(5.0 * one), size);
        let words = tr(if self.paused { "Let the preview go on" } else { "Pause the preview" });
        let r = ui.interact(rect, ui.scope_id().with("clip pause"), egui::Sense::click()).on_hover_text(&words);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &words));
        let lit = r.hovered() || r.has_focus();
        let p = ui.painter();
        p.rect_filled(rect, 0.0, theme::SLATE);
        let ink = if lit { theme::GOLD } else { theme::TEXT };
        let dot = |x: f32, y: f32, w: f32, h: f32| p.rect_filled(Rect::from_min_size(rect.min + vec2(x, y) * one, vec2(w, h) * one), 0.0, ink);
        if self.paused {
            for i in 0..4 {
                dot(5.0 + i as f32 * 1.5, 4.0 + i as f32, 1.5, 7.0 - 2.0 * i as f32);
            }
        } else {
            dot(4.0, 4.0, 2.0, 7.0);
            dot(9.0, 4.0, 2.0, 7.0);
        }
        if r.clicked() {
            self.paused = !self.paused;
        }
        Some(r)
    }
}

/// How many times larger a picture is made before it is laid over a place it is to fill: from there a soft filter
/// brings it to size, so that its pixels stay even squares at every size.
pub fn larger(ctx: &egui::Context, rect: Rect, w: usize, h: usize) -> usize {
    let k = (rect.width() / w as f32).max(rect.height() / h as f32) * ctx.pixels_per_point();
    let most = ctx.input(|i| i.max_texture_side).max(256) / w.max(h).max(1);
    (k.ceil() as usize).clamp(1, 8).min(most.max(1))
}

/// A picture `k` times larger, every pixel a square.
pub fn large(px: &[u32], w: usize, h: usize, k: usize) -> egui::ColorImage {
    let mut out = Vec::with_capacity(w * h * k * k);
    for row in px.chunks_exact(w) {
        let from = out.len();
        for p in row {
            let c = egui::Color32::from_rgb((p >> 16) as u8, (p >> 8) as u8, *p as u8);
            out.extend(std::iter::repeat_n(c, k));
        }
        for _ in 1..k {
            out.extend_from_within(from..from + w * k);
        }
    }
    egui::ColorImage::new([w * k, h * k], out)
}

/// The part of a picture that is seen where it fills a place of another shape: its middle, and of one that is too high
/// its upper part, where a game writes its hearts and points.
pub fn part(rect: Rect, w: usize, h: usize) -> Rect {
    let (w, h) = (w as f32, h as f32);
    let s = (rect.width() / w).max(rect.height() / h);
    let size = vec2(rect.width() / s / w, rect.height() / s / h);
    Rect::from_min_size(pos2((1.0 - size.x) / 2.0, 0.0), size)
}

/// The largest whole multiple of a picture that fits a place, in the pixels of the screen, in its middle and on its
/// pixels. (A place too small for the picture gets it as large as itself.)
pub fn whole(ctx: &egui::Context, rect: Rect, w: usize, h: usize) -> Rect {
    let ppp = ctx.pixels_per_point();
    let fit = (rect.width() * ppp / w as f32).min(rect.height() * ppp / h as f32);
    let k = if fit >= 1.0 { fit.floor() } else { fit };
    let size = vec2(w as f32, h as f32) * k;
    let min = ((rect.center().to_vec2() * ppp - size / 2.0).round() / ppp).to_pos2();
    Rect::from_min_size(min, size / ppp)
}

/// The mouse as the clip moves it, drawn into its picture: the system's own is not in there.
fn pointer(px: &mut [u32], w: usize, x: i32, y: i32, down: bool) {
    const ARROW: [&str; 11] = ["#", "##", "#.#", "#..#", "#...#", "#....#", "#.....#", "#...###", "#.#.#", "## #.#", "   ##"];
    for (dy, row) in ARROW.iter().enumerate() {
        for (dx, c) in row.bytes().enumerate() {
            let (x, y) = (x + dx as i32, y + dy as i32);
            if c != b' ' && x >= 0 && (x as usize) < w {
                if let Some(p) = px.get_mut(y as usize * w + x as usize) {
                    *p = match (c, down) {
                        (b'#', _) => 0x0f1119,
                        (_, true) => 0xffd75e,
                        _ => 0xffffff,
                    };
                }
            }
        }
    }
}

// --- the keys

/// A key or a group of keys the clip uses, and the word for what they do ("": none).
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    /// the places in the clip's list of keys
    pub keys: Vec<usize>,
    pub word: String,
}

/// The clip's keys in the groups they are shown in: those that move together, then each by itself, each with the word
/// the maker's Controls have for it (`controls`: the key as they wrote it, and what it does).
pub fn groups(keys: &[String], controls: &[(String, String)]) -> Vec<Group> {
    let word = |names: &[&str]| {
        let all: Vec<(&String, Vec<&str>)> = controls.iter().map(|(k, does)| (does, meant(k))).filter(|(does, _)| !does.trim().is_empty()).collect();
        // (the line that names just these keys before one that names more)
        let best = all.iter().filter(|(_, m)| names.iter().any(|n| m.contains(n))).min_by_key(|(_, m)| (names.iter().filter(|n| !m.contains(n)).count(), m.len()));
        best.map(|(does, _)| does.trim().to_string()).unwrap_or_default()
    };
    let at = |name: &str| keys.iter().position(|k| k == name);
    let mut out: Vec<Group> = vec![];
    for four in [ARROWS, WASD] {
        let there: Vec<&str> = four.iter().copied().filter(|k| at(k).is_some()).collect();
        // (one letter of the four is a letter like others)
        if there.len() < 2 && four == WASD {
            continue;
        }
        // (left and right run, up jumps: a group for every word)
        let mut said: Vec<(String, Vec<usize>)> = vec![];
        for k in &there {
            let w = word(&[k]);
            match said.iter_mut().find(|s| s.0 == w) {
                Some(s) => s.1.extend(at(k)),
                None => said.push((w, at(k).into_iter().collect())),
            }
        }
        out.extend(said.into_iter().map(|(word, keys)| Group { keys, word }));
    }
    for (i, k) in keys.iter().enumerate() {
        if !out.iter().any(|g| g.keys.contains(&i)) {
            out.push(Group { keys: vec![i], word: word(&[k]) });
        }
    }
    out
}

/// The height of the two rows of caps the arrows need.
const CAPS: i32 = CAP.1 * 2 + 1;

/// The height for the caps and the line of words under them, for a page that keeps the room free before it knows the
/// keys: `k` pixels of the screen for one of a cap's.
pub fn caps_height(ctx: &egui::Context, k: u32) -> f32 {
    (CAPS as u32 * k) as f32 / ctx.pixels_per_point() + 24.0
}

/// Draws the clip's keys into `rect`, in its middle, each group over its word, `k` pixels of the screen for one of a
/// cap's (smaller where they do not fit), and those held in `held` pressed down.
fn caps(ui: &mut Ui, tex: &mut Option<egui::TextureHandle>, rect: Rect, k: u32, keys: &[String], groups: &[Group], held: Held) {
    if groups.is_empty() {
        return;
    }
    let ppp = ui.ctx().pixels_per_point();
    let laid: Vec<(Vec<Cap>, Vec<(i32, i32)>, i32, i32)> = groups
        .iter()
        .map(|g| {
            let names: Vec<Cap> = g.keys.iter().filter_map(|i| keys.get(*i)).map(|k| Cap::of(k, &|w| tr(w))).collect();
            let (at, w, h) = places(&names);
            (names, at, w, h)
        })
        .collect();
    let font = egui::FontId::proportional(14.0);
    let gap = 22.0;
    let words: Vec<_> = groups.iter().map(|g| ui.painter().layout_no_wrap(g.word.clone(), font.clone(), theme::TEXT.now())).collect();
    let mut k = k.max(1) as f32;
    let wide = |k: f32| laid.iter().zip(&words).map(|(l, w)| (l.2 as f32 * k / ppp).max(w.size().x.min(170.0)) + gap).sum::<f32>() - gap;
    while k > 1.0 && wide(k) > rect.width() {
        k -= 1.0;
    }
    let one = k / ppp;
    let line = laid.iter().map(|l| l.3).max().unwrap_or(CAP.1);
    // the caps of all groups in one small picture, drawn anew when a key goes down or up
    let whole_w: i32 = laid.iter().map(|l| l.2 + 1).sum();
    let mut f = Frame::new(whole_w.max(1) as u32, line as u32);
    f.clear(CLEAR);
    let mut x = 0;
    for ((names, at, w, h), g) in laid.iter().zip(groups) {
        for ((name, (dx, dy)), i) in names.iter().zip(at).zip(&g.keys) {
            name.draw(&mut f, x + dx, line - h + dy, held.keys >> i & 1 == 1);
        }
        x += w + 1;
    }
    let px = f.px.iter().map(|p| if *p == CLEAR { egui::Color32::TRANSPARENT } else { egui::Color32::from_rgb((p >> 16) as u8, (p >> 8) as u8, *p as u8) }).collect();
    let img = egui::ColorImage::new([f.w as usize, f.h as usize], px);
    match tex {
        Some(t) => t.set(img, egui::TextureOptions::NEAREST),
        None => *tex = Some(ui.ctx().load_texture("caps", img, egui::TextureOptions::NEAREST)),
    }
    let Some(tex) = tex else { return };
    let mut left = rect.center().x - wide(k) / 2.0;
    // (one row of keys stands in the middle of the room for two)
    let bottom = rect.min.y + (CAPS.max(line) + line) as f32 / 2.0 * one;
    let (mut from, p) = (0, ui.painter_at(rect));
    for ((_, _, w, _), (g, word)) in laid.iter().zip(groups.iter().zip(words)) {
        let room = (*w as f32 * one).max(word.size().x.min(170.0));
        let at = pos2(((left + (room - *w as f32 * one) / 2.0) * ppp).round() / ppp, ((bottom - line as f32 * one) * ppp).round() / ppp);
        let uv = Rect::from_min_max(pos2(from as f32 / f.w as f32, 0.0), pos2((from + w) as f32 / f.w as f32, 1.0));
        p.image(tex.id(), Rect::from_min_size(at, vec2(*w as f32, line as f32) * one), uv, egui::Color32::WHITE);
        let on = g.keys.iter().any(|i| held.keys >> i & 1 == 1);
        let word = ui.painter().layout(g.word.clone(), font.clone(), if on { theme::TEXT.now() } else { theme::MUTED.now() }, 170.0);
        p.galley(pos2(left + (room - word.size().x) / 2.0, bottom + 5.0), word, theme::MUTED.now());
        left += room + gap;
        from += w + 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pxs_pxge::clip::Writer;

    /// Two cuts, each one colour with a dot that walks, the first with "x" held in its second half.
    fn clip() -> Clip {
        let mut w = Writer::new(16, 8, 1).unwrap();
        for (c, ground) in [0x204060u32, 0x602040].into_iter().enumerate() {
            w.cut();
            for i in 0..80usize {
                let mut px = vec![ground; 16 * 8];
                px[i / 5 % 16] = 0xffffff;
                w.picture(&px, (c == 0 && i >= 40).then_some("x").into_iter(), None);
            }
        }
        w.done().unwrap()
    }

    #[test]
    fn it_loops_without_an_end() {
        let mut s = Show::default();
        s.stand(Still { w: 16, h: 8, px: vec![0; 16 * 8] });
        s.play(clip());
        let (mut colours, mut pressed) = (std::collections::BTreeSet::new(), 0);
        for _ in 0..1000 {
            s.go();
            assert_eq!(s.shown.len(), 16 * 8);
            assert!(s.clip().is_some());
            colours.insert(s.shown[16 * 7]);
            pressed += (s.held().keys == 1) as u32;
        }
        assert_eq!(colours.into_iter().collect::<Vec<_>>(), [0x000000, 0x204060, 0x602040], "the picture it came out of, and its cuts");
        assert!((100..400).contains(&pressed), "the key is held in a part of each round: {pressed}");
    }

    // A slide has the cut that belongs to it, at once where the maker holds the movement.
    #[test]
    fn a_slide_asks_for_its_cut() {
        let mut s = Show::begin(true);
        s.play(clip());
        for (cut, colour) in [(Some(1), 0x602040), (Some(2), 0x204060), (None, 0x204060)] {
            s.cut(cut);
            assert_eq!(s.shown[16 * 7], colour, "{cut:?}");
        }
    }

    // The clip runs at its own speed on every screen, and on one of 60 pictures a second each frame has its picture.
    #[test]
    fn it_keeps_time_on_every_screen() {
        for (hz, every) in [(60.0, 1), (59.94, 1), (60.0, 2), (75.0, 1), (90.0, 1), (120.0, 1), (144.0, 1), (144.0, 2), (50.0, 1), (30.0, 1)] {
            let (mut b, mut x, mut all, mut odd) = (Beat::default(), 1u32, 0, 0);
            let frames = (hz * 60.0) as u32;
            for _ in 0..frames {
                // (up to 2.5 ms early or late)
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let n = b.due(1.0 / hz + ((x >> 16) as f64 / 65536.0 - 0.5) * 0.005, every);
                all += n;
                odd += (n != 1) as u32;
            }
            assert!((all as f64 * every as f64 / 3600.0 - 1.0).abs() < 0.01, "{hz}: {all} pictures in a minute");
            assert!(every == 2 || (hz - 60.0f64).abs() > 0.1 || odd == 0, "{hz}: {odd} frames with none or two");
        }
        assert!(Beat::default().due(20.0, 1) <= 6, "after a stall it goes on");
    }

    // Bytes that do not hold in the middle of a cut: the last picture that did stands still.
    #[test]
    fn a_broken_clip_stands_still() {
        let mut bytes = clip().bytes().to_vec();
        let n = bytes.len();
        bytes.truncate(n - 1);
        assert!(Clip::read(bytes.as_slice()).is_err(), "cut off is seen at once");
        let mut bytes = clip().bytes().to_vec();
        for b in bytes[n - 60..].iter_mut() {
            *b ^= 0x5a;
        }
        let mut s = Show::default();
        s.stand(Still { w: 32, h: 4, px: vec![0x112233; 32 * 4] });
        s.play(Clip::read(bytes).unwrap());
        for _ in 0..400 {
            s.go();
            assert_eq!(s.shown.len(), 16 * 8);
        }
        // (whatever the bytes said, there is a picture of the right size, and no clip once they did not hold)
        assert!(s.clip().is_some() || matches!(&s.stage, Stage::Still(p) if p.px == s.shown));
    }

    #[test]
    fn the_keys_get_the_makers_words() {
        let keys: Vec<String> = ["right", "space", "x", "down", "left"].iter().map(|k| k.to_string()).collect();
        let line = |k: &str, d: &str| (k.to_string(), d.to_string());
        let g = groups(&keys, &[line("Arrow keys", "climb and run"), line("Space", "jump"), line("Q", "never pressed")]);
        assert_eq!(g, [Group { keys: vec![4, 3, 0], word: "climb and run".into() }, Group { keys: vec![1], word: "jump".into() }, Group { keys: vec![2], word: String::new() }]);
        // (a word for the sides, another one for down)
        let g = groups(&keys, &[line("Left and right", "run"), line("Down", "duck")]);
        assert_eq!((g[0].keys.clone(), g[0].word.as_str(), g[1].keys.clone(), g[1].word.as_str()), (vec![4, 0], "run", vec![3], "duck"));
        assert!(groups(&[], &[]).is_empty());
    }
}
