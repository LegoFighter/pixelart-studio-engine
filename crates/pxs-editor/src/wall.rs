//! "Your games": what one sees first. Every game a large picture, edge to edge, the one played last first and largest; it
//! moves (its clip, clip.rs) when the pointer or the keyboard is on it, and a press opens it. "New game" is the last of
//! them, and with no game yet it is the whole window. A game in a save file and one of the account's stand in the same
//! wall: where a game lives is nothing one has to know to open it.

use crate::app::{Editor, Msg, View};
use crate::clip::{large, larger, part, Show, Still};
use crate::head::SIDE;
use crate::i18n::tr;
use crate::leaving::Way;
use crate::sky::{self, colour, MOODS};
use crate::theme;
use egui::{Align2, Color32, Painter, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2};
use pxs_pxge::clip::Clip;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;

/// What the wall keeps beside the games themselves.
#[derive(Default)]
pub struct Wall {
    pics: HashMap<String, Pic>,
    asked: HashSet<String>,
    /// the player of the tile the pointer is on, and which that is
    show: Show,
    on: Option<String>,
    /// the wall was on the screen in the last frame
    here: bool,
}

/// A game's picture, and as it lies on the graphics card: made so many times larger.
struct Pic {
    still: Rc<Still>,
    tex: Option<(usize, egui::TextureHandle)>,
}

/// What a thread read for the wall.
pub enum Read {
    Picture(String, Option<Still>),
    Clip(String, Option<Clip>),
    /// the account keeps a picture of the game now, under this word (none: it did not take one)
    Shared(String, Option<String>),
}

/// One game on the wall.
#[derive(Clone)]
pub struct Tile {
    /// its project's number, or where its file lies
    pub key: String,
    pub name: String,
    /// whose it is, where it is somebody else's
    pub from: String,
    pub file: Option<PathBuf>,
    pub played: u64,
    /// the word for its picture in the account
    pub cover: String,
    /// one of our own games, to look at (ours.rs)
    pub ours: bool,
}

impl Tile {
    /// Whose it is, where it is somebody else's.
    fn from(&self) -> String {
        if self.from.is_empty() { String::new() } else { tr("From {1}").replace("{1}", &self.from) }
    }
}

impl Editor {
    /// Every game there is to open, the one played last first.
    pub fn tiles(&self) -> Vec<Tile> {
        let played = |k: &str| self.prefs.played.get(k).copied().unwrap_or(0);
        let mut out: Vec<Tile> = self
            .projects
            .iter()
            .filter(|p| p.is_game())
            .map(|p| Tile { key: p.id.clone(), name: p.name.clone(), from: if p.is_theirs() { p.owner.clone() } else { String::new() }, file: None, played: played(&p.id), cover: p.cover.clone(), ours: false })
            .collect();
        for r in &self.files.rows {
            // (the save file of a game that stands here already is not a second game)
            if !r.project.is_empty() && self.projects.iter().any(|p| p.id == r.project) {
                continue;
            }
            let key = r.path.to_string_lossy().to_string();
            let played = played(&key).max(r.saved.max(0) as u64);
            out.push(Tile { key, name: r.name.clone(), from: String::new(), file: Some(r.path.clone()), played, cover: String::new(), ours: false });
        }
        out.sort_by_key(|t| std::cmp::Reverse(t.played));
        out
    }

    /// The open game is played now: the wall puts it first.
    pub fn played(&mut self) {
        let key = match &self.file {
            Some(f) if f.ours => return,
            Some(f) if f.local => f.path.to_string_lossy().to_string(),
            _ => self.work.project.clone(),
        };
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        if !key.is_empty() && self.prefs.played.get(&key).is_none_or(|t| now.saturating_sub(*t) > 30) {
            self.prefs.played.insert(key, now);
            // (the ones of games long gone are let go of)
            while self.prefs.played.len() > 200 {
                let Some(old) = self.prefs.played.iter().min_by_key(|(_, t)| **t).map(|(k, _)| k.clone()) else { break };
                self.prefs.played.remove(&old);
            }
            self.save_prefs();
        }
    }

