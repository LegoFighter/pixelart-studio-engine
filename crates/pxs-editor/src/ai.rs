//! The maker's own AI (Claude, Codex, Cursor and others), which writes the game through the local MCP (mcp.rs): who it
//! is, what it is doing just now, said in one quiet line, and the page that connects it.
//!
//! An AI's own program starts this app a second time as a small bridge (bridge.rs), so that nothing has to be copied
//! anew when the Engine starts again, and no address and no key is ever shown to anybody.

use crate::app::{Editor, View};
use crate::head::{column, page};
use crate::i18n::tr;
use crate::sky::{self, colour};
use crate::theme::{self, black, bold, muted, strong};
use egui::{Align, Align2, FontId, Layout, Rect, Ui, UiBuilder, pos2, vec2};
use serde_json::{Map, Value};
use std::time::{Duration, Instant};

/// How long after its last word an AI still counts as at work, and after how long its silence is said.
const LATELY: Duration = Duration::from_secs(45);
const SILENT: Duration = Duration::from_secs(3 * 60);
/// From when on nothing is said of it at all.
const GONE: Duration = Duration::from_secs(60 * 60);

/// What an AI does with a tool, as far as its maker would say so.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum Doing {
    #[default]
    Nothing,
    Reads,
    Looks,
    /// it plays the game itself (playing.rs)
    Plays,
    Listens,
    /// it wrote a file of the game: the part's name, where it has one of its own ("lamp")
    Writes(String),
    /// it wrote on one of the pages: which
    Designs(String),
}

impl Doing {
    /// What a call of one of the local MCP's tools means.
    pub fn of(tool: &str, args: &Map<String, Value>) -> Doing {
        let text = |k: &str| args.get(k).and_then(Value::as_str).unwrap_or("");
        match tool {
            "guide" | "rules" | "game" | "read" | "log" | "examples" | "example" | "feedback" | "compare_game" | "itch" => Doing::Reads,
            "shot" | "look" => Doing::Looks,
            "play" => Doing::Plays,
            "listen" => Doing::Listens,
            "write" => {
                // (of several files at once the first one says it)
                let first = args.get("files").and_then(|f| f.get(0)?.get("path")?.as_str()).unwrap_or("");
                let stem = if text("path").is_empty() { first } else { text("path") }.rsplit('/').next().unwrap_or("").split('.').next().unwrap_or("").replace(['_', '-'], " ");
                let own = !matches!(stem.as_str(), "" | "main" | "game" | "init" | "util" | "utils" | "config");
                Doing::Writes(if own { stem } else { String::new() })
            }
            "design" if args.get("with").is_none_or(Value::is_null) => Doing::Reads,
            "design" => Doing::Designs(text("part").into()),
            _ => Doing::Nothing,
        }
    }
}

/// The last that was heard of an AI on this computer (mcp.rs writes it down with every call).
#[derive(Clone, Debug, Default)]
pub struct Heard {
    /// when its program last said anything at all, and when it last used a tool
    pub met: Option<Instant>,
    pub at: Option<Instant>,
    /// what its program calls itself ("claude-ai", "codex-mcp-client")
    pub client: String,
    pub doing: Doing,
    /// it waits for what the maker shows it
    pub listens: bool,
}

/// What a maker calls the program that speaks to the MCP.
pub fn known(client: &str) -> Option<&'static str> {
    let c = client.to_ascii_lowercase();
    [("claude", "Claude"), ("codex", "Codex"), ("cursor", "Cursor"), ("gemini", "Gemini"), ("windsurf", "Windsurf"), ("copilot", "Copilot")].into_iter().find(|(k, _)| c.contains(k)).map(|(_, n)| n)
}

/// The ways to connect one: the program's name, and what is to do.
const WAYS: [&str; 3] = ["Claude", "Cursor", "Claude Code, Codex"];

impl Editor {
    /// Whether an AI was ever connected on this computer.
    pub fn knows_an_ai(&self) -> bool {
        !self.prefs.ai.is_empty()
    }

