//! The page Scripts: at the left the scripts of the game, as they lie in their folders or by what belongs together, at
//! the right the code of the one that is open, with a line on what it does and whom it works with. The third way of
//! looking is a map: every part a box, and lines from one script to those it loads and those that load it. What the
//! scripts are to each other is scriptmap.rs's.

use crate::app::Editor;
use crate::i18n::tr;
use crate::scriptmap::{Book, FOLDER, Kind, Part, folder, name};
use crate::theme::{self, gold, muted, strong};
use egui::{Align2, Color32, FontFamily, Painter, Pos2, Rect, Response, Role, Sense, Stroke, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2};
use std::collections::BTreeMap;

const ROW: f32 = 27.0;
const STEP: f32 = 16.0;
/// How many of a part the map shows until one asks for all.
const TILES: usize = 12;
const BOX: f32 = 236.0;
const GAP: f32 = 44.0;
/// From how many scripts on the folders begin shut.
const LONG: usize = 60;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Look {
    #[default]
    Files,
    Parts,
    Map,
}

/// How one looks at the scripts, and what was read of them.
#[derive(Default)]
pub struct Files {
    pub look: Look,
    pub book: Book,
    pub find: String,
    /// folders and parts opened or shut by hand
    folds: BTreeMap<String, bool>,
    /// what `find` found: how often it stands in which script, for which words and reading
    hits: (String, u64, Vec<Option<usize>>),
    /// the script the list was last brought to
    at: String,
    /// the place in the open script that is to be shown, from and to, in letters
    show: Option<(usize, usize)>,
    /// the boxes of the map that show all they hold
    whole: Vec<String>,
}

impl Files {
    fn open(&self, key: &str, by_itself: bool) -> bool {
        !self.find.trim().is_empty() || self.folds.get(key).copied().unwrap_or(by_itself)
    }

    /// Which scripts hold the words looked for, in their name or in their code.
    fn search(&mut self, files: &BTreeMap<String, Vec<u8>>) {
        let q = self.find.trim().to_lowercase();
        if self.hits.0 == q && self.hits.1 == self.book.turn {
            return;
        }
        let many = |text: &[u8]| {
            let q = q.as_bytes();
            if q.len() < 2 { 0 } else { text.windows(q.len()).filter(|w| w.eq_ignore_ascii_case(q)).count() }
        };
        let hits = self.book.scripts.iter().map(|s| {
            let n = files.get(&s.path).map_or(0, |b| many(b));
            (n > 0 || s.path.to_lowercase().contains(&q)).then_some(n)
        });
        self.hits = (q.clone(), self.book.turn, hits.collect());
    }

    fn found(&self, n: usize) -> Option<usize> {
        if self.hits.0.is_empty() { Some(0) } else { self.hits.2.get(n).copied().flatten() }
    }
}

/// Where a word stands first in a text, whichever way its letters are written, in letters from the beginning.
fn place_of(text: &str, word: &str) -> Option<(usize, usize)> {
    let at = (word.len() > 1).then(|| text.as_bytes().windows(word.len()).position(|w| w.eq_ignore_ascii_case(word.as_bytes())))??;
    let from = text.get(..at)?.chars().count();
    Some((from, from + word.chars().count()))
}

/// A kind's sign or the folder's, `px` points for each of its pixels.
fn picture(p: &Painter, at: Pos2, rows: &[&str], px: f32, colour: Color32) {
    let ppp = p.pixels_per_point();
    let px = (px * ppp).round().max(1.0) / ppp;
    let size = vec2(rows.iter().map(|r| r.len()).max().unwrap_or(0) as f32, rows.len() as f32) * px;
    let snap = |v: f32| (v * ppp).round() / ppp;
    let from = pos2(snap(at.x - size.x / 2.0), snap(at.y - size.y / 2.0));
    let dark = Color32::from_rgb((colour.r() as f32 * 0.5) as u8, (colour.g() as f32 * 0.47) as u8, (colour.b() as f32 * 0.58) as u8);
    for (y, row) in rows.iter().enumerate() {
        let row = row.as_bytes();
        let mut x = 0;
        while x < row.len() {
            let n = row[x..].iter().take_while(|b| **b == row[x]).count();
            if row[x] != b'.' {
                p.rect_filled(Rect::from_min_size(from + vec2(x as f32, y as f32) * px, vec2(n as f32, 1.0) * px), 0.0, if row[x] == b'#' { colour } else { dark });
            }
            x += n;
        }
    }
}

