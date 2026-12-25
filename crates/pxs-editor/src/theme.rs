//! The look of the app: that of pixelart.studio. A dark ground under a pixel sky (sky.rs), Inter for words and IBM Plex
//! Mono for code, square corners, no boxes for the sake of a box, one thing to press in the one colour for pressing.
//!
//! A colour here is a name for what it is for (`Shade`); which one that is, the hour says. The slides of a game keep a
//! type of their own (`SLIDE`, slide.rs).

use crate::i18n::tr;
use crate::sky::{self, colour};
use egui::text::{LayoutJob, TextFormat};
use egui::{Align2, Color32, FontData, FontDefinitions, FontFamily, FontId, Painter, Rect, Response, RichText, Role, Sense, Stroke, StrokeKind, TextStyle, Ui, Vec2, Visuals, WidgetInfo, pos2, vec2};
use std::sync::Arc;

/// A colour by what it is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shade {
    /// the ground everything stands on, a hollow in it, a step up from it, the step above that (under the pointer)
    Ground,
    Well,
    Rise,
    Lift,
    /// words on the ground, and quieter ones
    Ink,
    Second,
    /// what one presses, and the words on it
    Press,
    PressInk,
    /// what one stands at, or is meant
    Mark,
    /// what went wrong
    Bad,
}

impl Shade {
    pub fn now(self) -> Color32 {
        let m = sky::now();
        match self {
            Shade::Ground => colour(m.dark),
            Shade::Well => colour(m.well),
            Shade::Rise => colour(m.rise),
            Shade::Lift => mixed(m.rise, m.dark_ink_2, 0.22),
            Shade::Ink => colour(sky::DARK_INK),
            Shade::Second => colour(m.dark_ink_2),
            Shade::Press => colour(m.press),
            Shade::PressInk => colour(m.dark),
            Shade::Mark => colour(m.mark),
            Shade::Bad => Color32::from_rgb(0xff, 0x9c, 0x9c),
        }
    }

    pub fn gamma_multiply(self, k: f32) -> Color32 {
        self.now().gamma_multiply(k)
    }
}

impl From<Shade> for Color32 {
    fn from(s: Shade) -> Color32 {
        s.now()
    }
}

fn mixed(a: u32, b: u32, t: f32) -> Color32 {
    let part = |s: u32| {
        let (x, y) = ((a >> s & 255) as f32, (b >> s & 255) as f32);
        (x + (y - x) * t).round() as u8
    };
    Color32::from_rgb(part(16), part(8), part(0))
}

pub const GROUND: Shade = Shade::Ground;
pub const WELL: Shade = Shade::Well;
pub const RISE: Shade = Shade::Rise;
pub const LIFT: Shade = Shade::Lift;
pub const INK: Shade = Shade::Ink;
pub const SECOND: Shade = Shade::Second;
pub const PRESS: Shade = Shade::Press;
pub const PRESS_INK: Shade = Shade::PressInk;
pub const MARK: Shade = Shade::Mark;
pub const BAD: Shade = Shade::Bad;

/// The names the pages of slides (decks.rs) have for them.
pub const SLATE: Shade = GROUND;
pub const RAISED: Shade = WELL;
pub const HIGH: Shade = RISE;
pub const GOLD: Shade = PRESS;
pub const SKY: Shade = MARK;
pub const SKY_DIM: Shade = RISE;
pub const TEXT: Shade = INK;
pub const MUTED: Shade = SECOND;
pub const LINE_HOVER: Shade = SECOND;

/// The families of the words on a slide: their usual one and the strong one.
pub const SLIDE: [&str; 2] = ["slide", "slide-bold"];

/// The weights of the system's font for Japanese, Korean and Chinese beside Inter's: medium, bold, black.
const CJK: [(&str, f32); 3] = [("cjk", 500.0), ("cjk-bold", 700.0), ("cjk-black", 900.0)];

