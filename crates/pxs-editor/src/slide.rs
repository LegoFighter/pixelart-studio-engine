//! A slide of a game (pxs-deck, docs/decks.md) as egui shows it: its picture by whole pixels of the screen, and its words
//! laid over it in the app's type. The page shows it with this (decks.rs), and a picture of a slide for the agent and
//! for the tests is made with this as well (`still`), so all of them see the same.

use crate::i18n::tr;
use crate::theme;
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontFamily, FontId, Painter, Pos2, Rect, Vec2, pos2, vec2};
use pxs_deck::pixels::{H, W};
use pxs_deck::{Facts, Player, Spot};
use pxs_pxge::clip::Clip;
use pxs_pxge::show::Loop;
use pxs_runtime::sheet::Image;
use std::collections::HashMap;
use std::sync::Arc;

/// Where a slide stands on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    /// all of the picture, in points
    pub rect: Rect,
    /// one of the slide's pixels, in points: a whole number of the screen's pixels
    pub s: f32,
    /// how much of the slide is asked for
    pub size: (i32, i32),
}

impl Fit {
    /// The largest slide in `room`, `ppp` of the screen's pixels to a point.
    pub fn new(room: Rect, ppp: f32) -> Fit {
        let k = (Fit::wide(room, ppp) / W as f32).floor().max(1.0);
        Fit::of(room, ppp, k)
    }

    /// The same for slides that show a game's own picture: a little smaller than they could be where that picture then
    /// fits them better by whole pixels, instead of losing its edges.
    pub fn with(room: Rect, ppp: f32, game: (i32, i32)) -> Fit {
        let largest = Fit::new(room, ppp);
        let off = |f: &Fit| pxs_deck::look::whole(game, f.size).1;
        let k = (largest.s * ppp).round();
        let least = (Fit::wide(room, ppp) / pxs_deck::player::MOST.0 as f32).ceil().max(1.0);
        let others = (least as i32..k as i32).map(|k| Fit::of(room, ppp, k as f32));
        let best = others.min_by(|a, b| off(a).total_cmp(&off(b)));
        best.filter(|f| off(f) + 0.05 < off(&largest)).unwrap_or(largest)
    }

    fn wide(room: Rect, ppp: f32) -> f32 {
        (room.width() * ppp).min(room.height() * ppp * 16.0 / 9.0)
    }

    /// One of the slide's pixels is `k` of the screen's.
    fn of(room: Rect, ppp: f32, k: f32) -> Fit {
        let wide = Fit::wide(room, ppp);
        let size = ((wide / k) as i32, (wide / k * 9.0 / 16.0) as i32);
        let size = (size.0.clamp(16, pxs_deck::player::MOST.0), size.1.clamp(9, pxs_deck::player::MOST.1));
        let s = k / ppp;
        let whole = |v: f32| (v * ppp).round() / ppp;
        let all = vec2(size.0 as f32, size.1 as f32) * s;
        let min = room.center() - all / 2.0;
        Fit { rect: Rect::from_min_size(pos2(whole(min.x), whole(min.y)), all), s, size }
    }

    /// The slide's 0, 0.
    fn origin(&self) -> Pos2 {
        self.rect.min + vec2(((self.size.0 - W).div_euclid(2)) as f32, ((self.size.1 - H).div_euclid(2)) as f32) * self.s
    }

    pub fn at(&self, x: f32, y: f32) -> Pos2 {
        self.origin() + vec2(x, y) * self.s
    }

    /// The slide's pixel at a place of the screen.
    pub fn pixel(&self, p: Pos2) -> (i32, i32) {
        let d = (p - self.origin()) / self.s;
        (d.x.floor() as i32, d.y.floor() as i32)
    }

    fn area(&self, s: &Spot) -> Rect {
        Rect::from_min_size(self.at(s.x as f32, s.y as f32), vec2(s.w as f32, s.h as f32) * self.s)
    }
}

