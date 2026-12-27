//! Share: one picture, one line, one button. What still stands before the button is said as the one next step, with the
//! sentence that gets the maker's AI to take it; the rules come before the yes, in the server's own words. Under it
//! stand the ways to take the game along: for another computer, for the web, as its save file. Once the game is
//! posted, what players told its maker stands here as quotes.
//!
//! A game that was made here lives in a file (newgame.rs). When it is shared, it gets a project on pixelart.studio
//! first (`move_up`), for a game is posted from there.

use crate::app::{Editor, Msg, View};
use crate::head::{page, WIDE};
use crate::i18n::tr;
use crate::theme::{self, muted, plain};
use egui::{RichText, Ui, vec2};

/// The idea card's parts as the maker reads them.
const PARTS: [(&str, &str); 5] = [("goal", "Goal"), ("action", "Action"), ("resistance", "Resistance"), ("twist", "Twist"), ("differs", "Differs")];

/// Parts of the idea card ("goal", "twist") in the maker's words.
pub fn parts_said(parts: &[&str]) -> String {
    parts.iter().map(|p| PARTS.iter().find(|(k, _)| k == p).map_or_else(|| p.to_string(), |(_, n)| tr(n))).collect::<Vec<_>>().join(", ")
}

/// The computers a game can be packed for here, with their names. What this Engine has no player for cannot be made; of
/// two kinds of Linux the usual one stands here (Export has both), and both by name on a computer with an ARM chip:
/// most others have a PC.
pub fn computers() -> Vec<(pxs_export::Target, String)> {
    use pxs_export::Target::{self, LinuxAarch64, LinuxX86_64, Web};
    let players = Editor::players();
    let has = |t: Target| pxs_export::player_for(&players, t).is_some();
    let arm = Target::host() == Some(LinuxAarch64);
    let here = Target::ALL.into_iter().filter(|t| *t != Web && has(*t) && (*t != LinuxAarch64 || arm || !has(LinuxX86_64)));
    here.map(|t| {
        let name = match t {
            LinuxAarch64 if arm => "Linux (ARM)",
            LinuxX86_64 if arm => "Linux (PC)",
            LinuxAarch64 | LinuxX86_64 => "Linux",
            _ => t.label(),
        };
        (t, name.to_string())
    })
    .collect()
}

/// What stands before the game can be shared: one thing at a time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    /// there is no game yet
    Empty,
    /// it was opened from a file and never ran here
    PlayFirst,
    /// its idea card says too little, or does not hold
    Idea,
    /// it has sound files
    Sounds,
    SignIn,
    /// it came out of a file and has no project: it may be somebody else's
    NotOurs,
    /// nothing any more: the rules, and the button
    Rules,
}

impl Editor {
    /// What is next before the open game can be shared.
    pub fn next_step(&self) -> Step {
        if self.empty_game() || !self.work.loaded {
            Step::Empty
        } else if self.file.as_ref().is_some_and(|f| f.local && (f.opened || !f.assets.is_empty())) {
            // (said at once: whoever plays it first is not promised that it can be shared then)
            Step::NotOurs
        } else if self.waits_for_play() {
            Step::PlayFirst
        } else if !self.idea_holds() || !self.idea_lacks().is_empty() {
            Step::Idea
        } else if self.sounds_in_the_way().is_some() {
            Step::Sounds
        } else if !self.signed_in() {
            Step::SignIn
        } else {
            Step::Rules
        }
    }

