//! The pages for those who like to look inside a game: its assets, its scripts, its export in detail, its log and the
//! guides. They stand behind the gear (gear.rs).

use crate::app::{Editor, View};
use crate::i18n::tr;
use crate::theme::{self, bold, gold, muted, plain};
use egui::{Color32, RichText, Ui};

impl Editor {
    /// Which sets of assets the open game uses, to tick on and off. Its own always stays.
    fn packages_of_game(&mut self, ui: &mut Ui) {
        let sets: Vec<pxs_api::ProjectRow> = self.projects.iter().filter(|p| !p.is_game() && p.shared.is_empty()).cloned().collect();
        let Some(game) = self.project.clone().filter(|_| !sets.is_empty() && !self.file_only()) else { return };
        let using_names: Vec<String> = game.packages.iter().filter(|p| !p.shared).map(|p| p.name.clone()).collect();
        let head = if using_names.is_empty() { "Assets: its own only".to_string() } else { format!("Assets: {}", using_names.join(", ")) };
        egui::CollapsingHeader::new(muted(head)).id_salt(("packages", &game.id)).default_open(false).show(ui, |ui| {
            let mut using: Vec<String> = game.packages.iter().filter(|p| !p.shared).map(|p| p.id.clone()).collect();
            let mut changed = false;
            for p in game.packages.iter().filter(|p| p.shared) {
                ui.add_enabled(false, egui::Checkbox::new(&mut true, format!("its own · {}", p.assets)))
                    .on_disabled_hover_text(tr("What you ask for in this game is built here"));
            }
            for s in &sets {
                let mut on = using.contains(&s.id);
                if ui.checkbox(&mut on, format!("{} · {}", s.name, s.assets)).changed() {
                    if on {
                        using.push(s.id.clone());
                    } else {
                        using.retain(|x| x != &s.id);
                    }
                    changed = true;
                }
            }
            if changed {
                let (c, id) = (self.client.clone(), game.id.clone());
                self.jobs.spawn(move || crate::app::Msg::Changed(c.set_packages(&id, &using).map(|_| ()).map_err(|e| e.to_string())));
            }
        });
        ui.add_space(4.0);
    }

    /// Our library's pictures: a press puts one on Art Direction, where the maker's AI finds it, or takes it off.
    fn references(&mut self, ui: &mut Ui) {
        ui.label(muted("Pictures from our library. Click one to put it on Art Direction, as a picture your game should come close to."));
        ui.add_space(8.0);
        // (whole tiles in rows, the rest behind Show all: no carousel without an end)
        let mut items: Vec<_> = self.library.clone();
        let all = items.len();
        if !self.refs_all {
            items.truncate(tile_cols(ui, TILE.x) * SHELF_ROWS);
        }
        let shown = items.len();
        let mut picked = None;
        tile_grid(ui, "refs", shown, TILE, |ui, k, rect| {
            let it = &items[k];
            let key = format!("ref:{}", it.id);
            self.fetch_picture(key.clone(), it.picture_url.clone());
            let on = self.referred(&it.id);
            if tile(ui, rect, ("ref", &it.id), self.tex.get(&key).map(|t| &t.handle), &it.name, on).on_hover_text(&it.name).clicked() {
                picked = Some(pxs_deck::facts::Reference { from: "library".into(), id: it.id.clone(), name: it.name.clone() });
            }
        });
        if let Some(r) = picked {
            self.refer(r);
        }
        more(ui, &mut self.refs_all, shown, all);
    }

