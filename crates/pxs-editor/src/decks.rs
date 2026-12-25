//! The pages Art Direction, Core Mechanic and Story: presentations which the maker's own AI writes and draws.
//! They are slides and no form. The maker looks, clicks through, says "Fits" or "Not yet", marks a place, and talks to their agent;
//! nobody fills in a field. What the slides are made of and how each moves is pxs-deck's (docs/decks.md), how a slide
//! stands on the screen slide.rs's; the agent reads and writes them with the local MCP's `design` (design_tool.rs).

use crate::app::{Editor, View};
use crate::i18n::tr;
use crate::slide::{self, Back, Fit, Words};
use crate::theme::{self, muted};
use egui::{Align2, Color32, Key, Pos2, Rect, RichText, Sense, Ui, Vec2, pos2, vec2};
use pxs_deck::facts::{ART, Files, MECHANIC, Reference, STORY};
use pxs_deck::{FITS, Facts, Maker, Page, Player, Show, Slide};
use pxs_runtime::sheet::Image;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// What a file of the three pages is called in a sentence.
pub fn page_name(path: &str) -> Option<String> {
    match path {
        ART => Some(tr("Art Direction")),
        MECHANIC => Some(tr("Core Mechanic")),
        STORY => Some(tr("Story")),
        p if pxs_deck::ours(p) => Some(tr("the slides")),
        _ => None,
    }
}

impl View {
    /// The slides this page shows.
    pub fn slides(self) -> Option<Page> {
        match self {
            View::ArtDirection => Some(Page::Art),
            View::CoreMechanic => Some(Page::Mechanic),
            View::Story => Some(Page::Story),
            _ => None,
        }
    }
}

/// A place the maker marked on a slide, in the slide's pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub slide: String,
    /// the slide it was made on: once that is another, the mark is through
    stamp: String,
    pub x: i32,
    pub y: i32,
    /// what is there: a text, a colour
    pub what: String,
}

/// What the agent did last: the files before it, and as it left them.
struct Step {
    files: Vec<(String, Option<Vec<u8>>, Option<Vec<u8>>)>,
    slides: Vec<String>,
}

/// The slide that is on the screen.
struct Shown {
    player: Player,
    /// it is shown anew: the facts under it are others
    old: bool,
    /// how long it was looked at
    seen: f32,
    words: Words,
    /// whether the game's Lua may run in it
    lua: bool,
}

#[derive(Default)]
pub struct Decks {
    /// the files the slides were made from, whose, and in which language
    from: Option<(String, String, Vec<(String, Vec<u8>)>)>,
    pub facts: Facts,
    slides: [Vec<Slide>; 3],
    /// the slide that is open on each page
    open: [String; 3],
    shown: Option<Shown>,
    tex: Option<egui::TextureHandle>,
    /// the deck fills the screen
    pub full: bool,
    /// when the pointer moved last there: the buttons come with it, and go
    moved: f64,
    pub marking: bool,
    pub marks: Vec<Mark>,
    steps: Vec<Step>,
    /// slides whose last change the maker took back, until the agent writes again
    pub undone: Vec<String>,
    /// the slides the maker has seen, by id, as they were then (`Slide::stamp`); none: nothing is known of this game yet
    seen: Option<BTreeMap<String, String>>,
    /// the agent wrote since the last frame: the page goes to what it changed
    wrote: bool,
    /// the time of the last frame, of the last turn of the wheel, and how far it turned since the last slide
    now: f64,
    wheel: (f64, f32),
}

/// How many marks there can be, and how many steps back.
const MARKS: usize = 12;
const STEPS: usize = 20;
/// How long a slide is looked at until it counts as seen.
const LOOKED: f32 = 1.0;
/// Of how many games it is kept what their maker has seen.
const GAMES: usize = 300;

fn seen_file() -> std::path::PathBuf {
    crate::app::data_dir().join("decks.json")
}