    pub fn share_view(&mut self, ui: &mut Ui, all: egui::Rect) {
        let rest = self.low(ui, all);
        page(ui, rest, WIDE, "share", |ui| {
            ui.add_space(16.0);
            let wide = ui.available_width();
            if wide < 760.0 {
                self.cover_view(ui, wide.min(520.0));
                ui.add_space(18.0);
                self.share_words(ui);
            } else {
                let left = (wide * 0.5).floor();
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 36.0;
                    ui.vertical(|ui| {
                        ui.set_width(left);
                        self.cover_view(ui, left);
                    });
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        ui.set_width(wide - left - 36.0);
                        self.share_words(ui);
                    });
                });
            }
            ui.add_space(34.0);
            self.take_along(ui);
            self.itch_view(ui);
            if self.theirs().is_none() {
                self.feedback_view(ui);
            }
        });
    }

    /// The picture everybody sees first.
    fn cover_view(&mut self, ui: &mut Ui, wide: f32) {
        self.need_cover();
        self.preview_now(ui.ctx());
        let (w, h) = pxs_deck::facts::def(&self.work.files).map_or((384.0, 216.0), |d| (d.width.max(1) as f32, d.height.max(1) as f32));
        let (rect, _) = ui.allocate_exact_size(vec2(wide, (wide * h / w).min(wide)), egui::Sense::hover());
        let name = self.project.as_ref().map(|p| p.name.clone()).unwrap_or_default();
        let project = self.work.project.clone();
        let mut there = false;
        if let Some(c) = self.cover.as_mut().filter(|c| c.project == project && !c.blank) {
            if c.tex.is_none() {
                c.tex = c.png.as_ref().and_then(|p| crate::app::texture(ui.ctx(), "cover", p, None)).map(|t| t.handle);
            }
            if let Some(t) = &c.tex {
                let [tw, th] = t.resolution();
                ui.painter().image(t.id(), rect, crate::clip::part(rect, tw as usize, th as usize), egui::Color32::WHITE);
                there = true;
            }
        }
        // (none was made yet: the clip its title page plays)
        if !there && !self.show.empty() {
            self.show.cover(ui, rect);
        } else if !there {
            crate::wall::named(ui, rect, &name, &name, 22.0, false);
        } else if !self.empty_game() && theme::link(ui, "Another picture").clicked() {
            self.wants_cover = true;
            self.view = View::Play;
            if self.play.is_none() {
                self.press_play();
            }
        }
    }

    /// Beside the picture: what is next, or the rules and the button, or that the game is out.
    fn share_words(&mut self, ui: &mut Ui) {
        let posted = self.posted_page().filter(|_| self.posted().is_some());
        let of = |s: &Option<(String, String)>| s.as_ref().filter(|(p, _)| *p == self.work.project).map(|(_, words)| words.clone());
        let (off, down, object) = (of(&self.post_off), of(&self.post_down).filter(|_| posted.is_some()), of(&self.post_object));
        if let (Step::NotOurs, Some(p)) = (self.next_step(), &self.project) {
            theme::name(ui, &p.name, 38.0);
        } else {
            theme::headline(ui, if down.is_some() { "Your game was taken down." } else if posted.is_some() { "Everybody can play it." } else { "Show it to the world." }, 38.0);
        }
        ui.add_space(4.0);
        if let Some(goal) = pxs_deck::facts::def(&self.work.files).map(|d| pxs_deck::facts::card(&d).goal.trim().to_string()).filter(|g| !g.is_empty()) {
            ui.add(egui::Label::new(RichText::new(goal).size(16.0)).wrap());
        }
        ui.add_space(12.0);
        if self.posts_for_others(ui) {
            return;
        }
        self.how_new(ui);
        let not_up = down.is_some() || off.is_some();
        if let Some(why) = &down {
            if !why.is_empty() {
                ui.add(egui::Label::new(why.as_str()).wrap());
            }
            ui.label(muted("Nothing is lost: here you still have your game."));
        } else if let Some(url) = &posted {
            ui.horizontal_wrapped(|ui| {
                if theme::link_in(ui, url, 15.0, theme::PRESS.now(), theme::INK.now()).clicked() {
                    crate::bridge::web(url);
                }
                if theme::plain(ui, "Copy the link").clicked() {
                    self.copy(ui, url.clone());
                }
            });
            // (up, but not on the list of games: why, as the server said it)
            if let Some(why) = off {
                ui.add(egui::Label::new(muted(why)).wrap());
            }
        }
        if posted.is_some() {
            if let Some(url) = object.filter(|_| not_up) && theme::link(ui, "You see it differently? Tell us why.").clicked() {
                crate::bridge::web(&url);
            }
            ui.add_space(14.0);
        }
        match self.next_step() {
            Step::Empty => {
                ui.label(tr("First comes the game. Once there is something to play, you share it here."));
                ui.add_space(10.0);
                if theme::press(ui, "To your game").clicked() {
                    self.view = View::Play;
                }
            }
            Step::PlayFirst => {
                ui.label(tr("This game came out of a file and has not run here yet. Play it once, then share it."));
                ui.add_space(10.0);
                if theme::press(ui, "Play").clicked() {
                    self.view = View::Play;
                    self.press_play();
                }
            }
            Step::Idea => self.tell(ui, "One thing is still missing: a few words on what is new about your game. Players read them there. Tell your AI:", "Write down what my game is about: what one does in it, what gets in the way, and what is new about it."),
            Step::Sounds => {
                let why = self.sounds_in_the_way().map(|s| tr(&s)).unwrap_or_default();
                ui.add(egui::Label::new(muted(why)).wrap());
                self.tell(ui, "Sound files cannot go along. Your AI can make the sounds itself. Tell it:", "Make the sounds of my game yourself, so that it needs no sound files.");
                if theme::link(ui, "Take them out…").clicked() {
                    self.taking_out = true;
                }
            }
            Step::SignIn => {
                ui.label(tr("To share it you sign in once. It costs nothing."));
                ui.add_space(10.0);
                if theme::press(ui, "Sign in").clicked() {
                    self.sign_in_for(View::Share);
                }
            }
            Step::NotOurs => {
                ui.label(tr(crate::savefile::NO_PROJECT));
            }
            Step::Rules if posted.is_some() && !self.share_again && !self.publishing => {
                if theme::plain(ui, "Share the new version").clicked() {
                    self.share_again = true;
                }
            }
            Step::Rules => self.rules_and_go(ui),
        }
        self.said_view(ui);
        self.how_the_list_works(ui);
        self.unpost_view(ui);
    }

    /// One thing the maker's AI does, as a sentence to give to it.
    fn tell(&mut self, ui: &mut Ui, why: &str, say: &str) {
        ui.label(tr(why));
        ui.add_space(12.0);
        self.sentence(ui, &tr(say), 21.0);
        ui.add_space(8.0);
    }

    /// The rules for posted games, read from the server the app is signed in to and shown as they are, and the
    /// maker's yes to them. The app keeps no copy of the text: without the server's answer there is nothing to say
    /// yes to, and nothing is shared.
    fn rules_and_go(&mut self, ui: &mut Ui) {
        if self.post_rules.is_none() && self.post_rules_error.is_none() && !self.post_rules_busy {
            self.fetch_rules();
        }
        if self.publishing {
            ui.horizontal(|ui| {
                theme::waiting(ui, self.show.paused);
                ui.label(tr("Your game is on its way."));
            });
            return;
        }
        for words in ["The idea is yours. It is no copy of a game that exists.", "Pictures and sounds were made for this game.", "It stays your game. Nobody gets its files.", "You are 18 or older. Children can play it too."] {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), egui::Sense::hover());
                ui.painter().rect_filled(r.shrink(1.0), 0.0, theme::PRESS);
                ui.add(egui::Label::new(tr(words)).wrap());
            });
        }
        ui.add_space(6.0);
        match (&self.post_rules, &self.post_rules_error) {
            (Some(r), _) => {
                let (text, url, v) = (r.text.clone(), r.url.clone(), r.version);
                if theme::link(ui, if self.rules_open { "Fold the rules" } else { "All the rules" }).clicked() {
                    self.rules_open = !self.rules_open;
                }
                if self.rules_open {
                    egui::Frame::new().fill(theme::WELL.now()).inner_margin(14).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::ScrollArea::vertical().id_salt("post-rules").max_height(260.0).min_scrolled_height(260.0).show(ui, |ui| {
                            // (the server's own text, word for word: not translated, not reshaped)
                            ui.add(egui::Label::new(RichText::new(text).monospace().size(12.5)).wrap());
                        });
                    });
                    ui.label(muted(format!("{} {url}", tr("Read just now from"))));
                }
                let mut yes = self.post_yes == v;
                if ui.checkbox(&mut yes, tr("I have read the rules, and that is how it is.")).changed() {
                    self.post_yes = if yes { v } else { 0 };
                }
            }
            (None, Some(e)) => {
                ui.label(RichText::new(e.as_str()).color(theme::BAD));
                ui.label(muted("Without the rules nothing is shared: they are read from pixelart.studio each time."));
                if theme::link(ui, "Try again").clicked() {
                    self.post_rules_error = None;
                }
            }
            (None, None) => {
                ui.label(muted("Reading the rules…"));
            }
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(tr("Your name, as players see it"));
            // (left empty, the server takes the name of the account)
            ui.add(egui::TextEdit::singleline(&mut self.prefs.posted_by).char_limit(40).hint_text(tr("the name of your account")).desired_width(240.0));
        });
        if self.posted().is_none() && self.me.as_ref().is_some_and(|m| m.features.on_discord) {
            ui.add(egui::Label::new(tr("It also appears on our Discord, with its picture and your name.")).wrap());
        }
        ui.add_space(10.0);
        let yes = self.rules_accepted();
        let r = ui.add_enabled_ui(yes && !self.unposting, |ui| theme::press(ui, "Share")).inner;
        if r.on_disabled_hover_text(tr("Read the rules and say yes to them first")).clicked() && yes {
            self.publish();
        }
    }

    /// What the server said to the last post of this project: its own words where it refused the game, else what it
    /// says of the game it took (of its idea card, of known games near it).
    fn said_view(&self, ui: &mut Ui) {
        let Some(said) = self.post_said.as_ref().filter(|s| self.project.as_ref().is_some_and(|p| p.id == s.project)) else { return };
        ui.add_space(4.0);
        if said.down {
            // (the game is kept on the server and shown to nobody: the lines say it, and the heading of a refusal
            // would not be true)
        } else if said.refused {
            ui.label(muted("It is not out yet:"));
        } else {
            ui.label(muted("What pixelart.studio says about it:"));
        }
        for line in &said.lines {
            // (the server's words as it said them; the Engine's own in the chosen language)
            let words = if said.own { tr(line) } else { line.clone() };
            ui.add(egui::Label::new(RichText::new(words).color(if said.refused { theme::BAD } else { theme::INK })).wrap());
        }
    }

    /// The game for somewhere else: one press each, and the folder it lies in opens.
    fn take_along(&mut self, ui: &mut Ui) {
        if self.empty_game() || !self.work.loaded {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            ui.label(egui::RichText::new(tr("Take it with you:")).color(theme::SECOND));
            if let Some(what) = &self.taking {
                theme::waiting(ui, self.show.paused);
                ui.label(tr("The game for {1} is being packed.").replace("{1}", what));
                return;
            }
            // (where most small games are played: itch.rs. A game somebody shares with this maker is its owner's to put there)
            if self.theirs().is_none() && !self.itch_shown() && theme::link_in(ui, "itch.io", 14.0, theme::INK.now(), theme::PRESS.now()).clicked() {
                self.open_itch();
            }
            for (t, name) in computers().into_iter().chain([(pxs_export::Target::Web, tr("your own website"))]) {
                if theme::link_in(ui, &name, 14.0, theme::INK.now(), theme::PRESS.now()).clicked() {
                    self.take_for(t, name);
                }
            }
            if theme::link_in(ui, &tr("the save file"), 14.0, theme::INK.now(), theme::PRESS.now()).clicked() {
                match self.file.as_ref().filter(|f| !f.copy) {
                    Some(f) => crate::savefile::show_in_folder(&f.path),
                    None => self.ask_save_to(),
                }
            }
        });
    }

    fn take_for(&mut self, target: pxs_export::Target, name: String) {
        if self.waits_for_play() {
            self.error = Some(tr(crate::savefile::WAITS));
            return;
        }
        self.save_script_text();
        let (src, game, out) = (self.game_source(), self.game_id(), crate::savefile::exports_dir());
        self.taking = Some(name);
        self.jobs.spawn(move || Msg::Taken(crate::exporting::one(&src, &game, target, &out)));
    }

    pub fn taken_along(&mut self, r: Result<std::path::PathBuf, String>) {
        let what = self.taking.take().unwrap_or_default();
        match r {
            Ok(path) => {
                crate::savefile::show_in_folder(&path);
                let words = tr("The game for {1} is here: {2}").replace("{1}", &what).replace("{2}", &crate::savefile::place(&path));
                self.files.shown = Some((words.clone(), path));
                self.status = words;
            }
            Err(e) => self.error = Some(tr("The game for {1} could not be packed: {2}").replace("{1}", &what).replace("{2}", &e)),
        }
    }

    // --- a game that lives in its file gets a project

    /// Makes a project of a game that was made here, and sends its files there; it is shared after that.
    pub fn move_up(&mut self) {
        let Some(name) = self.project.as_ref().map(|p| p.name.clone()) else { return };
        self.publishing = true;
        let (c, files, from) = (self.client.clone(), self.work.files.clone(), self.work.project.clone());
        self.jobs.spawn(move || {
            let result = c.create_game(&name, &[]).map_err(|e| e.to_string()).and_then(|row| {
                let mut there = std::collections::BTreeMap::new();
                for (path, data) in &files {
                    // (the project is as new as this: what it began with is written over)
                    c.play_put(&row.id, path, data, None).map_err(|e| format!("{path}: {e}"))?;
                    there.insert(path.clone(), pxs_api::store::sha256_hex(data));
                }
                Ok((row, there))
            });
            Msg::Moved { from, files, result }
        });
    }

    /// The project is there: the open game is that project's from now on, and its file goes with it.
    pub fn moved_up(&mut self, from: String, files: std::collections::BTreeMap<String, Vec<u8>>, result: Result<(pxs_api::ProjectRow, std::collections::BTreeMap<String, String>), String>) {
        let here = self.work.project == from && self.file_only();
        let (row, there) = match result {
            Ok(r) => r,
            Err(e) => {
                self.publishing = false;
                self.error = Some(tr("Your game could not be sent: {1}").replace("{1}", &e));
                return;
            }
        };
        let (id, game) = (row.id.clone(), self.game_id());
        if !self.projects.iter().any(|p| p.id == id) {
            self.projects.insert(0, row);
        }
        if !here {
            self.publishing = false;
            return;
        }
        // (what the game saved, its picture and its clip go along under the new number)
        let _ = std::fs::copy(crate::app::save_path(&from), crate::app::save_path(&id));
        if let Some(ca) = &self.cache {
            for part in ["cover", "clip"] {
                if let Some(d) = ca.get(&format!("{from}/{part}")) {
                    let _ = ca.put(&format!("{id}/{part}"), &d);
                }
            }
        }
        if let Some(c) = self.cover.as_mut().filter(|c| c.project == from) {
            c.project = id.clone();
        }
        self.work.project = id.clone();
        self.work.server = there;
        self.work.cloud_game = files.get("game.json").cloned().unwrap_or_default();
        self.work.dirty = self.work.files.iter().filter(|(p, d)| files.get(*p) != Some(*d)).map(|(p, _)| p.clone()).collect();
        if let Some(p) = &mut self.project {
            p.id = id.clone();
        }
        if let Some(f) = &mut self.file {
            (f.local, f.head.project, f.wanted) = (false, id.clone(), true);
        }
        self.ai_knows = self.ai_knows.take().map(|_| id.clone());
        self.agent.moved(&from, &id);
        self.preview.moved(&from, &id);
        self.versions_moved(&game, &id);
        self.itch_moved(&game, &id);
        self.played();
        self.fetch_projects();
        self.publish();
    }

    // --- what players told

    /// What players told the maker of this game on pixelart.studio, read with the app's sign-in. What a player typed is
    /// a stranger's opinion: it is shown as a quote and as nothing else, never translated, never as a link and never as
    /// something the app acts on. The maker can report a text to the operator.
    fn feedback_view(&mut self, ui: &mut Ui) {
        let Some(project) = self.project.as_ref().map(|p| p.id.clone()) else { return };
        if self.posted().is_none() || !self.signed_in() {
            return;
        }
        ui.add_space(40.0);
        theme::headline(ui, "What players told you", 30.0);
        ui.add_space(8.0);
        let read = self.post_feedback.as_ref().is_some_and(|(p, _)| *p == project);
        // (the page was opened by its maker, and this is a part of it: it is read once by itself)
        if !read && !self.post_feedback_busy && self.post_feedback_error.is_none() {
            self.fetch_feedback();
        }
        if let Some(e) = &self.post_feedback_error {
            // (the server's words as it said them; the Engine's own in the chosen language)
            let words = if e.said { e.words.clone() } else { tr(&e.words) };
            ui.add(egui::Label::new(RichText::new(words).color(theme::BAD)).wrap());
            if theme::link(ui, "Try again").clicked() {
                self.post_feedback_error = None;
            }
        }
        if self.post_feedback_busy && !read {
            theme::waiting(ui, self.show.paused);
        }
        let (mut seen, mut report) = (false, None);
        if let Some((_, f)) = self.post_feedback.as_ref().filter(|(p, _)| *p == project) {
            if f.counts.count == 0 {
                ui.label(muted("Nobody has told you anything yet."));
            } else {
                // (one player is not "1 players": each count has its sentence)
                let players = if f.counts.count == 1 { tr("1 player told you something.") } else { tr(&format!("{} players told you something.", f.counts.count)) };
                ui.label(players);
                if f.counts.copy > 0 {
                    let copy = if f.counts.copy == 1 { tr("1 says it is a copy of a game they know.") } else { tr(&format!("{} say it is a copy of a game they know.", f.counts.copy)) };
                    ui.label(RichText::new(copy).color(theme::PRESS));
                }
                let typed: Vec<&pxs_api::posting::Told> = f.items.iter().filter(|t| t.best.is_some() || t.change.is_some() || t.copy_of.is_some()).collect();
                for t in typed.iter().take(60) {
                    ui.add_space(12.0);
                    for (name, text) in [("Liked best", &t.best), ("Would change", &t.change), ("Says it copies", &t.copy_of)] {
                        if let Some(text) = text {
                            quote(ui, &tr(name), &text.text);
                        }
                    }
                    let answers: Vec<String> = [&t.understood, &t.difficulty, &t.again, &t.novelty].into_iter().filter(|a| !a.is_empty()).map(|a| answer(a)).collect();
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(format!("{}{}{}", crate::views::day(t.at), if answers.is_empty() { "" } else { " · " }, answers.join(" · "))).color(theme::SECOND).size(13.0));
                        // (a text that does not belong here goes to the operator of pixelart.studio, who looks at it)
                        if t.reported {
                            ui.label(RichText::new(tr("Reported")).color(theme::SECOND).size(13.0));
                        } else if !self.post_feedback_busy && theme::link(ui, "Report this text").on_hover_text(tr("Tells pixelart.studio that this text does not belong here")).clicked() {
                            report = Some(t.id.clone());
                        }
                    });
                }
                for (question, name) in [("understood", "Understood"), ("difficulty", "Difficulty"), ("again", "Would play again"), ("novelty", "How new it felt")] {
                    let said: Vec<String> = f.answers.get(question).into_iter().flatten().filter(|(_, n)| **n > 0).map(|(a, n)| format!("{} {n}", answer(a))).collect();
                    if !said.is_empty() {
                        ui.label(RichText::new(format!("{}: {}", tr(name), said.join(" · "))).color(theme::SECOND));
                    }
                }
                if typed.len() > 60 || f.more {
                    ui.label(muted("There are more than are shown here: these are the newest."));
                }
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    if f.counts.unread > 0 && !self.post_feedback_busy && plain(ui, "I have read it").clicked() {
                        seen = true;
                    }
                });
            }
        }
        if seen {
            self.feedback_done(None);
        } else if let Some(id) = report {
            self.feedback_done(Some(id));
        }
    }

    /// The way to take the posted game down again, asked twice: it is gone for good, with what players told.
    fn unpost_view(&mut self, ui: &mut Ui) {
        let Some(project) = self.project.as_ref().map(|p| p.id.clone()) else { return };
        if self.posted().is_none() {
            return;
        }
        ui.add_space(6.0);
        if self.unposting {
            ui.horizontal(|ui| {
                theme::waiting(ui, self.show.paused);
                ui.label(muted("Taking the game down…"));
            });
        } else if self.unpost_asked.as_deref() == Some(project.as_str()) {
            ui.label(RichText::new(tr("Take this game down from pixelart.studio? It is deleted there for good, with what players told you. Your game here stays as it is.")));
            ui.horizontal(|ui| {
                if plain(ui, "Take it down").clicked() {
                    self.unpost();
                }
                if plain(ui, "Keep it").clicked() {
                    self.unpost_asked = None;
                }
            });
        } else if !self.publishing && theme::link(ui, "Take the game down…").clicked() {
            self.unpost_asked = Some(project);
        }
    }

}