    /// The things the engine knows well: a press copies the name of one, for the maker's AI.
    fn ready_made(&mut self, ui: &mut Ui) {
        ui.label(muted("Things the engine knows well. Click one to copy its name for your AI."));
        ui.add_space(8.0);
        let mut list: Vec<_> = self.recipes.clone();
        let all = list.len();
        if !self.recipes_all {
            list.truncate(tile_cols(ui, TILE.x) * SHELF_ROWS);
        }
        let shown = list.len();
        let mut picked = None;
        tile_grid(ui, "recipes", shown, TILE, |ui, k, rect| {
            let r = &list[k];
            let key = format!("recipe:{}", r.name);
            let url = if r.picture_url.is_empty() { format!("/api/app/recipes/{}.png", pxs_api::client::seg(&r.name)) } else { r.picture_url.clone() };
            self.fetch_picture(key.clone(), url);
            if tile(ui, rect, ("recipe", &r.name), self.tex.get(&key).map(|t| &t.handle), &r.name.replace('-', " "), false).on_hover_text(&r.about).clicked() {
                picked = Some(r.name.clone());
            }
        });
        if let Some(name) = picked {
            self.copy_name(ui, &name);
        }
        more(ui, &mut self.recipes_all, shown, all);
    }

    /// Copies a name for the maker's AI, and says so.
    fn copy_name(&mut self, ui: &Ui, name: &str) {
        ui.ctx().copy_text(name.to_string());
        self.say_once("Copied");
    }

