//! The pixelart.studio Engine: the desktop app.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod ai;
mod app;
mod bridge;
mod builds;
mod clip;
#[cfg(test)]
mod deck_tests;
mod decks;
mod design_tool;
mod exporting;
mod files;
mod gear;
mod head;
mod help;
mod i18n;
mod howsnew;
mod icon;
mod itch;
mod jobs;
mod leaving;
mod link;
mod mcp;
mod newgame;
mod ours;
mod play;
mod playing;
mod plugins;
mod preview;
mod raster;
mod savefile;
mod scene;
mod scriptmap;
mod share;
mod sky;
mod slide;
mod starter;
mod takeout;
#[cfg(test)]
mod stub;
mod theme;
mod together;
#[cfg(test)]
mod tour;
mod versions;
mod views;
mod wall;

use app::{Editor, View};

impl eframe::App for Editor {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = &ui.ctx().clone();
        theme::keep_time(ctx);
        self.fit_the_screen(ctx);
        self.take(ctx);
        self.take_drops(ctx);
        self.settle_decks();
        // (paused stays paused, the next time as well)
        if self.show.paused != self.prefs.still {
            self.prefs.still = self.show.paused;
            self.save_prefs();
        }
        self.close_window(ctx);
        self.frames += 1;
        // (a page of a game without one that is open or on its way: to the games there are)
        if self.view.of_a_game() && !self.game_open() && self.work.project.is_empty() && self.files.wanted.is_none() && !self.waits_for_a_link() {
            self.view = View::Games;
        }
        if self.view != View::Games {
            self.wall.left();
        }
        // (Play was pressed before every sheet of the game was here; PXS_AUTOPLAY: for pictures)
        if self.autoplay && self.game_open() && self.work.loaded && self.missing_sheets() == 0 {
            self.autoplay = false;
            self.view = View::Play;
            self.start_play();
        }
        // (the sound output wakes with the Play page, before the game's first sound, and sleeps again after it)
        if self.game_open() && (self.view == View::Play || self.autoplay) {
            self.speaker();
            // (a test has the gamepads it brings, not those of the computer it runs on)
            self.pads.get_or_insert_with(|| if cfg!(test) { pxs_pad::Pads::from(Vec::new) } else { pxs_pad::Pads::open() });
        } else if self.play.is_none() {
            (self.speaker, self.pads) = (None, None);
        }
        // (away from the page a game does not run on unseen)
        if self.view != View::Play {
            self.wants_cover = false;
            self.end_showing();
            if let Some(p) = self.play.as_mut().filter(|p| !p.rt.paused()) {
                p.left = true; // (it goes on when the maker comes back)
                if let Err(e) = p.pause(true) {
                    self.console.push(e);
                }
            }
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) && self.game_open() {
            self.save();
        }
        self.title_seen = false;
        let typed = std::mem::take(&mut self.typing_game);
        let whole = self.full_deck(ctx);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::GROUND.now())).show(ui, |ui| {
            let all = ui.max_rect();
            if self.view.of_a_game() && !self.game_open() {
                return self.coming(ui, all);
            }
            match self.view {
                View::Games => self.wall_view(ui, all),
                View::New => self.new_view(ui, all),
                View::Connect => self.connect_view(ui, all),
                View::SignIn => self.signin_view(ui, all),
                View::Play => self.play_view(ui, all),
                View::ArtDirection | View::CoreMechanic | View::Story => {
                    let page = self.view.slides().expect("a page of slides");
                    // (in full screen nothing else is there)
                    let rest = if whole { all } else { self.low(ui, all) };
                    let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(rest).id_salt("deck"));
                    self.deck_view(ui, page);
                }
                View::Share => self.share_view(ui, all),
                View::Settings => self.settings_view(ui, all),
                View::Assets => self.inside(ui, all, |e, ui| e.assets_view(ui)),
                View::Scripts => self.inside(ui, all, |e, ui| e.scripts_view(ui)),
                View::Export => self.inside(ui, all, |e, ui| e.export_view(ui)),
                View::Store => self.inside(ui, all, |e, ui| e.store_view(ui)),
                View::Log => self.inside(ui, all, |e, ui| e.log_view(ui)),
                View::Help => self.inside(ui, all, |e, ui| e.help_view(ui)),
            }
        });
        // (the title left with the page it stood on; game.json, once the maker is done typing in it)
        if !self.title_seen && self.title_edit.is_some() {
            self.title_done(true);
        }
        if typed && !self.typing_game {
            self.sync_game();
        }
        self.said_line(ctx);
        self.over_the_page(ctx, frame);
    }
}