    /// What its maker calls it at the beginning of a sentence.
    pub fn ai_name(&self) -> String {
        known(&self.prefs.ai).map_or_else(|| tr("Your AI"), String::from)
    }

    /// The same inside one ("Tell Claude", "Tell your AI").
    fn ai_told(&self) -> String {
        known(&self.prefs.ai).map_or_else(|| tr("your AI"), String::from)
    }

    /// While the page that connects one is there, an AI may come in, whatever was pressed on it: its program was told of
    /// the Engine before, or by hand. Whoever leaves the page and nobody came has let nobody in.
    fn open_for_one(&mut self) {
        if self.view == View::Connect {
            if !self.mcp.on() && self.mcp.error.is_none() {
                self.start_mcp();
                self.connect.open = true;
            }
        } else if std::mem::take(&mut self.connect.open) && !self.prefs.mcp {
            self.mcp.stop();
        }
    }

    /// Every frame: an AI has spoken for the first time, or another one than before: its name is kept, and the page
    /// that waited for it goes on.
    pub fn meet_the_ai(&mut self) {
        self.open_for_one();
        let h = self.mcp.heard();
        let (Some(at), client) = (h.met, if h.client.is_empty() { "ai" } else { h.client.as_str() }) else { return };
        // (the first one came while the page was open: from now on an AI is let in, also after the next start)
        if self.connect.open && !self.prefs.mcp {
            self.prefs.mcp = true;
            self.save_prefs();
        }
        if self.prefs.ai != client && (h.client != "" || self.prefs.ai.is_empty()) {
            self.prefs.ai = client.to_string();
            self.save_prefs();
        }
        if self.view == View::Connect && self.connect.since.is_some_and(|s| at > s) {
            self.connect.since = None;
            self.view = if self.game_open() { View::Play } else { View::Games };
        }
    }

    /// What it does or did last, as a sentence; none where nothing is known that is worth a word.
    pub fn ai_says(&self) -> Option<String> {
        let h = self.mcp.heard();
        let quiet = h.at?.elapsed();
        let named = |words: &str| tr(words).replace("{1}", &self.ai_name());
        if h.listens && quiet < LATELY * 2 {
            return Some(named("{1} is listening. Show it what you mean."));
        }
        if quiet > SILENT {
            return (quiet < GONE).then(|| {
                let n = quiet.as_secs() / 60;
                named("Nothing new from {1} for {2} minutes.").replace("{2}", &n.to_string())
            });
        }
        let now = quiet < LATELY;
        Some(match &h.doing {
            Doing::Writes(part) if part.is_empty() => named(if now { "{1} is working on your game." } else { "{1} changed your game." }),
            Doing::Writes(part) => named(if now { "{1} is working on this: {2}" } else { "{1} changed this: {2}" }).replace("{2}", part),
            Doing::Designs(part) => {
                let page = match part.as_str() {
                    "art" => tr("Art Direction"),
                    "mechanic" => tr("Core Mechanic"),
                    "story" => tr("Story"),
                    _ => return Some(named("{1} changed the slides.")),
                };
                named("{1} wrote on {2}.").replace("{2}", &page)
            }
            Doing::Reads if now => named("{1} is reading."),
            Doing::Looks if now => named("{1} is looking at your game."),
            Doing::Plays if now => named("{1} is playing your game."),
            _ => return None,
        })
    }