    /// The project's assets as their animated sheets; a click opens one on the stage.
    pub fn asset_grid(&mut self, ui: &mut Ui, size: f32, big: bool) {
        let Some(p) = self.project.clone() else { return };
        if p.assets.is_empty() {
            ui.label(muted("Nothing here: your AI draws this game with code."));
            return;
        }
        let t = ui.input(|i| i.time);
        // (whole tiles in rows across the width there is, like the references)
        let size2 = egui::vec2(size + 24.0, size + if big { 54.0 } else { 36.0 });
        let mut clicked: Option<String> = None;
        tile_grid(ui, "assets", p.assets.len(), size2, |ui, k, rect| {
            let a = &p.assets[k];
            let res = ui.interact(rect, ui.scope_id().with(("asset", &a.id)), egui::Sense::click());
            let fill = if res.hovered() { theme::LIFT } else { theme::WELL };
            ui.painter().rect_filled(rect, 0.0, fill);
            let pic = egui::Rect::from_min_size(rect.min + egui::vec2(12.0, 8.0), egui::vec2(size, size));
            match self.tex.get(&a.id) {
                Some(tx) => sprite_at(ui, pic, tx, t),
                None => {
                    ui.put(egui::Rect::from_center_size(pic.center(), egui::vec2(20.0, 20.0)), egui::Spinner::new());
                }
            }
            let line = |top: f32| egui::Rect::from_min_max(egui::pos2(rect.left() + 6.0, top), egui::pos2(rect.right() - 6.0, top + 18.0));
            let name = RichText::new(&a.name).size(if big { 13.0 } else { 11.5 }).color(theme::TEXT);
            ui.put(line(pic.bottom() + 6.0), egui::Label::new(name).truncate().selectable(false));
            if big {
                ui.put(line(pic.bottom() + 26.0), egui::Label::new(muted(format!("{} · {} sides · {} frames", a.kind, a.sides, a.frames)).size(11.0)).truncate().selectable(false));
            }
            res.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &a.name));
            if res.on_hover_text(tr("Click to open it on the stage")).clicked() {
                clicked = Some(a.id.clone());
            }
        });
        if let Some(id) = clicked {
            self.open_on_stage(id);
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));
    }

    pub fn assets_view(&mut self, ui: &mut Ui) {
        if self.open_asset.is_some() {
            self.stage_view(ui);
            return;
        }
        let Some(p) = self.project.clone() else { return };
        // (a game in its save file alone has the assets its file holds: nothing ready-made can be added to it)
        let alone = self.file_only();
        let shelf = if alone { 0 } else { self.shelf.unwrap_or(if p.assets.is_empty() && !self.recipes.is_empty() { 1 } else { 0 }) };
        let choice = !alone && (!self.recipes.is_empty() || !self.library.is_empty());
        ui.horizontal(|ui| {
            if !choice {
                return;
            }
            let counts = [("In this game", p.assets.len()), ("Ready-made", self.recipes.len()), ("References", self.library.len())];
            for (k, (name, n)) in counts.into_iter().enumerate() {
                if (k == 0 || n > 0 && !alone) && ui.selectable_label(shelf == k as u8, format!("{} · {n}", tr(name))).clicked() {
                    self.shelf = Some(k as u8);
                }
            }
        });
        ui.add_space(4.0);
        if shelf == 0 {
            if alone && !p.assets.is_empty() {
                ui.label(muted(crate::savefile::ALONE));
            }
            self.packages_of_game(ui);
            ui.add_space(8.0);
        }
        egui::ScrollArea::vertical().id_salt(("shelf", shelf)).auto_shrink([false, false]).show(ui, |ui| {
            match shelf {
                1 => self.ready_made(ui),
                2 => self.references(ui),
                _ => self.asset_grid(ui, 112.0, true),
            }
            ui.add_space(24.0);
        });
    }

    pub fn scripts_view(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if self.to_save() && gold(ui, "Save").clicked() {
                self.save();
            }
            let files: Vec<String> = self.work.files.keys().filter(|k| k.ends_with(".lua") || k.as_str() == "game.json").cloned().collect();
            for f in files {
                let on = f == self.script;
                let dirty = self.work.dirty.contains(&f);
                if ui.selectable_label(on, format!("{}{}", f.trim_start_matches("scripts/"), if dirty { " •" } else { "" })).clicked() && !on {
                    self.save_script_text();
                    self.open_script(f);
                }
            }
        });
        self.changed_by(ui);
        let before = self.script_text.clone();
        let typing = egui::ScrollArea::vertical().id_salt("code").show(ui, |ui| {
            if self.only_look() {
                // (to read and to select in, not to type in)
                ui.add(egui::TextEdit::multiline(&mut self.script_text.as_str()).code_editor().desired_rows(24).desired_width(f32::INFINITY));
                return false;
            }
            ui.add(egui::TextEdit::multiline(&mut self.script_text).code_editor().desired_rows(24).desired_width(f32::INFINITY).lock_focus(true)).has_focus()
        });
        if before != self.script_text {
            self.save_script_text();
        }
        self.typing_game = typing.inner && self.script == "game.json";
    }

    /// One asset, large: every side, every movement, played or stepped.
    pub fn stage_view(&mut self, ui: &mut Ui) {
        let Some(id) = self.open_asset.clone() else { return };
        let Some(a) = self.project.as_ref().and_then(|p| p.assets.iter().find(|a| a.id == id).cloned()) else {
            self.open_asset = None;
            return;
        };
        ui.horizontal(|ui| {
            if plain(ui, "‹ All assets").clicked() {
                self.open_asset = None;
            }
            ui.label(bold(&a.name, 24.0));
            let mut facts = vec![a.kind.clone(), format!("{}×{} px", a.cell[0], a.cell[1]), format!("{} sides", a.sides.max(1))];
            if !a.package.is_empty() {
                let name = self.project.as_ref().and_then(|p| p.packages.iter().find(|k| k.id == a.package || k.name == a.package)).map(|k| if k.shared { "its own package".to_string() } else { k.name.clone() });
                facts.push(format!("from {}", name.unwrap_or_else(|| a.package.clone())));
            }
            ui.label(muted(facts.join(" · ")));
            self.asset_changed_by(ui, &a);
        });
        if self.open_asset.is_none() {
            return;
        }
        ui.add_space(6.0);
        // the movements, as tabs
        let mut anims = vec!["default".to_string()];
        anims.extend(a.moves.iter().cloned());
        if !anims.contains(&self.stage.anim) {
            self.stage.anim = "default".into();
        }
        ui.horizontal_wrapped(|ui| {
            for m in &anims {
                let label = if m == "default" { "first".to_string() } else { m.clone() };
                if ui.selectable_label(self.stage.anim == *m, label).clicked() {
                    self.stage.anim = m.clone();
                    self.stage.frame = 0;
                }
            }
        });
        let key = crate::app::tex_key(&a.id, &self.stage.anim);
        let Some(tx) = self.tex.get(&key) else {
            ui.horizontal(|ui| {
                theme::waiting(ui, self.show.paused);
                ui.label(muted("The sheet is coming…"));
            });
            if let Some(a2) = self.project.as_ref().and_then(|p| p.assets.iter().find(|x| x.id == id).cloned()) {
                let anim = self.stage.anim.clone();
                self.fetch_sheet(&a2, &anim);
            }
            return;
        };
        let rows = (tx.size[1] / tx.cell[1].max(1)).max(1);
        let frames = tx.frames.max(1);
        // the controls: sides, playing, size, ground
        ui.horizontal_wrapped(|ui| {
            if rows > 1 {
                ui.label(muted("Side"));
                if plain(ui, "‹").on_hover_text(tr("Turn left ( , )")).clicked() {
                    self.stage.dir = (self.stage.dir + rows - 1) % rows;
                }
                ui.label(tr(&format!("{} / {}", self.stage.dir % rows + 1, rows)));
                if plain(ui, "›").on_hover_text(tr("Turn right ( . )")).clicked() {
                    self.stage.dir = (self.stage.dir + 1) % rows;
                }
                ui.add_space(10.0);
            }
            if plain(ui, if self.stage.paused { "Play" } else { "Pause" }).on_hover_text(tr("Space")).clicked() {
                self.stage.paused = !self.stage.paused;
            }
            if self.stage.paused && frames > 1 {
                if plain(ui, "‹").clicked() {
                    self.stage.frame = (self.stage.frame + frames - 1) % frames;
                }
                ui.label(tr(&format!("frame {} / {}", self.stage.frame % frames + 1, frames)));
                if plain(ui, "›").clicked() {
                    self.stage.frame = (self.stage.frame + 1) % frames;
                }
            }
            ui.add_space(10.0);
            ui.label(muted("Size"));
            ui.selectable_value(&mut self.stage.zoom, 0, tr("Fit"));
            for z in [1u32, 2, 4, 8] {
                ui.selectable_value(&mut self.stage.zoom, z, format!("{z}×"));
            }
            ui.add_space(10.0);
            ui.label(muted("Ground"));
            for (b, n) in [(0u8, "Dark"), (1, "Light"), (2, "Checks")] {
                ui.selectable_value(&mut self.stage.bg, b, n);
            }
        });
        // keys while nothing types: , . turn, space plays
        if ui.ctx().memory(|m| m.focused().is_none()) {
            ui.input(|i| {
                if i.key_pressed(egui::Key::Comma) {
                    self.stage.dir = (self.stage.dir + rows - 1) % rows;
                }
                if i.key_pressed(egui::Key::Period) {
                    self.stage.dir = (self.stage.dir + 1) % rows;
                }
                if i.key_pressed(egui::Key::Space) {
                    self.stage.paused = !self.stage.paused;
                }
            });
        }
        ui.add_space(6.0);
        // the stage
        let room = egui::vec2(ui.available_width(), (ui.available_height() - if rows > 1 { 80.0 } else { 12.0 }).max(220.0));
        let (rect, _) = ui.allocate_exact_size(room, egui::Sense::hover());
        let p = ui.painter_at(rect);
        match self.stage.bg {
            1 => {
                p.rect_filled(rect, 0.0, Color32::from_rgb(0xe8, 0xe6, 0xdf));
            }
            2 => {
                p.rect_filled(rect, 0.0, Color32::from_rgb(0x2a, 0x2e, 0x40));
                let s = 16.0;
                let (nx, ny) = ((rect.width() / s) as i32 + 1, (rect.height() / s) as i32 + 1);
                for y in 0..ny {
                    for x in 0..nx {
                        if (x + y) % 2 == 0 {
                            p.rect_filled(egui::Rect::from_min_size(rect.min + egui::vec2(x as f32 * s, y as f32 * s), egui::vec2(s, s)).intersect(rect), 0.0, Color32::from_rgb(0x22, 0x26, 0x36));
                        }
                    }
                }
            }
            _ => {
                p.rect_filled(rect, 0.0, theme::WELL);
            }
        }
        let (cw, ch) = (tx.cell[0] as f32, tx.cell[1] as f32);
        let fit = ((room.x - 40.0) / cw).min((room.y - 40.0) / ch);
        let k = if self.stage.zoom == 0 { if fit >= 1.0 { fit.floor() } else { fit } } else { self.stage.zoom as f32 };
        let f = if self.stage.paused { self.stage.frame % frames } else { ((ui.input(|i| i.time) * tx.fps as f64) as u32) % frames };
        if !self.stage.paused {
            self.stage.frame = f;
        }
        let row = self.stage.dir % rows;
        let (w, h) = (tx.size[0] as f32, tx.size[1] as f32);
        let uv = egui::Rect::from_min_size(egui::pos2(f as f32 * cw / w, row as f32 * ch / h), egui::vec2(cw / w, ch / h));
        let draw = egui::Rect::from_center_size(rect.center(), egui::vec2(cw * k, ch * k));
        p.image(tx.handle.id(), draw, uv, Color32::WHITE);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(30));
        // the sides at a glance, as a strip under the stage
        if rows > 1 {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let s = 56.0;
                for r in 0..rows {
                    let (cell, resp) = ui.allocate_exact_size(egui::vec2(s, s), egui::Sense::click());
                    let on = r == row;
                    ui.painter().rect_filled(cell, 0.0, if on { theme::SKY_DIM } else { theme::RAISED });
                    let kk = ((s - 8.0) / cw.max(ch)).min(4.0);
                    let uv = egui::Rect::from_min_size(egui::pos2(0.0, r as f32 * ch / h), egui::vec2(cw / w, ch / h));
                    ui.painter().image(tx.handle.id(), egui::Rect::from_center_size(cell.center(), egui::vec2(cw * kk, ch * kk)), uv, Color32::WHITE);
                    if resp.clicked() {
                        self.stage.dir = r;
                    }
                }
            });
        }
    }

    pub fn export_view(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical().id_salt("export").auto_shrink([false, false]).show(ui, |ui| self.export_settings(ui));
    }

    /// The platforms, what happens with the archives, the build and its log.
    fn export_settings(&mut self, ui: &mut Ui) {
        ui.scope(|ui| {
            ui.label(bold("Say what you need", 16.0));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.export_ask).hint_text(tr("for Windows and Linux, then upload to itch.io me/my-game")).desired_width(ui.available_width() - 150.0));
                if gold(ui, "Set up").clicked() {
                    let installed = self.installed_plugins();
                    let said = crate::exporting::setup_from_words(&self.export_ask, &mut self.prefs, &installed);
                    self.status = said.join(", ");
                    self.save_prefs();
                }
            });
            ui.label(muted("Setting up an export is done here on your machine and costs nothing."));
        });
        ui.add_space(8.0);
        ui.label(bold("Platforms", 16.0));
        let players = Editor::players();
        ui.horizontal_wrapped(|ui| {
            for t in pxs_export::Target::ALL {
                let mut on = self.prefs.targets.contains(t.key());
                let have = pxs_export::player_for(&players, t).is_some();
                let label = match (t, have) {
                    (pxs_export::Target::Web, _) => tr("Web (a folder for any web server)"),
                    (pxs_export::Target::MacOS, false) => tr(&format!("{} (needs the Mac build)", t.label())),
                    (_, false) => tr("{1} (its player is missing here)").replace("{1}", t.label()),
                    _ => t.label().to_string(),
                };
                if ui.checkbox(&mut on, label).changed() {
                    if on { self.prefs.targets.insert(t.key().into()) } else { self.prefs.targets.remove(t.key()) };
                    self.save_prefs();
                }
            }
        });
        ui.add_space(6.0);
        ui.label(bold("Then", 16.0));
        let installed = self.installed_plugins();
        ui.horizontal_wrapped(|ui| {
            if ui.selectable_label(self.prefs.plugin.is_none(), tr("Keep the archives")).clicked() {
                self.prefs.plugin = None;
            }
            for m in &installed {
                if ui.selectable_label(self.prefs.plugin.as_deref() == Some(&m.id), &m.name).clicked() {
                    self.prefs.plugin = Some(m.id.clone());
                }
            }
        });
        if let Some(m) = installed.iter().find(|m| Some(&m.id) == self.prefs.plugin.as_ref()) {
            let held = self.plugin_held(&m.id);
            ui.scope(|ui| {
                ui.label(bold(&m.name, 15.0));
                if held {
                    // (the catalogue withdrew it: it does not run until its owner decided, on the Plugins page)
                    ui.label(RichText::new(tr("The catalogue withdrew this plugin. It does not run until you decide.")).color(theme::GOLD));
                    if plain(ui, "Open Plugins to decide").clicked() {
                        self.view = View::Store;
                    }
                }
                if m.from_folder() {
                    ui.label(RichText::new(tr("Loaded from a folder on this computer. Nobody has tested or reviewed it.")).color(theme::GOLD));
                }
                if m.stub {
                    ui.label(muted("A first version: it prepares everything and calls the platform's tool."));
                }
                let entry = self.prefs.plugin_settings.entry(m.id.clone()).or_default();
                for s in &m.settings {
                    ui.horizontal(|ui| {
                        ui.label(if s.label.is_empty() { &s.key } else { &s.label });
                        let v = entry.entry(s.key.clone()).or_insert_with(|| s.default.clone().unwrap_or_default());
                        // (the manifest's example shows what belongs here)
                        ui.add(egui::TextEdit::singleline(v).hint_text(s.example.clone().unwrap_or_default()).desired_width(260.0));
                    });
                }
                for k in &m.permissions.env {
                    ui.horizontal(|ui| {
                        ui.label(tr(&format!("{k} (kept in the keychain)")));
                        let kept = crate::plugins::secret_name(&m.id, k);
                        let mut v = self.secrets.get(&kept).unwrap_or_default();
                        if ui.add(egui::TextEdit::singleline(&mut v).password(true).desired_width(260.0)).changed() {
                            let _ = self.secrets.set(&kept, &v);
                        }
                    });
                }
                if !m.permissions.exec.is_empty() {
                    ui.label(muted(format!("It may run: {}", m.permissions.exec.join(", "))));
                    ui.label(muted("A program it starts can do whatever you can on this computer."));
                }
            });
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if self.exporting {
                theme::waiting(ui, self.show.paused);
            } else if ui.add_enabled_ui(!self.waits_for_play(), |ui| gold(ui, "Build export").clicked()).inner {
                self.save_prefs();
                self.export();
            }
            ui.label(muted(format!("into {}", crate::savefile::place(&crate::app::data_dir().join("exports")))));
        });
        if self.waits_for_play() {
            ui.label(RichText::new(tr(crate::savefile::WAITS)).color(theme::GOLD));
        }
        if !self.export_log.is_empty() {
            let mut log = self.export_log.clone();
            console(ui, &mut log, 200.0);
        }
    }

    pub fn help_view(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            for (i, (title, _)) in crate::help::GUIDES.iter().enumerate() {
                ui.selectable_value(&mut self.help, i, tr(title));
            }
        });
        ui.add_space(10.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| crate::help::show(ui, crate::help::guide(crate::i18n::now(), self.help)));
    }

    /// What the game printed, what the Engine's own check says of its rules, and the way to its first run again.
    pub fn log_view(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if !self.console.is_empty() && plain(ui, "Clear the log").clicked() {
                self.console.clear();
                self.console_foreign = false;
            }
            // (what the game saved is kept for it in the app's data folder: this forgets it)
            let kept = self.play.as_ref().map_or_else(|| crate::app::save_path(&self.work.project).exists(), |p| p.save.kept());
            if kept && plain(ui, "Forget what the game saved").on_hover_text(tr("Its best scores and progress: the next run is a first one again")).clicked() {
                self.clear_save();
            }
        });
        ui.add_space(8.0);
        self.rules_part(ui);
        if self.console.is_empty() {
            ui.label(muted("Your game has said nothing so far."));
            return;
        }
        let h = ui.available_height() - 24.0;
        console(ui, &mut self.console, h.max(120.0));
    }

    /// What the Engine's own check says of the game's rules (pxs_runtime::rules), for a game that has some and runs.
    fn rules_part(&mut self, ui: &mut Ui) {
        let Some(rules) = self.play.as_ref().map(|p| p.rt.rules()).filter(|r| r.any()) else { return };
        let found: Vec<&String> = rules.flaws.iter().chain(&rules.broken).collect();
        if found.is_empty() {
            ui.label(tr("The game keeps to its rules."));
        } else {
            for f in found.iter().take(12) {
                ui.label(RichText::new(f.as_str()).color(theme::BAD));
            }
            if plain(ui, "Copy for your AI").clicked() {
                let list = found.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n");
                self.copy(ui, format!("The engine's check of logic/game.machine.json found this. Change the Lua, the rules or both, so they agree:\n{list}"));
            }
        }
        ui.add_space(8.0);
    }
}

