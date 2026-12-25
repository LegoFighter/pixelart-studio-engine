//! Leaving the open game for something else: another project of the list, a save file (chosen, dropped, named by a
//! second a link of a web page, "Disconnect", the window's own close. Every one of these ways goes through
//! `Editor::go`, which asks first where something of the open game is saved nowhere: "Save", "Discard" or "Stay".
//! After "Save" it goes on once everything is saved; where that fails, the question is there again.

use crate::app::{Editor, View, Work};
use crate::i18n::tr;
use crate::theme::{self, bold, gold, muted, plain};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// How many files the question names.
const NAMED: usize = 5;

/// How long the window that closes waits at most for a save file that is being written.
const CLOSING: Duration = Duration::from_secs(3);

/// Where the maker goes from the open game.
#[derive(Clone, Debug)]
pub enum Way {
    /// a project of the list
    Project(String),
    /// a new game, begun with these cards (newgame.rs)
    New(crate::newgame::Drawn),
    /// a project a link names (link.rs: any web page can open one)
    Linked(String),
    /// a save file; `alone`: whatever project it names
    File { path: PathBuf, alone: bool },
    /// one of our own games: its id, and its save file as the server gave it (ours.rs)
    Ours(String, std::sync::Arc<Vec<u8>>),
    /// nowhere: the account is let go, and its game with it
    SignOut,
    /// nowhere: the window closes
    Close,
}

/// The way that waits for the maker's word, or (`saving`) for the open game to be saved.
pub struct Leaving {
    pub way: Way,
    pub saving: bool,
}

impl Editor {
    /// Goes this way: at once where all of the open game is saved, else the maker is asked.
    pub fn go(&mut self, way: Way) {
        // (a save on its way is waited for: what it saves is no question any more)
        let saving = self.saving_now() || self.leaving.as_ref().is_some_and(|l| l.saving);
        if self.unsaved().is_empty() {
            self.leaving = None;
            self.leave_for(way);
        } else {
            self.leaving = Some(Leaving { way, saving });
        }
    }

    fn leave_for(&mut self, way: Way) {
        match way {
            Way::Project(id) => self.open_project(id),
            Way::New(drawn) => self.make_game(drawn),
            Way::Linked(id) => {
                self.leave();
                self.project = None; // (the fresh list opens it: it may have been made since)
                self.work = Work::default();
                self.open_linked(id);
                self.view = View::Play;
            }
            Way::File { path, alone } => self.open_file_now(path, alone),
            Way::Ours(id, save) => self.open_ours_now(&id, &save),
            Way::SignOut => self.sign_out(),
            Way::Close => self.closes = Some(Instant::now()),
        }
    }

    /// The files of the open game whose changes are kept nowhere: neither in the cloud save nor in the game's save
    /// file. What the Engine itself wrote into them does not count (the assets and the name in game.json, a new game's
    /// empty script), nor what lies in the save file the game was opened from as it is.
    pub fn unsaved(&self) -> Vec<String> {
        let w = &self.work;
        let own = |p: &String| {
            let Some(d) = w.files.get(p) else { return true };
            if w.laid.get(p) == Some(d) {
                return false;
            }
            if self.file_only() {
                return true;
            }
            match p.as_str() {
                "game.json" => {
                    let new = serde_json::to_vec(&crate::starter::game("")).unwrap_or_default();
                    let was = crate::builds::by_hand(if w.cloud_game.is_empty() { &new } else { &w.cloud_game });
                    crate::builds::by_hand(d) != was || self.name_in_game().is_some_and(|n| n != w.named)
                }
                "scripts/main.lua" => w.server.contains_key(p) || !crate::starter::empty(d),
                _ => true,
            }
        };
        let mut out: Vec<String> = w.dirty.iter().filter(|p| own(p)).cloned().collect();
        // (and what was taken out of it, which a save would carry on)
        out.extend(w.taken.iter().chain(&w.delete).cloned());
        out
    }