/// How long a word in passing stays.
const SAID: std::time::Duration = std::time::Duration::from_secs(5);

impl Editor {
    /// On a large window everything is larger, not lost in the middle of it: in two steps, by the size it has in the
    /// system's own measure. (What the maker chose with the keys, Ctrl and + or -, stays until the window reaches
    /// another step.)
    fn fit_the_screen(&mut self, ctx: &egui::Context) {
        let size = ctx.content_rect().size() * ctx.zoom_factor();
        let step = if size.x >= 2300.0 && size.y >= 1240.0 { 1.5 } else if size.x >= 1800.0 && size.y >= 960.0 { 1.25 } else { 1.0 };
        if self.step != step {
            self.step = step;
            ctx.set_zoom_factor(step);
        }
    }

    /// A game is on its way from pixelart.studio: its place, under the sky, until its name is known.
    fn coming(&mut self, ui: &mut egui::Ui, all: egui::Rect) {
        let rest = self.low(ui, all);
        let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(rest.center(), egui::Vec2::splat(22.0))));
        theme::waiting(ui, self.show.paused);
    }

    /// What is said in passing: over the foot of the page, where it moves nothing. What went wrong stays until it is
    /// closed, the rest goes by itself; and the question of a file that was changed on both sides stands there too.
    fn said_line(&mut self, ctx: &egui::Context) {
        let words = self.error.clone().unwrap_or_else(|| self.status.clone());
        if self.error.is_none() && !self.status.is_empty() {
            let since = match &self.said {
                Some((w, since)) if *w == self.status => *since,
                _ => self.said.insert((self.status.clone(), std::time::Instant::now())).1,
            };
            match SAID.checked_sub(since.elapsed()) {
                Some(left) => ctx.request_repaint_after(left),
                None => {
                    self.status.clear();
                    self.said = None;
                }
            }
        }
        let clash = self.both_changed();
        if words.is_empty() && !clash {
            return;
        }
        let wide = (ctx.content_rect().width() - 2.0 * head::SIDE).min(760.0);
        egui::Area::new(egui::Id::unique("said")).order(egui::Order::Foreground).anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -(play::FOOT + 12.0))).show(ctx, |ui| {
            ui.set_max_width(wide);
            theme::over().inner_margin(egui::Margin::symmetric(18, 10)).show(ui, |ui| {
                if clash {
                    self.both_changed_bar(ui);
                }
                if words.is_empty() {
                    return;
                }
                ui.horizontal_wrapped(|ui| {
                    let bad = self.error.is_some();
                    let ink = if bad { theme::BAD } else { theme::INK };
                    ui.label(egui::RichText::new(&words).color(ink));
                    // (a save file was written: where it is)
                    if let Some((_, path)) = self.files.shown.as_ref().filter(|(w, _)| *w == words)
                        && theme::link(ui, "Show in folder").clicked()
                    {
                        savefile::show_in_folder(path);
                    }
                    if bad && theme::link(ui, "Close").clicked() {
                        self.error = None;
                    }
                });
            });
        });
    }

    /// The windows and questions that come over whichever page is there.
    fn over_the_page(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.file_windows(ctx);
        self.both_sides(ctx);
        self.takeout_window(ctx);
        self.leaving_window(ctx);
        // (the system's file chooser is opened here, where the window is known)
        if let Some(save) = self.files.choose.take() {
            self.choose(save, frame);
        }
        // (the question before a plugin is installed, and the folder one is loaded from: over every page)
        self.plugin_windows(ctx);
        if std::mem::take(&mut self.plugins.choose) {
            self.choose_plugin_folder(frame);
        }
        // PXS_SHOT=<file.png>: a picture of the window after some frames, then close (store pages, the site); it says how
        // long the start took and what a frame costs the processor on average
        if let Some((path, at)) = self.shot.clone() {
            let since = BEGAN.get().map_or(0, |b| b.elapsed().as_millis());
            self.shot_work += frame.info().cpu_usage.unwrap_or(0.0);
            if self.frames == 1 {
                eprintln!("first frame {since} ms after the start");
            }
            if self.frames == at {
                eprintln!("{at} frames in {since} ms, {:.2} ms of work each", self.shot_work * 1000.0 / at as f32);
                let c = ctx.clone();
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                    let [w, h] = img.resolution();
                    let rgba: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
                    let png = pxs_runtime::sheet::Image { w: w as u32, h: h as u32, rgba }.to_png();
                    let _ = std::fs::write(&path, png);
                    c.send_viewport_cmd(egui::ViewportCommand::Close);
                    c.request_repaint();
                })));
            }
            ctx.request_repaint();
        }
    }
}