/// The sprite's current frame in a given place, at a whole multiple of its pixels where it fits.
pub(crate) fn sprite_at(ui: &Ui, rect: egui::Rect, tx: &crate::app::Tex, t: f64) {
    let f = ((t * tx.fps as f64) as u32) % tx.frames.max(1);
    let (w, h) = (tx.size[0] as f32, tx.size[1] as f32);
    let uv = egui::Rect::from_min_size(egui::pos2(f as f32 * tx.cell[0] as f32 / w, 0.0), egui::vec2(tx.cell[0] as f32 / w, tx.cell[1] as f32 / h));
    let k = (rect.width() / tx.cell[0] as f32).min(rect.height() / tx.cell[1] as f32).max(0.1);
    let k = if k >= 1.0 { k.floor() } else { k };
    let draw = egui::Rect::from_center_size(rect.center(), egui::vec2(tx.cell[0] as f32 * k, tx.cell[1] as f32 * k));
    ui.painter().image(tx.handle.id(), draw, uv, Color32::WHITE);
}

fn console(ui: &mut Ui, lines: &mut Vec<String>, h: f32) {
    if lines.len() > 500 {
        lines.drain(..lines.len() - 500);
    }
    egui::Frame::new().fill(theme::WELL.now()).inner_margin(12).show(ui, |ui| {
        ui.set_min_height(h);
        ui.set_width(ui.available_width());
        egui::ScrollArea::vertical().id_salt(h as i32).max_height(h).stick_to_bottom(true).show(ui, |ui| {
            for l in lines.iter() {
                ui.label(RichText::new(l).monospace().size(12.5).color(theme::MUTED));
            }
        });
    });
}