/// One of the answers a player ticks on the sheet of a posted game, in the language chosen. The server names them in
/// English ("at-once"); one it names tomorrow is shown as it comes.
fn answer(a: &str) -> String {
    match a {
        "at-once" => tr("at once"),
        "after-a-while" => tr("after a while"),
        "not-really" => tr("not really"),
        "too-easy" => tr("too easy"),
        "right" => tr("just right"),
        "too-hard" => tr("too hard"),
        "yes" => tr("yes"),
        "maybe" => tr("maybe"),
        "no" => tr("no"),
        "new" => tr("new"),
        "familiar" => tr("familiar"),
        "copy" => tr("a copy"),
        _ => a.replace('-', " "),
    }
}

/// A text somebody else typed, as a quote: in quotation marks, plain, selectable and never a link. `name` says what it
/// is.
fn quote(ui: &mut Ui, name: &str, text: &str) {
    ui.label(RichText::new(name).color(theme::SECOND).size(13.0));
    ui.add(egui::Label::new(RichText::new(format!("“{text}”")).size(19.0)).wrap());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builds::tests::{app, until, world};

    /// The picture the Engine takes by itself is one of the game as it is: another game, another picture. The one the
    /// maker took stays whatever they change.
    #[test]
    fn the_picture_is_of_the_newest_game() {
        let f = world();
        let mut h = app(&f);
        let paint = |h: &mut crate::builds::tests::Harness, colour: &str| h.state_mut().set_file("scripts/main.lua", format!("function draw() gfx.clear('#102030') gfx.rect(4, 4, 20, 20, '{colour}') end").into_bytes());
        let shows = |e: &Editor, want: [u8; 3]| {
            let c = e.cover.as_ref().filter(|c| !c.busy)?;
            let img = pxs_runtime::sheet::Image::from_png(c.png.as_ref()?).ok()?;
            img.rgba.chunks(4).any(|p| p[..3] == want).then_some(c.chosen)
        };
        paint(&mut h, "#ff0000");
        h.state_mut().view = View::Share;
        until(&mut h, "a picture is there", |e| shows(e, [255, 0, 0]) == Some(false));
        paint(&mut h, "#0000ff");
        until(&mut h, "the newest is there", |e| shows(e, [0, 0, 255]) == Some(false));
        h.state_mut().cover.as_mut().unwrap().chosen = true;
        paint(&mut h, "#00ff00");
        h.run_steps(5);
        assert_eq!(shows(h.state(), [0, 0, 255]), Some(true));
        // "Another picture" is let go of with the page
        h.state_mut().wants_cover = true;
        h.run_steps(2);
        assert!(!h.state().wants_cover);
    }
}