/// The words of a slide while it is shown: since when each of them is there, so that new ones come in softly.
#[derive(Default)]
pub struct Words {
    since: HashMap<(&'static str, usize, String), f32>,
    /// no movement: everything is there at once
    pub still: bool,
}

/// How long a word takes to come in.
const COMES: f32 = 0.28;

impl Words {
    fn there(&mut self, s: &Spot, t: f32) -> f32 {
        if self.still {
            return 1.0;
        }
        let from = *self.since.entry((s.role, s.n, s.text.clone())).or_insert(t);
        ((t - from) / COMES).clamp(0.0, 1.0)
    }
}

/// What the page needs to know of what was painted.
#[derive(Default)]
pub struct Painted {
    /// the answers of a dialogue, to be pressed
    pub answers: Vec<(usize, Rect, String)>,
}

/// The nearest place on the screen's own pixels.
fn whole(p: &Painter, at: Pos2) -> Pos2 {
    let ppp = p.ctx().pixels_per_point();
    pos2((at.x * ppp).round() / ppp, (at.y * ppp).round() / ppp)
}

fn colour(s: &str) -> Color32 {
    Color32::from_hex(s).unwrap_or(theme::TEXT.now())
}

/// A text as wide as its box, with only its first `out` letters to be seen.
fn galley(p: &Painter, s: &Spot, size: f32, wide: f32, col: Color32, rows: usize) -> Arc<egui::Galley> {
    let family = FontFamily::Name(theme::SLIDE[s.strong as usize].into());
    let format = |c: Color32| TextFormat { font_id: FontId::new(size, family.clone()), color: c, line_height: Some(size * 1.24), ..Default::default() };
    let mut job = LayoutJob::default();
    let cut = s.out.map_or(s.text.len(), |n| s.text.char_indices().nth(n).map_or(s.text.len(), |(i, _)| i));
    job.append(&s.text[..cut], 0.0, format(col));
    if cut < s.text.len() {
        job.append(&s.text[cut..], 0.0, format(Color32::TRANSPARENT));
    }
    job.wrap.max_width = wide;
    job.wrap.max_rows = rows;
    job.halign = match s.align {
        "center" => egui::Align::Center,
        "right" => egui::Align::RIGHT,
        _ => egui::Align::LEFT,
    };
    let g = p.layout_job(job.clone());
    // (a last line of one word is no line: a text of two to four is as narrow as it can be without another)
    let n = g.rows.len();
    if !(2..=4).contains(&n) || g.elided || s.out.is_some() {
        return g;
    }
    let (mut lo, mut hi) = (wide * 0.5, wide);
    for _ in 0..5 {
        let mid = (lo + hi) / 2.0;
        job.wrap.max_width = mid;
        let g = p.layout_job(job.clone());
        if g.rows.len() > n || g.elided { lo = mid } else { hi = mid }
    }
    job.wrap.max_width = hi;
    p.layout_job(job)
}

/// Several texts one under the other in one box, each smaller until all of it fits.
fn block(p: &Painter, f: &Fit, all: &[&Spot], alpha: impl Fn(&Spot) -> f32, rise: f32) {
    let area = f.area(all[0]);
    let mut k = 1.0;
    let gap = |s: &Spot| if s.role == "label" { 1.2 } else { 2.6 } * f.s;
    loop {
        let col = |s: &Spot| colour(&s.colour).gamma_multiply(alpha(s));
        let set: Vec<_> = all.iter().map(|s| galley(p, s, s.size * f.s * k, area.width(), col(s), usize::MAX)).collect();
        let high: f32 = set.iter().zip(all).map(|(g, s)| g.size().y + gap(s)).sum::<f32>() - gap(all[all.len() - 1]);
        if high > area.height() && k > 0.62 {
            k -= 0.06;
            continue;
        }
        let mut y = if all[0].up { area.max.y - high } else { area.min.y } + rise;
        for (g, s) in set.into_iter().zip(all) {
            let x = match s.align {
                "center" => area.center().x,
                "right" => area.max.x,
                _ => area.min.x,
            };
            let at = whole(p, pos2(x, y));
            y += g.size().y + gap(s);
            // (its shadow, hard, half a pixel of the slide away: the words stand off from any picture)
            let a = alpha(s);
            let drop = (f.s * 0.5).max(1.0 / p.ctx().pixels_per_point());
            shadow(p, at + Vec2::splat(drop), s, s.size * f.s * k, area.width(), a, usize::MAX);
            p.galley(at, g, Color32::PLACEHOLDER);
        }
        return;
    }
}

fn shadow(p: &Painter, at: Pos2, s: &Spot, size: f32, wide: f32, alpha: f32, rows: usize) {
    let g = galley(p, s, size, wide, Color32::from_rgb(8, 9, 14).gamma_multiply(alpha * 0.9), rows);
    p.galley(at, g, Color32::PLACEHOLDER);
}

/// The name of a key there is no drawn cap for, on the empty one in the picture: as large as it fits, and cut where it
/// is far too long.
fn key(p: &Painter, f: &Fit, s: &Spot, alpha: f32) {
    let r = f.area(s);
    let name = Spot { align: "left", out: None, ..s.clone() };
    let ink = colour(&s.colour).gamma_multiply(alpha);
    let mut size = s.size * f.s;
    while size > 4.4 * f.s && galley(p, &name, size, f32::INFINITY, ink, 1).size().x > r.width() {
        size *= 0.94;
    }
    let g = galley(p, &name, size, r.width(), ink, 1);
    p.galley(whole(p, r.center() - g.size() / 2.0), g, Color32::PLACEHOLDER);
}

/// The words of `player` over its picture. `pictures`: what is behind the references, where it is here.
pub fn words(p: &Painter, f: &Fit, player: &Player, words: &mut Words, pictures: &[Option<(egui::TextureId, Vec2)>]) -> Painted {
    let spots = player.spots(&|s| tr(s));
    let mut done = Painted::default();
    let t = player.t;
    // (the slide's own words come with its picture, a few pixels upwards)
    let k = if words.still { 1.0 } else { ((t - 0.18) / 0.36).clamp(0.0, 1.0) };
    let rise = ((1.0 - k) * (1.0 - k) * 5.0).floor() * f.s;
    let own: Vec<&Spot> = spots.iter().filter(|s| matches!(s.role, "label" | "title" | "words") && s.n == 0 && (s.role != "label" || s.y < 100 || spots.iter().any(|o| o.role == "title" && o.y == s.y))).collect();
    let (own, rest): (Vec<&Spot>, Vec<&Spot>) = spots.iter().partition(|s| own.iter().any(|o| std::ptr::eq(*o, *s)));
    if !own.is_empty() {
        block(p, f, &own, |_| k, rise);
    }
    for s in rest {
        let a = words.there(s, t) * k;
        if a <= 0.0 {
            continue;
        }
        match s.role {
            "picture" => {
                let r = f.area(s);
                if let Some(Some((id, size))) = pictures.get(s.n) {
                    // (as large as it fits, by whole pixels of the slide where it is small)
                    let fit = (r.width() / size.x).min(r.height() / size.y);
                    let by = (fit / f.s).floor() * f.s;
                    let r = Rect::from_center_size(r.center(), *size * if by > 0.0 { by } else { fit });
                    let r = Rect::from_min_size(whole(p, r.min), r.size());
                    p.image(*id, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE.gamma_multiply(a));
                }
            }
            "key" => key(p, f, s, a),
            "note" => {
                // (beside its key, on the middle of it)
                let r = f.area(s);
                let mut size = s.size * f.s;
                let g = loop {
                    let g = galley(p, s, size, r.width(), colour(&s.colour).gamma_multiply(a), 3);
                    if g.size().y <= r.height() + 4.0 * f.s || size < 7.0 * f.s * 0.7 {
                        break g;
                    }
                    size *= 0.94;
                };
                let at = whole(p, pos2(r.min.x, r.center().y - g.size().y / 2.0));
                shadow(p, at + Vec2::splat(f.s * 0.5), s, size, r.width(), a, 3);
                p.galley(at, g, Color32::PLACEHOLDER);
            }
            "answer" => {
                let r = f.area(s);
                let over = p.ctx().pointer_hover_pos().is_some_and(|h| r.contains(h));
                let mut s = s.clone();
                if over {
                    s.colour = {
                        let c = theme::PRESS.now();
                        format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
                    };
                }
                // (a small arrow of three pixels before it)
                for i in 0..3 {
                    let at = pos2(r.min.x + i as f32 * f.s, r.center().y - (2.5 - i as f32) * f.s);
                    p.rect_filled(Rect::from_min_size(whole(p, at), vec2(f.s, (5 - 2 * i) as f32 * f.s)), 0.0, theme::GOLD.gamma_multiply(a));
                }
                s.x += 7;
                s.w -= 7;
                block(p, f, &[&s], |_| a, 0.0);
                done.answers.push((s.n, r, s.text.clone()));
            }
            _ => block(p, f, &[s], |_| a, 0.0),
        }
    }
    done
}

/// The game's own picture behind the slides: of its clip where it has one.
#[derive(Default)]
pub struct Back {
    pub img: Option<Image>,
    pub clip: Option<Clip>,
}

/// A slide as the maker sees it `t` seconds after it opened, `w` × `h` pixels, without a window. (Its words are set by
/// an egui of their own.)
pub struct Still {
    back: (Option<Image>, Option<Loop>),
    ctx: egui::Context,
    raster: crate::raster::Raster,
    tex: Option<egui::TextureHandle>,
    pictures: Vec<Option<egui::TextureHandle>>,
    words: Words,
    size: (u32, u32),
}

impl Still {
    pub fn new(w: u32, h: u32) -> Still {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        Still { back: (None, None), ctx, raster: Default::default(), tex: None, pictures: vec![], words: Words::default(), size: (w, h) }
    }