/// The day (UTC) of a time in milliseconds, as 2026-12-23.
pub fn day(ms: i64) -> String {
    // (days since 1970-01-01 to a date of the calendar: the era of 400 years, the year in it, the day of that year)
    let z = ms.div_euclid(86_400_000) + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{m:02}-{d:02}", yoe + era * 400 + if m <= 2 { 1 } else { 0 })
}

pub fn mb(b: u64) -> String {
    if b >= 1 << 30 {
        format!("{:.1} GB", b as f64 / (1u64 << 30) as f64)
    } else if b >= 1 << 20 {
        format!("{:.0} MB", b as f64 / (1u64 << 20) as f64)
    } else {
        format!("{} KB", b.div_ceil(1024))
    }
}

/// Show all (n) under a grid that holds back some of its items, Show fewer when it shows them all.
pub(crate) fn more(ui: &mut Ui, all_shown: &mut bool, shown: usize, all: usize) {
    if *all_shown && all > 0 {
        if theme::link(ui, "Show fewer").clicked() {
            *all_shown = false;
        }
    } else if shown < all && theme::link(ui, &format!("Show all ({all})")).clicked() {
        *all_shown = true;
    }
    ui.add_space(6.0);
}

/// The size of a tile in the grids of references and ready-made things.
pub(crate) const TILE: egui::Vec2 = egui::vec2(96.0, 100.0);
/// How many rows of a shelf show before "Show all".
const SHELF_ROWS: usize = 8;
const TILE_GAP: f32 = 8.0;