/// The type and the measures, and the colours of the hour.
pub fn apply(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    for (name, data) in [
        ("inter", &include_bytes!("../assets/inter-medium.ttf")[..]),
        ("inter-bold", include_bytes!("../assets/inter-bold.ttf")),
        ("inter-black", include_bytes!("../assets/inter-black.ttf")),
        ("plex-mono", include_bytes!("../assets/plex-mono.ttf")),
        ("nunito", include_bytes!("../assets/nunito-regular.ttf")),
        ("nunito-bold", include_bytes!("../assets/nunito-bold.ttf")),
    ] {
        fonts.font_data.insert(name.into(), FontData::from_static(data).into());
    }
    // what the app's own type lacks comes from egui's fonts, and Japanese, Korean and Chinese from a font of the system
    // after everything else: never a box
    let mut rest = fonts.families[&FontFamily::Proportional].clone();
    if let Some((font, index)) = crate::i18n::cjk_font() {
        // (in three weights: the system's font is often a variable one, and its own first weight is a hairline. One
        // that has a single weight stays as it is)
        for (name, weight) in CJK {
            let mut data = FontData::from_static(font);
            data.index = index;
            data.tweak.coords = egui::epaint::text::VariationCoords::new([(b"wght", weight)]);
            fonts.font_data.insert(name.into(), data.into());
        }
        rest.push(CJK[0].0.into());
    }
    let mono = fonts.families[&FontFamily::Monospace].clone();
    let with = |own: &[&str], rest: &[String]| -> Vec<String> { own.iter().map(|s| s.to_string()).chain(rest.iter().cloned()).collect() };
    // the strong families end in a strong one
    let strong = |n: usize| -> Vec<String> { rest.iter().map(|r| if r == CJK[0].0 { CJK[n].0.to_string() } else { r.clone() }).collect() };
    fonts.families.insert(FontFamily::Proportional, with(&["inter"], &rest));
    fonts.families.insert(FontFamily::Name("bold".into()), with(&["inter-bold"], &strong(1)));
    fonts.families.insert(FontFamily::Name("black".into()), with(&["inter-black"], &strong(2)));
    fonts.families.insert(FontFamily::Monospace, with(&["plex-mono"], &with(&mono.iter().map(String::as_str).collect::<Vec<_>>(), &rest)));
    fonts.families.insert(FontFamily::Name(SLIDE[0].into()), with(&["nunito", "inter"], &rest));
    fonts.families.insert(FontFamily::Name(SLIDE[1].into()), with(&["nunito-bold", "nunito", "inter-bold"], &strong(1)));
    ctx.set_fonts(fonts);

    ctx.all_styles_mut(|s| {
        s.text_styles.insert(TextStyle::Body, FontId::proportional(15.0));
        s.text_styles.insert(TextStyle::Button, FontId::proportional(15.0));
        s.text_styles.insert(TextStyle::Small, FontId::proportional(13.0));
        s.text_styles.insert(TextStyle::Heading, FontId::new(24.0, black()));
        s.text_styles.insert(TextStyle::Monospace, FontId::monospace(14.0));
        s.spacing.item_spacing = vec2(10.0, 8.0);
        s.spacing.button_padding = vec2(14.0, 7.0);
        s.spacing.interact_size.y = 34.0;
    });
    sky::look_at_the_clock();
    tint(ctx);
}

/// Every frame: another part of the day has begun, and the app takes its colours.
pub fn keep_time(ctx: &egui::Context) {
    if sky::look_at_the_clock() {
        tint(ctx);
        ctx.request_repaint();
    }
}

fn tint(ctx: &egui::Context) {
    let mut v = Visuals::dark();
    v.panel_fill = GROUND.now();
    v.window_fill = WELL.now();
    v.extreme_bg_color = WELL.now();
    v.faint_bg_color = WELL.now();
    v.override_text_color = Some(INK.now());
    v.hyperlink_color = PRESS.now();
    v.selection.bg_fill = mixed(sky::now().rise, sky::now().mark, 0.35);
    v.selection.stroke = Stroke::new(1.0, INK);
    v.window_stroke = Stroke::new(2.0, RISE);
    v.window_corner_radius = 0.into();
    v.menu_corner_radius = 0.into();
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.bg_stroke = Stroke::NONE;
        w.corner_radius = 0.into();
        w.fg_stroke = Stroke::new(1.5, INK);
        w.expansion = 0.0;
    }
    v.widgets.noninteractive.bg_fill = WELL.now();
    v.widgets.noninteractive.bg_stroke = Stroke::new(2.0, RISE); // (a line between two parts)
    for (w, fill) in [(&mut v.widgets.inactive, RISE), (&mut v.widgets.hovered, LIFT), (&mut v.widgets.active, LIFT), (&mut v.widgets.open, LIFT)] {
        w.bg_fill = fill.now();
        w.weak_bg_fill = fill.now();
    }
    // (a field, a box to tick, a list to choose from: a hollow with a line round it that can be seen, as light as the
    // words beside it; our buttons say Stroke::NONE themselves)
    v.text_edit_bg_color = Some(WELL.now());
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, SECOND);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, INK);
    v.widgets.active.bg_stroke = Stroke::new(2.0, PRESS);
    v.widgets.open.bg_stroke = Stroke::new(1.0, INK);
    ctx.set_visuals_of(egui::Theme::Dark, v.clone());
    ctx.set_visuals_of(egui::Theme::Light, v);
    ctx.set_theme(egui::Theme::Dark);
}

