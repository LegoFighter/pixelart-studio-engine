//! The top of the window, and the sky every page stands under: one strip with the way back to "Your games", the game's
//! name, the five words of a game and one gear. It lies on the pixel sky of the hour (sky.rs), whose hills run into the
//! dark ground of the page.
//!
//! A page asks for its sky first and gets the room that is left: `low` where the page needs the room (a game, a slide,
//! the wall), `tall` where a few large words are the page.

use crate::app::{Editor, TitleEdit, View};
use crate::i18n::tr;
use crate::sky::{self, colour};
use crate::theme;
use egui::{Align2, Color32, FontId, Pos2, Rect, Response, Role, Sense, Stroke, Ui, UiBuilder, WidgetInfo, pos2, vec2};

/// The strip, and the hills under it.
const STRIP: f32 = 56.0;
const HILLS: usize = 18;
const PX: f32 = 2.0;
/// How much of the window a low sky takes.
pub const LOW: f32 = STRIP + HILLS as f32 * PX;
/// The space at both sides of a page, and how wide its content gets.
pub const SIDE: f32 = 32.0;
pub const WIDE: f32 = 1120.0;

/// Where the content of a page begins and how wide it is: in the middle of a wide window, up to its edges in a narrow
/// one.
pub fn column(all: Rect, wide: f32) -> (f32, f32) {
    let w = (all.width() - 2.0 * SIDE).min(WIDE);
    (all.min.x + ((all.width() - w) / 2.0).round(), w.min(wide))
}

/// The sky a page of few words ends in: `free` is the height nothing else needs at the foot of the window. How high it
/// became; 0 where there is no room for one.
pub fn foot(ui: &Ui, rest: Rect, free: f32) -> f32 {
    let high = free.min(150.0);
    if high < 60.0 {
        return 0.0;
    }
    sky::paint_foot(ui.painter(), Rect::from_min_max(pos2(rest.min.x, rest.max.y - high), rest.max), sky::now(), 3.0);
    high
}

/// A page of words that scrolls where the window is too low for it, in a column at most `wide`.
pub fn page<R>(ui: &mut Ui, rest: Rect, wide: f32, id: &str, f: impl FnOnce(&mut Ui) -> R) -> R {
    let (x, w) = column(rest, wide);
    let mut ui = ui.new_child(UiBuilder::new().max_rect(rest).id_salt(id));
    // (how high the words were in the last frame: what they leave free is sky)
    let was = ui.scope_id().with("words");
    if let Some(words) = ui.ctx().data(|d| d.get_temp::<f32>(was)) {
        foot(&ui, rest, (rest.height() - words - 20.0) * 0.6);
    }
    let shown = egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show(&mut ui, |ui| {
        let mut out = None;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(x - rest.min.x);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.set_width(w);
                out = Some(f(ui));
                ui.add_space(40.0);
            });
        });
        out.expect("the page was drawn")
    });
    if ui.ctx().data_mut(|d| std::mem::replace(d.get_temp_mut_or(was, 0.0), shown.content_size.y)) != shown.content_size.y {
        ui.ctx().request_repaint();
    }
    shown.inner
}

/// Words to press on the sky, their left edge and middle at `at`. `on`: one stands there now.
fn word(ui: &mut Ui, at: Pos2, text: &str, on: bool, small: Option<&str>) -> Response {
    let m = sky::now();
    let font = FontId::new(14.5, theme::strong());
    let g = ui.painter().layout_no_wrap(text.to_string(), font, Color32::PLACEHOLDER);
    let mark = small.map(|s| ui.painter().layout_no_wrap(s.to_string(), FontId::new(10.5, theme::strong()), Color32::PLACEHOLDER));
    let wide = g.size().x + mark.as_ref().map_or(0.0, |m| m.size().x + 4.0);
    let rect = Rect::from_min_size(pos2(at.x, at.y - 16.0), vec2(wide + 20.0, 32.0));
    let r = ui.interact(rect, ui.scope_id().with(("head", text)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, text));
    let (block, inked) = m.block();
    let ink = if on { inked } else { colour(m.ink) };
    let p = ui.painter();
    if on {
        p.rect_filled(rect, 0.0, block);
    }
    let from = pos2(rect.min.x + 10.0, at.y - g.size().y / 2.0);
    let end = from.x + g.size().x;
    if r.hovered() && !on {
        p.hline(from.x..=end, at.y + g.size().y / 2.0 + 1.0, Stroke::new(2.0, ink));
    }
    p.galley(from, g, ink);
    if let Some(m) = mark {
        p.galley(pos2(end + 4.0, at.y - 11.0), m, ink);
    }
    theme::ring(p, &r, rect.shrink(1.0), colour(m.ink));
    r
}