/// How many tiles of this width fit across, in what is really visible of the page (not what a scroll area offers).
pub(crate) fn tile_cols(ui: &Ui, w: f32) -> usize {
    let room = ui.available_width().min(ui.clip_rect().right() - ui.cursor().left()).max(w);
    (((room + TILE_GAP) / (w + TILE_GAP)).floor() as usize).max(1)
}

/// Lays out n tiles of one size in rows across the width there is, and lets `f` fill each.
pub(crate) fn tile_grid(ui: &mut Ui, salt: &str, n: usize, size: egui::Vec2, mut f: impl FnMut(&mut Ui, usize, egui::Rect)) {
    if n == 0 {
        return;
    }
    let cols = tile_cols(ui, size.x);
    let rows = n.div_ceil(cols);
    let total = egui::vec2(cols as f32 * (size.x + TILE_GAP) - TILE_GAP, rows as f32 * (size.y + TILE_GAP) - TILE_GAP);
    let (area, _) = ui.allocate_exact_size(egui::vec2(total.x.min(ui.available_width()), total.y), egui::Sense::hover());
    // (the tiles are drawn in a child of their own: what is put inside them never moves the page's cursor)
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(area).id_salt(salt));
    for k in 0..n {
        let (r, c) = (k / cols, k % cols);
        let at = area.min + egui::vec2(c as f32 * (size.x + TILE_GAP), r as f32 * (size.y + TILE_GAP));
        let rect = egui::Rect::from_min_size(at, size);
        inner.push_id((salt, k), |ui| f(ui, k, rect));
    }
}