fn all_seen() -> BTreeMap<String, BTreeMap<String, String>> {
    std::fs::read(seen_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// What of game.json belongs to the slides.
fn of_the_slides(def: &pxs_runtime::GameDef) -> Value {
    json!([def.palette, def.light, def.idea, def.width, def.height])
}

impl Decks {
    pub fn slides(&self, page: Page) -> &[Slide] {
        &self.slides[page as usize]
    }

    /// The slide that is open on a page, and its place among the others.
    fn at(&self, page: Page) -> usize {
        let id = &self.open[page as usize];
        self.slides(page).iter().position(|s| s.id == *id).unwrap_or(0)
    }

    pub fn current(&self, page: Page) -> Option<&Slide> {
        self.slides(page).get(self.at(page))
    }

    fn go(&mut self, page: Page, to: usize) {
        if let Some(s) = self.slides(page).get(to) {
            self.open[page as usize] = s.id.clone();
        }
    }

    /// Whether the slide is another than the one the maker saw last.
    fn fresh(&self, s: &Slide) -> bool {
        !s.id.starts_with("empty-") && self.seen.as_ref().is_some_and(|k| k.get(&s.id) != Some(&s.stamp))
    }

    /// The game is put down: what belongs to it goes.
    pub fn leave(&mut self) {
        *self = Decks { tex: self.tex.take(), full: self.full, now: self.now, ..Default::default() };
    }

    /// What the maker has seen, on the disk.
    fn keep_seen(&self) {
        let (Some((project, ..)), Some(seen)) = (&self.from, &self.seen) else { return };
        if project.is_empty() {
            return;
        }
        let mut all = all_seen();
        while all.len() >= GAMES && !all.contains_key(project) {
            all.pop_first();
        }
        all.insert(project.clone(), seen.clone());
        let _ = std::fs::create_dir_all(crate::app::data_dir());
        let _ = std::fs::write(seen_file(), serde_json::to_vec(&all).unwrap_or_default());
    }

    /// The slides anew, where the files under them, or the language, are others.
    fn read(&mut self, project: &str, files: &Files) {
        let mine = || files.iter().filter(|(p, _)| *p == "game.json" || *p == STORY || p.starts_with("design/"));
        let lang = crate::i18n::now().to_string();
        let known = self.from.as_ref().is_some_and(|(p, l, f)| p == project && *l == lang && f.len() == mine().count() && f.iter().zip(mine()).all(|(a, b)| a.0 == *b.0 && a.1 == *b.1));
        if known {
            return;
        }
        let same = self.from.as_ref().is_some_and(|(p, ..)| p == project);
        if !same {
            self.leave();
        }
        let facts = Facts::of(files);
        let slides = Page::ALL.map(|p| facts.slides(p, &|w| tr(w)));
        let old = std::mem::replace(&mut self.slides, slides);
        let was = std::mem::replace(&mut self.facts, facts);
        self.from = Some((project.into(), lang, mine().map(|(p, d)| (p.clone(), d.clone())).collect()));
        if !same {
            self.seen = all_seen().remove(project);
            if self.seen.is_none() {
                // (a game seen for the first time here: nothing in it is news)
                self.seen = Some(self.slides.iter().flatten().filter(|s| !s.id.starts_with("empty-")).map(|s| (s.id.clone(), s.stamp.clone())).collect());
                self.keep_seen();
            }
        }
        let wrote = std::mem::take(&mut self.wrote);
        for page in Page::ALL {
            let (old, new) = (&old[page as usize], &self.slides[page as usize]);
            let open = &mut self.open[page as usize];
            let changed = new.iter().find(|s| old.iter().all(|o| o.id != s.id || o.stamp != s.stamp));
            if let Some(s) = changed.filter(|_| wrote && same) {
                *open = s.id.clone();
            } else if !new.iter().any(|s| s.id == *open) {
                // (it is gone: the one that has its place now)
                let k = old.iter().position(|s| s.id == *open).unwrap_or(0).min(new.len().saturating_sub(1));
                *open = new.get(k).map(|s| s.id.clone()).unwrap_or_default();
            }
        }
        let slides = &self.slides;
        self.marks.retain(|m| slides.iter().flatten().any(|s| s.id == m.slide && s.stamp == m.stamp));
        if let Some(s) = &mut self.shown {
            let id = &s.player.slide.id;
            let now = slides.iter().flatten().find(|n| n.id == *id);
            s.old = now != Some(&s.player.slide) || was.palette != self.facts.palette || was.time != self.facts.time;
        }
    }
}

impl Editor {
    /// Once a frame, before the pages: the slides follow the game's files.
    pub fn settle_decks(&mut self) {
        if !self.game_open() || !self.work.loaded {
            return;
        }
        self.decks.read(&self.work.project, &self.work.files);
    }

    /// Whether the slides fill the screen just now; where none can be seen, the full screen ends.
    pub fn full_deck(&mut self, ctx: &egui::Context) -> bool {
        if !self.decks.full {
            return false;
        }
        let there = self.view.slides().is_some() && self.game_open() && self.work.loaded && (self.signed_in() || self.file_only());
        if !there {
            self.fill(ctx, false);
        }
        there
    }

    /// What the AI writes with `design`: these files, or without them; all of it is one step back. (`mcp::Host`)
    pub fn agent_designs(&mut self, files: Vec<(String, Option<Vec<u8>>)>) {
        self.settle_decks();
        let old: Vec<(String, String)> = self.decks.slides.iter().flatten().map(|s| (s.id.clone(), s.stamp.clone())).collect();
        let was: Vec<(String, Option<Vec<u8>>)> = files.iter().map(|(p, _)| (p.clone(), self.work.files.get(p).cloned())).collect();
        self.write_design(files);
        self.decks.wrote = true;
        self.settle_decks();
        let new: Vec<(String, String)> = self.decks.slides.iter().flatten().map(|s| (s.id.clone(), s.stamp.clone())).collect();
        let slides = new.iter().filter(|s| !old.contains(s)).chain(old.iter().filter(|o| new.iter().all(|n| n.0 != o.0))).map(|s| s.0.clone()).collect();
        let files = was.into_iter().map(|(p, w)| (self.work.files.get(&p).cloned(), p, w)).map(|(now, p, w)| (p, w, now)).collect();
        self.decks.undone.clear();
        self.decks.steps.push(Step { files, slides });
        let over = self.decks.steps.len().saturating_sub(STEPS);
        self.decks.steps.drain(..over);
    }

    fn write_design(&mut self, files: Vec<(String, Option<Vec<u8>>)>) {
        self.save_script_text();
        for (path, data) in files {
            match data {
                Some(d) => self.set_file(&path, d),
                None => self.delete_file(&path),
            }
            if path == "game.json" {
                self.sync_game();
            }
            if self.script == path {
                let open = if self.work.files.contains_key(&path) { path } else { "scripts/main.lua".into() };
                self.open_script(open);
            }
        }
    }

    /// The agent's last step, where nothing else changed its files since: a step whose files are others now is none.
    fn step_back(&self) -> Option<&Step> {
        let step = self.decks.steps.last()?;
        let def = |d: &Option<Vec<u8>>| d.as_ref().and_then(|d| serde_json::from_slice::<pxs_runtime::GameDef>(d).ok()).map(|d| of_the_slides(&d));
        step.files.iter().all(|(p, _, left)| {
            let now = self.work.files.get(p).cloned();
            // (game.json changes for many reasons: only what the slides say of it counts)
            now == *left || p == "game.json" && def(&now).is_some() && def(&now) == def(left)
        }).then_some(step)
    }

    /// Takes the agent's last change back.
    pub fn take_back(&mut self) {
        if self.step_back().is_none() {
            return;
        }
        let Some(step) = self.decks.steps.pop() else { return };
        let mut files = vec![];
        for (path, was, _) in step.files {
            let was = match (path.as_str(), was, self.work.files.get(&path)) {
                ("game.json", Some(was), Some(now)) => match (serde_json::from_slice::<pxs_runtime::GameDef>(&was), serde_json::from_slice::<pxs_runtime::GameDef>(now)) {
                    (Ok(was), Ok(mut now)) => {
                        (now.palette, now.light, now.idea, now.width, now.height) = (was.palette, was.light, was.idea, was.width, was.height);
                        Some(pxs_deck::facts::write(&now))
                    }
                    _ => Some(was),
                },
                (_, was, _) => was,
            };
            files.push((path, was));
        }
        self.write_design(files);
        self.decks.wrote = true;
        self.settle_decks();
        // (the maker knows what they took back)
        let known: Vec<_> = self.decks.slides.iter().flatten().filter(|s| step.slides.contains(&s.id)).map(|s| (s.id.clone(), s.stamp.clone())).collect();
        self.decks.seen.get_or_insert_default().extend(known);
        self.decks.keep_seen();
        for id in step.slides {
            if !self.decks.undone.contains(&id) {
                self.decks.undone.push(id);
            }
        }
        self.save_by_itself();
    }

    /// The maker's word on a slide; the same once more takes it back.
    pub fn say(&mut self, s: &Slide, fits: bool) {
        if self.only_look() {
            return;
        }
        let mut all = pxs_deck::Fits::read(&self.work.files);
        let on = all.of(s);
        let word = (on != if fits { Maker::Fits } else { Maker::NotYet }).then_some(fits);
        all.say(s, word, now());
        self.set_file(FITS, all.write());
        self.settle_decks();
        self.save_by_itself();
    }

    /// The page: the slide as large as it fits, and what one does with it.
    pub fn deck_view(&mut self, ui: &mut Ui, page: Page) {
        if !self.work.loaded {
            theme::waiting(ui, self.show.paused);
            return;
        }
        let ctx = ui.ctx().clone();
        let full = self.decks.full;
        let all = if full { ctx.content_rect() } else { ui.available_rect_before_wrap() };
        let foot = if full { 0.0 } else { FOOT + LINE + EDGE };
        let room = Rect::from_min_max(all.min, pos2(all.max.x, all.max.y - foot));
        let (Some(slide), at, n) = (self.decks.current(page).cloned(), self.decks.at(page), self.decks.slides(page).len()) else { return };
        // (a drawing of the agent's fills the slide, whatever the game's size)
        let game = self.show.game().filter(|_| !slide.drawn || self.decks.shown.as_ref().is_some_and(|s| s.player.slide.id == slide.id && !s.player.draws()));
        let fit = match game {
            Some(size) => Fit::with(room, ctx.pixels_per_point(), size),
            None => Fit::new(room, ctx.pixels_per_point()),
        };
        let time = ctx.input(|i| i.time);
        let elapsed = (time - std::mem::replace(&mut self.decks.now, time)).clamp(0.0, 0.1) as f32;

        // the slide itself, under all that is on it
        let id = ui.scope_id().with("slide");
        let r = ui.interact(fit.rect, id, Sense::click());
        let words = format!("{}. {}", tr("Slide {1} of {2}").replace("{1}", &(at + 1).to_string()).replace("{2}", &n.to_string()), slide::says(&self.decks.facts, &slide));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &words));
        self.open_slide(&slide);
        self.move_slide(&ctx, fit, elapsed);
        let p = ui.painter().with_clip_rect(all);
        if let Some(t) = &self.decks.tex {
            p.image(t.id(), fit.rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        let pictures = self.pictures(&ctx, &slide.show);
        let still = self.show.paused;
        let mut answers = vec![];
        if let Some(s) = &mut self.decks.shown {
            s.words.still = still;
            answers = slide::words(&p, &fit, &s.player, &mut s.words, &pictures).answers;
        }
        if r.has_focus() {
            p.rect_stroke(fit.rect.expand(3.0), 0.0, egui::Stroke::new(2.0, theme::SKY), egui::StrokeKind::Outside);
        }

        // the answers of a dialogue, the marks, a press on the picture
        let mut pressed = None;
        for (n, rect, text) in answers {
            let a = ui.interact(rect.expand(3.0), id.with(("answer", n)), Sense::click());
            a.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &text));
            if a.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                pressed = Some(n);
            }
        }
        if let (Some(n), Some(s)) = (pressed, &mut self.decks.shown) {
            s.player.press(n);
            if still {
                s.player.seek(s.player.t + 3.0);
            }
        }
        let gone = self.marks_on(ui, &fit, &slide, id);
        let over = r.hover_pos();
        let clicked = r.clicked() && pressed.is_none() && !gone;
        if self.decks.marking && over.is_some() {
            ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        if let Some(at) = r.interact_pointer_pos().filter(|_| !gone && (r.secondary_clicked() || clicked && self.decks.marking)) {
            self.mark(&fit, &slide, at);
        } else if clicked {
            self.decks.go(page, at + 1);
        }
        let keys = ctx.memory(|m| m.focused().is_none_or(|f| f == id) && m.top_modal_layer().is_none());
        if r.has_focus() {
            // (the arrows belong to the slides here, and Escape leaves the full screen)
            ctx.memory_mut(|m| m.set_focus_lock_filter(id, egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, escape: true, tab: false }));
        }
        if keys {
            self.steer(&ctx, page, fit.rect);
        }

        if full {
            self.full_foot(ui, all, page, &slide);
        } else {
            // (under the slide, as wide as it; a small slide still has room for its buttons)
            let wide = fit.rect.width().max(LEAST).min(all.width() - 2.0 * crate::head::SIDE);
            let x = (fit.rect.center().x - wide / 2.0).max(all.min.x);
            let foot = Rect::from_min_size(pos2(x, fit.rect.max.y + 8.0), vec2(wide, FOOT - 8.0));
            self.foot(ui, foot, page, &slide);
            self.line(ui, Rect::from_min_size(foot.left_bottom(), vec2(wide, LINE)), &slide);
            ui.advance_cursor_after_rect(Rect::from_min_max(all.min, pos2(all.max.x, foot.max.y + LINE + EDGE)));
        }
        self.seen_now(&ctx, &slide, elapsed);
        if !still {
            // (a window that is not looked at moves less often)
            let wait = if ctx.input(|i| i.focused) { 0 } else { 60 };
            ctx.request_repaint_after(std::time::Duration::from_millis(wait));
        }
    }

    /// Whether the open slide is drawn by the agent and may not run yet: the game is out of a file somebody else may
    /// have written, and nobody pressed Play.
    fn drawing_waits(&self, s: &Slide) -> bool {
        s.drawn && self.waits_for_play()
    }

    /// The slide that is to be seen runs: another one comes in over the one before.
    fn open_slide(&mut self, slide: &Slide) {
        let lua = !self.waits_for_play();
        let waited = self.decks.shown.as_ref().is_some_and(|s| s.player.slide.drawn && !s.lua && lua);
        if self.decks.shown.as_ref().is_some_and(|s| s.player.slide.id == slide.id && !s.old && !waited) {
            return;
        }
        let was = self.decks.shown.take();
        // (what stays the same is not dithered into itself)
        let files = if slide.drawn || matches!(slide.show, Show::Cast(_) | Show::Talk(_)) { self.game_source().0 } else { Default::default() };
        let mut player = Player::show(&files, &self.decks.facts, slide.clone(), lua);
        if self.show.paused {
            player.seek(STILL);
        } else if let Some(w) = was {
            player = player.after(w.player);
        }
        self.decks.shown = Some(Shown { player, old: false, seen: 0.0, words: Words::default(), lua });
    }

    /// Its picture of this moment, on the graphics card.
    fn move_slide(&mut self, ctx: &egui::Context, fit: Fit, elapsed: f32) {
        self.preview_now(ctx);
        let still = self.show.paused;
        let Some(s) = &mut self.decks.shown else { return };
        if !s.player.draws() {
            // (the game's own picture: its clip as it plays, the one of the title page, and of it the cut of this slide)
            s.player.back(self.show.picture_of(ctx, s.player.cut()));
            s.player.plays = self.show.clip().is_some();
        }
        if !s.player.run(if still { 0.0 } else { elapsed }, fit.size.0, fit.size.1) {
            return;
        }
        let (rgba, w, h) = s.player.picture();
        let img = slide::image(rgba, w as usize, h as usize);
        match &mut self.decks.tex {
            Some(t) => t.set(img, egui::TextureOptions::NEAREST),
            None => self.decks.tex = Some(self.jobs.sender().1.load_texture("slide", img, egui::TextureOptions::NEAREST)),
        }
    }

    /// The pictures of the references, where they are here.
    fn pictures(&mut self, ctx: &egui::Context, show: &Show) -> Vec<Option<(egui::TextureId, Vec2)>> {
        let Show::References(list) = show else { return vec![] };
        list.iter().map(|r| self.reference_picture(ctx, r).map(|t| (t.id(), t.resolution_vec2()))).collect()
    }

    /// Keys and wheel.
    fn steer(&mut self, ctx: &egui::Context, page: Page, slide: Rect) {
        let (at, last) = (self.decks.at(page), self.decks.slides(page).len().saturating_sub(1));
        let hit = |k: Key| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
        let mut to = at;
        for k in [Key::ArrowRight, Key::ArrowDown, Key::PageDown, Key::Space] {
            to += hit(k) as usize;
        }
        for k in [Key::ArrowLeft, Key::ArrowUp, Key::PageUp] {
            to = to.saturating_sub(hit(k) as usize);
        }
        if hit(Key::Home) {
            to = 0;
        }
        if hit(Key::End) {
            to = last;
        }
        // (one slide for each notch of a wheel; on a touch pad one for each push, however long it rolls on)
        let (over, time) = ctx.input(|i| (i.pointer.hover_pos().is_some_and(|p| slide.contains(p)), i.time));
        if over {
            for (unit, by) in ctx.input(|i| i.events.iter().filter_map(|e| if let egui::Event::MouseWheel { unit, delta, modifiers, source, .. } = e { (modifiers.is_none() && *source != egui::MouseWheelSource::Momentum).then_some((*unit, delta.y + delta.x)) } else { None }).collect::<Vec<_>>()) {
                let quiet = time - self.decks.wheel.0 > 0.22;
                let (line, enough) = if unit == egui::MouseWheelUnit::Point { (false, 24.0) } else { (true, 0.5) };
                if quiet {
                    self.decks.wheel.1 = 0.0;
                }
                let gone = self.decks.wheel.1.is_infinite() && !line;
                self.decks.wheel.0 = time;
                if gone {
                    continue;
                }
                let sum = if self.decks.wheel.1.is_infinite() { by } else { self.decks.wheel.1 + by };
                self.decks.wheel.1 = sum;
                if sum.abs() >= enough {
                    to = if sum < 0.0 { to + 1 } else { to.saturating_sub(1) };
                    self.decks.wheel.1 = f32::INFINITY;
                }
            }
        }
        if to != at {
            self.decks.go(page, to.min(last));
        }
        if hit(Key::F) {
            self.fill(ctx, !self.decks.full);
        }
        if self.decks.full && hit(Key::Escape) {
            self.fill(ctx, false);
        }
    }

    /// The deck fills the screen, or goes back into its page.
    pub fn fill(&mut self, ctx: &egui::Context, on: bool) {
        self.decks.full = on;
        self.decks.moved = ctx.input(|i| i.time);
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(on));
    }

    /// The slide was looked at for a moment: it is no news any more.
    fn seen_now(&mut self, ctx: &egui::Context, slide: &Slide, elapsed: f32) {
        let (focused, news) = (ctx.input(|i| i.focused), self.decks.fresh(slide));
        let Some(s) = &mut self.decks.shown else { return };
        s.seen += if focused { elapsed } else { 0.0 };
        if news && s.seen >= LOOKED {
            self.decks.seen.get_or_insert_default().insert(slide.id.clone(), slide.stamp.clone());
            self.decks.keep_seen();
        } else if news {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    // --- marks

    /// Marks a place, and says what is there: the text whose box it is in, or the colour.
    fn mark(&mut self, fit: &Fit, slide: &Slide, at: Pos2) {
        if self.only_look() {
            return;
        }
        let Some(s) = &self.decks.shown else { return };
        let (x, y) = fit.pixel(at);
        let spots = s.player.spots(&|w| tr(w));
        let near = spots.iter().filter(|s| (s.x - 2..=s.x + s.w + 2).contains(&x) && (s.y - 2..=s.y + s.h + 2).contains(&y)).min_by_key(|s| s.w * s.h);
        let (rgba, w, _) = s.player.picture();
        let i = (((y + (fit.size.1 - pxs_deck::pixels::H).div_euclid(2)) * w + x + (fit.size.0 - pxs_deck::pixels::W).div_euclid(2)) * 4).max(0) as usize;
        let colour = rgba.get(i..i + 3).and_then(|c| self.decks.facts.palette.iter().find(|(_, p)| p == c)).map(|(n, _)| format!("the colour {n}"));
        let what = match (near, colour) {
            (Some(s), _) => format!("the {} “{}”", s.role, s.text),
            (None, c) => c.unwrap_or_default(),
        };
        if self.decks.marks.len() < MARKS {
            self.decks.marks.push(Mark { slide: slide.id.clone(), stamp: slide.stamp.clone(), x, y, what });
        }
    }

    /// The marks of this slide; a press on one takes it out.
    fn marks_on(&mut self, ui: &mut Ui, fit: &Fit, slide: &Slide, id: egui::Id) -> bool {
        let mut gone = None;
        for (i, m) in self.decks.marks.iter().enumerate().filter(|(_, m)| m.slide == slide.id) {
            let at = fit.at(m.x as f32 + 0.5, m.y as f32 + 0.5);
            let r = ui.interact(Rect::from_center_size(at, Vec2::splat(30.0)), id.with(("mark", i)), Sense::click());
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr("Take mark {1} out").replace("{1}", &(i + 1).to_string())));
            crate::play::frame(ui.painter(), Rect::from_center_size(at, Vec2::splat(26.0)), i as u32 + 1);
            if r.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tr("Click to take it out")).clicked() {
                gone = Some(i);
            }
        }
        if let Some(i) = gone {
            self.decks.marks.remove(i);
        }
        gone.is_some()
    }

    // --- the foot

    fn full_foot(&mut self, ui: &mut Ui, all: Rect, page: Page, slide: &Slide) {
        let ctx = ui.ctx().clone();
        let (time, moved) = ctx.input(|i| (i.time, i.pointer.delta() != Vec2::ZERO || i.pointer.any_down()));
        let foot = Rect::from_center_size(pos2(all.center().x, all.max.y - 40.0), vec2((all.width() - 48.0).min(960.0), 48.0));
        let on = ctx.input(|i| i.pointer.hover_pos().is_some_and(|p| foot.expand(8.0).contains(p))) || ctx.memory(|m| m.focused().is_some_and(|f| f != ui.scope_id().with("slide")));
        if moved || on {
            self.decks.moved = time;
        }
        let left = 2.5 - (time - self.decks.moved) as f32;
        if left <= 0.0 {
            ctx.set_cursor_icon(egui::CursorIcon::None);
            return;
        }
        ui.painter().rect_filled(foot, 0.0, theme::WELL.gamma_multiply(0.94));
        self.foot(ui, foot.shrink2(vec2(10.0, 7.0)), page, slide);
        ctx.request_repaint_after(std::time::Duration::from_secs_f32(left + 0.02));
    }

    /// Under the slide: the maker's word and marks, where one is in the deck, and the ways to look at it.
    fn foot(&mut self, ui: &mut Ui, rect: Rect, page: Page, slide: &Slide) {
        let ctx = ui.ctx().clone();
        let part = |ui: &mut Ui, name: &str, layout: egui::Layout, add: &mut dyn FnMut(&mut Ui)| -> Rect {
            ui.scope_builder(egui::UiBuilder::new().id_salt(name).max_rect(rect).layout(layout), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.spacing_mut().button_padding.x = 12.0;
                add(ui)
            }).response.rect
        };
        let maker = self.decks.facts.fits.of(slide);
        let empty = slide.show == Show::Empty;
        let look = self.only_look();
        let left = part(ui, "said", egui::Layout::left_to_right(egui::Align::Center), &mut |ui| {
            if look {
                ui.label(crate::ours::said());
                return;
            }
            if empty {
                return;
            }
            if word(ui, "Fits", maker == Maker::Fits, matches!(maker, Maker::Nothing | Maker::Before)).clicked() {
                self.say(slide, true);
            }
            if word(ui, "Not yet", maker == Maker::NotYet, false).clicked() {
                self.say(slide, false);
            }
            let on = self.decks.marking;
            if word(ui, "Mark a place", on, false).on_hover_text(tr("Click into the slide to mark a place: your AI sees the mark and knows what you mean. Right-click marks too.")).clicked() {
                self.decks.marking = !on;
            }
        });
        let right = part(ui, "look", egui::Layout::right_to_left(egui::Align::Center), &mut |ui| {
            let still = self.show.paused;
            if sign(ui, if still { Sign::Play } else { Sign::Pause }, if still { "Let it move" } else { "Hold the movement" }).clicked() {
                self.show.paused = !still;
            }
            let full = self.decks.full;
            if sign(ui, if full { Sign::Small } else { Sign::Full }, if full { "Leave the full screen" } else { "Full screen" }).clicked() {
                self.fill(&ctx, !full);
            }
            if self.step_back().is_some() && theme::plain(ui, "Undo").on_hover_text(tr("Takes back what your AI changed last.")).clicked() {
                self.take_back();
            }
        });
        // where one is: a small square for each slide, the open one in sky, news in gold
        let n = self.decks.slides(page).len();
        if n < 2 {
            return;
        }
        let (at, a, b) = (self.decks.at(page), left.max.x + 10.0, right.min.x - 10.0);
        let step = ((b - a) / n as f32).min(22.0);
        if step < 12.0 {
            ui.painter().text(pos2((a + b) / 2.0, rect.center().y), Align2::CENTER_CENTER, format!("{} / {n}", at + 1), egui::FontId::proportional(14.0), theme::MUTED.now());
            return;
        }
        let wide = step * n as f32;
        let x = (rect.center().x - wide / 2.0).clamp(a, (b - wide).max(a));
        for i in 0..n {
            let s = self.decks.slides(page)[i].clone();
            let (news, on) = (self.decks.fresh(&s), i == at);
            let place = Rect::from_min_size(pos2(x + i as f32 * step, rect.center().y - 14.0), vec2(step, 28.0));
            let r = ui.interact(place, ui.scope_id().with(("to", page.id(), i)), Sense::click());
            let name = [&s.title, &s.label, &s.words].into_iter().find(|t| !t.is_empty()).cloned().unwrap_or_else(|| slide::says(&self.decks.facts, &s));
            let name: String = if name.chars().count() > 60 { name.chars().take(58).collect::<String>() + " …" } else { name };
            let mut says = format!("{}: {name}", tr("Slide {1} of {2}").replace("{1}", &(i + 1).to_string()).replace("{2}", &n.to_string()));
            if news {
                says = format!("{says} ({})", tr("changed"));
            }
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &says));
            let side = if on { 10.0 } else { 7.0 };
            let colour = if on { theme::SKY } else if news { theme::GOLD } else if r.hovered() || r.has_focus() { theme::TEXT } else { theme::LINE_HOVER };
            let c = pos2(place.center().x.round(), place.center().y.round());
            ui.painter().rect_filled(Rect::from_center_size(c, Vec2::splat(side)), 0.0, colour);
            if on && news {
                ui.painter().rect_filled(Rect::from_center_size(c, Vec2::splat(4.0)), 0.0, theme::GOLD);
            }
            if r.has_focus() {
                ui.painter().rect_stroke(Rect::from_center_size(c, Vec2::splat(16.0)), 2.0, egui::Stroke::new(1.5, theme::SKY), egui::StrokeKind::Outside);
            }
            if r.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(says).clicked() {
                self.decks.go(page, i);
            }
        }
    }

    /// One quiet line under the buttons, where there is something to say.
    fn line(&mut self, ui: &mut Ui, rect: Rect, slide: &Slide) {
        let stopped = self.decks.shown.as_ref().is_some_and(|s| s.player.stopped.is_some());
        let words = if self.drawing_waits(slide) {
            "Your AI drew a picture for this slide. You see it once you have pressed Play."
        } else if stopped {
            "The picture of this slide does not run. Your AI can see why."
        } else if self.decks.marks.iter().any(|m| m.slide == slide.id) {
            "Tell your AI what you mean by the mark: it sees where it is."
        } else if self.decks.facts.fits.of(slide) == Maker::NotYet {
            "Tell your AI what does not fit yet. It knows which slide you are looking at."
        } else {
            return self.ai_line(ui, rect, false);
        };
        ui.scope_builder(egui::UiBuilder::new().id_salt("line").max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            ui.add(egui::Label::new(muted(words)).truncate());
        });
    }

    // --- what the agent hears

    /// What the maker is looking at and what they said with it, for the agent's `game`.
    pub fn looked_at(&self) -> Value {
        let mut out = json!({ "page": self.view.name() });
        if let Some(page) = self.view.slides()
            && let Some(s) = self.decks.current(page)
        {
            out["slide"] = json!(s.id);
            let title = [&s.title, &s.words].into_iter().find(|t| !t.is_empty());
            if let Some(t) = title {
                out["title"] = json!(t);
            }
            if let Some(e) = self.decks.shown.as_ref().filter(|p| p.player.slide.id == s.id).and_then(|p| p.player.stopped.as_ref()) {
                out["drawing_stopped"] = json!(e);
            }
        }
        if !self.decks.marks.is_empty() {
            let said = |(i, m): (usize, &Mark)| format!("#{} on {} at {}, {}{}", i + 1, m.slide, m.x, m.y, if m.what.is_empty() { String::new() } else { format!(": {}", m.what) });
            out["marked"] = json!(self.decks.marks.iter().enumerate().map(said).collect::<Vec<_>>());
        }
        if !self.decks.undone.is_empty() {
            out["taken_back"] = json!(self.decks.undone);
        }
        out
    }

    /// What a picture of a slide needs besides the game's files: the game's picture or clip, and those of the references.
    /// (None: there is no such slide.)
    pub fn slide_pictures(&mut self, id: &str) -> Option<(Back, Vec<Option<Image>>)> {
        self.settle_decks();
        let slide = self.decks.slides.iter().flatten().find(|s| s.id == id).cloned()?;
        let refs = match &slide.show {
            Show::References(list) => list.iter().map(|r| self.reference_png(r).and_then(|b| Image::from_png(&b).ok())).collect(),
            _ => vec![],
        };
        Some((Back { img: self.show.picture(), clip: self.show.clip().cloned() }, refs))
    }

    // --- the references

    /// A press on a picture of our library on Assets: it goes on Art Direction, or comes off again.
    pub fn refer(&mut self, r: Reference) {
        let mut art = pxs_deck::facts::art(&self.work.files).0;
        let name = r.name.clone();
        let said = if let Some(k) = art.references.iter().position(|x| x.from == r.from && x.id == r.id) {
            art.references.remove(k);
            tr("{1} is off Art Direction again.").replace("{1}", &name)
        } else if art.references.len() >= pxs_deck::facts::REFERENCES {
            tr("Art Direction holds five references. Take one out first.")
        } else {
            art.references.push(r);
            tr("{1} is on Art Direction now.").replace("{1}", &name)
        };
        self.set_file(ART, pxs_deck::facts::write(&art.tidy()));
        self.save_by_itself();
        self.status = said;
    }

    /// Whether a picture of our library stands on Art Direction.
    pub fn referred(&self, id: &str) -> bool {
        self.decks.facts.art.references.iter().any(|r| r.from == "library" && r.id == id)
    }

    /// The picture behind a reference, once it is here.
    fn reference_picture(&mut self, ctx: &egui::Context, r: &Reference) -> Option<egui::TextureHandle> {
        if r.from == "library" {
            let key = format!("ref:{}", r.id);
            if let Some(url) = self.library.iter().find(|l| l.id == r.id).map(|l| l.picture_url.clone()) {
                self.fetch_picture(key.clone(), url);
            }
            return self.tex.get(&key).map(|t| t.handle.clone());
        }
        let key = format!("example:{}", r.id);
        if !self.tex.contains_key(&key) {
            let t = crate::app::texture(ctx, &key, pxs_book::get(&r.id)?.png, None)?;
            self.tex.insert(key.clone(), t);
        }
        self.tex.get(&key).map(|t| t.handle.clone())
    }

    /// The same as it was sent, where it is on this computer.
    fn reference_png(&self, r: &Reference) -> Option<Vec<u8>> {
        if r.from == "library" { self.cache.as_ref()?.get(&format!("ref:{}", r.id)) } else { Some(pxs_book::get(&r.id)?.png.to_vec()) }
    }
}