/// The space before the game's name, between the five words, and the least of the name that is seen.
const NAME: f32 = 14.0;
const GAP: f32 = 2.0;
const LEAST: f32 = 60.0;

/// Where the five words begin: in the middle of the window, further right where a long name needs the room (up to 260
/// points of it), and never into the gear.
fn begins(middle: f32, name: f32, right: f32, long: f32, wide: f32) -> f32 {
    (middle - wide / 2.0).max(name + long.clamp(LEAST, 260.0) + 16.0).min(right - wide - 8.0)
}

fn wide_of(ui: &Ui, text: &str, small: Option<&str>) -> f32 {
    let one = |s: &str, size: f32| ui.painter().layout_no_wrap(s.to_string(), FontId::new(size, theme::strong()), Color32::PLACEHOLDER).size().x;
    one(text, 14.5) + 20.0 + small.map_or(0.0, |s| one(s, 10.5) + 4.0)
}

impl Editor {
    /// The strip with the hills under it. What is left of the window is returned.
    pub fn low(&mut self, ui: &mut Ui, all: Rect) -> Rect {
        let top = Rect::from_min_size(all.min, vec2(all.width(), LOW));
        sky::paint(ui.painter(), top, sky::now(), PX, HILLS, 0);
        self.strip(ui, Rect::from_min_size(all.min, vec2(all.width(), STRIP)));
        Rect::from_min_max(pos2(all.min.x, top.max.y), all.max)
    }

    /// A sky over the upper `high` points of the window, in larger pixels: the room on it above the hills, and what is
    /// left below it.
    pub fn tall(&mut self, ui: &mut Ui, all: Rect, high: f32) -> (Rect, Rect) {
        let px = if all.height() < 720.0 { 3.0 } else { 4.0 };
        let top = Rect::from_min_size(all.min, vec2(all.width(), high.min(all.height())));
        let hills = 44.min((top.height() / px * 0.32) as usize);
        sky::paint(ui.painter(), top, sky::now(), px, hills, 0);
        self.strip(ui, Rect::from_min_size(all.min, vec2(all.width(), STRIP)));
        let free = Rect::from_min_max(pos2(all.min.x, all.min.y + STRIP), pos2(all.max.x, top.max.y - hills as f32 * px));
        (free, Rect::from_min_max(pos2(all.min.x, top.max.y), all.max))
    }