    /// What the slides show of the game.
    pub fn back(&mut self, of: Back) {
        self.back = (of.img, of.clip.and_then(Loop::begin));
    }

    /// The game's picture `elapsed` seconds on, for the slide as it is now.
    fn behind(&mut self, player: &mut Player, elapsed: f32) {
        if let Some(run) = &mut self.back.1 {
            run.only(player.cut());
            let every = run.clip().every();
            (0..((elapsed * 60.0 / every as f32).round() as u32).max(1)).for_each(|_| _ = run.go());
            let (mut one, mut two, mut out) = (vec![], vec![], vec![]);
            run.paint(&mut one, &mut two, &mut out);
            let (w, h) = run.clip().size();
            self.back.0 = Some(Image { w: w as u32, h: h as u32, rgba: out.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]).collect() });
        }
        player.back(self.back.0.clone());
        player.plays = self.back.1.is_some();
    }

    /// What is behind the references of the slide.
    pub fn pictures(&mut self, all: &[Option<Image>]) {
        self.pictures = all.iter().enumerate().map(|(i, img)| img.as_ref().map(|img| self.ctx.load_texture(format!("ref{i}"), image(&img.rgba, img.w as usize, img.h as usize), egui::TextureOptions::NEAREST))).collect();
    }

    /// The slide as it stands `t` seconds after it opened.
    pub fn at(&mut self, player: &mut Player, t: f32) -> Image {
        player.seek(t);
        self.words = Words { still: true, ..Default::default() };
        // (a second and a half into the cut that belongs to the slide)
        self.behind(player, 1.5);
        self.draw(player, 0.0)
    }

    /// One picture of a slide that moves: `elapsed` seconds after the one before.
    #[cfg(test)]
    pub fn next(&mut self, player: &mut Player, elapsed: f32) -> Image {
        self.behind(player, elapsed);
        self.draw(player, elapsed)
    }

    fn draw(&mut self, player: &mut Player, elapsed: f32) -> Image {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(self.size.0 as f32, self.size.1 as f32));
        let f = match self.back.0.as_ref().filter(|_| !player.draws()) {
            Some(i) => Fit::with(screen, 1.0, (i.w as i32, i.h as i32)),
            None => Fit::new(screen, 1.0),
        };
        player.run(elapsed, f.size.0, f.size.1);
        let mut out = None;
        // (twice the first time: the fonts are there after one)
        for _ in 0..if self.tex.is_none() { 2 } else { 1 } {
            let (rgba, w, h) = player.picture();
            let img = image(rgba, w as usize, h as usize);
            match &mut self.tex {
                Some(t) => t.set(img, egui::TextureOptions::NEAREST),
                None => self.tex = Some(self.ctx.load_texture("slide", img, egui::TextureOptions::NEAREST)),
            }
            let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
            let (tex, pics, words_) = (self.tex.as_ref().unwrap().id(), &self.pictures, &mut self.words);
            let mut shown = self.ctx.clone().run_ui(input, |ui| {
                let p = ui.ctx().layer_painter(egui::LayerId::background());
                p.rect_filled(screen, 0.0, theme::SLATE);
                p.image(tex, f.rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                let pics: Vec<_> = pics.iter().map(|t| t.as_ref().map(|t| (t.id(), t.resolution_vec2()))).collect();
                words(&p, &f, player, words_, &pics);
            });
            self.raster.take(&shown);
            shown.textures_delta.clear();
            out = Some(shown);
        }
        self.raster.draw(&self.ctx, &out.unwrap(), self.size.0, self.size.1)
    }
}