/// One tile: its picture in the square above, its name on one line below (cut with an ellipsis), sky when chosen.
pub(crate) fn tile(ui: &mut Ui, rect: egui::Rect, id: impl std::hash::Hash + std::fmt::Debug, picture: Option<&egui::TextureHandle>, name: &str, on: bool) -> egui::Response {
    let res = ui.interact(rect, ui.scope_id().with(id), egui::Sense::click());
    let fill = if on { theme::LIFT } else if res.hovered() { theme::LIFT } else { theme::RISE };
    ui.painter().rect_filled(rect, 0.0, fill);
    let pic = egui::Rect::from_min_size(rect.min + egui::vec2(8.0, 8.0), egui::vec2(rect.width() - 16.0, rect.height() - 34.0));
    match picture {
        Some(t) => {
            let [w, h] = t.resolution();
            let k = (pic.width() / w as f32).min(pic.height() / h as f32);
            let k = if k >= 1.0 { k.floor() } else { k };
            let draw = egui::Rect::from_center_size(pic.center(), egui::vec2(w as f32 * k, h as f32 * k));
            ui.painter().image(t.id(), draw, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        }
        None => {
            ui.put(egui::Rect::from_center_size(pic.center(), egui::vec2(20.0, 20.0)), egui::Spinner::new());
        }
    }
    let label = egui::Rect::from_min_max(egui::pos2(rect.left() + 6.0, rect.bottom() - 24.0), egui::pos2(rect.right() - 6.0, rect.bottom() - 4.0));
    ui.put(label, egui::Label::new(RichText::new(name).size(11.5).color(if on { theme::SKY } else { theme::TEXT })).truncate().selectable(false));
    res.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
    res
}