/// The height of the row under a slide, and of the line under that.
const FOOT: f32 = 48.0;
const LINE: f32 = 26.0;
const EDGE: f32 = 14.0;
/// The least width of the row.
const LEAST: f32 = 620.0;
/// The moment of a slide that is shown without movement.
const STILL: f32 = 4.0;

/// A word to press: in the colour for pressing where it is what one does next, light where it is chosen.
fn word(ui: &mut Ui, text: &str, on: bool, next: bool) -> egui::Response {
    let text = tr(text);
    let (fill, colour) = if on { (theme::INK, theme::PRESS_INK) } else if next { (theme::PRESS, theme::PRESS_INK) } else { (theme::RISE, theme::INK) };
    let shown = RichText::new(&text).color(colour).font(egui::FontId::new(14.5, theme::strong()));
    let r = ui.add(egui::Button::new(shown).fill(fill).stroke(egui::Stroke::NONE).corner_radius(0).min_size(vec2(0.0, 34.0)));
    theme::ring(ui.painter(), &r, r.rect.shrink(1.0), theme::INK.now());
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &text));
    r
}

/// The signs of the small buttons: drawn, because the font has none of them.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sign {
    Pause,
    Play,
    Full,
    Small,
}

fn sign(ui: &mut Ui, sign: Sign, does: &str) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
    let words = tr(does);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &words));
    let near = r.hovered() || r.has_focus();
    ui.painter().rect_filled(rect, 0.0, if near { theme::LIFT } else { theme::RISE });
    let c = pos2(rect.center().x.round(), rect.center().y.round());
    let bar = |x: f32, y: f32, w: f32, h: f32| ui.painter().rect_filled(Rect::from_min_size(c + vec2(x, y), vec2(w, h)), 0.0, theme::TEXT);
    match sign {
        Sign::Pause => {
            bar(-5.0, -6.0, 4.0, 12.0);
            bar(1.0, -6.0, 4.0, 12.0);
        }
        Sign::Play => {
            for i in 0..6 {
                bar(-4.0 + i as f32 * 2.0, -6.0 + i as f32, 2.0, 12.0 - i as f32 * 2.0);
            }
        }
        Sign::Full | Sign::Small => {
            // (four corners: outwards, or inwards)
            let (far, turn) = if sign == Sign::Full { (7.0, 1.0) } else { (2.0, -1.0) };
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let corner = c + vec2(sx * far, sy * far);
                let to = |x: f32, y: f32| ui.painter().rect_filled(Rect::from_two_pos(corner, corner + vec2(x, y)), 0.0, theme::TEXT);
                to(-sx * turn * 5.0, -sy * turn * 2.0);
                to(-sx * turn * 2.0, -sy * turn * 5.0);
            }
        }
    }
    r.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(words)
}

/// (for deck_tests.rs)
#[cfg(test)]
impl Decks {
    /// Whether the picture that is seen is the agent's own.
    pub fn shown_by_lua(&self) -> bool {
        self.shown.as_ref().is_some_and(|s| s.player.draws())
    }

    /// A pixel of the picture that is seen.
    pub fn pixel_shown(&self, x: i32, y: i32) -> [u8; 3] {
        let (px, w, h) = self.shown.as_ref().unwrap().player.picture();
        let i = (((y + (h - 180) / 2) * w + x + (w - 320) / 2) * 4) as usize;
        [px[i], px[i + 1], px[i + 2]]
    }

    /// How long the slide that is seen has been shown.
    pub fn since(&self) -> (String, f32) {
        self.shown.as_ref().map(|s| (s.player.slide.id.clone(), s.player.t)).unwrap_or_default()
    }

    /// Opens a slide by its name.
    pub fn show(&mut self, page: Page, id: &str) {
        self.open[page as usize] = id.into();
    }
}