    /// The quiet line: what stands in the way first, then what the maker is to say, then what the AI does. `play`: it
    /// stands under the game.
    pub fn ai_line(&mut self, ui: &mut Ui, room: Rect, play: bool) {
        if self.only_look() {
            return self.ours_line(ui, room);
        }
        // (it changes by itself: a silence grows, a "now" becomes a "then")
        ui.ctx().request_repaint_after(Duration::from_secs(5));
        let mut ui = ui.new_child(UiBuilder::new().max_rect(room).id_salt("ai line").layout(Layout::left_to_right(Align::Center)));
        let ui = &mut ui;
        ui.spacing_mut().item_spacing.x = 14.0;
        let line = |ui: &mut Ui, words: String, less: f32| {
            let words = theme::cut(ui.painter(), &words, 15.0, egui::FontFamily::Proportional, ui.available_width() - less);
            ui.label(egui::RichText::new(words).size(15.0).color(theme::SECOND));
        };
        if play && self.newest.behind.is_some() {
            return line(ui, tr("The newest change does not run yet. Your AI can see why."), 0.0);
        }
        let listens = self.mcp.heard().listens;
        if play && !listens && self.notes.iter().any(|n| !n.read) {
            let say = tr("Look at what I marked in the game.");
            line(ui, tr("Now tell {1}: “{2}”").replace("{1}", &self.ai_told()).replace("{2}", &say), 90.0);
            if theme::link(ui, "Copy").clicked() {
                self.copy(ui, say);
            }
            return;
        }
        if let Some(words) = self.ai_says() {
            return line(ui, words, 0.0);
        }
        if !self.knows_an_ai() && theme::link(ui, "Connect your AI").clicked() {
            self.view = View::Connect;
        }
    }

    /// Copies words for the maker's AI, and says so.
    pub fn copy(&mut self, ui: &Ui, words: String) {
        ui.ctx().copy_text(words);
        self.say_once("Copied");
    }

    /// A sentence to give to the AI, large, with the button that copies it.
    pub fn sentence(&mut self, ui: &mut Ui, words: &str, size: f32) {
        let g = ui.painter().layout(words.to_string(), FontId::new(size, strong()), theme::INK.now(), ui.available_width().min(760.0));
        ui.add(egui::Label::new(g));
        ui.add_space(14.0);
        if theme::press(ui, "Copy").clicked() {
            self.copy(ui, words.to_string());
        }
    }

    // --- a game that is still empty

    /// Play of a game nobody has written anything of yet: a tall sky, and what to tell one's AI. From its first word
    /// for this game on, the sky says that the game is on its way.
    pub fn empty_view(&mut self, ui: &mut Ui, all: Rect) {
        let small = all.height() < 720.0;
        let (free, rest) = self.tall(ui, all, all.height() * if small { 0.46 } else { 0.52 });
        let (x, w) = column(rest, 860.0);
        let m = sky::now();
        let at_work = self.mcp.heard().at.is_some_and(|t| self.begun.is_none_or(|b| t > b));
        let head = if at_work { [tr("Your game appears"), tr("here.")] } else { [tr("Now tell"), tr("your AI.")] };
        let size = if small { 58.0 } else { 88.0 };
        let p = ui.painter();
        let first = p.layout_no_wrap(head[0].clone(), FontId::new(size, egui::FontFamily::Proportional), colour(m.ink));
        let second = theme::poster(p, &head[1], size, w, 1, colour(m.ink));
        let low = free.max.y - 10.0;
        p.galley(pos2(x, low - second.size().y - first.size().y * 0.92), first, colour(m.ink));
        p.galley(pos2(x, low - second.size().y), second, colour(m.ink));
        let name = self.project.as_ref().map(|p| p.name.clone()).unwrap_or_default();
        page(ui, rest.with_min_y(rest.min.y + if small { 10.0 } else { 26.0 }), 860.0, "tell", |ui| {
            if at_work {
                ui.horizontal(|ui| {
                    theme::waiting(ui, self.show.paused);
                    let words = self.ai_says().unwrap_or_else(|| tr("{1} has opened the game.").replace("{1}", &self.ai_name()));
                    ui.label(egui::RichText::new(words).size(17.0));
                });
                return;
            }
            let words = match crate::newgame::own_idea(&self.work.files) {
                true => tr("Open my game “{1}” in the pixelart.studio Engine. I have an idea for it."),
                false => tr("Open my game “{1}” in the pixelart.studio Engine. Ask me how it should look, then build a first small step of it."),
            }
            .replace("{1}", &name);
            self.sentence(ui, &words, if small { 21.0 } else { 26.0 });
            ui.add_space(if small { 10.0 } else { 26.0 });
            ui.horizontal(|ui| {
                theme::waiting(ui, self.show.paused);
                ui.label(muted("Waiting for your AI to open the game. Then this page goes on by itself."));
            });
            if theme::link(ui, if self.knows_an_ai() { "Connect another AI" } else { "Connect your AI" }).clicked() {
                self.view = View::Connect;
            }
        });
    }