pub fn image(rgba: &[u8], w: usize, h: usize) -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied([w, h], rgba)
}

/// The words a slide says beside its own, for a reader of the screen.
pub fn says(facts: &Facts, s: &pxs_deck::Slide) -> String {
    facts.says(s, &|w| tr(w))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use pxs_deck::facts::Files;

    /// A game in a folder.
    pub fn folder(dir: &std::path::Path) -> Files {
        let mut out = Files::new();
        let mut open = vec![dir.to_path_buf()];
        while let Some(d) = open.pop() {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()) {
                if e.is_dir() {
                    open.push(e);
                } else if let Ok(data) = std::fs::read(&e) {
                    out.insert(e.strip_prefix(dir).unwrap().to_string_lossy().replace('\\', "/"), data);
                }
            }
        }
        out
    }

    // The slide keeps whole pixels of the screen for each of its own, at any size of the window and of the letters.
    #[test]
    fn a_slide_fits_by_whole_pixels() {
        for (w, h, ppp) in [(694.0, 520.0, 1.0), (1134.0, 700.0, 1.0), (1134.0, 700.0, 1.5), (1920.0, 1080.0, 2.0), (300.0, 900.0, 1.0), (90.0, 40.0, 1.0)] {
            let f = Fit::new(Rect::from_min_size(pos2(10.0, 20.0), vec2(w, h)), ppp);
            let k = f.s * ppp;
            assert!((k - k.round()).abs() < 1e-3 && k >= 1.0, "{w} × {h}: {k}");
            assert!(k > 1.0 || f.size.0 <= 480);
            assert!(w < 320.0 || (f.rect.width() <= w + 1.0 && f.rect.height() <= h + 1.0 && (f.size.0 >= W && f.size.1 >= H - 1)), "{w} × {h}: {f:?}");
            let (x, y) = f.pixel(f.at(17.5, 90.5));
            assert_eq!((x, y), (17, 90));
        }
    }

    // Pictures of slides, for looking at them: PXS_SLIDES=<folder of a game> PXS_SLIDES_OUT=<folder>, and as wanted
    // PXS_SLIDES_IDS=a,b PXS_SLIDES_AT=1.5,4 (seconds) PXS_SLIDES_SIZE=1134x638 PXS_SLIDES_FILM=<frames a second>
    // PXS_SLIDES_LANG=de.
    #[test]
    fn pictures_of_slides() {
        let var = |n: &str| std::env::var(format!("PXS_SLIDES{n}")).ok();
        let (Some(dir), Some(out)) = (var(""), var("_OUT")) else { return };
        crate::i18n::set(&var("_LANG").unwrap_or_else(|| "de".into()));
        let files = folder(dir.as_ref());
        let facts = Facts::of(&files);
        let tr = |w: &str| tr(w);
        let ids: Vec<String> = match var("_IDS") {
            Some(l) => l.split(',').map(String::from).collect(),
            None => pxs_deck::Page::ALL.into_iter().flat_map(|p| facts.slides(p, &tr)).map(|s| s.id).collect(),
        };
        let at: Vec<f32> = var("_AT").unwrap_or_else(|| "4".into()).split(',').map(|v| v.parse().unwrap()).collect();
        let (w, h) = var("_SIZE").and_then(|v| v.split_once('x').map(|(w, h)| (w.parse().unwrap(), h.parse().unwrap()))).unwrap_or((1134, 638));
        // (the clip its card tells, or the cover.png beside it)
        let img = std::fs::read(std::path::Path::new(&dir).join("cover.png")).ok().and_then(|b| Image::from_png(&b).ok());
        let clip = if img.is_none() { crate::preview::told_by(&files) } else { None };
        std::fs::create_dir_all(&out).unwrap();
        let mut still = Still::new(w, h);
        still.back(Back { img, clip });
        if let Some(fps) = var("_FILM").map(|v| v.parse::<f32>().unwrap()) {
            // (one slide after the other, each as long as the first number of _AT says)
            let mut was: Option<Player> = None;
            let mut n = 0;
            for id in &ids {
                let mut p = Player::open(&files, &facts, id, true, &tr).unwrap_or_else(|| panic!("no slide {id}"));
                if let Some(w) = was.take() {
                    p = p.after(w);
                }
                still.words = Words::default();
                for _ in 0..(at[0] * fps) as u32 {
                    let img = still.next(&mut p, 1.0 / fps);
                    std::fs::write(format!("{out}/film-{n:05}.png"), img.to_png()).unwrap();
                    n += 1;
                }
                assert_eq!(p.stopped, None, "{id}");
                was = Some(p);
            }
            return;
        }
        for id in &ids {
            for (i, t) in at.iter().enumerate() {
                let mut p = Player::open(&files, &facts, id, true, &tr).unwrap_or_else(|| panic!("no slide {id}"));
                let img = still.at(&mut p, *t);
                assert_eq!(p.stopped, None, "{id}");
                let name = if at.len() == 1 { format!("{out}/{id}.png") } else { format!("{out}/{id}-{i}.png") };
                std::fs::write(name, img.to_png()).unwrap();
            }
        }
    }
}
