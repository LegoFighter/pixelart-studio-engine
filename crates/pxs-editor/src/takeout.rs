//! "Take them out…" on the Share page: the open game's sound files, which stand in the way of posting it, leave it
//! after a yes. They are out of the game here at once. The cloud save (it may hold some from before it took none) and
//! this computer's copies follow at the next save the maker makes, and until then opening the project anew has them
//! all again. The game's scripts and its game.json stay as they are: a sound that is not there is silent, and the game
//! runs on. The local MCP has no tool for this, and what it writes does not carry the removal to the cloud save.

use crate::app::{kept_sounds, sounds_kept_in, Editor};
use crate::i18n::tr;
use crate::savefile::shown;
use crate::theme::{self, bold, gold, muted, plain};
use egui::RichText;

/// How many names one sentence lists.
const NAMED: usize = 5;

impl Editor {
    /// The open game's sound files, by name: its own, and what a save file holds besides.
    pub fn sound_files(&self) -> Vec<String> {
        let more = self.file.iter().filter(|f| f.local).flat_map(|f| f.assets.keys());
        let mut all: Vec<String> = self.work.files.keys().chain(more).filter(|f| pxs_api::is_sound(f)).cloned().collect();
        all.sort();
        all.dedup();
        all
    }

    /// Takes every sound file out of the open game: after the maker's yes, and nothing else calls it.
    fn take_sounds_out(&mut self) {
        for name in self.sound_files() {
            self.work.files.remove(&name);
            self.work.dirty.remove(&name);
            self.work.laid.remove(&name);
            if let Some(f) = self.file.as_mut().filter(|f| f.local) {
                f.assets.remove(&name);
            }
            self.work.taken.insert(name);
        }
        // (a project's save file stays as it is, with the sounds: Save does not write it any more)
        if let Some(f) = self.file.as_mut().filter(|f| !f.local) {
            f.copy = true;
            f.wanted = false;
        }
        // (the run that goes on has them still: the game starts anew)
        self.play = None;
    }

    /// The maker saves: what they took out leaves this computer's copies now, and the cloud save with this save. (A
    /// game in its file alone has neither: the file is written without them.)
    pub fn let_go_of_taken(&mut self) {
        if self.file_only() || self.work.taken.is_empty() {
            return;
        }
        let taken = std::mem::take(&mut self.work.taken);
        if let Some(ca) = &self.cache {
            let project = &self.work.project;
            let mut kept = kept_sounds(ca, project);
            for name in &taken {
                kept.remove(name);
                ca.remove(&format!("{project}/play/{name}"));
            }
            let _ = ca.put(&sounds_kept_in(project), &serde_json::to_vec(&kept).unwrap());
            let names: Vec<&String> = self.work.files.keys().collect();
            let _ = ca.put(&format!("{project}/play-index"), &serde_json::to_vec(&names).unwrap());
        }
        // (loaded without a network, nothing is known of the cloud save: then it is asked to delete them all)
        let unknown = self.work.server.values().all(String::is_empty);
        let there = taken.into_iter().filter(|n| unknown || self.in_cloud(n));
        self.work.delete.extend(there.collect::<Vec<_>>());
        self.status = tr("Saved.");
    }

    /// Whether the cloud save has this file, as far as it was seen.
    fn in_cloud(&self, name: &str) -> bool {
        self.work.server.get(name).is_some_and(|h| !h.is_empty())
    }