    /// The page.
    pub fn wall_view(&mut self, ui: &mut Ui, all: Rect) {
        if !std::mem::replace(&mut self.wall.here, true) {
            // (pictures may have changed since: they are read again, and what is there stands until then)
            self.wall.asked.clear();
            self.wall.on = None;
        }
        // (our own games at the foot of the page, under one's own)
        let (all, ours) = all.split_top_bottom_at_y(all.max.y - self.ours_high());
        self.ours_row(ui, ours);
        let tiles = self.tiles();
        if tiles.is_empty() {
            return self.first_page(ui, all);
        }
        let rest = self.low(ui, all);
        let (cells, wide, rows, scrolls) = laid(tiles.len(), rest.size());
        crate::head::foot(ui, rest, rest.height() - rows.iter().sum::<f32>() - 60.0);
        let mut ui = ui.new_child(UiBuilder::new().max_rect(rest).id_salt("wall"));
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let scroll = egui::ScrollArea::vertical().id_salt("wall").auto_shrink([false, false]);
        let scroll = if scrolls { scroll } else { scroll.scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden) };
        scroll.show(&mut ui, |ui| {
            let (area, _) = ui.allocate_exact_size(vec2(rest.width(), rows.iter().sum()), Sense::hover());
            // (every edge on a pixel of the screen, so that no line shows between two tiles)
            let ppp = ui.ctx().pixels_per_point();
            let at = |x: usize, y: usize| { let p = area.min + vec2(x as f32 * wide, rows[..y].iter().sum()); pos2((p.x * ppp).round() / ppp, (p.y * ppp).round() / ppp) };
            let place = |c: &Cell| Rect::from_min_max(at(c.0, c.1), at(c.0 + c.2, c.1 + c.3));
            let mut on = None;
            for (i, t) in tiles.iter().enumerate() {
                let rect = place(&cells[i]);
                let r = ui.interact(rect, ui.scope_id().with(("game", &t.key)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                r.widget_info(|| WidgetInfo::labeled(Role::Button, true, [t.name.clone(), t.from()].join(" ").trim()));
                if r.gained_focus() {
                    ui.scroll_to_rect(rect, None);
                }
                if ui.is_rect_visible(rect) {
                    let lit = r.hovered() || r.has_focus();
                    if lit {
                        on = Some(t.key.clone());
                    }
                    self.game_tile(ui, rect, t, i == 0, lit);
                    edge(ui.painter(), &r, rect);
                }
                if r.clicked() {
                    self.open_tile(t);
                }
            }
            if self.wall.on != on && on.is_none() {
                self.wall.on = None;
            }
            let rect = place(&cells[tiles.len()]);
            if new_tile(ui, rect).clicked() {
                self.begin_new();
            }
        });
    }

    /// One of our own games; whether it was pressed.
    pub fn small_tile(&mut self, ui: &mut Ui, rect: Rect, t: &Tile) -> bool {
        let r = ui.interact(rect, ui.scope_id().with(("game", &t.key)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, &t.name));
        self.game_tile(ui, rect, t, false, false);
        edge(ui.painter(), &r, rect);
        r.clicked()
    }

    fn open_tile(&mut self, t: &Tile) {
        // (the one that is open already: back to it, as it was)
        let open = match &t.file {
            Some(path) => self.file.as_ref().is_some_and(|f| f.path == *path),
            None => !self.file_only() && self.project.as_ref().is_some_and(|p| p.id == t.key),
        };
        if open {
            self.view = View::Play;
            return;
        }
        match &t.file {
            Some(path) => self.open_file(path.clone()),
            None => self.go(Way::Project(t.key.clone())),
        }
    }

    /// One game: its picture over the whole tile, its name in the corner. One without a picture has a sky of its own,
    /// and its name is the picture.
    fn game_tile(&mut self, ui: &mut Ui, rect: Rect, t: &Tile, first: bool, lit: bool) {
        self.ask_picture(ui, t);
        let small = rect.width() < 260.0;
        let pad = if rect.width() > 700.0 { 28.0 } else if small { 9.0 } else { 18.0 };
        let Some(pic) = self.wall.pics.get_mut(&t.key) else {
            let words = named(ui, rect, &t.name, t.name.as_str(), pad, lit && !self.show.paused);
            let ink = colour(MOODS[sky::of(&t.name)].ink);
            ui.painter().text(words.left_bottom() + vec2(1.0, 4.0), egui::Align2::LEFT_TOP, t.from(), egui::FontId::new(13.0, theme::strong()), ink);
            return;
        };
        let mut moving = false;
        if lit {
            if self.wall.on.as_ref() != Some(&t.key) {
                self.wall.on = Some(t.key.clone());
                self.wall.show.clear();
                self.wall.show.stand((*pic.still).clone());
                self.ask_clip(t);
            }
            moving = !self.wall.show.empty();
        }
        if moving {
            self.wall.show.paused = self.show.paused;
            self.wall.show.cover(ui, rect);
        } else if let Some(pic) = self.wall.pics.get_mut(&t.key) {
            pic.cover(ui, rect);
        }
        let p = ui.painter();
        let g = theme::poster(p, &t.name, if first { 34.0 } else if small { 14.0 } else { 21.0 }, rect.width() - 2.0 * pad, 2, theme::INK.now());
        let from = (!t.from.is_empty()).then(|| p.layout_no_wrap(t.from(), egui::FontId::new(13.0, theme::strong()), theme::SECOND.now()));
        let below = from.as_ref().map_or(0.0, |f| f.size().y + 4.0);
        let size = vec2(g.size().x.max(from.as_ref().map_or(0.0, |f| f.size().x)) + 2.0 * pad, g.size().y + below + pad * 1.2);
        let block = Rect::from_min_size(pos2(rect.min.x, rect.max.y - size.y), size);
        p.rect_filled(block, 0.0, theme::GROUND);
        let at = block.min + vec2(pad, pad * 0.6);
        let under = at.y + g.size().y + 4.0;
        p.galley(at, g, theme::INK.now());
        if let Some(f) = from {
            p.galley(pos2(at.x, under), f, theme::SECOND.now());
        }
        if moving {
            self.wall.show.pause_button(ui, rect);
            self.show.paused = self.wall.show.paused;
        }
    }

    /// No game yet: the whole window is the button that makes the first one.
    fn first_page(&mut self, ui: &mut Ui, all: Rect) {
        let (free, rest) = self.tall(ui, all, all.height());
        // (the games are still being looked for: nothing is said until it is known that there are none)
        if !self.files.read || self.signed_in() && !self.listed {
            let mut ui = ui.new_child(UiBuilder::new().max_rect(Rect::from_center_size(free.center(), Vec2::splat(22.0))));
            theme::waiting(&mut ui, self.show.paused);
            return;
        }
        let rect = Rect::from_min_max(free.min, pos2(free.max.x, rest.min.y));
        let r = ui.interact(rect, ui.scope_id().with("first game"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let words = tr("New game");
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, &words));
        let ink = colour(sky::now().ink);
        let p = ui.painter();
        let size = (rect.width() * 0.125).min(rect.height() * 0.32).clamp(56.0, 230.0);
        let g = theme::poster(p, &words, size, rect.width() - 2.0 * SIDE, 2, ink);
        let px = (size / 14.0).round();
        let sign = theme::sign_size(theme::PLUS, px);
        let top = (rect.center().y - (g.size().y + sign.y) * 0.56).max(rect.min.y + 8.0);
        let x = rect.min.x + SIDE + (rect.width() * 0.02).round();
        theme::sign(p, pos2(x + sign.x / 2.0 + size * 0.03, top + sign.y / 2.0), theme::PLUS, px, ink);
        let at = pos2(x, top + sign.y + size * 0.1);
        let under = at + vec2(size * 0.04, g.size().y);
        if r.hovered() || r.has_focus() {
            p.rect_filled(Rect::from_min_size(under, vec2(g.size().x - size * 0.06, (size * 0.07).round())), 0.0, ink);
        }
        p.galley(at, g, ink);
        if r.clicked() {
            self.begin_new();
        }
    }

    // --- reading

    /// Asks for a game's picture once each time the wall comes up, and when it became another one: a file brings its own
    /// (savefile.rs reads them with the list), a project has one in the account (`share_cover`), and one in the cache once
    /// it was open here.
    fn ask_picture(&mut self, ui: &Ui, t: &Tile) {
        if !self.wall.asked.insert(format!("{} {}", t.key, t.cover)) {
            return;
        }
        if t.ours {
            let (key, client) = (t.key.clone(), self.client.clone());
            self.jobs.spawn(move || Msg::Wall(crate::ours::picture(&client, &key)));
            return;
        }
        if let Some(path) = &t.file {
            if let Some(still) = self.files.rows.iter().find(|r| r.path == *path).and_then(|r| r.still.clone()) {
                self.wall.set(&t.key, still);
            }
            return;
        }
        // (the one that is open: as it stands on its own page)
        if self.project.as_ref().is_some_and(|p| p.id == t.key) {
            if let Some(i) = self.show.picture() {
                let px = i.rgba.chunks_exact(4).map(|p| (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32).collect();
                self.wall.set(&t.key, Rc::new(Still { w: i.w as usize, h: i.h as usize, px }));
            }
        }
        let Some(cache) = self.cache.clone() else { return };
        let _ = ui;
        let (key, word, client) = (t.key.clone(), t.cover.clone(), self.client.clone());
        self.jobs.spawn(move || {
            if let Some(still) = Still::of(&in_account(&cache, &client, &key, &word)) {
                return Msg::Wall(Read::Picture(key, Some(still)));
            }
            let chosen = cache.get(&format!("{key}/cover")).filter(|p| !crate::exporting::blank(p)).and_then(|p| Still::of(&p));
            let still = chosen.or_else(|| {
                let (_, clip) = crate::preview::kept(&cache, &key)?;
                let mut show = Show::begin(true);
                show.play(clip);
                let i = show.picture()?;
                Some(Still { w: i.w as usize, h: i.h as usize, px: i.rgba.chunks_exact(4).map(|p| (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32).collect() })
            });
            Msg::Wall(Read::Picture(key, still))
        });
    }

    fn ask_clip(&mut self, t: &Tile) {
        let (key, file, cache) = (t.key.clone(), t.file.clone(), self.cache.clone());
        self.jobs.spawn(move || {
            let clip = match file {
                Some(path) => pxs_pxge::load(&path).ok().and_then(|b| pxs_pxge::read(&b).ok()).filter(|g| !g.clip.is_empty()).and_then(|g| Clip::read(g.clip).ok()),
                None => cache.and_then(|c| crate::preview::kept(&c, &key)).map(|k| k.1),
            };
            Msg::Wall(Read::Clip(key, clip))
        });
    }

    pub fn wall_read(&mut self, read: Read) {
        match read {
            Read::Picture(key, Some(still)) => self.wall.set(&key, Rc::new(still)),
            Read::Picture(_, None) | Read::Clip(_, None) | Read::Shared(_, None) => {}
            Read::Shared(key, Some(word)) => {
                if let Some(p) = self.projects.iter_mut().find(|p| p.id == key) {
                    p.cover = word;
                }
            }
            Read::Clip(key, Some(clip)) => {
                if self.wall.on.as_ref() == Some(&key) {
                    self.wall.show.play(clip);
                }
            }
        }
    }
}

/// The picture of a game in the account, from the cache where it is still that one; empty where there is none.
fn in_account(cache: &pxs_api::cache::Cache, client: &pxs_api::Client, project: &str, word: &str) -> Vec<u8> {
    if word.is_empty() {
        return vec![];
    }
    let (at, head) = (format!("{project}/covered"), format!("{word}\n").into_bytes());
    if let Some(png) = cache.get(&at).and_then(|b| b.strip_prefix(head.as_slice()).map(<[u8]>::to_vec)) {
        return png;
    }
    let png = client.cover(project).unwrap_or_default();
    if !png.is_empty() {
        let _ = cache.put(&at, &[head, png.clone()].concat());
    }
    png
}

impl Wall {
    /// Another page is up.
    pub fn left(&mut self) {
        self.here = false;
    }

    /// The list of files was read again: their pictures are taken from it.
    pub fn again(&mut self) {
        self.asked.clear();
    }

    fn set(&mut self, key: &str, still: Rc<Still>) {
        if still.w == 0 || still.h == 0 || self.pics.get(key).is_some_and(|p| p.still == still) {
            return;
        }
        self.pics.insert(key.to_string(), Pic { still, tex: None });
    }

    /// Whether a game has a picture here.
    #[cfg(test)]
    pub fn has(&self, key: &str) -> bool {
        self.pics.contains_key(key)
    }

    #[cfg(test)]
    pub fn moves(&self) -> Option<&str> {
        self.on.as_deref().filter(|_| self.show.clip().is_some())
    }
}

impl Pic {
    fn cover(&mut self, ui: &Ui, rect: Rect) {
        let (w, h) = (self.still.w, self.still.h);
        let k = larger(ui.ctx(), rect, w, h);
        if self.tex.as_ref().is_none_or(|t| t.0 != k) {
            let img = large(&self.still.px, w, h, k);
            self.tex = Some((k, ui.ctx().load_texture("game", img, egui::TextureOptions::LINEAR)));
        }
        if let Some((_, t)) = &self.tex {
            ui.painter().image(t.id(), rect, part(rect, w, h), Color32::WHITE);
        }
    }
}

/// The keyboard is on a tile: a line inside its edge, for the wall has no room between its tiles.
fn edge(p: &Painter, r: &Response, rect: Rect) {
    if r.has_focus() {
        p.rect_stroke(rect, 0.0, Stroke::new(8.0, theme::GROUND), StrokeKind::Inside);
        p.rect_stroke(rect.shrink(2.0), 0.0, Stroke::new(4.0, theme::PRESS), StrokeKind::Inside);
    }
}

/// A game that has no picture yet: a sky of its own (always the same for the same name) and its name on it, as large as
/// it fits. The hills go by while the pointer is on it.
/// Where the name stands.
pub fn named(ui: &mut Ui, rect: Rect, name: &str, of: &str, pad: f32, moves: bool) -> Rect {
    let m = &MOODS[sky::of(of)];
    let px = if rect.width() > 700.0 { 4.0 } else { 3.0 };
    let shift = if moves {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));
        (ui.input(|i| i.time) * 14.0) as usize
    } else {
        0
    };
    sky::paint(ui.painter(), rect, m, px, 18, shift);
    let room = vec2(rect.width() - 2.0 * pad, rect.height() - 18.0 * px - pad * 1.5);
    let g = fitted(ui.painter(), name, room, if rect.width() > 700.0 { 96.0 } else { 54.0 }, colour(m.ink));
    let at = pos2(rect.min.x + pad, rect.min.y + pad * 0.8);
    let words = Rect::from_min_size(at, g.size());
    ui.painter().galley(at, g, colour(m.ink));
    words
}

/// Words as large as they fit: at most `most` points, on few rows, no word broken.
pub fn fitted(p: &Painter, words: &str, room: Vec2, most: f32, ink: Color32) -> std::sync::Arc<egui::Galley> {
    let mut size = most;
    loop {
        let g = theme::poster(p, words, size, room.x, 4, ink);
        let longest = words.split_whitespace().map(|w| theme::poster(p, w, size, f32::INFINITY, 1, ink).size().x).fold(0.0, f32::max);
        if size <= 16.0 || longest <= room.x && g.size().y <= room.y && !g.elided {
            return g;
        }
        size = (size * 0.9).floor();
    }
}

/// The last tile.
fn new_tile(ui: &mut Ui, rect: Rect) -> Response {
    let r = ui.interact(rect, ui.scope_id().with("new game"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let words = tr("New game");
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, &words));
    if r.gained_focus() {
        ui.scroll_to_rect(rect, None);
    }
    let over = r.hovered() || r.has_focus();
    let p = ui.painter();
    let ink = if over {
        sky::paint(p, rect, sky::now(), 3.0, 12, 0);
        colour(sky::now().ink)
    } else {
        p.rect_filled(rect, 0.0, theme::WELL);
        theme::PRESS.now()
    };
    let pad = if rect.width() > 700.0 { 28.0 } else { 18.0 };
    let base = rect.max.y - pad - if over { 30.0 } else { 0.0 };
    let words = theme::words(p, pos2(rect.min.x + pad, base), Align2::LEFT_BOTTOM, &words, 24.0, theme::black(), ink);
    let size = theme::sign_size(theme::PLUS, 4.0);
    theme::sign(p, pos2(rect.min.x + pad + size.x / 2.0, words.min.y - 10.0 - size.y / 2.0), theme::PLUS, 4.0, ink);
    r
}

// --- the places

/// A tile's place in cells: column, row, columns, rows.
pub type Cell = (usize, usize, usize, usize);

/// Where the `n` games and "New game" stand in a window of this size: the first over two by two cells, the others one
/// each, "New game" over what is left of its row, or in a row of its own over what is left of the window. A cell is as
/// high as a game's picture wants it, so that nothing of it is cut away; a wall that is nearly as high as the window is
/// made to fit. The width of a cell and the heights of the rows come along, and whether the wall is higher than the
/// window.
pub fn laid(n: usize, room: Vec2) -> (Vec<Cell>, f32, Vec<f32>, bool) {
    let cols = if room.x >= 1900.0 && n > 5 { 4 } else { 3 };
    let mut taken: HashSet<(usize, usize)> = [(0, 0), (1, 0), (0, 1), (1, 1)].into();
    let mut out = vec![(0, 0, 2, 2)];
    let free = |taken: &mut HashSet<(usize, usize)>| {
        let at = (0..).flat_map(|y| (0..cols).map(move |x| (x, y))).find(|c| !taken.contains(c)).unwrap();
        taken.insert(at);
        at
    };
    for _ in 1..n {
        let (x, y) = free(&mut taken);
        out.push((x, y, 1, 1));
    }
    let (x, y) = free(&mut taken);
    let w = (x..cols).take_while(|c| *c == x || !taken.contains(&(*c, y))).count();
    // (beside the first game alone it is as high as that)
    let h = if y == 0 { (1..2).take_while(|r| (x..x + w).all(|c| !taken.contains(&(c, *r)))).count() + 1 } else { 1 };
    let games = out.iter().map(|c| c.1 + c.3).max().unwrap_or(1);
    out.push((x, y, w, h));
    let wide = room.x / cols as f32;
    let high = (wide * 9.0 / 16.0).round();
    let mut rows = vec![high; games];
    if y >= games {
        rows.push((room.y - high * games as f32).clamp(high * 0.55, high));
    }
    let all: f32 = rows.iter().sum();
    if (all / room.y - 1.0).abs() < 0.13 {
        rows.iter_mut().for_each(|h| *h *= room.y / all);
    }
    (out, wide, rows.clone(), rows.iter().sum::<f32>() > room.y + 0.5)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Editor;
    use crate::builds::tests::{until, world};
    use crate::savefile::tests::signed_out;
    use egui_kittest::kittest::Queryable;
    use std::collections::BTreeMap;

    // The start with two games in files: both hang there as pictures, the one played last first and largest, and
    // "New game" is the last tile. The one that is pointed at or reached with the keyboard plays its clip; with the
    // pause on it stands. A press opens it.
    #[test]
    fn the_games_hang_on_the_wall_and_the_one_pointed_at_plays() {
        let f = world();
        let dir = f.dir.join("files");
        std::fs::create_dir_all(&dir).unwrap();
        let show = |c: u32, frames: usize| {
            let mut i = pxs_runtime::sheet::Image { w: 64, h: 36, rgba: vec![255; 64 * 36 * 4] };
            i.rgba.chunks_exact_mut(4).for_each(|p| p[..3].copy_from_slice(&c.to_be_bytes()[1..]));
            let mut w = pxs_pxge::clip::Writer::new(64, 36, 2).unwrap();
            w.cut();
            for n in 0..frames {
                let mut px = vec![c; 64 * 36];
                px[n] = 0xffffff;
                w.picture(&px, std::iter::empty(), None);
            }
            (i.to_png(), w.done().unwrap().bytes().to_vec())
        };
        for (name, saved, colour) in [("Old", 1_800_000_000, 0x204060), ("New", 1_800_000_500, 0x604020)] {
            let (picture, clip) = show(colour, 40);
            let files = BTreeMap::from([("game.json".to_string(), format!(r#"{{"name":"{name}","width":64,"height":36}}"#).into_bytes()), ("scripts/main.lua".into(), b"function draw() gfx.clear('#ff0000') end".to_vec())]);
            let header = pxs_pxge::Header { engine: pxs_api::VERSION.into(), name: name.into(), created: saved, saved, ..Default::default() };
            pxs_pxge::write_file(&dir.join(format!("{name}.pxge")), &pxs_pxge::write(&pxs_pxge::Game { header, picture, clip, files }).unwrap()).unwrap();
        }
        let mut h = signed_out(&f, None);
        until(&mut h, "both pictures are there", |e: &Editor| { let t = e.tiles(); t.len() == 2 && t.iter().all(|t| e.wall.has(&t.key)) });
        let at = |h: &crate::builds::tests::Harness, name: &str| h.query_all_by_label(name).last().unwrap().rect();
        let (new, old, add) = (at(&h, "New"), at(&h, "Old"), at(&h, "New game"));
        assert!(new.area() >= old.area() && (new.min.y, new.min.x) < (old.min.y, old.min.x) && (old.min.y, old.min.x) < (add.min.y, add.min.x), "{new:?} {old:?} {add:?}");
        assert!(h.state().wall.moves().is_none(), "a game moves that nobody points at");
        let key = |h: &crate::builds::tests::Harness, name: &str| h.state().tiles().iter().find(|t| t.name == name).unwrap().key.clone();
        for name in ["Old", "New"] {
            h.hover_at(at(&h, name).center());
            let key = key(&h, name);
            until(&mut h, "it plays", |e| e.wall.moves() == Some(key.as_str()));
        }
        h.hover_at(add.center());
        h.run_steps(3);
        assert!(h.state().wall.moves().is_none(), "it goes on when the pointer is elsewhere");
        h.query_all_by_label("Old").last().unwrap().focus();
        let old_key = key(&h, "Old");
        until(&mut h, "it plays for the keyboard too", |e| e.wall.moves() == Some(old_key.as_str()));
        h.key_press(egui::Key::Enter);
        until(&mut h, "it is open", |e| e.game_open() && e.project.as_ref().is_some_and(|p| p.name == "Old"));
        assert!(h.state().view == View::Play && h.state().play.is_none());
    }

    // A game of the account has its picture there, for whoever works on it: "Sun" was never open on this computer and
    // hangs on the wall all the same; "Moon" has none until it is opened, and then gives the one of its card, once.
    #[test]
    fn a_games_picture_is_in_the_account() {
        let f = world();
        let png = |c: [u8; 4]| pxs_runtime::sheet::Image { w: 64, h: 32, rgba: [c.repeat(64 * 31), [9, 9, 9, 255].repeat(64)].concat() }.to_png();
        {
            let mut w = f.w.lock().unwrap();
            w.covers.insert("sun".into(), ("aaaaaaaaaaaa".into(), png([200, 90, 40, 255])));
            w.files.insert(("moon".into(), "scripts/main.lua".into()), b"function draw() gfx.clear('#102030') gfx.rect(3, 3, 9, 9, '#e0c040') end".to_vec());
        }
        let mut h = crate::builds::tests::signed_in(&f, None);
        until(&mut h, "the picture of a game never opened here", |e: &Editor| e.wall.has("sun"));
        assert_eq!(f.w.lock().unwrap().covers.len(), 1, "a game gave a picture before it was opened");
        h.state_mut().open_project("moon".into());
        until(&mut h, "its picture is in the account", |e: &Editor| e.projects.iter().any(|p| p.id == "moon" && !p.cover.is_empty()));
        let given = |f: &crate::builds::tests::Fake| f.w.lock().unwrap().given.clone();
        assert_eq!(given(&f), ["moon game"]);
        let (_, shown) = f.w.lock().unwrap().covers["moon"].clone();
        assert!(pxs_runtime::sheet::Image::from_png(&shown).is_ok_and(|i| (i.w, i.h) == (64, 32)) && !crate::exporting::blank(&shown));
        for _ in 0..5 {
            h.state_mut().share_cover();
            h.run_steps(3);
        }
        assert_eq!(given(&f), ["moon game"], "the same picture is sent twice");
        // (somebody else gives another one: the wall takes it once the list says so)
        let red = png([220, 20, 30, 255]);
        f.w.lock().unwrap().covers.insert("sun".into(), ("bbbbbbbbbbbb".into(), red.clone()));
        h.state_mut().fetch_projects();
        until(&mut h, "the list has the new word", |e: &Editor| e.tiles().iter().any(|t| t.cover == "bbbbbbbbbbbb"));
        let (cache, client) = (h.state().cache.clone().unwrap(), h.state().client.clone());
        assert_eq!(in_account(&cache, &client, "sun", "bbbbbbbbbbbb"), red);
    }
}