fn icon(p: &Painter, at: Pos2, kind: Kind, px: f32) {
    picture(p, at, kind.sign(), px, crate::sky::colour(kind.colour()));
}

/// What a line of the list shows.
struct Line<'a> {
    depth: usize,
    /// open or shut, for what folds
    fold: Option<bool>,
    kind: Option<Kind>,
    words: &'a str,
    /// at its right end, quietly
    end: String,
    on: bool,
    unsaved: bool,
    /// for who cannot see it
    says: &'a str,
}

fn line(ui: &mut Ui, l: Line) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, l.on, l.says));
    if !ui.is_rect_visible(rect) {
        return r;
    }
    let p = ui.painter();
    if l.on || r.hovered() {
        p.rect_filled(rect, 0.0, if l.on { theme::RISE } else { theme::WELL });
    }
    if l.on {
        p.rect_filled(Rect::from_min_size(rect.min, vec2(3.0, ROW)), 0.0, theme::MARK);
    }
    let y = rect.center().y;
    let mut x = rect.min.x + 8.0 + l.depth as f32 * STEP;
    if let Some(open) = l.fold {
        let sign: &[&str] = if open { &["#####", ".###.", "..#.."] } else { &["#..", "##.", "###", "##.", "#.."] };
        picture(p, pos2(x + 4.0, y), sign, 2.0, theme::SECOND.now());
    }
    x += 14.0;
    match l.kind {
        Some(k) => icon(p, pos2(x + 9.0, y), k, 2.0),
        None => picture(p, pos2(x + 9.0, y), FOLDER, 2.0, theme::SECOND.now()),
    }
    x += 27.0;
    let end = if l.end.is_empty() { rect.max.x - 6.0 } else { theme::words(p, pos2(rect.max.x - 8.0, y), Align2::RIGHT_CENTER, &l.end, 12.5, FontFamily::Proportional, theme::SECOND).min.x - 6.0 };
    let dot = if l.unsaved { 12.0 } else { 0.0 };
    let family = if l.fold.is_some() { strong() } else { FontFamily::Proportional };
    let words = theme::cut(p, l.words, 14.5, family.clone(), end - x - dot);
    let w = theme::words(p, pos2(x, y), Align2::LEFT_CENTER, &words, 14.5, family, theme::INK);
    if l.unsaved {
        p.rect_filled(Rect::from_center_size(pos2(w.max.x + 8.0, y + 1.0), Vec2::splat(5.0)), 0.0, theme::PRESS);
    }
    theme::ring(p, &r, rect.shrink(3.0), theme::INK.now());
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A script to go to, small, among others in a row.
fn tag(ui: &mut Ui, kind: Kind, path: &str) -> Response {
    let g = ui.painter().layout_no_wrap(name(path).to_string(), egui::FontId::proportional(13.5), Color32::PLACEHOLDER);
    let (rect, r) = ui.allocate_exact_size(vec2(g.size().x + 27.0, 24.0), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::Link, true, path));
    let over = r.hovered() || r.has_focus();
    let p = ui.painter();
    p.rect_filled(rect, 0.0, if over { theme::LIFT } else { theme::RISE });
    icon(p, pos2(rect.min.x + 12.0, rect.center().y), kind, 1.0);
    p.galley(pos2(rect.min.x + 21.0, rect.center().y - g.size().y / 2.0), g, theme::INK.now());
    theme::ring(p, &r, rect, theme::INK.now());
    r.on_hover_text(path).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// What a part is called: as the agent said it, or its kind's name.
fn called(p: &Part) -> String {
    if p.name.is_empty() { tr(p.icon.name()) } else { p.name.clone() }
}