/// The app's data folder, where another than the usual one is named: PXS_DATA_DIR, or a test's own (nothing of the
/// person at this machine is read or written then).
fn own_dir() -> Option<std::path::PathBuf> {
    #[cfg(test)]
    if let Some(d) = TEST_DIR.with_borrow(Clone::clone) {
        return Some(d);
    }
    std::env::var_os("PXS_DATA_DIR").map(Into::into)
}

/// Whether the keys are kept in a file of the data folder without asking this machine's keychain: in a test with a
/// data folder of its own.
fn own_secrets() -> bool {
    #[cfg(test)]
    return TEST_DIR.with_borrow(Option::is_some);
    #[cfg(not(test))]
    false
}

#[cfg(test)]
thread_local! {
    static TEST_DIR: std::cell::RefCell<Option<std::path::PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// The least size of the window: the five words fit beside a game's name, and every page into its room.
const MIN_W: f32 = 960.0;
const MIN_H: f32 = 600.0;

const HELP: &str = "\
The pixelart.studio Engine: your own AI writes a game, this window plays it.

  pixelart-studio-engine                  opens the window
  pixelart-studio-engine <file.pxge>      opens a game in it
  pixelart-studio-engine --mcp            for an AI: an MCP server on standard input and output, for the window that is
                                          open. The window's first page has the line that connects your AI.
  pixelart-studio-engine --version";

static BEGAN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

fn main() -> eframe::Result {
    let _ = BEGAN.set(std::time::Instant::now());
    // (the icon as a PNG for a desktop entry: the Linux package and `--install` write it)
    if let Some(i) = std::env::args().position(|a| a == "--write-icon") {
        let path = std::env::args().nth(i + 1).expect("--write-icon <file.png>");
        let png = pxs_runtime::sheet::Image { w: 256, h: 256, rgba: icon::rgba(256) }.to_png();
        std::fs::write(&path, png).unwrap_or_else(|e| panic!("{path}: {e}"));
        return Ok(());
    }
    if std::env::args().any(|a| a == "--version") {
        println!("{} {}", pxs_api::PRODUCT, pxs_api::VERSION);
        return Ok(());
    }
    // (another word with two dashes is a slip, or somebody who looks what there is: no window for that)
    if let Some(what) = std::env::args().skip(1).find(|a| a == "-h" || a.starts_with("--") && a != "--mcp") {
        println!("{HELP}");
        std::process::exit(if matches!(what.as_str(), "--help" | "-h") { 0 } else { 2 });
    }
    // (the maker's AI starts this same program to reach the one that is open: bridge.rs)
    if let Some(i) = std::env::args().position(|a| a == "--mcp") {
        bridge::run(&std::env::args_os().nth(i + 1).map_or_else(app::data_dir, Into::into));
        return Ok(());
    }
    // a project or a save file to open (link.rs): the app that runs already takes it, else this one starts with it
    let wanted = std::env::args_os().skip(1).find_map(|a| link::wanted(&a));
    let running = link::alone(&app::data_dir());
    if let (None, Some(what)) = (&running, &wanted) {
        if link::hand_over(&app::data_dir(), what) {
            return Ok(());
        }
    }
    // PXS_WINDOW=<w>x<h>: the window's first size (pictures of a narrow window); never below the least size
    let size = std::env::var("PXS_WINDOW")
        .ok()
        .and_then(|v| v.split_once('x').and_then(|(w, h)| Some([w.parse::<f32>().ok()?.max(MIN_W), h.parse::<f32>().ok()?.max(MIN_H)])))
        .unwrap_or([1360.0, 860.0]);
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(pxs_api::PRODUCT)
            .with_app_id("studio.pixelart.engine")
            .with_icon(std::sync::Arc::new(icon::window(256)))
            .with_inner_size(size)
            .with_min_inner_size([MIN_W, MIN_H]),
        ..Default::default()
    };
    eframe::run_native("pixelart.studio Engine", opts, Box::new(|cc| Ok(Box::new(Editor::new(cc, wanted, running)))))
}