    /// The question, over every page.
    pub fn takeout_window(&mut self, ctx: &egui::Context) {
        if !self.taking_out {
            return;
        }
        let sounds = self.sound_files();
        if sounds.is_empty() || !self.work.loaded {
            self.taking_out = false;
            return;
        }
        let few = |names: Vec<&String>| {
            let more = names.len().saturating_sub(NAMED);
            let list = names.into_iter().take(NAMED).cloned().collect::<Vec<_>>().join(", ");
            if more > 0 { format!("{list} {}", tr(&format!("and {more} more"))) } else { list }
        };
        let cloud: Vec<&String> = sounds.iter().filter(|n| self.in_cloud(n)).collect();
        let file = self.file.as_ref().map(|f| (shown(&f.path), f.local));
        let (mut go, mut copy, mut close) = (false, false, false);
        egui::Modal::new(egui::Id::unique("take-out")).frame(theme::over()).show(ctx, |ui| {
            ui.set_width(520.0);
            ui.label(bold("Take these sound files out of the game?", 18.0));
            egui::ScrollArea::vertical().id_salt("take-out-list").max_height(180.0).show(ui, |ui| {
                for name in &sounds {
                    ui.label(RichText::new(name).monospace());
                }
            });
            ui.add_space(6.0);
            ui.label(tr("The game runs as before. Where it would play one of them, you hear nothing."));
            if !cloud.is_empty() {
                ui.label(RichText::new(tr(&format!("Your cloud save has these too: {}. The next time you save, they are deleted there.", few(cloud)))).color(theme::GOLD));
            }
            match &file {
                Some((file, true)) => {
                    ui.label(RichText::new(tr(&format!("This game lives in {file} alone: the next time you save, they are gone from there too."))).color(theme::GOLD));
                }
                Some((file, false)) => {
                    ui.label(tr(&format!("{file} stays as it is: from now on, Save leaves this file alone.")));
                }
                None => {}
            }
            ui.label(muted("Want to keep them? Then save a copy of the game first, with “Save to file…” and a name of its own."));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                go = gold(ui, "Take them out").clicked();
                copy = plain(ui, "Save to file…").clicked();
                close = plain(ui, "Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape));
            });
        });
        if go {
            self.take_sounds_out();
        } else if copy {
            self.ask_save_to();
        }
        if go || copy || close {
            self.taking_out = false;
        }
    }
}

// Against a server of the test's own and a data folder of the test's own (builds.rs).
#[cfg(test)]
mod tests {
    use crate::app::View;
    use crate::builds::tests::{app, until, world, Fake, Harness};
    use egui_kittest::kittest::Queryable;
    use std::path::PathBuf;

    const OLD: &[u8] = b"RIFFfrom before";
    const MAIN: &[u8] = b"function init() sound.play('hit') sound.loop('song') end\nfunction update(dt) sound.play('hit') sound.stop('song') end\n";
    const GAME: &[u8] = br#"{"name":"Moon","width":64,"height":32,"sounds":{"hit":"sounds/hit.wav","song":"sounds/song.ogg"},"idea":{"goal":"Reach the far shore.","action":"Row and bail.","resistance":"The boat fills.","twist":"Every stroke lets water in.","like":[],"differs":"No enemies."}}"#;

    fn cloud(f: &Fake, name: &str) -> Option<Vec<u8>> {
        f.w.lock().unwrap().files.get(&("moon".to_string(), name.to_string())).cloned()
    }

    /// The Share page of a game with a whole idea card says that sound files are in the way, and offers this.
    fn ask(h: &mut Harness) {
        h.state_mut().view = View::Share;
        until(h, "the account is here", |e| e.me.is_some());
        h.run_steps(3);
        if h.state().file_only() {
            // (a game that came as a file is not shared from here: the question itself is the same)
            h.state_mut().taking_out = true;
        } else {
            h.get_by_label("Take them out…").click_accesskit();
        }
        h.run_steps(3);
        assert!(says(h, "Take these sound files out of the game?"));
    }

    fn says(h: &Harness, words: &str) -> bool {
        h.query_all_by_label_contains(words).next().is_some()
    }

    fn press(h: &mut Harness, label: &str) {
        h.query_all_by_label(label).last().unwrap_or_else(|| panic!("no “{label}”")).click();
        h.run_steps(3);
    }

    /// The game reopened from the list, once all of it is here.
    fn again(h: &mut Harness) {
        for id in ["sun", "moon"] {
            h.state_mut().open_project(id.into());
            until(h, "the game is open", |e| e.work.loaded && e.work.project == id && e.project.as_ref().is_some_and(|p| p.id == id) && e.missing_sheets() == 0);
        }
    }

