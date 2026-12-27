//! The gear: one page in plain words for everything that is not the game itself. Whose AI builds here, the language,
//! who builds along, what the game was before, where it lies, the account. At its very end the ways inside, for those who
//! like to look there: they open the pages of views.rs and plugins.rs.

use crate::app::{Editor, View};
use crate::head::{column, page, WIDE};
use crate::i18n::tr;
use crate::leaving::Way;
use crate::theme::{self, muted};
use egui::{Rect, RichText, Sense, Ui, UiBuilder, pos2, vec2};

/// How wide the words of the page get, and how far its parts stand from each other.
const WORDS: f32 = 720.0;
const APART: f32 = 40.0;

fn head(ui: &mut Ui, words: &str) {
    ui.add_space(APART);
    theme::headline(ui, words, 26.0);
    ui.add_space(2.0);
}

impl Editor {
    pub fn settings_view(&mut self, ui: &mut Ui, all: Rect) {
        let rest = self.low(ui, all);
        page(ui, rest, WORDS, "gear", |ui| {
            ui.add_space(26.0 - APART);
            head(ui, "Your AI");
            self.ai_part(ui);
            head(ui, "Language");
            self.language_part(ui);
            if self.game_open() && !self.only_look() {
                head(ui, "People who build with you");
                self.people_part(ui);
                head(ui, "Earlier versions");
                self.versions_part(ui);
                head(ui, "The save file");
                self.file_part(ui);
            }
            head(ui, "Your account");
            self.account_part(ui);
            head(ui, "For those who like to look inside");
            self.inside_part(ui);
        });
    }