    /// Whether a save of the open game is under way, or waits for a word of the maker's.
    pub fn saving_now(&self) -> bool {
        self.work.saving || self.work.with.ask.is_some() || self.files.writing || self.files.to.is_some() || self.files.ask.is_some() || self.files.send || self.files.save_to.is_some() || self.file.as_ref().is_some_and(|f| f.wanted)
    }

    /// Every frame: once the open game is saved, the way that waited for it is gone. Saved only in part (no network,
    /// a file changed elsewhere, a "Cancel"), the question is there again.
    pub fn leave_once_saved(&mut self) {
        if self.leaving.as_ref().is_none_or(|l| !l.saving) || self.saving_now() {
            return;
        }
        let Some(l) = self.leaving.take() else { return };
        self.go(l.way);
    }

    /// Every frame: a window that is to close goes the same way as every other. It stays while the question is open, and
    /// closes by itself once everything is saved or let go of.
    pub fn close_window(&mut self, ctx: &egui::Context) {
        let asked = ctx.input(|i| i.viewport().close_requested());
        if asked && self.closes.is_none() {
            self.go(Way::Close);
        }
        match self.closes {
            Some(since) if self.files.writing && since.elapsed() < CLOSING => ctx.request_repaint_after(Duration::from_millis(50)),
            Some(_) if asked => return,
            Some(_) => return ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            None => {}
        }
        if asked {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
    }

    /// The question, over every page.
    pub fn leaving_window(&mut self, ctx: &egui::Context) {
        let Some(l) = &self.leaving else { return };
        // (the questions of a save come first)
        if self.files.ask.is_some() || self.files.send || self.files.save_to.is_some() || self.work.with.ask.is_some() {
            return;
        }
        let (saving, linked) = (l.saving, matches!(l.way, Way::Linked(_)));
        let mut files = self.unsaved();
        let more = files.len() > NAMED;
        files.truncate(NAMED);
        let files = files.join(", ") + if more { " …" } else { "" };
        let name = self.project.as_ref().map(|p| p.name.clone()).unwrap_or_default();
        let (mut save, mut discard, mut stay) = (false, false, false);
        egui::Modal::new(egui::Id::unique("leaving")).frame(theme::over()).show(ctx, |ui| {
            ui.set_width(520.0);
            ui.label(bold("Save your changes first?", 18.0));
            if linked {
                ui.label(tr("A link wants to open something else here."));
            }
            ui.label(tr(&format!("{name} has changes that are saved nowhere yet: {files}")));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if saving {
                    theme::waiting(ui, self.show.paused);
                    ui.label(muted("Saving…"));
                } else {
                    save = gold(ui, "Save").clicked();
                }
                discard = plain(ui, "Discard").on_hover_text(tr("What you discard is gone for good.")).clicked();
                stay = plain(ui, "Stay").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape));
            });
        });
        if stay {
            self.leaving = None;
        } else if discard {
            if let Some(l) = self.leaving.take() {
                self.leave_for(l.way);
            }
        } else if save {
            if let Some(l) = &mut self.leaving {
                l.saving = true;
            }
            self.save();
        }
    }
}