impl Editor {
    pub fn scripts_view(&mut self, ui: &mut Ui) {
        self.tree.book.read(&self.work.files);
        ui.horizontal(|ui| {
            for (look, says) in [(Look::Files, "Files"), (Look::Parts, "Parts"), (Look::Map, "Map")] {
                if ui.selectable_label(self.tree.look == look, egui::RichText::new(tr(says)).size(15.0)).clicked() {
                    self.tree.look = look;
                }
            }
            if self.to_save() {
                ui.add_space(12.0);
                if gold(ui, "Save").clicked() {
                    self.save();
                }
            }
        });
        ui.add_space(6.0);
        let all = ui.available_rect_before_wrap();
        if self.tree.look == Look::Map {
            self.typing_game = false;
            self.map(ui, all);
            return;
        }
        let wide = (all.width() * 0.28).clamp(190.0, 300.0);
        let list = Rect::from_min_size(all.min, vec2(wide, all.height()));
        let code = Rect::from_min_max(pos2(list.max.x + 20.0, all.min.y), all.max);
        self.list(&mut ui.new_child(UiBuilder::new().max_rect(list).id_salt("list of scripts")));
        self.code(&mut ui.new_child(UiBuilder::new().max_rect(code).id_salt("code of a script")));
    }

    fn go_to_script(&mut self, path: &str) {
        if path != self.script {
            self.save_script_text();
            self.open_script(path.to_string());
        }
    }

    // --- the list