// --- words

pub fn strong() -> FontFamily {
    FontFamily::Name("bold".into())
}

pub fn black() -> FontFamily {
    FontFamily::Name("black".into())
}

pub fn bold(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(tr(&text.into())).font(FontId::new(size, strong()))
}

pub fn muted(text: impl Into<String>) -> RichText {
    RichText::new(tr(&text.into())).color(SECOND)
}

/// Large words, set tight as on the site: as they are (a name), no wider than `wide`, at most `rows` rows of them.
pub fn poster(p: &Painter, words: &str, size: f32, wide: f32, rows: usize, colour: Color32) -> Arc<egui::Galley> {
    let mut job = LayoutJob::default();
    let tight = if words.is_ascii() || words.chars().all(|c| (c as u32) < 0x500) { -0.035 } else { 0.0 };
    job.append(words, 0.0, TextFormat { font_id: FontId::new(size, black()), color: colour, extra_letter_spacing: size * tight, line_height: Some((size * 1.06).round()), ..Default::default() });
    job.wrap = egui::text::TextWrapping { max_width: wide, max_rows: rows, break_anywhere: false, ..Default::default() };
    p.layout_job(job)
}

/// The same as a label, in the language spoken.
pub fn headline(ui: &mut Ui, words: &str, size: f32) -> Response {
    name(ui, &tr(words), size)
}

/// The same for a game's name, which nothing translates.
pub fn name(ui: &mut Ui, words: &str, size: f32) -> Response {
    let g = poster(ui.painter(), words, size, ui.available_width(), 6, INK.now());
    ui.add(egui::Label::new(g).selectable(false))
}

// --- what one presses