    // --- the page that connects one

    pub fn connect_view(&mut self, ui: &mut Ui, all: Rect) {
        let rest = self.low(ui, all);
        if self.connect.since.is_none() {
            self.connect.since = Some(Instant::now());
        }
        page(ui, rest, 720.0, "connect", |ui| {
            ui.add_space(if rest.height() < 600.0 { 12.0 } else { 34.0 });
            theme::headline(ui, "Connect your AI", if rest.height() < 600.0 { 40.0 } else { 56.0 });
            ui.label(egui::RichText::new(tr("Once. Then you just talk to it.")).size(17.0));
            ui.add_space(18.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (i, name) in WAYS.iter().enumerate() {
                    if tab(ui, name, self.connect.way == i).clicked() {
                        self.connect.way = i;
                    }
                }
            });
            ui.add_space(20.0);
            match self.connect.way {
                0 => {
                    step(ui, 1, "Press this button. The Claude app opens and asks whether it may add the Engine.");
                    self.under_step(ui, |e, ui| {
                        if theme::press(ui, "Open Claude").clicked() {
                            e.open_claude();
                        }
                        if e.connect.no_claude {
                            ui.label(tr("Nothing opened? Then the Claude app is not on this computer yet."));
                            if theme::link(ui, "Get the Claude app").clicked() {
                                crate::bridge::web("https://claude.com/download");
                            }
                        }
                    });
                    step(ui, 2, "Say yes there.");
                }
                1 => {
                    step(ui, 1, "Press this button. Cursor opens and asks whether it may add the Engine.");
                    self.under_step(ui, |e, ui| {
                        if theme::press(ui, "Open Cursor").clicked() {
                            e.set_mcp(true);
                            crate::bridge::web(&crate::bridge::cursor_link());
                        }
                    });
                    step(ui, 2, "Say yes there.");
                }
                _ => {
                    for (i, (words, line)) in [("Claude Code: paste this line into the terminal.", crate::bridge::claude_line()), ("Codex: paste this one.", crate::bridge::codex_line())].into_iter().enumerate() {
                        ui.push_id(i, |ui| {
                            ui.label(bold(words, 16.0));
                            theme::code(ui, &line);
                            if theme::gold(ui, "Copy").clicked() {
                                self.set_mcp(true);
                                self.copy(ui, line);
                            }
                            ui.add_space(14.0);
                        });
                    }
                }
            }
            if let Some(e) = self.mcp.error.clone() {
                ui.label(egui::RichText::new(e).color(theme::BAD));
            }
            ui.add_space(16.0);
            if self.mcp.on() {
                ui.horizontal(|ui| {
                    theme::waiting(ui, self.show.paused);
                    ui.label(muted("Waiting for your AI. As soon as it has said hello, this page goes on by itself."));
                });
            }
            if theme::link(ui, "Not now").clicked() {
                self.connect.since = None;
                self.view = if self.game_open() { View::Play } else { View::Games };
            }
        });
    }

    fn under_step(&mut self, ui: &mut Ui, f: impl FnOnce(&mut Editor, &mut Ui)) {
        ui.horizontal(|ui| {
            ui.add_space(STEP);
            ui.vertical(|ui| f(self, ui));
        });
        ui.add_space(14.0);
    }

    /// Hands the Claude app a small file that says how it finds the Engine: it asks its owner, and that is all.
    fn open_claude(&mut self) {
        self.set_mcp(true);
        match crate::bridge::bundle(&crate::app::data_dir()) {
            Ok(path) => {
                self.connect.no_claude = true;
                crate::bridge::open(&path);
            }
            Err(e) => self.error = Some(e),
        }
    }
}

/// The page that connects an AI.
#[derive(Default)]
pub struct Connect {
    way: usize,
    /// since when it waits for one
    pub since: Option<Instant>,
    /// it let the AI's programs in by itself, and takes that back when it closes
    open: bool,
    /// the Claude app was asked for: what to do where there is none is said from then on
    no_claude: bool,
}