    // The whole way: a game with a sound of its own on this computer and one the cloud save has from before. Nothing
    // goes without the yes; after it they are out of the game at once, and out of the cloud save and this computer's
    // copies with the maker's next save, not with one of the MCP's. The game loads and runs without them.
    #[test]
    fn sound_files_leave_the_game_after_a_yes_and_the_cloud_save_with_the_next_save() {
        let f = world();
        for (name, data) in [("sounds/hit.wav", OLD), ("game.json", GAME), ("scripts/main.lua", MAIN)] {
            f.w.lock().unwrap().files.insert(("moon".into(), name.into()), data.to_vec());
        }
        let mut h = app(&f);
        until(&mut h, "the game is here", |e| e.work.loaded);
        h.state_mut().set_file("sounds/song.ogg", b"OggSmy own".to_vec());
        h.state_mut().set_file("sounds/hit.wav", b"RIFFa newer take".to_vec());
        h.state_mut().save();
        until(&mut h, "it is saved", |e| !e.to_save() && !e.work.saving);
        again(&mut h);
        assert_eq!(h.state().sound_files(), ["sounds/hit.wav", "sounds/song.ogg"]);
        f.w.lock().unwrap().written.clear();

        ask(&mut h);
        for words in ["sounds/hit.wav", "sounds/song.ogg", "The game runs as before. Where it would play one of them, you hear nothing.", "Your cloud save has these too: sounds/hit.wav. The next time you save, they are deleted there.", "Want to keep them? Then save a copy of the game first"] {
            assert!(says(&h, words), "{words}");
        }
        press(&mut h, "Cancel");
        assert!(!h.state().taking_out && h.state().sound_files().len() == 2 && !h.state().to_save());

        ask(&mut h);
        press(&mut h, "Take them out");
        assert!(!h.state().taking_out && !h.state().has_sounds() && h.state().sounds_in_the_way().is_none());
        assert!(!says(&h, "Take them out…"));
        // (nothing is sent before a save, and leaving asks)
        assert_eq!(h.state().unsaved(), ["sounds/hit.wav", "sounds/song.ogg"]);
        // (a save that is not the maker's, as after a file the MCP wrote, does not carry it on)
        h.state_mut().set_file("scripts/more.lua", b"return 1\n".to_vec());
        h.state_mut().save_written();
        until(&mut h, "it is saved", |e| e.work.dirty.is_empty() && !e.work.saving);
        assert_eq!(f.w.lock().unwrap().written, ["PUT scripts/more.lua"]);
        assert!(cloud(&f, "sounds/hit.wav").as_deref() == Some(OLD) && h.state().work.taken.len() == 2);
        // it runs without them: what plays a sound that is not there is silent
        h.state_mut().start_play();
        let play = h.state_mut().play.as_mut().expect("it loads");
        for _ in 0..30 {
            play.rt.frame(1.0 / 60.0, &mut Default::default());
        }
        assert_eq!(play.rt.error, None);
        h.state_mut().play = None;

        // the maker's save: gone from the cloud, which is asked for nothing it does not have
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::S);
        until(&mut h, "it is saved", |e| !e.to_save() && !e.work.saving);
        assert_eq!(f.w.lock().unwrap().written, ["PUT scripts/more.lua", "DELETE sounds/hit.wav"]);
        // (the game's own files are not touched: game.json names its sounds as before)
        assert!(cloud(&f, "sounds/hit.wav").is_none() && String::from_utf8_lossy(&cloud(&f, "game.json").unwrap()).contains("sounds/song.ogg"));
        again(&mut h);
        assert!(!h.state().has_sounds() && h.state().work.dirty.is_empty(), "{:?}", h.state().sound_files());
    }

    // Before a save, opening the project anew has all of them again; without a network nothing is lost on the way, and
    // the cloud save follows once it answers.
    #[test]
    fn what_was_taken_out_comes_back_until_a_save_and_a_failed_one_is_tried_again() {
        let f = world();
        for (name, data) in [("sounds/hit.wav", OLD), ("game.json", GAME)] {
            f.w.lock().unwrap().files.insert(("moon".into(), name.into()), data.to_vec());
        }
        let mut h = app(&f);
        until(&mut h, "the game is here", |e| e.work.loaded);
        ask(&mut h);
        press(&mut h, "Take them out");
        h.state_mut().go(crate::leaving::Way::Project("sun".into()));
        h.run_steps(3);
        assert!(says(&h, "Moon has changes that are saved nowhere yet: sounds/hit.wav"));
        press(&mut h, "Discard");
        again(&mut h);
        assert_eq!(h.state().sound_files(), ["sounds/hit.wav"]);
        ask(&mut h);
        press(&mut h, "Take them out");
        let there = h.state().client.clone();
        let dead = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        h.state_mut().client = pxs_api::Client::new(&format!("http://{dead}"), Some("pxs_test".into()));
        h.state_mut().save();
        until(&mut h, "it fails", |e| !e.work.saving && e.error.is_some());
        assert!(h.state().to_save() && cloud(&f, "sounds/hit.wav").is_some());
        h.state_mut().client = there;
        h.state_mut().save();
        until(&mut h, "it is saved", |e| !e.to_save() && !e.work.saving);
        assert!(cloud(&f, "sounds/hit.wav").is_none());
    }

    // A save file: a project's own keeps the sounds, and Save no longer writes it; a game that lives in its file alone
    // has them until the next save, and a copy under another name keeps them.
    #[test]
    fn a_save_file_keeps_or_loses_them_as_the_question_says() {
        let f = world();
        for (name, data) in [("sounds/hit.wav", OLD), ("game.json", GAME)] {
            f.w.lock().unwrap().files.insert(("moon".into(), name.into()), data.to_vec());
        }
        let mut h = app(&f);
        until(&mut h, "the game is here", |e| e.work.loaded);
        let to = |h: &mut Harness, name: &str| -> PathBuf {
            let path = f.dir.join("files").join(name);
            h.state_mut().save_to_file(path.clone());
            until(h, "the file is written", |e| !e.files.writing && e.files.to.is_none() && e.file.as_ref().is_some_and(|f| f.path == path));
            path
        };
        let has = |path: &PathBuf| pxs_pxge::read_file(path).unwrap().files.contains_key("sounds/hit.wav");
        let copy = to(&mut h, "Moon.pxge");
        ask(&mut h);
        assert!(says(&h, "Moon.pxge stays as it is: from now on, Save leaves this file alone."));
        press(&mut h, "Take them out");
        h.state_mut().save();
        until(&mut h, "it is saved", |e| !e.to_save() && !e.work.saving && !e.files.writing);
        h.run_steps(5);
        assert!(has(&copy) && cloud(&f, "sounds/hit.wav").is_none(), "the copy lost its sounds");
        // (written to again only after a question)
        h.state_mut().save_to_file(copy.clone());
        until(&mut h, "it asks", |e| e.files.ask.is_some());
        h.state_mut().files.ask = None;
        assert!(has(&copy));

        // the copy as somebody's game in its file alone
        let mut game = pxs_pxge::read_file(&copy).unwrap();
        game.header.project = String::new();
        let alone = f.dir.join("files").join("Alone.pxge");
        pxs_pxge::write_file(&alone, &pxs_pxge::write(&game).unwrap()).unwrap();
        h.state_mut().open_file(alone.clone());
        h.run_steps(3);
        assert!(h.state().file_only() && h.state().has_sounds());
        let kept = to(&mut h, "Kept.pxge");
        let work = to(&mut h, "Work.pxge");
        ask(&mut h);
        assert!(says(&h, "This game lives in Work.pxge alone: the next time you save, they are gone from there too."));
        press(&mut h, "Take them out");
        assert!(has(&work) && h.state().to_save());
        h.state_mut().save();
        until(&mut h, "it is saved", |e| !e.to_save() && !e.files.writing);
        assert_eq!((has(&work), has(&kept), has(&alone)), (false, true, true));
    }

    // It is the maker's to decide: the local MCP has no tool for it.
    #[test]
    fn the_mcp_takes_nothing_out() {
        let tools = crate::mcp::tools();
        let mut names: Vec<&str> = tools.as_array().unwrap().iter().filter_map(|t| t["name"].as_str()).collect();
        names.sort();
        assert_eq!(names, ["compare_game", "design", "example", "examples", "feedback", "game", "guide", "itch", "listen", "log", "look", "play", "read", "rules", "run", "shot", "write"]);
    }
}