/// A line round what the keyboard stands at: outside it, in the colour of the words there.
pub fn ring(p: &Painter, r: &Response, rect: Rect, ink: Color32) {
    if r.has_focus() {
        p.rect_stroke(rect.expand(3.0), 0.0, Stroke::new(2.0, ink), StrokeKind::Outside);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Press,
    Quiet,
}

fn button(ui: &mut Ui, words: &str, size: f32, tall: f32, way: Way) -> Response {
    let words = tr(words);
    let g = ui.painter().layout_no_wrap(words.clone(), FontId::new(size, strong()), Color32::PLACEHOLDER);
    let (rect, r) = ui.allocate_exact_size(vec2(g.size().x + (tall * 0.42).round() * 2.0, tall), Sense::click());
    let on = ui.is_enabled();
    r.widget_info(|| WidgetInfo::labeled(Role::Button, on, &words));
    let (over, down) = (on && r.hovered(), on && r.is_pointer_button_down_on());
    let (fill, line, ink) = match way {
        Way::Press => (if down { colour(sky::now().press_down) } else if over { INK.now() } else { PRESS.now() }, Color32::TRANSPARENT, PRESS_INK.now()),
        Way::Quiet => (if down { RISE.now() } else if over { INK.now() } else { Color32::TRANSPARENT }, INK.now(), if over && !down { PRESS_INK.now() } else { INK.now() }),
    };
    let p = ui.painter();
    p.rect(rect, 0.0, fill, Stroke::new(if way == Way::Quiet { 2.0 } else { 0.0 }, line), StrokeKind::Inside);
    p.galley(rect.center() - g.size() / 2.0, g, ink);
    ring(p, &r, rect, INK.now());
    if on { r.on_hover_cursor(egui::CursorIcon::PointingHand) } else { r }
}

/// The one thing to press on a page.
pub fn press(ui: &mut Ui, words: &str) -> Response {
    button(ui, words, 17.0, 54.0, Way::Press)
}

/// The same where it stands in a line of others.
pub fn gold(ui: &mut Ui, words: &str) -> Response {
    button(ui, words, 14.5, 36.0, Way::Press)
}

/// What one may press as well.
pub fn plain(ui: &mut Ui, words: &str) -> Response {
    button(ui, words, 14.5, 36.0, Way::Quiet)
}

/// Underlined words to press, the quietest there is.
pub fn link(ui: &mut Ui, words: &str) -> Response {
    link_in(ui, &tr(words), 14.0, SECOND.now(), INK.now())
}

/// The same with words as they are, in these colours: at rest, and under the pointer.
pub fn link_in(ui: &mut Ui, words: &str, size: f32, ink: Color32, over: Color32) -> Response {
    let g = ui.painter().layout_no_wrap(words.to_string(), FontId::new(size, strong()), Color32::PLACEHOLDER);
    let (rect, r) = ui.allocate_exact_size(vec2(g.size().x, 34.0), Sense::click());
    let on = ui.is_enabled();
    r.widget_info(|| WidgetInfo::labeled(Role::Link, on, words));
    let c = if on && (r.hovered() || r.has_focus()) { over } else { ink };
    let at = pos2(rect.min.x, rect.center().y - g.size().y / 2.0);
    let line = at.y + g.size().y + 1.0;
    let p = ui.painter();
    p.galley(at, g, c);
    p.hline(rect.x_range(), line, Stroke::new(if r.hovered() { 2.0 } else { 1.0 }, c));
    ring(p, &r, rect.expand2(vec2(3.0, -2.0)), over);
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A sign of whole pixels, each row a string: '#' is one of them.
pub type Sign = &'static [&'static str];

pub const BACK: Sign = &["...#....", "..#.....", ".#######", "..#.....", "...#...."];
pub const AGAIN: Sign = &["..####...", ".#....#..", "###...#..", ".#....#..", "......#..", ".#....#..", "..####..."];
pub const SOUND: Sign = &["...#.....", "..##..#..", "####.#.#.", "####.#.#.", "####.#.#.", "..##..#..", "...#....."];
pub const NO_SOUND: Sign = &["...#.....", "..##.....", "####.#.#.", "####..#..", "####.#.#.", "..##.....", "...#....."];
pub const PAUSE: Sign = &["##.##", "##.##", "##.##", "##.##", "##.##", "##.##", "##.##"];
pub const GO: Sign = &["##...", "###..", "####.", "#####", "####.", "###..", "##..."];
pub const GEAR: Sign = &["....#....", ".#.###.#.", "..#####..", ".##...##.", "###...###", ".##...##.", "..#####..", ".#.###.#.", "....#...."];
pub const PLUS: Sign = &["...##...", "...##...", "...##...", "########", "########", "...##...", "...##...", "...##..."];
pub const AWAY: Sign = &["#...#", ".#.#.", "..#..", ".#.#.", "#...#"];

/// How large a sign is with `px` points for each of its pixels.
pub fn sign_size(s: Sign, px: f32) -> Vec2 {
    vec2(s.iter().map(|r| r.len()).max().unwrap_or(0) as f32, s.len() as f32) * px
}

/// Draws a sign with its middle at `at`.
pub fn sign(p: &Painter, at: egui::Pos2, s: Sign, px: f32, c: impl Into<Color32>) {
    let (c, ppp) = (c.into(), p.pixels_per_point());
    let px = (px * ppp).round().max(1.0) / ppp;
    let from = at - sign_size(s, px) / 2.0;
    let from = pos2((from.x * ppp).round() / ppp, (from.y * ppp).round() / ppp);
    for (y, row) in s.iter().enumerate() {
        // (pixels beside each other are one piece: no seam between them)
        let mut x = 0;
        while x < row.len() {
            let n = row.as_bytes()[x..].iter().take_while(|b| **b == b'#').count();
            if n > 0 {
                p.rect_filled(Rect::from_min_size(from + vec2(x as f32, y as f32) * px, vec2(n as f32, 1.0) * px), 0.0, c);
            }
            x += n.max(1);
        }
    }
}

/// A sign to press, `says` for the pointer and for who cannot see it.
pub fn sign_button(ui: &mut Ui, s: Sign, says: &str) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::click());
    let words = tr(says);
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, &words));
    let over = r.hovered() || r.has_focus();
    sign(ui.painter(), rect.center(), s, 2.0, if over { INK } else { SECOND });
    ring(ui.painter(), &r, rect.shrink(4.0), INK.now());
    r.on_hover_text(words).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The mark of pixelart.studio: nine squares, the four corners and the middle in one, the others in another.