// Against a server of the test's own and a data folder of the test's own (builds.rs).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Msg;
    use crate::builds::tests::{app, until, world, Fake, Harness};
    use crate::link::Wanted;
    use egui_kittest::kittest::Queryable;

    const MINE: &[u8] = b"-- mine\nfunction init() end\n";

    /// A save file of a game that is nobody's project.
    fn venus(f: &Fake) -> PathBuf {
        let files = std::collections::BTreeMap::from([("game.json".to_string(), br#"{"name":"Venus","width":64,"height":32}"#.to_vec()), ("scripts/main.lua".to_string(), b"-- venus\n".to_vec())]);
        let header = pxs_pxge::Header { engine: pxs_api::VERSION.into(), name: "Venus".into(), created: 1_800_000_000, saved: 1_800_000_000, ..Default::default() };
        let path = f.dir.join("files").join("Venus.pxge");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        pxs_pxge::write_file(&path, &pxs_pxge::write(&pxs_pxge::Game { header, picture: vec![], clip: vec![], files }).unwrap()).unwrap();
        path
    }

    fn asked(h: &Harness) -> bool {
        h.query_by_label("Save your changes first?").is_some()
    }

    /// Presses a button of the question (another "Save" stands in the header).
    fn press(h: &mut Harness, label: &str) {
        h.query_all_by_label(label).last().unwrap_or_else(|| panic!("no “{label}”")).click();
        h.run_steps(3);
    }

    fn change(h: &mut Harness) {
        h.state_mut().set_file("scripts/main.lua", MINE.to_vec());
        h.state_mut().open_script("scripts/main.lua".into());
        h.run_steps(2);
    }

    fn linked(h: &mut Harness, to: Wanted) {
        h.state().jobs.sender().0.send(Msg::Linked(to)).unwrap();
        h.run_steps(3);
    }

    // Every way out of a game with something unsaved asks the same question, and "Stay" leaves everything as it was.
    #[test]
    fn every_way_out_of_an_unsaved_game_asks_first() {
        let f = world();
        let path = venus(&f);
        let mut h = app(&f);
        change(&mut h);
        let ways: Vec<(&str, Box<dyn Fn(&mut Harness)>)> = vec![
            ("the wall", Box::new(|h| {
                h.state_mut().view = View::Games;
                h.run_steps(3);
                h.query_all_by_label_contains("Sun").next().expect("the tile").click_accesskit();
            })),
            ("a link", Box::new(|h| linked(h, crate::link::wanted("pixelart-engine://open/000000000000".as_ref()).unwrap()))),
            ("a second start with a file", { let p = path.clone(); Box::new(move |h| linked(h, Wanted::File(p.clone()))) }),
            ("the file chooser", { let p = path.clone(); Box::new(move |h| h.state_mut().picked(false, Some(p.clone()), false)) }),
            ("a new game", Box::new(move |h| h.state_mut().go(Way::New(Default::default())))),
            ("signing out", Box::new(|h| {
                h.state_mut().view = View::Settings;
                h.run_steps(3);
                h.get_by_label("Sign out").click_accesskit();
            })),
        ];
        for (name, way) in ways {
            way(&mut h);
            h.run_steps(3);
            assert!(asked(&h), "{name}: nothing is asked");
            assert!(h.query_by_label("Moon has changes that are saved nowhere yet: scripts/main.lua").is_some(), "{name}");
            assert_eq!(h.query_by_label("A link wants to open something else here.").is_some(), name == "a link", "{name}");
            press(&mut h, "Stay");
            let e = h.state();
            assert!(!asked(&h) && e.leaving.is_none() && e.signed_in() && e.file.is_none(), "{name}");
            assert_eq!((e.project.as_ref().unwrap().id.as_str(), e.work.files["scripts/main.lua"].as_slice()), ("moon", MINE), "{name}");
        }
        assert_eq!(f.w.lock().unwrap().files[&("moon".to_string(), "scripts/main.lua".to_string())], b"-- moon\nfunction init() end\n", "nothing was sent");
    }

    // The window's own close asks as well: "Stay" keeps it open, "Discard" closes it, and with nothing unsaved it closes
    // at once.
    #[test]
    fn closing_the_window_asks_first() {
        let f = world();
        let mut h = app(&f);
        let sent = |h: &Harness, c: egui::ViewportCommand| h.output().viewport_output.values().any(|v| v.commands.contains(&c));
        let close = |h: &mut Harness| {
            h.input_mut().viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
            h.step();
            h.input_mut().viewports.entry(egui::ViewportId::ROOT).or_default().events.clear();
        };
        change(&mut h);
        close(&mut h);
        assert!(sent(&h, egui::ViewportCommand::CancelClose), "the window closes over what is unsaved");
        h.run_steps(2);
        assert!(asked(&h));
        press(&mut h, "Stay");
        assert!(h.state().closes.is_none() && h.state().work.files["scripts/main.lua"] == MINE);
        close(&mut h);
        h.run_steps(2);
        h.query_all_by_label("Discard").last().unwrap().click();
        let mut closed = false;
        for _ in 0..5 {
            h.step();
            closed |= sent(&h, egui::ViewportCommand::Close);
        }
        assert!(closed, "the window never closes");
        drop(h);
        let mut h = app(&f);
        close(&mut h);
        assert!(!sent(&h, egui::ViewportCommand::CancelClose) && h.state().leaving.is_none());
    }

    // "Save" goes on once the cloud save has it, "Discard" at once; where saving fails, the question is there again.
    #[test]
    fn save_goes_on_when_it_is_saved_and_discard_at_once() {
        let f = world();
        let mut h = app(&f);
        change(&mut h);
        h.state_mut().go(Way::Project("sun".into()));
        h.run_steps(3);
        press(&mut h, "Save");
        until(&mut h, "the other game", |e| e.work.loaded && e.work.project == "sun");
        assert_eq!(f.w.lock().unwrap().files[&("moon".to_string(), "scripts/main.lua".to_string())], MINE);
        // (nothing unsaved: nothing is asked)
        h.state_mut().view = View::Games;
        h.run_steps(3);
        h.query_all_by_label_contains("Moon").next().unwrap().click_accesskit();
        h.run_steps(3);
        assert!(!asked(&h) && h.state().work.project == "moon");
        until(&mut h, "the first game", |e| e.work.loaded && e.project.is_some() && e.missing_sheets() == 0);

        // without a network the save fails, and the game is not left
        h.state_mut().set_file("scripts/main.lua", b"-- mine again\n".to_vec());
        let there = h.state().client.clone();
        let dead = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        h.state_mut().client = pxs_api::Client::new(&format!("http://{dead}"), Some("pxs_test".into()));
        h.state_mut().go(Way::Project("sun".into()));
        h.run_steps(3);
        press(&mut h, "Save");
        until(&mut h, "it could not be saved", |e| e.error.is_some());
        h.run_steps(3);
        assert!(asked(&h) && h.state().work.project == "moon" && h.state().work.files["scripts/main.lua"] == b"-- mine again\n");
        h.state_mut().client = there;
        press(&mut h, "Discard");
        until(&mut h, "the other game", |e| e.work.loaded && e.work.project == "sun");
        assert_eq!(f.w.lock().unwrap().files[&("moon".to_string(), "scripts/main.lua".to_string())], MINE, "discarded");
    }

    // A game in its file alone: a link asks too, "Save" writes the file first; what only the Engine wrote is no
    // question, nor is the project that is open already.
    #[test]
    fn a_link_leaves_a_game_in_its_file_only_after_the_question() {
        let f = world();
        let path = venus(&f);
        let mut h = app(&f);
        h.state_mut().open_file(path.clone());
        h.run_steps(3);
        assert!(h.state().file_only() && h.state().unsaved().is_empty());
        change(&mut h);
        f.w.lock().unwrap().projects.push(("aaaaaaaaaaaa".into(), "Mars".into(), true, vec![]));
        let link = || crate::link::wanted("pixelart-engine://open/aaaaaaaaaaaa".as_ref()).unwrap();
        linked(&mut h, link());
        assert!(asked(&h) && h.state().file_only());
        press(&mut h, "Save");
        until(&mut h, "the project of the link", |e| e.project.as_ref().is_some_and(|p| p.id == "aaaaaaaaaaaa") && e.work.loaded);
        assert_eq!(pxs_pxge::read_file(&path).unwrap().files["scripts/main.lua"], MINE);
        // (a new game: its game.json and its empty script are the Engine's, and nobody is asked about them)
        assert!(!h.state().work.dirty.is_empty() && h.state().unsaved().is_empty(), "{:?}", h.state().work.dirty);
        // (the same project again: it stays, with what is not saved of it)
        change(&mut h);
        linked(&mut h, link());
        assert!(!asked(&h) && h.state().work.files["scripts/main.lua"] == MINE && h.state().work.project == "aaaaaaaaaaaa");
        // a size written by hand in game.json counts, and so does a name
        for json in [r#"{"name":"Mars","width":100,"height":50}"#, r#"{"name":"Deimos"}"#] {
            h.state_mut().work.dirty = ["game.json".to_string()].into();
            h.state_mut().work.files.insert("game.json".into(), json.into());
            assert_eq!(h.state().unsaved(), ["game.json"], "{json}");
        }
    }
}