    fn list(&mut self, ui: &mut Ui) {
        ui.add(egui::TextEdit::singleline(&mut self.tree.find).hint_text(tr("Find a name or a word")).desired_width(f32::INFINITY));
        self.tree.search(&self.work.files);
        ui.add_space(6.0);
        // (opened from elsewhere, a script is brought into view)
        let moved = self.tree.at != self.script;
        if moved {
            self.tree.at = self.script.clone();
        }
        let mut go = None;
        egui::ScrollArea::vertical().id_salt(("scripts", self.tree.look == Look::Parts)).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            if self.tree.look == Look::Parts { self.by_parts(ui, moved, &mut go) } else { self.by_folders(ui, moved, &mut go) }
            if (0..self.tree.book.scripts.len()).all(|n| self.tree.found(n).is_none()) {
                ui.label(muted("No script has this in its name or its code."));
            }
            ui.add_space(16.0);
        });
        if let Some(n) = go {
            let path = self.tree.book.scripts[n].path.clone();
            self.go_to_script(&path);
            self.tree.show = place_of(&self.script_text, self.tree.find.trim());
        }
    }

    fn script_line(&self, ui: &mut Ui, n: usize, depth: usize, moved: bool, go: &mut Option<usize>) {
        let Some(hits) = self.tree.found(n) else { return };
        let s = &self.tree.book.scripts[n];
        let on = s.path == self.script;
        let r = line(ui, Line { depth, fold: None, kind: Some(s.kind), words: s.name(), end: if hits > 0 { format!("{hits}×") } else { String::new() }, on, unsaved: self.work.dirty.contains(&s.path), says: &s.path });
        if on && moved {
            r.scroll_to_me(Some(egui::Align::Center));
        }
        let r = if s.about.is_empty() { r } else { r.on_hover_text(&s.about) };
        if r.clicked() && !on {
            *go = Some(n);
        }
    }

    /// The line of what folds. Whether it is open.
    fn fold(&mut self, ui: &mut Ui, key: &str, l: Line, by_itself: bool) -> bool {
        let open = self.tree.open(key, by_itself);
        if line(ui, Line { fold: Some(open), ..l }).clicked() {
            self.tree.folds.insert(key.into(), !open);
        }
        open
    }

    fn by_folders(&mut self, ui: &mut Ui, moved: bool, go: &mut Option<usize>) {
        // (first what lies in no folder, the game's beginning before the rest; then the folders, the slides' last)
        let scripts = &self.tree.book.scripts;
        let mut loose: Vec<usize> = (0..scripts.len()).filter(|&n| folder(&scripts[n].path).is_empty()).collect();
        loose.sort_by_key(|&n| (scripts[n].kind != Kind::Start, scripts[n].kind != Kind::Settings, n));
        let mut folders: Vec<String> = vec![];
        for s in scripts {
            let mut f = folder(&s.path);
            while !f.is_empty() {
                if !folders.iter().any(|x| x == f) {
                    folders.push(f.to_string());
                }
                f = f.rsplit_once('/').map_or("", |(f, _)| f);
            }
        }
        folders.sort_by_key(|f| (Kind::of(&format!("{f}/x.lua")) == Kind::Slides, f.clone()));
        for n in loose {
            self.script_line(ui, n, 0, moved, go);
        }
        let short = self.tree.book.scripts.len() <= LONG;
        let mut shut: Option<String> = None;
        for f in folders {
            let within = |p: &str, f: &str| folder(p) == f || folder(p).starts_with(&format!("{f}/"));
            if shut.as_ref().is_some_and(|s| f.starts_with(&format!("{s}/"))) {
                continue;
            }
            let files: Vec<usize> = (0..self.tree.book.scripts.len()).filter(|&n| within(&self.tree.book.scripts[n].path, &f) && self.tree.found(n).is_some()).collect();
            if files.is_empty() {
                continue;
            }
            let (here, dirty) = (within(&self.script, &f), files.iter().any(|&n| self.work.dirty.contains(&self.tree.book.scripts[n].path)));
            if here && moved {
                self.tree.folds.insert(f.clone(), true);
            }
            let slides = f == "design";
            let words = if slides { tr("Slides") } else { name(&f).to_string() };
            let l = Line { depth: f.matches('/').count(), fold: None, kind: None, words: &words, end: files.len().to_string(), on: false, unsaved: dirty, says: &f };
            if !self.fold(ui, &f, l, short && !slides) {
                shut = Some(f);
                continue;
            }
            for n in files {
                if folder(&self.tree.book.scripts[n].path) == f {
                    self.script_line(ui, n, f.matches('/').count() + 1, moved, go);
                }
            }
        }
    }

    fn by_parts(&mut self, ui: &mut Ui, moved: bool, go: &mut Option<usize>) {
        let short = self.tree.book.scripts.len() <= LONG;
        for p in self.tree.book.parts.clone() {
            let files: Vec<usize> = p.files.iter().copied().filter(|&n| self.tree.found(n).is_some()).collect();
            if files.is_empty() {
                continue;
            }
            let words = called(&p);
            let key = format!("part {words}");
            if moved && files.iter().any(|&n| self.tree.book.scripts[n].path == self.script) {
                self.tree.folds.insert(key.clone(), true);
            }
            let dirty = files.iter().any(|&n| self.work.dirty.contains(&self.tree.book.scripts[n].path));
            let l = Line { depth: 0, fold: None, kind: Some(p.icon), words: &words, end: files.len().to_string(), on: false, unsaved: dirty, says: &words };
            if !self.fold(ui, &key, l, short && p.icon != Kind::Slides) {
                continue;
            }
            if !p.about.is_empty() {
                ui.horizontal(|ui| {
                    ui.add_space(49.0);
                    ui.add(egui::Label::new(egui::RichText::new(&p.about).color(theme::SECOND).size(13.0)).wrap());
                });
            }
            for n in files {
                self.script_line(ui, n, 1, moved, go);
            }
        }
        if !self.tree.book.said && self.tree.find.trim().is_empty() {
            ui.add_space(12.0);
            ui.add(egui::Label::new(muted("Sorted by their names. Your AI knows better what belongs together: ask it to sort the scripts into parts.").size(13.0)).wrap());
        }
    }

    // --- the code

    /// What stands over the code: what this script does, whom it loads, who loads it. A press on one opens it.
    fn about_script(&mut self, ui: &mut Ui) {
        let Some(n) = self.tree.book.place(&self.script) else { return };
        let s = self.tree.book.scripts[n].clone();
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(22.0, 26.0), Sense::hover());
            icon(ui.painter(), rect.center(), s.kind, 2.0);
            ui.label(egui::RichText::new(s.name()).font(egui::FontId::new(19.0, strong())));
            ui.label(egui::RichText::new(folder(&s.path)).color(theme::SECOND));
        });
        if !s.about.is_empty() {
            ui.add(egui::Label::new(egui::RichText::new(&s.about).color(theme::SECOND)).wrap());
        }
        self.changed_by(ui);
        let mut go = None;
        ui.spacing_mut().interact_size.y = 24.0;
        for (says, list) in [("Uses", &s.uses), ("Used by", &s.used)] {
            if list.is_empty() {
                continue;
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                ui.label(muted(says).size(13.0));
                for &n in list.iter().take(10) {
                    let s = &self.tree.book.scripts[n];
                    if tag(ui, s.kind, &s.path).clicked() {
                        go = Some(s.path.clone());
                    }
                }
                if list.len() > 10 && theme::link_in(ui, &tr(&format!("Show {} more", list.len() - 10)), 13.0, theme::SECOND.now(), theme::INK.now()).clicked() {
                    self.tree.look = Look::Map;
                }
            });
        }
        if let Some(p) = go {
            self.go_to_script(&p);
        }
        ui.add_space(4.0);
    }

    fn code(&mut self, ui: &mut Ui) {
        self.about_script(ui);
        let before = self.script_text.clone();
        let rows = (ui.available_height() / 18.0) as usize;
        let typing = egui::ScrollArea::vertical().id_salt(("code", &self.script)).auto_shrink([false, false]).show(ui, |ui| {
            if self.only_look() {
                // (to read and to select in, not to type in)
                ui.add(egui::TextEdit::multiline(&mut self.script_text.as_str()).code_editor().desired_rows(rows).desired_width(f32::INFINITY));
                return false;
            }
            let mut out = egui::TextEdit::multiline(&mut self.script_text).code_editor().desired_rows(rows).desired_width(f32::INFINITY).lock_focus(true).show(ui);
            if let Some((from, to)) = self.tree.show.take() {
                let (from, to) = (egui::text::CCursor::new(from), egui::text::CCursor::new(to));
                out.state.cursor.set_char_range(Some(egui::text::CCursorRange::two(from, to)));
                out.state.store(ui.ctx(), out.response.id);
                out.response.request_focus();
                ui.scroll_to_rect(out.galley.pos_from_cursor(from).translate(out.galley_pos.to_vec2()), Some(egui::Align::Center));
            }
            out.response.has_focus()
        });
        if before != self.script_text {
            self.save_script_text();
        }
        self.typing_game = typing.inner && self.script == "game.json";
    }

    // --- the map

    fn map(&mut self, ui: &mut Ui, all: Rect) {
        let ui = &mut ui.new_child(UiBuilder::new().max_rect(all).id_salt("map of the scripts"));
        let me = self.tree.book.place(&self.script);
        ui.horizontal(|ui| {
            let Some(s) = me.map(|n| self.tree.book.scripts[n].clone()) else { return };
            let (rect, _) = ui.allocate_exact_size(vec2(22.0, 36.0), Sense::hover());
            icon(ui.painter(), rect.center(), s.kind, 2.0);
            ui.label(egui::RichText::new(s.name()).font(egui::FontId::new(19.0, strong())));
            ui.label(egui::RichText::new(tr(&format!("uses {}", s.uses.len()))).color(theme::MARK));
            ui.label(egui::RichText::new(tr(&format!("used by {}", s.used.len()))).color(theme::PRESS));
            ui.add_space(8.0);
            if theme::plain(ui, "Read the code").clicked() {
                self.tree.look = Look::Files;
                self.tree.at.clear();
            }
        });
        if let Some(s) = me.map(|n| &self.tree.book.scripts[n]).filter(|s| !s.about.is_empty()) {
            ui.add(egui::Label::new(egui::RichText::new(&s.about).color(theme::SECOND)).wrap());
        }
        ui.add_space(8.0);
        let mut go = None;
        egui::ScrollArea::both().id_salt("map").auto_shrink([false, false]).show(ui, |ui| self.boxes(ui, me, &mut go));
        if let Some(n) = go {
            let path = self.tree.book.scripts[n].path.clone();
            if path == self.script {
                self.tree.look = Look::Files;
                self.tree.at.clear();
            }
            self.go_to_script(&path);
        }
    }

    fn boxes(&mut self, ui: &mut Ui, me: Option<usize>, go: &mut Option<usize>) {
        let book = &self.tree.book;
        let (uses, used): (&[usize], &[usize]) = me.map_or((&[], &[]), |n| (&book.scripts[n].uses, &book.scripts[n].used));
        let columns = (((ui.available_width() + GAP) / (BOX + GAP)) as usize).clamp(1, 6);
        let from = ui.min_rect().min;
        let mut foot = vec![0.0f32; columns];
        // where each script stands, for the lines: a tile of its own or the line that says how many more there are
        let mut at: BTreeMap<usize, Rect> = BTreeMap::new();
        let mut open = None;
        let ties = |n: usize| book.scripts[n].uses.len() + book.scripts[n].used.len();
        // (first the boxes, over them the lines, over those the words: the places are known only at the end)
        let under = ui.painter().add(egui::Shape::Noop);
        let mut boxes: Vec<egui::Shape> = vec![];
        for p in &book.parts {
            let c = (0..columns).min_by(|a, b| foot[*a].total_cmp(&foot[*b])).unwrap_or(0);
            let words = called(p);
            let mut files = p.files.clone();
            files.sort_by_key(|&n| (std::cmp::Reverse(ties(n)), n));
            let show = if files.len() <= TILES + 2 || self.tree.whole.contains(&words) { files.len() } else { TILES };
            let rows = show + (show < files.len()) as usize;
            let rect = Rect::from_min_size(from + vec2(c as f32 * (BOX + GAP), foot[c]), vec2(BOX, 34.0 + rows as f32 * ROW + 6.0));
            foot[c] += rect.height() + 18.0;
            let ui = &mut ui.new_child(UiBuilder::new().max_rect(rect).id_salt(("box", &words)));
            ui.spacing_mut().item_spacing.y = 0.0;
            boxes.push(egui::Shape::rect_filled(rect, 0.0, theme::WELL.now()));
            icon(ui.painter(), rect.min + vec2(20.0, 18.0), p.icon, 2.0);
            let title = theme::cut(ui.painter(), &words, 14.5, strong(), BOX - 50.0);
            theme::words(ui.painter(), rect.min + vec2(38.0, 18.0), Align2::LEFT_CENTER, &title, 14.5, strong(), theme::INK);
            let head = ui.allocate_exact_size(vec2(BOX, 34.0), Sense::hover()).1;
            if !p.about.is_empty() {
                head.on_hover_text(&p.about);
            }
            for &n in &files[..show] {
                let s = &book.scripts[n];
                let (rect, r) = ui.allocate_exact_size(vec2(BOX, ROW), Sense::click());
                at.insert(n, rect);
                r.widget_info(|| WidgetInfo::selected(Role::Button, true, me == Some(n), &s.path));
                let meant = me == Some(n) || uses.contains(&n) || used.contains(&n);
                let p = ui.painter();
                if me == Some(n) || r.hovered() {
                    boxes.push(egui::Shape::rect_filled(rect, 0.0, theme::RISE.now()));
                }
                icon(p, rect.min + vec2(20.0, ROW / 2.0), s.kind, 1.0);
                let words = theme::cut(p, s.name(), 14.0, FontFamily::Proportional, BOX - 56.0);
                theme::words(p, rect.min + vec2(34.0, ROW / 2.0), Align2::LEFT_CENTER, &words, 14.0, FontFamily::Proportional, if meant || me.is_none() { theme::INK } else { theme::SECOND });
                theme::ring(p, &r, rect.shrink(3.0), theme::INK.now());
                let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
                if (if s.about.is_empty() { r } else { r.on_hover_text(&s.about) }).clicked() {
                    *go = Some(n);
                }
            }
            if show < files.len() {
                let (rect, r) = ui.allocate_exact_size(vec2(BOX, ROW), Sense::click());
                let says = tr(&format!("Show {} more", files.len() - show));
                r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{words}: {says}")));
                theme::words(ui.painter(), rect.min + vec2(34.0, ROW / 2.0), Align2::LEFT_CENTER, &says, 14.0, strong(), if r.hovered() { theme::INK } else { theme::SECOND });
                theme::ring(ui.painter(), &r, rect.shrink(3.0), theme::INK.now());
                at.extend(files[show..].iter().map(|n| (*n, rect)));
                if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    open = Some(words);
                }
            }
        }
        let size = vec2(columns as f32 * (BOX + GAP) - GAP, foot.iter().copied().fold(0.0, f32::max) + 16.0);
        if let Some(a) = me.and_then(|n| at.get(&n)) {
            for (list, colour) in [(uses, theme::MARK), (used, theme::PRESS)] {
                for b in list.iter().filter_map(|n| at.get(n)) {
                    tie(&mut boxes, *a, *b, colour.now());
                }
            }
        }
        ui.painter().set(under, egui::Shape::Vec(boxes));
        ui.allocate_rect(Rect::from_min_size(from, size), Sense::hover());
        self.tree.whole.extend(open);
    }
}