    fn strip(&mut self, ui: &mut Ui, rect: Rect) {
        let ui = &mut ui.new_child(UiBuilder::new().max_rect(rect).id_salt("strip"));
        let (y, ink) = (rect.center().y, colour(sky::now().ink));
        // (the head stands at the window's edges, its words as far in as the page's where the window is narrow)
        let (mut left, mut right) = (rect.min.x + SIDE - 10.0, rect.max.x - SIDE + 8.0);
        if self.view == View::Games {
            let size = 6.0;
            theme::logo(ui.painter(), pos2(rect.min.x + SIDE, y - size * 1.5), size, ink, colour(sky::now().ink_2));
            theme::words(ui.painter(), pos2(rect.min.x + SIDE + 28.0, y), Align2::LEFT_CENTER, "pixelart.studio", 15.5, theme::strong(), ink);
        } else {
            let at = pos2(rect.min.x + SIDE + 6.0, y);
            theme::sign(ui.painter(), at, theme::BACK, 2.0, ink);
            left = rect.min.x + SIDE + 8.0;
            let r = word(ui, pos2(left, y), &tr("Your games"), false, None);
            left = r.rect.max.x;
            if r.clicked() {
                self.view = View::Games;
            }
        }
        // the gear, and on the wall what else one may do, as quiet as it goes
        let gear = Rect::from_center_size(pos2(right - 20.0, y), vec2(40.0, 40.0));
        let words = tr("Settings");
        let r = ui.interact(gear, ui.scope_id().with("gear"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        r.widget_info(|| WidgetInfo::selected(Role::Button, true, self.view.behind_the_gear(), &words));
        let (block, inked) = sky::now().block();
        if self.view.behind_the_gear() {
            ui.painter().rect_filled(gear.shrink(4.0), 0.0, block);
        }
        theme::sign(ui.painter(), gear.center(), theme::GEAR, 2.0, if self.view.behind_the_gear() { inked } else { ink });
        theme::ring(ui.painter(), &r, gear.shrink(5.0), ink);
        if r.on_hover_text(words).clicked() {
            self.view = View::Settings;
        }
        right = gear.min.x;
        if self.view == View::Games {
            let mut quiet = |ui: &mut Ui, text: &str| {
                let text = tr(text);
                right -= wide_of(ui, &text, None) + 4.0;
                word(ui, pos2(right, y), &text, false, None).clicked()
            };
            if !self.signed_in() && quiet(ui, "Sign in") {
                self.view = View::SignIn;
            }
            if quiet(ui, "Open a file") {
                self.files.choose = Some(false);
            }
            return;
        }
        if !self.game_open() {
            return;
        }
        // the five words in the middle of the window, and the game's name in what is left before them
        let beta = tr("Beta");
        let words: Vec<(View, String, Option<&str>)> = View::WORDS.iter().filter(|(v, _)| *v != View::Share || !self.only_look()).map(|(v, w)| (*v, tr(w), (*v == View::Story).then_some(beta.as_str()))).collect();
        let wide: f32 = words.iter().map(|(_, w, s)| wide_of(ui, w, *s) + GAP).sum();
        let name = Rect::from_min_max(pos2(left + NAME, rect.min.y), pos2(right, rect.max.y));
        let long = self.project.as_ref().map_or(0.0, |p| ui.painter().layout_no_wrap(p.name.clone(), FontId::new(15.5, theme::black()), Color32::PLACEHOLDER).size().x + 10.0);
        let mut x = begins(rect.center().x, name.min.x, right, long, wide);
        let room = Rect::from_min_max(name.min, pos2(x - 16.0, name.max.y));
        if self.only_look() {
            let of = self.project.as_ref().map_or("", |p| p.name.as_str());
            let of = theme::cut(ui.painter(), of, 15.5, theme::black(), room.width());
            theme::words(ui.painter(), pos2(room.min.x, y), Align2::LEFT_CENTER, &of, 15.5, theme::black(), ink);
        } else {
            self.name_on_sky(ui, room);
        }
        for (view, text, small) in words {
            let r = word(ui, pos2(x, y), &text, self.view == view, small);
            x = r.rect.max.x + GAP;
            if r.clicked() {
                self.view = view;
            }
        }
    }

    /// The game's name, to be written over: Enter or leaving it keeps it, Escape leaves it as it was. It looks like a
    /// name until it is pointed at.
    fn name_on_sky(&mut self, ui: &mut Ui, room: Rect) {
        let Some((id, name)) = self.project.as_ref().map(|p| (p.id.clone(), p.name.clone())) else { return };
        // (another game was opened while the name of the one before was being edited)
        if self.title_edit.as_ref().is_some_and(|t| t.id != id) {
            self.title_done(true);
        }
        self.title_seen = true;
        let m = sky::now();
        let (ink, sheer) = (colour(m.ink), Color32::TRANSPARENT);
        let font = FontId::new(15.5, theme::black());
        let field = egui::Id::unique(("title", &id));
        let writing = ui.ctx().memory(|mem| mem.has_focus(field));
        let mut text = self.title_edit.as_ref().map(|t| t.text.clone()).unwrap_or_else(|| name.clone());
        // (a long name is cut, and whole again while it is written)
        let shown = if writing { text.clone() } else { theme::cut(ui.painter(), &text, 15.5, theme::black(), room.width()) };
        let cut = shown != text;
        let wide = ui.painter().layout_no_wrap(shown.clone(), font.clone(), ink).size().x + 8.0;
        let rect = Rect::from_min_size(pos2(room.min.x, room.center().y - 17.0), vec2(wide.clamp(60.0, room.width().max(60.0)), 34.0));
        let under = ui.painter().add(egui::Shape::Noop);
        if cut {
            text = shown;
        }
        let light = if writing { theme::INK.now() } else { ink };
        let edit = egui::TextEdit::singleline(&mut text).id(field).font(font).text_color(light).char_limit(60).frame(egui::Frame::NONE).margin(egui::Margin::symmetric(0, 4)).align(egui::Align2::LEFT_CENTER).desired_width(rect.width());
        let r = ui.put(rect, edit);
        if r.has_focus() {
            ui.painter().set(under, egui::epaint::RectShape::filled(rect.expand2(vec2(8.0, -1.0)), 0.0, colour(m.dark)));
        } else if r.hovered() {
            ui.painter().set(under, egui::epaint::RectShape::stroke(rect.expand2(vec2(8.0, -1.0)), 0.0, Stroke::new(2.0, ink), egui::StrokeKind::Inside));
        } else {
            ui.painter().set(under, egui::epaint::RectShape::filled(rect, 0.0, sheer));
        }
        if (r.has_focus() || r.lost_focus()) && !cut {
            self.title_edit.get_or_insert_with(|| TitleEdit { id, was: name.clone(), text: String::new() }).text = text;
        } else if r.has_focus() {
            self.title_edit = Some(TitleEdit { id, was: name.clone(), text: name.clone() });
        }
        let tip = tr("Click to rename: Enter saves, Escape leaves it as it was");
        ui.ctx().accesskit_node_builder(r.id, |n| n.set_label(tip.clone()));
        if r.lost_focus() {
            let stay = ui.input(|i| i.key_pressed(egui::Key::Escape));
            self.title_done(!stay);
        } else if !r.has_focus() {
            r.on_hover_text(if cut { name } else { tip });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The narrowest window has room for the way back, some of the game's name, the five words and the gear, in every
    // language and with the longest name there may be; nothing lies over anything.
    #[test]
    fn the_strip_fits_in_every_language() {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut tight = vec![];
        for _ in 0..2 {
            tight.clear();
            let mut out = ctx.run_ui(Default::default(), |ui| {
                for (code, words) in crate::i18n::all() {
                    let tr = |w: &str| words.get(w).cloned().unwrap_or_else(|| w.to_string());
                    let beta = tr("Beta");
                    let wide: f32 = View::WORDS.iter().map(|(v, w)| wide_of(ui, &tr(w), (*v == View::Story).then_some(beta.as_str())) + GAP).sum();
                    let name = SIDE + 8.0 + wide_of(ui, &tr("Your games"), None) + NAME;
                    let right = 960.0 - SIDE + 8.0 - 40.0;
                    for long in [10.0, 180.0, 900.0] {
                        let x = begins(480.0, name, right, long, wide);
                        if x - 16.0 - name < LEAST.min(long) || x + wide > right {
                            tight.push(format!("{code}: {:.0} points for the name, the words end {:.0} before the gear", x - 16.0 - name, right - x - wide));
                        }
                    }
                }
            });
            out.textures_delta.clear();
        }
        assert!(tight.is_empty(), "{tight:#?}");
    }
}