    fn ai_part(&mut self, ui: &mut Ui) {
        if !self.knows_an_ai() {
            ui.label(tr("It writes the game, and you talk to it. Connect it once."));
            ui.add_space(8.0);
            if theme::press(ui, "Connect your AI").clicked() {
                self.view = View::Connect;
            }
            return;
        }
        let name = self.ai_name();
        let words = if self.mcp.on() { self.ai_says().unwrap_or_else(|| tr("{1} is connected. Tell it what to build.").replace("{1}", &name)) } else { tr("{1} was connected here. It is switched off now.").replace("{1}", &name) };
        ui.label(words);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 20.0;
            if theme::link(ui, "Connect another AI").clicked() {
                self.view = View::Connect;
            }
            if self.mcp.on() {
                if theme::link(ui, "Switch it off").clicked() {
                    self.set_mcp(false);
                }
            } else if theme::link(ui, "Switch it on again").clicked() {
                self.set_mcp(true);
            }
        });
        if let Some(e) = &self.mcp.error {
            ui.label(RichText::new(e).color(theme::BAD));
        }
    }

    fn language_part(&mut self, ui: &mut Ui) {
        let now = crate::i18n::now();
        let name = |c: &str| crate::i18n::LANGS.iter().find(|(k, _)| *k == c).map(|(_, n)| *n).unwrap_or("English");
        let shown = if self.prefs.lang.is_empty() { format!("{} ({})", name(now), tr("as the system")) } else { name(now).to_string() };
        egui::ComboBox::from_id_salt("lang").width(280.0).selected_text(shown).show_ui(ui, |ui| {
            let mut pick = self.prefs.lang.clone();
            ui.selectable_value(&mut pick, String::new(), format!("{} · {}", tr("As the system"), name(crate::i18n::system())));
            for (code, own) in crate::i18n::LANGS {
                ui.selectable_value(&mut pick, code.to_string(), *own);
            }
            if pick != self.prefs.lang {
                self.prefs.lang = pick;
                crate::i18n::set(&self.prefs.lang);
                theme::apply(ui.ctx());
                self.save_prefs();
            }
        });
    }

    fn people_part(&mut self, ui: &mut Ui) {
        if let Some(owner) = self.theirs() {
            ui.label(if owner.is_empty() { tr("This game is somebody else's, and you build along.") } else { tr("This is {1}'s game, and you build along.").replace("{1}", &owner) });
        } else if self.file_only() {
            ui.label(tr("Just you so far. Your game lives on this computer; once you have shared it, others can build along."));
        } else {
            ui.label(tr("You ask somebody to join you on pixelart.studio. Then the game stands on their wall as well."));
            if theme::link(ui, "Open pixelart.studio").clicked() {
                crate::bridge::web(&format!("{}/app", self.prefs.server));
            }
        }
    }

    /// The versions as pictures, each to go back to.
    fn versions_part(&mut self, ui: &mut Ui) {
        self.want_versions();
        let Some(all) = &self.versions.all else {
            theme::waiting(ui, self.show.paused);
            return;
        };
        if all.is_empty() {
            ui.label(muted("Every time your game changes and runs, it is kept here as it was."));
            return;
        }
        ui.label(muted("Nothing is lost: what is there now is kept as well when you go back."));
        ui.add_space(8.0);
        const COLS: usize = 4;
        const GAP: f32 = 12.0;
        let wide = ((ui.available_width() - GAP * (COLS as f32 - 1.0)) / COLS as f32).floor();
        let shown = if self.all_versions { all.len() } else { all.len().min(COLS * 2) };
        let more = all.len() > shown;
        let mut back = None;
        for (row, list) in all[..shown].chunks(COLS).enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                for (i, v) in list.iter().enumerate() {
                    let (rect, r) = ui.allocate_exact_size(vec2(wide, (wide * 9.0 / 16.0).round() + 30.0), Sense::click());
                    let pic = Rect::from_min_max(rect.min, pos2(rect.max.x, rect.max.y - 30.0));
                    let (when, does) = (crate::versions::ago(v.saved), tr("Go back to this"));
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{when}: {does}")));
                    let lit = r.hovered() || r.has_focus();
                    ui.painter().rect_filled(pic, 0.0, theme::WELL);
                    if let Some(s) = &v.still {
                        let id = egui::Id::unique(("version", &v.path, v.saved));
                        let tex = ui.data(|d| d.get_temp::<egui::TextureHandle>(id)).unwrap_or_else(|| {
                            let px = s.px.iter().map(|c| egui::Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, *c as u8)).collect();
                            let t = ui.ctx().load_texture("version", egui::ColorImage::new([s.w, s.h], px), egui::TextureOptions::NEAREST);
                            ui.data_mut(|d| d.insert_temp(id, t.clone()));
                            t
                        });
                        ui.painter().image(tex.id(), pic, crate::clip::part(pic, s.w, s.h), egui::Color32::WHITE);
                    }
                    if lit {
                        ui.painter().rect_stroke(pic, 0.0, egui::Stroke::new(3.0, theme::PRESS), egui::StrokeKind::Inside);
                    }
                    let words = if lit { does } else { when };
                    let words = theme::cut(ui.painter(), &words, 13.5, theme::strong(), rect.width());
                    theme::words(ui.painter(), pos2(rect.min.x, rect.max.y - 13.0), egui::Align2::LEFT_CENTER, &words, 13.5, theme::strong(), if lit { theme::INK } else { theme::SECOND });
                    if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        back = Some(all[row * COLS + i].path.clone());
                    }
                }
            });
        }
        if more && theme::link(ui, "Show all").clicked() {
            self.all_versions = true;
        }
        if let Some(path) = back {
            self.go_back(&path);
        }
    }

    fn file_part(&mut self, ui: &mut Ui) {
        ui.label(muted("Your whole game in one file: to keep, to copy, to send to somebody."));
        let path = self.file.as_ref().filter(|f| !f.copy).map(|f| f.path.clone());
        if let Some(p) = &path {
            ui.label(crate::savefile::place(p));
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 20.0;
            if let Some(p) = &path && theme::link(ui, "Show in folder").clicked() {
                crate::savefile::show_in_folder(p);
            }
            let words = if path.is_some() { "Save it somewhere else…" } else { "Save to file…" };
            if ui.add_enabled_ui(self.can_save_to(), |ui| theme::link(ui, words)).inner.clicked() {
                self.ask_save_to();
            }
        });
    }

    fn account_part(&mut self, ui: &mut Ui) {
        if !self.signed_in() {
            ui.label(muted("You need none to build and play. To share a game you sign in once, and it costs nothing."));
            if theme::link(ui, "Sign in").clicked() {
                self.sign_in_for(View::Settings);
            }
            return;
        }
        if let Some(me) = &self.me {
            ui.label(&me.team.name);
            let st = &me.storage;
            // (said where it matters: when it gets tight)
            if st.read_only {
                ui.label(RichText::new(tr("Your place on pixelart.studio is full: what you change stays on this computer until there is room again.")).color(theme::BAD));
            } else if st.warn && st.quota > 0 {
                ui.label(muted(format!("{} of {} are used on pixelart.studio.", crate::views::mb(st.used), crate::views::mb(st.quota))));
            }
            if self.game_open() && !self.file_only() && self.has_sounds() {
                ui.label(muted("Sound files stay on this computer: pixelart.studio takes none."));
            }
        }
        if theme::link(ui, "Sign out").clicked() {
            // (a game that lives in its file alone stays open: nothing of it goes)
            if self.file_only() { self.sign_out() } else { self.go(Way::SignOut) }
        }
    }

    fn inside_part(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 22.0;
            for (view, name) in View::INSIDE {
                if (!view.of_a_game() || self.game_open()) && !(view == View::Export && self.only_look()) && theme::link_in(ui, &tr(name), 16.0, theme::INK.now(), theme::PRESS.now()).clicked() {
                    self.view = view;
                }
            }
        });
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.label(muted("Server"));
            ui.add(egui::TextEdit::singleline(&mut self.prefs.server).desired_width(300.0));
            if theme::link(ui, "Use").clicked() {
                self.save_prefs();
                let key = self.client.key.clone();
                self.client = pxs_api::Client::new(&self.prefs.server, key);
                // (nobody signed in: naming a server asks it nothing)
                self.plugins.forget();
                self.forget_posting();
                self.refresh();
                self.check_plugins(false);
            }
        });
        // (where the key is kept comes from the API crate, in English: said here in the chosen language)
        if self.signed_in() {
            let kind = match self.secrets.kind() {
                "the system keychain" => tr("the system keychain"),
                "a private file (no keychain on this machine)" => tr("a private file (no keychain on this machine)"),
                k => k.to_string(),
            };
            ui.label(muted(format!("Your key is kept in {kind}.")).size(13.0));
        }
        ui.label(RichText::new(format!("pixelart.studio Engine {}", pxs_api::VERSION)).color(theme::SECOND).size(13.0));
        ui.label(muted("Lua 5.4 © Lua.org, PUC-Rio (MIT). Inter © The Inter Project Authors, IBM Plex © IBM Corp., Nunito © The Nunito Project Authors (SIL OFL 1.1).").size(13.0));
        if theme::link(ui, "The Engine is free").clicked() {
            crate::bridge::web(&format!("{}/eula", self.prefs.server));
        }
    }

    /// The frame of a page behind the gear: the way back, its name, and the page itself with the room that is left.
    pub fn inside(&mut self, ui: &mut Ui, all: Rect, f: impl FnOnce(&mut Editor, &mut Ui)) {
        let rest = self.low(ui, all);
        let (x, w) = column(rest, WIDE);
        let rect = Rect::from_min_max(pos2(x, rest.min.y + 6.0), pos2(x + w, rest.max.y - 12.0));
        let ui = &mut ui.new_child(UiBuilder::new().max_rect(rect).id_salt(("inside", self.view.name())));
        if theme::link(ui, "Back to the settings").clicked() {
            self.view = View::Settings;
            return;
        }
        theme::headline(ui, self.view.name(), 34.0);
        ui.add_space(6.0);
        f(self, ui);
    }

    // --- signing in

    pub fn signin_view(&mut self, ui: &mut Ui, all: Rect) {
        let rest = self.low(ui, all);
        page(ui, rest, 640.0, "sign in", |ui| {
            ui.add_space(if rest.height() < 600.0 { 12.0 } else { 34.0 });
            theme::headline(ui, "Sign in", if rest.height() < 600.0 { 40.0 } else { 56.0 });
            ui.add_space(6.0);
            match &self.signin {
                None => {
                    ui.label(RichText::new(tr("Your browser opens, and there you sign in to pixelart.studio.")).size(17.0));
                    ui.add_space(16.0);
                    if theme::press(ui, "Open the browser").clicked() {
                        self.start_signin();
                    }
                }
                Some(c) => {
                    let (code, url) = (c.code.clone(), c.verify_url.clone());
                    ui.label(RichText::new(tr("Sign in there first, if it asks you to. Then your browser shows this code, and you press Connect.")).size(17.0));
                    ui.add_space(8.0);
                    ui.label(RichText::new(code).font(egui::FontId::monospace(52.0)).color(theme::PRESS));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        theme::waiting(ui, self.show.paused);
                        ui.label(muted("Waiting for you in the browser."));
                    });
                    if theme::link(ui, "Open the page again").clicked() {
                        crate::bridge::web(&url);
                    }
                }
            }
            ui.add_space(28.0);
            if theme::link(ui, "Not now").clicked() {
                self.signin = None;
                self.view = self.after_signin.take().unwrap_or(View::Games);
            }
            ui.add_space(28.0);
            egui::CollapsingHeader::new(muted("No browser on this computer?").size(14.0)).id_salt("paste").show(ui, |ui| {
                ui.label(muted("Then take a key from your page on pixelart.studio and paste it here."));
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.paste_key).hint_text("pxs_…").password(true).desired_width(320.0));
                    if theme::plain(ui, "Use this key").clicked() && self.paste_key.trim().starts_with("pxs_") {
                        let k = std::mem::take(&mut self.paste_key);
                        self.use_key(k.trim().to_string());
                    }
                });
            });
        });
    }
}