/// How far a step's words stand from its number.
const STEP: f32 = 44.0;

fn step(ui: &mut Ui, n: usize, words: &str) {
    let g = ui.painter().layout(tr(words), FontId::proportional(17.0), theme::INK.now(), ui.available_width() - STEP);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y.max(30.0) + 8.0), egui::Sense::hover());
    ui.painter().text(rect.min + vec2(0.0, -4.0), Align2::LEFT_TOP, n.to_string(), FontId::new(26.0, black()), theme::PRESS.now());
    let text = Rect::from_min_size(rect.min + vec2(STEP, 2.0), g.size());
    ui.put(text, egui::Label::new(g).selectable(false));
}

/// One of a few things to choose from: the chosen one stands on a block.
pub fn tab(ui: &mut Ui, words: &str, on: bool) -> egui::Response {
    let g = ui.painter().layout_no_wrap(tr(words), FontId::new(15.0, strong()), egui::Color32::PLACEHOLDER);
    let (rect, r) = ui.allocate_exact_size(g.size() + vec2(24.0, 16.0), egui::Sense::click());
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, tr(words)));
    let over = r.hovered() || r.has_focus();
    ui.painter().rect_filled(rect, 0.0, if on { theme::INK.now() } else if over { theme::LIFT.now() } else { theme::RISE.now() });
    ui.painter().galley(rect.center() - g.size() / 2.0, g, if on { theme::PRESS_INK.now() } else { theme::INK.now() });
    theme::ring(ui.painter(), &r, rect, theme::INK.now());
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::builds::tests::{app, world};
    use egui_kittest::kittest::Queryable;

    // The quiet line says what is known and no more: what the AI does while it does it, in the past once it is over, how
    // long it has been silent, and after an hour nothing. What the maker marked and it has not read stands before that,
    // and a change that does not run before everything.
    #[test]
    fn the_line_says_what_is_known() {
        let f = world();
        let mut h = app(&f);
        h.state_mut().prefs.ai = "claude-ai".into();
        h.state_mut().start_mcp();
        h.state_mut().view = View::ArtDirection;
        h.run_steps(2);
        assert_eq!(h.state().ai_says(), None, "something is said of an AI that never did anything");
        let ago = |s: u64| Instant::now().checked_sub(Duration::from_secs(s));
        let lamp = || Doing::Writes("lamp".into());
        for (doing, quiet, listens, words) in [
            (lamp(), 5, false, Some("Claude is working on this: lamp")),
            (Doing::of("write", serde_json::json!({ "path": "scripts/main.lua" }).as_object().unwrap()), 5, false, Some("Claude is working on your game.")),
            (lamp(), 90, false, Some("Claude changed this: lamp")),
            (Doing::of("write", serde_json::json!({ "files": [{ "path": "scripts/tide_mill.lua", "text": "" }, { "path": "game.json", "text": "{}" }] }).as_object().unwrap()), 5, false, Some("Claude is working on this: tide mill")),
            (Doing::Looks, 5, false, Some("Claude is looking at your game.")),
            (Doing::Looks, 90, false, None),
            (Doing::of("play", &Map::new()), 5, false, Some("Claude is playing your game.")),
            (Doing::Plays, 90, false, None),
            (Doing::Designs("art".into()), 5, false, Some("Claude wrote on Art Direction.")),
            (Doing::Listens, 30, true, Some("Claude is listening. Show it what you mean.")),
            (lamp(), 7 * 60 + 5, false, Some("Nothing new from Claude for 7 minutes.")),
            (lamp(), 61 * 60, false, None),
        ] {
            let Some(at) = ago(quiet) else { continue };
            h.state().mcp.hear(Heard { met: Some(at), at: Some(at), client: "claude-ai".into(), doing, listens });
            h.run_steps(1);
            assert_eq!(h.state().ai_says().as_deref(), words);
            assert!(words.is_none_or(|w| h.query_by_label(w).is_some()), "{words:?} is not on the page");
        }
    }
}