pub fn logo(p: &Painter, at: egui::Pos2, px: f32, ink: Color32, second: Color32) {
    for r in 0..3 {
        for c in 0..3 {
            let col = if (r + c) % 2 == 0 { ink } else { second };
            let min = at + vec2(c as f32, r as f32) * px;
            p.rect_filled(Rect::from_min_size(min, Vec2::splat(px)), 0.0, col);
        }
    }
}

/// Waiting: the eight squares round a middle, one after the other.
pub fn waiting(ui: &mut Ui, still: bool) -> Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
    let t = if still { 0 } else { (ui.input(|i| i.time) / 0.2) as usize % 8 };
    const ROUND: [(f32, f32); 8] = [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (2.0, 1.0), (2.0, 2.0), (1.0, 2.0), (0.0, 2.0), (0.0, 1.0)];
    for (i, (x, y)) in ROUND.into_iter().enumerate() {
        let c = if i == t { PRESS.now() } else if (i + 1) % 8 == t { colour(sky::now().press_down) } else { RISE.now() };
        ui.painter().rect_filled(Rect::from_min_size(rect.min + vec2(x, y) * 8.0, Vec2::splat(6.0)), 0.0, c);
    }
    if !still {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    }
    r
}

/// The frame of a question that comes over a page.
pub fn over() -> egui::Frame {
    egui::Frame::new().fill(WELL.now()).stroke(Stroke::new(2.0, RISE)).inner_margin(24)
}

/// A line of code or an address to copy: in a hollow, whole.
pub fn code(ui: &mut Ui, text: &str) {
    egui::Frame::new().fill(WELL.now()).inner_margin(egui::Margin::symmetric(14, 10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add(egui::Label::new(RichText::new(text).monospace().size(13.5)).wrap());
    });
}

/// Words painted at a place, for what is drawn and not laid out.
pub fn words(p: &Painter, at: egui::Pos2, how: Align2, text: &str, size: f32, family: FontFamily, c: impl Into<Color32>) -> Rect {
    p.text(at, how, text, FontId::new(size, family), c.into())
}

/// The words cut to fit `wide`, with "…" where something is missing.
pub fn cut(p: &Painter, text: &str, size: f32, family: FontFamily, wide: f32) -> String {
    let long = |s: &str| p.layout_no_wrap(s.to_string(), FontId::new(size, family.clone()), Color32::WHITE).size().x;
    if long(text) <= wide {
        return text.to_string();
    }
    let all: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0, all.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let s: String = all[..mid].iter().collect::<String>().trim_end().to_string() + "…";
        if long(&s) <= wide { lo = mid } else { hi = mid - 1 }
    }
    if lo == 0 { String::new() } else { all[..lo].iter().collect::<String>().trim_end().to_string() + "…" }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Every letter of every language the app speaks is in its type, and no box stands for one: also what a maker of
    // that language types as a name. (Japanese, Korean and Chinese come from a font of the system, i18n::cjk_font.)
    #[test]
    fn every_word_has_its_letters() {
        let ctx = egui::Context::default();
        apply(&ctx);
        ctx.run_ui(Default::default(), |_| ()).textures_delta.clear();
        let mut lacks = std::collections::BTreeSet::new();
        for (code, words) in crate::i18n::all().filter(|(c, _)| !["ja", "ko", "zh-cn", "zh-tw"].contains(c)) {
            for c in words.iter().flat_map(|(k, v)| k.chars().chain(v.chars())).chain("„“«»‹›‘’–…·×→←".chars()).filter(|c| !c.is_control()).collect::<std::collections::BTreeSet<_>>() {
                for f in [FontFamily::Proportional, strong(), black(), FontFamily::Monospace, FontFamily::Name(SLIDE[0].into()), FontFamily::Name(SLIDE[1].into())] {
                    if !ctx.fonts_mut(|fonts| fonts.has_glyph(&FontId::new(15.0, f.clone()), c)) {
                        lacks.insert(format!("{code} {c:?} in {f:?}"));
                    }
                }
            }
        }
        assert!(lacks.is_empty(), "{lacks:?}");
    }
}