/// A line from one tile to another: out at the side that looks there, and a small square where it arrives.
fn tie(to_draw: &mut Vec<egui::Shape>, a: Rect, b: Rect, colour: Color32) {
    let line = Stroke::new(1.5, colour.gamma_multiply(0.75));
    let mut bend = |from: Pos2, to: Pos2, out: f32, into: f32| to_draw.push(egui::epaint::CubicBezierShape::from_points_stroke([from, from + vec2(out, 0.0), to + vec2(into, 0.0), to], false, Color32::TRANSPARENT, line).into());
    let to = if b.min.x > a.max.x {
        let to = b.left_center();
        bend(a.right_center(), to, 26.0, -26.0);
        to
    } else if b.max.x < a.min.x {
        let to = b.right_center();
        bend(a.left_center(), to, -26.0, 26.0);
        to
    } else {
        let to = b.right_center();
        let out = 14.0 + ((a.center().y - b.center().y).abs() / 40.0).min(16.0);
        bend(a.right_center(), to, out, out);
        to
    };
    to_draw.push(egui::Shape::rect_filled(Rect::from_center_size(to, Vec2::splat(6.0)), 0.0, colour));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::View;
    use crate::builds::tests::{Harness, app, world};
    use egui_kittest::kittest::Queryable;

    fn with(h: &mut Harness, files: &[(&str, &str)]) {
        let e = h.state_mut();
        e.work.files.retain(|p, _| p == "game.json");
        e.work.files.extend(files.iter().map(|(p, t)| (p.to_string(), t.as_bytes().to_vec())));
        e.open_script("scripts/main.lua".into());
        e.view = View::Scripts;
        h.run_steps(3);
    }

    const TOWN: &[(&str, &str)] = &[
        ("scripts/main.lua", "-- The town, from the first minute on.\nrequire('street.van') require('people')"),
        ("scripts/street/van.lua", "-- The van: how it drives and turns. More of it.\nlocal wheel = require('street.wheel')"),
        ("scripts/street/wheel.lua", "return {}"),
        ("scripts/people.lua", "-- Who walks here.\nreturn {}"),
    ];

    fn there(h: &Harness, label: &str) -> bool {
        h.query_all_by_label(label).next().is_some()
    }

    #[test]
    fn many_scripts_are_found_by_folder_part_and_word() {
        let f = world();
        let mut h = app(&f);
        with(&mut h, TOWN);
        // the folders fold, what lies in none stands first
        assert!(there(&h, "scripts/people.lua") && there(&h, "scripts/street/van.lua") && there(&h, "street"));
        h.get_by_label("street").click();
        h.run_steps(3);
        assert!(!there(&h, "scripts/street/wheel.lua"));
        // the script beside the list says what it is and whom it works with, and one goes from one to the other (which
        // brings its folder open again)
        h.get_all_by_label("scripts/street/van.lua").next().unwrap().click();
        h.run_steps(3);
        assert_eq!(h.state().script, "scripts/street/van.lua");
        assert!(there(&h, "The van: how it drives and turns.") && there(&h, "street"));
        assert_eq!(h.query_all_by_label("scripts/street/wheel.lua").count(), 2, "in the list, and among those it uses");
        // a word is found in names and in code
        h.state_mut().tree.find = "WHO walks".into();
        h.run_steps(3);
        assert!(there(&h, "scripts/people.lua") && !there(&h, "scripts/street/van.lua"));
        h.state_mut().tree.find = "nobody says this".into();
        h.run_steps(3);
        assert!(there(&h, "No script has this in its name or its code."));
        // (and one arrives at the place where it stands)
        h.state_mut().tree.find = "STREET.wheel".into();
        h.run_steps(3);
        h.get_all_by_label("scripts/street/van.lua").next().unwrap().click();
        h.run_steps(3);
        assert_eq!(place_of(&h.state().script_text, "STREET.wheel").map(|(a, b)| h.state().script_text[a..b].to_string()).as_deref(), Some("street.wheel"));
        assert_eq!((place_of("ähm, Öl und oel", "OEL"), place_of("x", "x")), (Some((12, 15)), None));
        h.state_mut().tree.find.clear();
        // the parts: by kind until the agent said them
        h.get_by_label("Parts").click();
        h.run_steps(3);
        assert!(there(&h, "Vehicles") && there(&h, "Characters"));
        h.state_mut().work.files.insert(crate::scriptmap::PARTS_FILE.into(), br#"{"parts":[{"name":"Driving","icon":"vehicle","about":"All that rolls.","files":["scripts/street/*"]}]}"#.to_vec());
        h.run_steps(3);
        assert!(there(&h, "Driving") && there(&h, "All that rolls.") && there(&h, "Everything else") && !there(&h, "Vehicles"));
    }

    #[test]
    fn the_map_shows_who_works_with_whom() {
        let f = world();
        let mut h = app(&f);
        with(&mut h, TOWN);
        h.get_by_label("Map").click();
        h.run_steps(3);
        h.get_by_label("scripts/street/van.lua").click();
        h.run_steps(3);
        assert_eq!((h.state().script.as_str(), h.state().tree.look), ("scripts/street/van.lua", Look::Map));
        assert!(there(&h, "uses 1") && there(&h, "used by 1"));
        // a second press goes to its code
        h.get_by_label("scripts/street/van.lua").click();
        h.run_steps(3);
        assert_eq!(h.state().tree.look, Look::Files);
        assert!(h.state().script_text.starts_with("-- The van"));
    }

    #[test]
    fn what_is_typed_is_kept_when_another_script_opens() {
        let f = world();
        let mut h = app(&f);
        with(&mut h, TOWN);
        h.state_mut().script_text = "-- Another beginning.".into();
        h.get_all_by_label("scripts/people.lua").next().unwrap().click();
        h.run_steps(3);
        assert_eq!(h.state().work.files["scripts/main.lua"], b"-- Another beginning.");
        assert!(h.state().work.dirty.contains("scripts/main.lua"));
    }

    /// Pictures of the page with a real game: PXS_GAME=<its folder> PXS_PICTURES=<dir> cargo test -p pxs-editor the_page_with_a_real_game -- --ignored
    /// (PXS_NAME: what the game is called, PXS_PICTURES_SIZE=<w>x<h>, PXS_PICTURES_SCALE: pixels to a point)
    #[test]
    #[ignore]
    fn the_page_with_a_real_game() {
        let from = std::path::PathBuf::from(std::env::var("PXS_GAME").unwrap());
        fn all(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                if e.path().is_dir() { all(&e.path(), out) } else { out.push(e.path()) }
            }
        }
        let mut paths = vec![];
        for d in ["scripts", "design"] {
            all(&from.join(d), &mut paths);
        }
        let files: Vec<(String, String)> = paths.iter().filter_map(|p| Some((p.strip_prefix(&from).unwrap().to_str()?.to_string(), std::fs::read_to_string(p).ok()?))).collect();
        let files: Vec<(&str, &str)> = files.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
        let f = world();
        let mut h = app(&f);
        with(&mut h, &files);
        if let Ok(l) = std::env::var("PXS_PICTURES_LANG") {
            crate::i18n::set(&l);
            crate::theme::apply(&h.ctx);
        }
        if let Some((w, t)) = std::env::var("PXS_PICTURES_SIZE").ok().and_then(|s| Some((s.split_once('x')?.0.parse().ok()?, s.split_once('x')?.1.parse().ok()?))) {
            h.set_size(egui::vec2(w, t));
        }
        if let (Ok(name), Some(p)) = (std::env::var("PXS_NAME"), h.state_mut().project.as_mut()) {
            p.name = name;
        }
        let open = std::env::var("PXS_SCRIPT").unwrap_or("scripts/main.lua".into());
        h.state_mut().open_script(open);
        for (look, name) in [(Look::Files, "files"), (Look::Parts, "parts"), (Look::Map, "map")] {
            h.state_mut().tree.look = look;
            h.state_mut().tree.at.clear();
            h.run_steps(4);
            crate::tour::shot(&h, name);
        }
        h.state_mut().tree.look = Look::Files;
        h.state_mut().tree.find = "light".into();
        h.state_mut().tree.show = place_of(&h.state().script_text, "wheel turns");
        h.run_steps(4);
        crate::tour::shot(&h, "find");
        let t = std::time::Instant::now();
        for _ in 0..60 {
            h.run_steps(1);
        }
        eprintln!("a frame of the list: {:.2} ms", t.elapsed().as_secs_f32() * 1000.0 / 60.0);
    }
}
