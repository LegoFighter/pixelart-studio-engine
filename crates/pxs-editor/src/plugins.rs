//! Plugins as the person at the app meets them: what is installed on this machine, and the catalogue to get more
//! from, category by category, so that nobody has to load a list of everything.
//!
//! - **Installed** is this machine's: read from the app's folder, grouped by category, shown and usable with nobody
//!   signed in and without a network. Nothing here asks a server.
//! - **The catalogue** is the server's, and only for somebody signed in. The page opens on the categories (one
//!   request: names, a line each, how many plugins); opening a category asks for that category's page, a search is
//!   a request of its own, a plugin's entry is asked for when somebody presses Install, and its code only after
//!   their yes. A list of everything is never asked for. Of the installed plugins the app asks one thing: what the
//!   catalogue says of exactly these (ids and versions), at the start, when the page opens, and on a press.
//! - **Before the yes** the dialog says who wrote the plugin (pixelart.studio for the ones the catalogue marks as
//!   ours; else the author's name and that it comes from the community, reviewed and not written by us), its
//!   licence, and exactly which programs it may run and which environment it is given.
//! - **A newer version** is said, never installed by itself. Where it may do more than the one installed, the
//!   dialog asks again and names what is new.
//! - **A withdrawn plugin** is said in words with the catalogue's reason and does not run until its owner decided:
//!   keep it or remove it. That is remembered in the settings, so it holds without a network too.
//! - **From a folder**: whoever writes a plugin loads it from its folder to try it, through the registry's own read
//!   (`pxs_export::registry::check_folder`), the same dialog and the same sandbox. Such a plugin is marked as
//!   tested by nobody and the catalogue never updates it.
//!
//! The person never meets the registry, a pull request or git here: those are the authors' side (`plugins/README.md`).

use crate::app::{data_dir, Editor, Msg, View};
use crate::i18n::tr;
use crate::theme::{self, bold, gold, muted, plain};
use egui::{RichText, Ui};
use pxs_api::store::{newer, Category, Latest, Manifest, Page, Permissions, Summary};
use pxs_export::registry;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How long the catalogue's word on the installed plugins is taken as fresh when the page opens again.
const RECHECK: Duration = Duration::from_secs(600);

/// What has to outlast a run of the app about an installed plugin (kept in the settings).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Note {
    /// the catalogue withdrew it, for this reason
    pub withdrawn: String,
    /// its owner decided to keep it all the same
    pub kept: bool,
}

/// What the lower half of the page lists.
#[derive(Clone, Debug, PartialEq)]
pub enum Shown {
    Category(String),
    Search(String),
}

pub struct Listing {
    pub what: Shown,
    /// the page as it came (none yet: it is on its way)
    pub page: Page,
    pub busy: bool,
    pub failed: bool,
}

/// Why the dialog asks.
#[derive(Clone, Debug, PartialEq)]
pub enum Why {
    Install,
    /// a newer version that may do more than the installed one (`from`): what is new
    Update { from: String, more: Permissions },
    /// from a folder on this machine, by hand
    Folder,
}

/// The question before a plugin gets onto this machine.
pub struct Ask {
    pub m: Manifest,
    pub why: Why,
    /// the code, where it is here already (from a folder)
    pub code: Option<Vec<u8>>,
}

/// "Load a plugin from a folder…": the path typed or chosen, and what the check found there.
#[derive(Default)]
pub struct FolderAsk {
    pub path: String,
    pub found: Vec<String>,
}

pub enum News {
    Categories(Result<Vec<Category>, String>),
    Page { what: Shown, result: Result<Page, String> },
    /// a plugin's entry is here: the dialog asks, or a newer version that may do nothing more installs
    Entry { id: String, result: Result<Manifest, String> },
    /// `dropped`: the variables the version before named and this one does not
    Installed { id: String, dropped: Vec<String>, result: Result<Manifest, String> },
    /// `asked`: somebody pressed "Check for updates" (else the app asked by itself, and says less)
    Checked { asked: bool, result: Result<Vec<Latest>, String> },
    /// the system's folder chooser is back
    Folder(Option<PathBuf>),
}

#[derive(Default)]
pub struct Plugins {
    /// the catalogue's categories with their counts, once asked for
    pub categories: Option<Vec<Category>>,
    pub categories_busy: bool,
    pub categories_failed: bool,
    /// the open category or search
    pub list: Option<Listing>,
    /// what stands in the search field
    pub words: String,
    pub ask: Option<Ask>,
    pub folder: Option<FolderAsk>,
    /// the system's folder chooser is to be opened (main.rs does, where the window is known), or is open
    pub choose: bool,
    pub choosing: bool,
    /// plugins whose entry or code is on its way
    pub busy: BTreeSet<String>,
    /// what the catalogue said of the installed plugins when it was asked last, and when that was
    pub latest: BTreeMap<String, Latest>,
    checked: Option<Instant>,
    pub checking: bool,
    /// the page was shown last frame
    shown: bool,
    /// PXS_PLUGIN=<category>[:<id>] or folder:<path>: the page begins with this open (pictures)
    pub shot: Option<String>,
}

impl Plugins {
    /// Nobody is signed in any more: the catalogue is the account's. What is installed is not kept here.
    pub fn forget(&mut self) {
        let (folder, shown) = (self.folder.take(), self.shown);
        *self = Plugins { folder, shown, ..Default::default() };
    }
}

/// Where the installed plugins lie.
pub fn plugins_dir() -> PathBuf {
    data_dir().join("plugins")
}

/// The name in the keychain of a value the maker entered for one plugin's environment variable. It belongs to that
/// plugin alone: another one that names the same variable is asked for its own.
pub fn secret_name(id: &str, var: &str) -> String {
    format!("plugin:{id}:{var}")
}

/// The line an export's log gets when its plugin did not run because the catalogue withdrew it.
pub fn held_words(name: &str) -> String {
    format!("{name}: {}", tr("The catalogue withdrew this plugin. It did not run. Open Store and decide: keep it or remove it."))
}

fn s<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

/// The licence as it is said: the name the manifest gives, and words for what is free like the Engine.
fn licence_words(l: &str) -> String {
    match l {
        "" => tr("not said"),
        registry::OUR_LICENCE => tr("free, like the Engine"),
        other => other.to_string(),
    }
}

fn list_or_none(items: &[String]) -> String {
    if items.is_empty() { tr("none") } else { items.join(", ") }
}

/// Who wrote it, as every list and the dialog say it: pixelart.studio for the plugins the catalogue marks as ours;
/// for every other the author's name and that it comes from the community; for one loaded from a folder that nobody
/// tested it, whatever its manifest says.
fn by_line(ui: &mut Ui, author: &str, ours: bool, from_folder: bool) {
    if from_folder {
        ui.label(RichText::new(tr("Loaded from a folder on this computer. Nobody has tested or reviewed it.")).color(theme::GOLD));
        if !author.is_empty() {
            ui.label(quiet(format!("{} {author}", tr("Its own manifest names as its author:"))));
        }
    } else if ours {
        ui.label(RichText::new(tr("by pixelart.studio")).color(theme::SKY));
    } else if !author.is_empty() {
        ui.label(format!("{} {author}", tr("by")));
        ui.label(muted("From the community. We reviewed it; we did not write it."));
    }
}

/// Exactly what a plugin may do, in three lines.
fn may_do(ui: &mut Ui, m: &Manifest) {
    ui.label(format!("{} {}", tr("Programs it may run:"), list_or_none(&m.permissions.exec)));
    ui.label(format!("{} {}", tr("Environment variables it is given:"), list_or_none(&m.permissions.env)));
    if !m.permissions.env.is_empty() {
        ui.label(muted("You enter these values under Export. They stay in your keychain and are handed to the plugin's programs, never to its code."));
    }
    ui.label(muted("Its own code runs after an export, sees that export's folder and can write only there."));
    if !m.permissions.exec.is_empty() {
        ui.label(RichText::new(tr("A program it starts can do whatever you can on this computer.")).color(theme::GOLD));
    }
}

/// Words that are said as they are: a plugin's own name, a version, a line put together from words already in the
/// chosen language. (`bold` and `muted` look their text up in the catalog; these do not.)
fn strong(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(egui::FontId::new(size, egui::FontFamily::Name("bold".into())))
}

fn quiet(text: impl Into<String>) -> RichText {
    RichText::new(text).color(theme::MUTED)
}

/// One entry of a list: its lines, and a line under it.
fn row<R>(ui: &mut Ui, f: impl FnOnce(&mut Ui) -> R) -> R {
    let out = ui.vertical(f).inner;
    ui.add_space(6.0);
    ui.separator();
    out
}

fn badge(ui: &mut Ui, words: &str, fill: theme::Shade) {
    ui.label(RichText::new(tr(words)).color(theme::PRESS_INK).background_color(fill.now()).size(11.0));
}

impl Editor {
    // --- what is installed

    pub fn installed_plugins(&self) -> Vec<Manifest> {
        let dir = plugins_dir();
        let mut out = vec![];
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                if let Some((m, _)) = pxs_export::plugin::installed(&dir, &e.file_name().to_string_lossy()) {
                    out.push(m);
                }
            }
        }
        out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.id.cmp(&b.id)));
        out
    }

    /// Whether a plugin waits for its owner's decision: the catalogue withdrew it, and they have not said "keep it".
    pub fn plugin_held(&self, id: &str) -> bool {
        self.prefs.plugin_notes.get(id).is_some_and(|n| !n.withdrawn.is_empty() && !n.kept)
    }

    /// The values the maker entered for a plugin's environment variables, for the programs it starts.
    pub fn plugin_env(&self, m: &Manifest) -> BTreeMap<String, String> {
        m.permissions.env.iter().filter_map(|k| Some((k.clone(), self.secrets.get(&secret_name(&m.id, k))?))).collect()
    }

    /// Takes the values entered for these variables of a plugin out of the keychain.
    fn forget_env<'a>(&self, id: &str, vars: impl IntoIterator<Item = &'a String>) {
        for k in vars {
            self.secrets.delete(&secret_name(id, k));
        }
    }

    /// Takes a plugin off this machine: its folder in the app's data, what was noted about it, and the values that
    /// were entered for it.
    pub fn remove_plugin(&mut self, id: &str) {
        if !registry::id_ok(id) {
            return;
        }
        if let Some((m, _)) = pxs_export::plugin::installed(&plugins_dir(), id) {
            self.forget_env(id, &m.permissions.env);
        }
        let _ = std::fs::remove_dir_all(plugins_dir().join(id));
        self.prefs.plugin_notes.remove(id);
        self.plugins.latest.remove(id);
        if self.prefs.plugin.as_deref() == Some(id) {
            self.prefs.plugin = None;
        }
        self.save_prefs();
    }

    pub fn keep_plugin(&mut self, id: &str) {
        if let Some(n) = self.prefs.plugin_notes.get_mut(id) {
            n.kept = true;
            self.save_prefs();
        }
    }

    // --- the catalogue (signed in only: each of these is one request, and none is sent with nobody signed in)

    /// Once a frame: when the page opens, the categories are asked for (if they are not here) and the catalogue's
    /// word on the installed plugins (if it is old). Nothing with nobody signed in.
    pub fn plugins_page(&mut self, _ctx: &egui::Context) {
        let on = self.view == View::Store;
        let entered = on && !self.plugins.shown;
        self.plugins.shown = on;
        if !entered {
            return;
        }
        // (a picture of the folder window needs no account)
        if let Some(path) = self.plugins.shot.as_ref().and_then(|s| s.strip_prefix("folder:")).map(String::from) {
            self.plugins.shot = None;
            self.plugins.folder = Some(FolderAsk { path, found: vec![] });
            self.load_folder();
        }
        if !self.signed_in() {
            return;
        }
        if self.plugins.categories.is_none() {
            self.load_categories();
        }
        if self.plugins.checked.is_none_or(|t| t.elapsed() > RECHECK) {
            self.check_plugins(false);
        }
    }

    pub fn load_categories(&mut self) {
        if !self.signed_in() || self.plugins.categories_busy {
            return;
        }
        self.plugins.categories_busy = true;
        self.plugins.categories_failed = false;
        let c = self.client.clone();
        self.jobs.spawn(move || Msg::Plugins(News::Categories(c.store_categories().map_err(s))));
    }

    /// Opens a category or a search at a page: one request for that page, and nothing else.
    pub fn open_listing(&mut self, what: Shown, page: u32) {
        if !self.signed_in() {
            return;
        }
        let kept = self.plugins.list.take().filter(|l| l.what == what).map(|l| l.page).unwrap_or_default();
        self.plugins.list = Some(Listing { what: what.clone(), page: kept, busy: true, failed: false });
        let c = self.client.clone();
        self.jobs.spawn(move || {
            let result = match &what {
                Shown::Category(id) => c.store_category(id, page),
                Shown::Search(words) => c.store_search(words, page),
            };
            Msg::Plugins(News::Page { what, result: result.map_err(s) })
        });
    }

    /// Asks the catalogue what it says of the plugins installed from it: their ids and versions go, nothing else,
    /// and nothing at all when none is installed. `asked`: somebody pressed the button.
    pub fn check_plugins(&mut self, asked: bool) {
        if !self.signed_in() || self.plugins.checking {
            return;
        }
        let installed: Vec<(String, String)> = self.installed_plugins().into_iter().filter(|m| !m.from_folder()).map(|m| (m.id, m.version)).collect();
        self.plugins.checked = Some(Instant::now());
        if installed.is_empty() {
            self.plugins.latest.clear();
            if asked {
                self.status = tr("Nothing from the catalogue is installed.");
            }
            return;
        }
        self.plugins.checking = true;
        let c = self.client.clone();
        self.jobs.spawn(move || Msg::Plugins(News::Checked { asked, result: c.store_check(&installed).map_err(s) }));
    }

    /// Somebody pressed Install or Update: the plugin's entry is asked for. The dialog comes with it.
    pub fn want_plugin(&mut self, id: &str) {
        if !self.signed_in() || !self.plugins.busy.insert(id.to_string()) {
            return;
        }
        self.error = None;
        let (c, id) = (self.client.clone(), id.to_string());
        self.jobs.spawn(move || Msg::Plugins(News::Entry { result: c.store_plugin(&id).map_err(|e| if e.said { e.message } else { e.to_string() }), id }));
    }

    /// After the yes (or for a newer version that may do nothing more): the code is fetched, held against the hash
    /// its entry names and against the rules every plugin is under, and only then written.
    pub fn install(&mut self, m: Manifest) {
        if !self.signed_in() {
            return;
        }
        self.plugins.busy.insert(m.id.clone());
        let dropped = pxs_export::plugin::installed(&plugins_dir(), &m.id).map(|(old, _)| no_longer(&old, &m)).unwrap_or_default();
        let (c, dir) = (self.client.clone(), plugins_dir().join(&m.id));
        self.jobs.spawn(move || {
            let id = m.id.clone();
            let result = (|| {
                let code = c.store_file(&m.id, registry::CODE).map_err(s)?;
                m.verify(&code)?;
                let mut broken = registry::check_permissions(&m.permissions);
                broken.extend(registry::check_programs(&m.permissions));
                broken.extend(registry::check_code(&m, &code));
                if let Some(first) = broken.first() {
                    return Err(format!("{} {first}", tr("The catalogue handed out a plugin that breaks its own rules. It was not installed:")));
                }
                write_plugin(&dir, &m, &code)?;
                Ok(m)
            })();
            Msg::Plugins(News::Installed { id, dropped, result })
        });
    }

    // --- from a folder

    /// Opens the system's folder chooser (main.rs calls it, where the window is known). A test never opens one.
    pub fn choose_plugin_folder(&mut self, parent: &eframe::Frame) {
        if self.plugins.choosing || cfg!(test) {
            return;
        }
        self.plugins.choosing = true;
        let dialog = rfd::FileDialog::new().set_title(tr("Load a plugin from a folder")).set_parent(parent);
        let (tx, ctx) = self.jobs.sender();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Plugins(News::Folder(dialog.pick_folder())));
            ctx.request_repaint();
        });
    }

    /// Reads the folder named in the window as the registry's check reads it. What it finds is listed there;
    /// nothing found: the dialog asks, as for any plugin.
    pub fn load_folder(&mut self) {
        let Some(ask) = &mut self.plugins.folder else { return };
        let typed = ask.path.trim().to_string();
        if typed.is_empty() {
            return;
        }
        let dir = Path::new(&typed).canonicalize().unwrap_or_else(|_| PathBuf::from(&typed));
        let mut found = registry::check_folder(&dir, &registry::Rules::embedded());
        let read = if found.is_empty() { registry::read_folder(&dir).map_err(|e| found.push(e)).ok() } else { None };
        let Some((mut m, code)) = read else {
            if let Some(ask) = &mut self.plugins.folder {
                ask.found = found;
            }
            return;
        };
        // (never ours, never withdrawn, never updated: it is what lies in that folder)
        m.ours = false;
        m.withdrawn.clear();
        m.folder = dir.to_string_lossy().to_string();
        let installed = self.installed_plugins().into_iter().find(|i| i.id == m.id);
        if installed.as_ref().is_some_and(|i| !i.from_folder()) {
            if let Some(ask) = &mut self.plugins.folder {
                ask.found = vec![tr("A plugin with this id is installed from the catalogue. Remove that one first, then load yours.")];
            }
            return;
        }
        self.plugins.folder = None;
        self.plugins.ask = Some(Ask { m, why: Why::Folder, code: Some(code) });
    }

    /// Reads a plugin again from the folder it was loaded from: its author changed it.
    pub fn reload_plugin(&mut self, m: &Manifest) {
        self.plugins.folder = Some(FolderAsk { path: m.folder.clone(), found: vec![] });
        self.load_folder();
    }

    // --- what comes back

    pub fn on_plugins(&mut self, news: News) {
        match news {
            News::Categories(result) => {
                self.plugins.categories_busy = false;
                match result {
                    Ok(list) => {
                        self.plugins.categories = Some(list);
                        // (PXS_PLUGIN names a category to open)
                        if let Some(cat) = self.plugins.shot.as_ref().map(|s| s.split(':').next().unwrap_or("").to_string()).filter(|c| !c.is_empty()) {
                            self.open_listing(Shown::Category(cat), 1);
                        }
                    }
                    Err(e) => {
                        self.plugins.categories_failed = true;
                        self.console.push(format!("plugins: {e}"));
                    }
                }
            }
            News::Page { what, result } => {
                let Some(l) = self.plugins.list.as_mut().filter(|l| l.what == what) else { return };
                l.busy = false;
                match result {
                    Ok(page) => l.page = page,
                    Err(e) => {
                        l.failed = true;
                        self.console.push(format!("plugins: {e}"));
                    }
                }
                // (… and a plugin whose dialog to open)
                if let Some(id) = self.plugins.shot.take().and_then(|s| s.split_once(':').map(|(_, id)| id.to_string())) {
                    self.want_plugin(&id);
                }
            }
            News::Entry { id, result } => {
                self.plugins.busy.remove(&id);
                match result {
                    Ok(m) => self.entry_here(&id, m),
                    Err(e) => self.error = Some(e),
                }
            }
            News::Installed { id, dropped, result } => {
                self.plugins.busy.remove(&id);
                match result {
                    Ok(m) => {
                        self.forget_env(&id, &dropped);
                        self.status = format!("{} {}", tr("Installed:"), m.name);
                        self.error = None;
                        // (what the catalogue said of the version before is settled)
                        self.plugins.latest.remove(&id);
                        if self.prefs.plugin_notes.remove(&id).is_some() {
                            self.save_prefs();
                        }
                    }
                    Err(e) => self.error = Some(e),
                }
            }
            News::Checked { asked, result } => {
                self.plugins.checking = false;
                match result {
                    Ok(list) => self.checked(asked, list),
                    // (asked by the app itself, it is no error that the catalogue could not be reached)
                    Err(e) if asked => self.error = Some(e),
                    Err(e) => self.console.push(format!("plugins: {e}")),
                }
            }
            News::Folder(path) => {
                self.plugins.choosing = false;
                if let Some(p) = path {
                    self.plugins.folder.get_or_insert_with(Default::default).path = p.to_string_lossy().to_string();
                    self.load_folder();
                }
            }
        }
    }

    /// A plugin's entry as the catalogue handed it out, after a press on Install or Update.
    fn entry_here(&mut self, id: &str, mut m: Manifest) {
        // (the entry names where it is written to: only the plugin that was asked for, under a plain id)
        if m.id != id || !registry::id_ok(&m.id) || m.entry != registry::CODE {
            self.error = Some(tr("The catalogue answered with another plugin than the one asked for. Nothing was installed."));
            return;
        }
        m.folder.clear();
        if !m.withdrawn.is_empty() {
            self.error = Some(format!("{} {}", tr("The catalogue withdrew this plugin:"), m.withdrawn));
            return;
        }
        if !m.runs_on(pxs_api::VERSION) {
            self.error = Some(format!("{} {} ({} {})", tr("This plugin needs a newer Engine:"), m.engine, tr("this is"), pxs_api::VERSION));
            return;
        }
        // (only programs somebody has looked at: the list is this Engine's own, whatever the catalogue says)
        if let Some(other) = m.permissions.exec.iter().find(|e| pxs_export::plugin::refused(e).is_none() && !pxs_export::plugin::reviewed(e)) {
            self.error = Some(tr(&format!("This plugin starts a program that is not on the Engine's list of reviewed ones: {other}. A newer Engine may have it on its list.")));
            return;
        }
        match self.installed_plugins().into_iter().find(|i| i.id == m.id) {
            Some(old) if old.from_folder() => self.error = Some(tr("A plugin with this id is loaded from a folder here. Remove that one first to install the catalogue's.")),
            Some(old) => {
                let more = m.permissions.more_than(&old.permissions);
                if more.is_empty() {
                    self.install(m); // (it may do nothing the installed one could not: no second yes is needed)
                } else {
                    self.plugins.ask = Some(Ask { m, why: Why::Update { from: old.version, more }, code: None });
                }
            }
            None => self.plugins.ask = Some(Ask { m, why: Why::Install, code: None }),
        }
    }

    /// What the catalogue says of the installed plugins: a newer version is noted for the page, a withdrawal is kept
    /// in the settings and said at once.
    fn checked(&mut self, asked: bool, list: Vec<Latest>) {
        let installed = self.installed_plugins();
        let (mut withdrawn, mut updates, mut changed) = (vec![], 0, false);
        for l in &list {
            let Some(m) = installed.iter().find(|m| m.id == l.id) else { continue };
            if l.withdrawn.is_empty() {
                // (it is back in the catalogue: nothing to decide any more)
                changed |= self.prefs.plugin_notes.remove(&l.id).is_some();
                updates += newer(&l.version, &m.version) as usize;
            } else {
                let note = self.prefs.plugin_notes.entry(l.id.clone()).or_default();
                if note.withdrawn != l.withdrawn {
                    if note.withdrawn.is_empty() {
                        withdrawn.push(m.name.clone());
                    }
                    note.withdrawn = l.withdrawn.clone();
                    changed = true;
                }
            }
        }
        self.plugins.latest = list.into_iter().map(|l| (l.id.clone(), l)).collect();
        if changed {
            self.save_prefs();
        }
        if !withdrawn.is_empty() {
            self.status = format!("{} {}. {}", tr("Withdrawn from the catalogue:"), withdrawn.join(", "), tr("What was withdrawn does not run until you decide. Open Store to keep it or remove it."));
        } else if asked {
            self.status = tr(if updates > 0 { "Newer versions are there: see Installed." } else { "Your plugins are up to date." });
        } else if updates > 0 && self.view != View::Store && self.status.is_empty() {
            self.status = tr("A newer version of a plugin you have installed is there: open Store.");
        }
    }

    // --- what is shown

    pub fn store_view(&mut self, ui: &mut Ui) {
        ui.label(bold("Plugins that take your game to platforms and stores", 20.0));
        egui::ScrollArea::vertical().id_salt("plugins").auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width().min(900.0));
            self.installed_view(ui);
            ui.add_space(16.0);
            if self.signed_in() {
                self.catalogue_view(ui);
            } else {
                // (one plain sentence: nothing failed, the catalogue belongs to the account)
                ui.label(bold("Catalogue", 17.0));
                ui.label(tr("The catalogue of plugins appears once you are signed in. What you have installed stays here and works without it."));
                if plain(ui, "Sign in").clicked() {
                    self.view = View::Assets;
                    self.sign_in_for(View::Store);
                }
            }
            ui.add_space(14.0);
            ui.label(muted("Console SDKs come as private plugins for teams with the platform's agreement. Write to support@pixelart.studio."));
        });
    }

    /// What is installed, grouped by category, from this machine alone.
    fn installed_view(&mut self, ui: &mut Ui) {
        let installed = self.installed_plugins();
        ui.horizontal(|ui| {
            ui.label(bold("Installed", 17.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if plain(ui, "Load a plugin from a folder…").on_hover_text(tr("For people who write plugins: try yours before you hand it in")).clicked() {
                    self.plugins.folder = Some(FolderAsk::default());
                }
                if self.signed_in() && installed.iter().any(|m| !m.from_folder()) {
                    if self.plugins.checking {
                        ui.spinner();
                    } else if plain(ui, "Check for updates").clicked() {
                        self.check_plugins(true);
                    }
                }
            });
        });
        if installed.is_empty() {
            ui.label(muted("Nothing is installed yet."));
            return;
        }
        let known = registry::Rules::embedded().categories;
        let mut groups: Vec<(String, Vec<&Manifest>)> = known.iter().map(|c| (c.name.clone(), installed.iter().filter(|m| m.category == c.id).collect())).collect();
        groups.push(("Without a category".into(), installed.iter().filter(|m| !known.iter().any(|c| c.id == m.category)).collect()));
        for (name, group) in groups.iter().filter(|(_, g)| !g.is_empty()) {
            ui.add_space(4.0);
            ui.label(muted(name.as_str())); // (a category's name, or "Without a category": both are in the catalogs)
            for m in group {
                self.installed_row(ui, m);
                ui.add_space(6.0);
            }
        }
    }

    fn installed_row(&mut self, ui: &mut Ui, m: &Manifest) {
        let note = self.prefs.plugin_notes.get(&m.id).cloned().filter(|n| !n.withdrawn.is_empty());
        let latest = self.plugins.latest.get(&m.id).cloned().filter(|_| !m.from_folder());
        row(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(strong(m.name.as_str(), 16.0));
                ui.label(quiet(m.version.as_str()));
                if m.stub {
                    badge(ui, "first version", theme::SKY);
                }
                if m.from_folder() {
                    badge(ui, "from a folder", theme::GOLD);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if plain(ui, "Remove").clicked() {
                        self.remove_plugin(&m.id);
                    }
                    if m.from_folder() && plain(ui, "Load again").on_hover_text(m.folder.as_str()).clicked() {
                        self.reload_plugin(m);
                    }
                });
            });
            by_line(ui, &m.author, m.ours, m.from_folder());
            if !m.about.is_empty() {
                ui.label(m.about.as_str());
            }
            ui.label(quiet(format!(
                "{} {} · {} {} · {} {}",
                tr("Licence:"),
                licence_words(&m.licence),
                tr("Programs it may run:"),
                list_or_none(&m.permissions.exec),
                tr("Environment variables it is given:"),
                list_or_none(&m.permissions.env)
            )));
            if let Some(note) = note {
                ui.add_space(4.0);
                egui::Frame::new().fill(theme::HIGH.now()).corner_radius(0).inner_margin(10).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(bold("The catalogue withdrew this plugin.", 15.0));
                    // (the catalogue's own words, as they are)
                    ui.label(format!("{} “{}”", tr("The reason it gives:"), note.withdrawn));
                    if note.kept {
                        ui.label(muted("You decided to keep it. It runs as before, and nobody looks after it any more."));
                    } else {
                        ui.label(tr("It does not run until you decide."));
                        ui.horizontal(|ui| {
                            if gold(ui, "Remove it").clicked() {
                                self.remove_plugin(&m.id);
                            }
                            if plain(ui, "Keep it").clicked() {
                                self.keep_plugin(&m.id);
                            }
                        });
                    }
                });
            } else if let Some(l) = latest {
                if newer(&l.version, &m.version) {
                    ui.add_space(4.0);
                    egui::Frame::new().fill(theme::HIGH.now()).corner_radius(0).inner_margin(10).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(strong(format!("{} {}", tr("A newer version is there:"), l.version), 15.0));
                        let more = l.permissions.more_than(&m.permissions);
                        if more.is_empty() {
                            ui.label(muted("It may do nothing more than the one you have."));
                        } else {
                            ui.label(tr("It may do more than the one you have. You are asked again before it is installed."));
                            if !more.exec.is_empty() {
                                ui.label(format!("{} {}", tr("New programs it may run:"), more.exec.join(", ")));
                            }
                            if !more.env.is_empty() {
                                ui.label(format!("{} {}", tr("New environment variables it is given:"), more.env.join(", ")));
                            }
                        }
                        if self.plugins.busy.contains(&m.id) {
                            ui.spinner();
                        } else if gold(ui, "Update").clicked() {
                            self.want_plugin(&m.id);
                        }
                    });
                } else if l.unknown {
                    ui.label(muted("The catalogue does not list this plugin."));
                }
            }
        });
    }

    /// The catalogue: its categories, or the one that is open, or what a search found.
    fn catalogue_view(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(bold("Catalogue", 17.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let go = plain(ui, "Search").clicked();
                let field = ui.add(egui::TextEdit::singleline(&mut self.plugins.words).hint_text(tr("Search names and descriptions")).desired_width(260.0));
                let words = self.plugins.words.trim().to_string();
                if (go || field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) && words.chars().count() >= 2 {
                    self.open_listing(Shown::Search(words), 1);
                }
            });
        });
        if self.plugins.list.is_some() {
            return self.listing_view(ui);
        }
        if self.plugins.categories_busy {
            ui.spinner();
        }
        if self.plugins.categories_failed {
            ui.label(muted("The catalogue cannot be reached just now."));
            if plain(ui, "Try again").clicked() {
                self.load_categories();
            }
        }
        let Some(cats) = self.plugins.categories.clone() else { return };
        let mut open = None;
        for c in &cats {
            row(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(bold(c.name.as_str(), 16.0)).fill(theme::HIGH.now()).stroke(egui::Stroke::NONE).corner_radius(0).min_size(egui::vec2(0.0, 34.0))).clicked() {
                        open = Some(c.id.clone());
                    }
                    ui.label(muted(if c.count == 1 { format!("{} plugin", c.count) } else { format!("{} plugins", c.count) }));
                });
                ui.label(tr(&c.about));
            });
            ui.add_space(6.0);
        }
        if let Some(id) = open {
            self.open_listing(Shown::Category(id), 1);
        }
    }

    fn listing_view(&mut self, ui: &mut Ui) {
        let Some(l) = &self.plugins.list else { return };
        let (what, page, busy, failed) = (l.what.clone(), l.page.clone(), l.busy, l.failed);
        let installed = self.installed_plugins();
        let mut back = false;
        ui.horizontal(|ui| {
            back = plain(ui, "All categories").clicked();
            match &what {
                Shown::Category(id) => {
                    let name = self.plugins.categories.iter().flatten().find(|c| &c.id == id).map_or(id.clone(), |c| c.name.clone());
                    ui.label(bold(name, 16.0));
                }
                Shown::Search(words) => {
                    ui.label(bold("Found for", 16.0));
                    ui.label(strong(format!("“{words}”"), 16.0));
                }
            }
            if busy {
                ui.spinner();
            }
        });
        if back {
            self.plugins.list = None;
            return;
        }
        if failed {
            ui.label(muted("The catalogue cannot be reached just now."));
        } else if !busy && page.plugins.is_empty() {
            ui.label(muted(if matches!(what, Shown::Search(_)) { "Nothing found." } else { "Nothing in this category yet." }));
        }
        for p in &page.plugins {
            self.summary_row(ui, p, installed.iter().find(|m| m.id == p.id));
            ui.add_space(6.0);
        }
        if page.pages > 1 {
            ui.horizontal(|ui| {
                if ui.add_enabled(page.page > 1 && !busy, egui::Button::new(tr("Previous")).fill(theme::HIGH.now()).stroke(egui::Stroke::NONE).corner_radius(0)).clicked() {
                    self.open_listing(what.clone(), page.page - 1);
                }
                ui.label(muted(format!("Page {} of {}", page.page, page.pages)));
                if ui.add_enabled(page.page < page.pages && !busy, egui::Button::new(tr("Next")).fill(theme::HIGH.now()).stroke(egui::Stroke::NONE).corner_radius(0)).clicked() {
                    self.open_listing(what.clone(), page.page + 1);
                }
            });
        }
    }

    fn summary_row(&mut self, ui: &mut Ui, p: &Summary, here: Option<&Manifest>) {
        row(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(strong(p.name.as_str(), 16.0));
                ui.label(quiet(p.version.as_str()));
                if p.stub {
                    badge(ui, "first version", theme::SKY);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.plugins.busy.contains(&p.id) {
                        ui.spinner();
                        return;
                    }
                    match here {
                        Some(m) if m.from_folder() => drop(ui.label(muted("Loaded from a folder"))),
                        Some(m) if newer(&p.version, &m.version) => {
                            if gold(ui, "Update").clicked() {
                                self.want_plugin(&p.id);
                            }
                        }
                        Some(_) => drop(ui.label(muted("Installed"))),
                        None => {
                            if gold(ui, "Install").clicked() {
                                self.want_plugin(&p.id);
                            }
                        }
                    }
                });
            });
            by_line(ui, &p.author, p.ours, false);
            if !p.about.is_empty() {
                ui.label(p.about.as_str());
            }
            ui.label(quiet(format!("{} {}", tr("Licence:"), licence_words(&p.licence))));
        });
    }

    /// Over the page: the question before a plugin is installed, updated or loaded, and the folder to load one from.
    pub fn plugin_windows(&mut self, ctx: &egui::Context) {
        let frame = theme::over();
        if let Some(ask) = &mut self.plugins.folder {
            let (mut go, mut close, mut choose) = (false, false, false);
            egui::Modal::new(egui::Id::unique("plugin-folder")).frame(frame).show(ctx, |ui| {
                ui.set_width(600.0);
                ui.label(bold("Load a plugin from a folder", 18.0));
                ui.label(tr("For people who write plugins: try yours here before you hand it in. Nobody has tested a plugin that is loaded this way, and nothing updates it."));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(tr("Folder"));
                    ui.add(egui::TextEdit::singleline(&mut ask.path).hint_text("/home/you/plugins/my-upload").desired_width(380.0));
                    choose = plain(ui, "Choose…").clicked();
                });
                if !ask.found.is_empty() {
                    ui.add_space(6.0);
                    ui.label(bold("This folder cannot be loaded yet.", 15.0));
                    ui.label(muted("What the check for plugins finds (in English, as its authors read it):"));
                    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                        for line in &ask.found {
                            ui.horizontal_top(|ui| {
                                ui.label(RichText::new("•").color(theme::GOLD));
                                ui.add(egui::Label::new(line.as_str()).wrap());
                            });
                        }
                    });
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    go = gold(ui, "Check and load").clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter));
                    close = plain(ui, "Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape));
                });
            });
            if choose {
                self.plugins.choose = true;
            }
            if close {
                self.plugins.folder = None;
            } else if go {
                self.load_folder();
            }
        }
        let Some(ask) = &self.plugins.ask else { return };
        let (m, why) = (ask.m.clone(), ask.why.clone());
        let (mut yes, mut no) = (false, false);
        egui::Modal::new(egui::Id::unique("plugin-ask")).frame(frame).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.label(bold(
                match &why {
                    Why::Install => "Install this plugin?",
                    Why::Update { .. } => "Update this plugin?",
                    Why::Folder => "Load this plugin from its folder?",
                },
                18.0,
            ));
            ui.horizontal(|ui| {
                ui.label(strong(m.name.as_str(), 16.0));
                ui.label(quiet(m.version.as_str()));
            });
            by_line(ui, &m.author, m.ours, matches!(why, Why::Folder));
            if !m.about.is_empty() {
                ui.label(m.about.as_str());
            }
            ui.add_space(6.0);
            ui.label(format!("{} {}", tr("Licence:"), licence_words(&m.licence)));
            may_do(ui, &m);
            match &why {
                Why::Update { from, more } => {
                    ui.add_space(6.0);
                    egui::Frame::new().fill(theme::HIGH.now()).corner_radius(0).inner_margin(10).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(strong(format!("{} {from}", tr("It may do more than the version you have:")), 15.0));
                        if !more.exec.is_empty() {
                            ui.label(format!("{} {}", tr("New programs it may run:"), more.exec.join(", ")));
                        }
                        if !more.env.is_empty() {
                            ui.label(format!("{} {}", tr("New environment variables it is given:"), more.env.join(", ")));
                        }
                    });
                }
                Why::Folder => {
                    ui.add_space(6.0);
                    ui.label(quiet(m.folder.as_str()));
                    ui.label(tr("Load it only if you wrote it yourself or trust who did."));
                }
                Why::Install => {}
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                // (the yes is a sentence of its own: no other button on the page reads like it)
                yes = gold(
                    ui,
                    match &why {
                        Why::Install => "Yes, install",
                        Why::Update { .. } => "Yes, update",
                        Why::Folder => "Yes, load",
                    },
                )
                .clicked();
                no = plain(ui, "Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape));
            });
        });
        if no {
            self.plugins.ask = None;
        } else if yes {
            let Some(ask) = self.plugins.ask.take() else { return };
            match ask.code {
                // (from a folder: the code is here already, read when the folder was checked)
                Some(code) => {
                    let old = pxs_export::plugin::installed(&plugins_dir(), &ask.m.id).map(|(old, _)| old);
                    match write_plugin(&plugins_dir().join(&ask.m.id), &ask.m, &code) {
                        Ok(()) => {
                            // (from another folder it is another plugin, whatever id it gives itself)
                            if let Some(old) = old {
                                let gone = if old.folder == ask.m.folder { no_longer(&old, &ask.m) } else { old.permissions.env };
                                self.forget_env(&ask.m.id, &gone);
                            }
                            self.error = None;
                            self.status = format!("{} {}", tr("Loaded from its folder:"), ask.m.name);
                        }
                        Err(e) => self.error = Some(e),
                    }
                }
                None => self.install(ask.m),
            }
        }
    }
}

/// The environment variables an installed plugin names and the version that takes its place does not.
fn no_longer(old: &Manifest, new: &Manifest) -> Vec<String> {
    old.permissions.env.iter().filter(|k| !new.permissions.env.contains(k)).cloned().collect()
}

/// Puts a plugin into the app's folder: its code, and its manifest beside it (`plugin.json`).
fn write_plugin(dir: &Path, m: &Manifest, code: &[u8]) -> Result<(), String> {
    if !registry::id_ok(&m.id) || dir.file_name().is_none_or(|n| n.to_string_lossy() != m.id) {
        return Err(format!("{}: no id a plugin is kept under", m.id));
    }
    let m = Manifest { entry: registry::CODE.into(), sha256: pxs_api::store::sha256_hex(code), ..m.clone() };
    std::fs::create_dir_all(dir).map_err(s)?;
    std::fs::write(dir.join(registry::CODE), code).map_err(s)?;
    std::fs::write(dir.join("plugin.json"), serde_json::to_vec_pretty(&m).map_err(s)?).map_err(s)
}

#[cfg(test)]
impl Plugins {
    /// The catalogue's word on the installed plugins is old: the next opening of the page asks again.
    pub(crate) fn age(&mut self, then: Instant) {
        if self.checked.is_some() {
            self.checked = Some(then);
        }
    }
}

// The app in a home of the test's own, with a stand-in on this machine for pixelart.studio (stub.rs): its settings
// name the stand-in before the app starts, and the stand-in keeps every request it gets. No test reaches a real host.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::builds::tests::{until, Harness};
    use crate::stub::Asked;
    use crate::TEST_DIR;
    use egui_kittest::kittest::Queryable;
    use pxs_api::store::sha256_hex;
    use serde_json::{json, Value};
    use std::sync::{Arc, Mutex};

    /// The stand-in hands a category out two plugins at a time: a third needs a second page.
    const PAGE: usize = 2;
    const KEY: &str = "pxs_test";
    const RULES: &str = "The rules of a stand-in\n\nVersion: 7 (a test)\n\nPost what you made yourself.\n";
    const COMMUNITY: &str = "From the community. We reviewed it; we did not write it.";
    const SENTENCE: &str = "The catalogue of plugins appears once you are signed in. What you have installed stays here and works without it.";
    const POSTING: &str = "To share it you sign in once. It costs nothing.";
    const REASON: &str = "It uploaded to a server its README did not name.";

    const UPLOAD_LUA: &str = "local e = plugin.export\nplugin.log(\"Uploading \" .. e.name .. \" \" .. e.version)\nlocal code = plugin.exec(\"steamcmd\", { \"push\", e.dir })\nif code ~= 0 then error(\"steamcmd stopped\") end\n";
    const ZIP_LUA: &str = "local e = plugin.export\nplugin.exec(\"butler\", { \"-r\", \"game.zip\", e.dir })\nplugin.exec(\"steamcmd\", { \"push\", \"game.zip\" })\n";
    const NOTES_LUA: &str = "local e = plugin.export\nplugin.log(\"Notes for \" .. e.name)\nplugin.write(\"NOTES.txt\", e.name .. \" \" .. e.version .. \"\\n\")\n";

    /// What the stand-in's catalogue holds: each plugin's entry and its code. A test changes it as the catalogue
    /// would change.
    type Shelf = Arc<Mutex<Vec<(Value, String)>>>;

    struct Home {
        dir: PathBuf,
        base: String,
        asked: Asked,
        shelf: Shelf,
    }

    impl Drop for Home {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.dir).ok();
        }
    }

    /// A plugin of the community as the catalogue lists it. (The author is made up.)
    fn theirs(id: &str, name: &str, version: &str, category: &str, exec: &[&str], env: &[&str], code: &str) -> (Value, String) {
        let m = json!({
            "id": id, "name": name, "version": version, "author": "Ann Example", "licence": "MIT", "category": category,
            "about": format!("{name}: a plugin in the catalogue of a stand-in, for the tests."),
            "permissions": {"exec": exec, "env": env}, "settings": [], "entry": "plugin.lua", "sha256": sha256_hex(code.as_bytes()),
            "ours": false, "withdrawn": "",
        });
        (m, code.to_string())
    }

    fn upload(version: &str) -> (Value, String) {
        theirs("my-upload", "My upload", version, "hosting", &["steamcmd"], &["MYTOOL_KEY"], UPLOAD_LUA)
    }

    fn notes() -> (Value, String) {
        theirs("build-notes", "Build notes", "1.0.0", "checks", &[], &[], NOTES_LUA)
    }

    /// One of the registry's own two, as its index lists it.
    fn ours(id: &str) -> (Value, String) {
        let (m, code) = registry::read_folder(&registry::here().join(id)).unwrap();
        assert!(registry::Rules::embedded().ours.contains(id));
        (serde_json::to_value(Manifest { ours: true, ..m }).unwrap(), String::from_utf8(code).unwrap())
    }

    fn summary(m: &Value) -> Value {
        let mut out = json!({});
        for k in ["id", "name", "version", "about", "author", "ours", "licence", "category", "stub"] {
            if let Some(v) = m.get(k) {
                out[k] = v.clone();
            }
        }
        out
    }

    /// pixelart.studio on this machine. It answers what the server's store answers, an account without projects, and the rules for posted games.
    fn stand_in(shelf: Shelf) -> (String, Asked) {
        crate::stub::site(move |r| {
            let kind = "application/json";
            let ok = |v: Value| (200, kind, v.to_string());
            let gone = |why: &str| (410, kind, json!({"error": format!("This plugin was withdrawn: {why}")}).to_string());
            let shelf = shelf.lock().unwrap();
            let withdrawn = |m: &Value| m["withdrawn"].as_str().unwrap_or("").to_string();
            let offered: Vec<&Value> = shelf.iter().map(|(m, _)| m).filter(|m| withdrawn(m).is_empty()).collect();
            let query = |name: &str| r.path().split_once('?').map_or("", |(_, q)| q).split('&').find_map(|kv| kv.strip_prefix(&format!("{name}="))).unwrap_or("").to_string();
            let page = |list: Vec<&Value>| {
                let at = query("page").parse::<usize>().unwrap_or(1).max(1);
                let rows: Vec<Value> = list.iter().skip((at - 1) * PAGE).take(PAGE).map(|m| summary(m)).collect();
                json!({"plugins": rows, "page": at, "pages": list.len().div_ceil(PAGE).max(1), "total": list.len(), "page_size": PAGE})
            };
            let find = |id: &str| shelf.iter().find(|(m, _)| m["id"] == id && m.get("served_as").is_none() || m["served_as"] == id);
            let parts: Vec<&str> = r.at().trim_start_matches('/').split('/').collect();
            match (r.method(), parts.as_slice()) {
                ("GET", ["api", "app", "me"]) => ok(json!({"team": {"name": "T", "credits": 5000}})),
                ("GET", ["api", "projects"]) => ok(json!({"credits": 5000, "projects": []})),
                ("GET", ["api", "app", "store", "categories"]) => {
                    let list: Vec<Value> = registry::Rules::embedded().categories.iter().map(|c| json!({"id": c.id, "name": c.name, "about": c.about, "count": offered.iter().filter(|m| m["category"] == c.id.as_str()).count()})).collect();
                    ok(json!({"categories": list, "page_size": PAGE}))
                }
                ("GET", ["api", "app", "store", "categories", id]) => ok(page(offered.iter().filter(|m| m["category"] == *id).copied().collect())),
                ("GET", ["api", "app", "store", "search"]) => {
                    let words = query("q").replace("%20", " ").to_lowercase();
                    ok(page(offered.iter().filter(|m| format!("{} {}", m["name"], m["about"]).to_lowercase().contains(&words)).copied().collect()))
                }
                ("GET", ["api", "app", "store", "plugins", id]) => match find(id) {
                    Some((m, _)) if !withdrawn(m).is_empty() => gone(&withdrawn(m)),
                    Some((m, _)) => ok(json!({"plugin": m})),
                    None => (404, kind, r#"{"error":"There is no such plugin."}"#.to_string()),
                },
                ("POST", ["api", "app", "store", "check"]) => {
                    let sent: Value = serde_json::from_slice(&r.body).unwrap();
                    let list: Vec<Value> = sent["installed"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|i| match find(i["id"].as_str().unwrap()) {
                            Some((m, _)) => json!({"id": i["id"], "version": m["version"], "permissions": m["permissions"], "withdrawn": withdrawn(m)}),
                            None => json!({"id": i["id"], "unknown": true}),
                        })
                        .collect();
                    ok(json!({"plugins": list}))
                }
                ("GET", ["api", "app", "store", id, "plugin.lua"]) => match find(id) {
                    Some((m, _)) if !withdrawn(m).is_empty() => gone(&withdrawn(m)),
                    Some((_, code)) => (200, "text/plain; charset=utf-8", code.clone()),
                    None => (404, kind, r#"{"error":"There is no such plugin."}"#.to_string()),
                },
                // (the list of everything, for apps built before the catalogue: no test may find it asked for)
                ("GET", ["api", "app", "store"]) => ok(json!({"plugins": offered})),
                // (nobody is signed in by the stand-in, and so no browser is opened)
                ("POST", ["api", "app", "connect"]) => (503, kind, r#"{"error":"The stand-in signs nobody in."}"#.to_string()),
                ("GET", ["api", "app", _]) => ok(json!([])),
                ("GET", ["games", "rules.txt"]) => (200, "text/plain; charset=utf-8", RULES.to_string()),
                // (what players told: the stand-in refuses in the words of the game asked for)
                ("GET", ["api", "app", "games", "closed", "feedback"]) => (403, kind, json!({"error": "closed", "message": "Posting games on pixelart.studio is not open yet."}).to_string()),
                ("GET", ["api", "app", "games", "key", "feedback"]) => (403, kind, json!({"error": "key", "message": "Who only views a team posts no game and reads none of its feedback: ask the team's owner for a seat."}).to_string()),
                ("GET", ["api", "app", "games", "blocked", "feedback"]) => (403, kind, json!({"error": "blocked", "message": "The stand-in's own words: this team cannot post."}).to_string()),
                _ => (404, kind, r#"{"error":"missing"}"#.to_string()),
            }
        })
    }

    /// A home for the app with a stand-in beside it. `signed_in`: a key lies in the home's own key file.
    fn home(catalogue: Vec<(Value, String)>, signed_in: bool) -> Home {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let shelf: Shelf = Arc::new(Mutex::new(catalogue));
        let (base, asked) = stand_in(shelf.clone());
        let dir = std::env::temp_dir().join(format!("pxs-plugins-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("settings.json"), json!({"server": base, "lang": "en"}).to_string()).unwrap();
        let home = Home { dir, base, asked, shelf };
        sign(&home, signed_in);
        home
    }

    fn sign(home: &Home, signed_in: bool) {
        let file = home.dir.join("secrets.json");
        if signed_in {
            std::fs::write(file, json!({"team-key": KEY}).to_string()).unwrap();
        } else {
            let _ = std::fs::remove_file(file);
        }
    }

    /// Starts the app in this home. Before its first frame it knows the stand-in and no other server.
    fn start(home: &Home) -> Harness {
        TEST_DIR.set(Some(home.dir.clone()));
        let h = egui_kittest::Harness::builder().with_size(egui::vec2(1360.0, 860.0)).with_accessibility_check(false).build_eframe(|cc| Editor::new(cc, None, None));
        let e = h.state();
        assert_eq!((e.prefs.server.as_str(), e.client.base.as_str()), (home.base.as_str(), home.base.as_str()));
        h
    }

    /// Puts a plugin into the home as an app that installed it from the catalogue left it.
    fn put(home: &Home, plugin: &(Value, String)) {
        let m: Manifest = serde_json::from_value(plugin.0.clone()).unwrap();
        write_plugin(&home.dir.join("plugins").join(&m.id), &m, plugin.1.as_bytes()).unwrap();
    }

    /// A game in a save file, as the app writes one: no project, no account.
    fn game_file(home: &Home) -> PathBuf {
        let mut files = BTreeMap::new();
        files.insert("game.json".to_string(), br#"{"name":"Moon","width":64,"height":32,"idea":{"goal":"Reach the far shore.","action":"Row and bail.","resistance":"The boat fills.","twist":"Every stroke lets water in.","like":[],"differs":"No enemies."}}"#.to_vec());
        files.insert("scripts/main.lua".to_string(), b"function init() end\n".to_vec());
        let header = pxs_pxge::Header { engine: pxs_api::VERSION.into(), name: "Moon".into(), created: 1_800_000_000, saved: 1_800_000_000, ..Default::default() };
        let path = home.dir.join("files").join("Moon.pxge");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        pxs_pxge::write_file(&path, &pxs_pxge::write(&pxs_pxge::Game { header, picture: vec![], clip: vec![], files }).unwrap()).unwrap();
        path
    }

    /// Every request the stand-in got, in its order: "GET /api/app/me".
    fn lines(home: &Home) -> Vec<String> {
        home.asked.lock().unwrap().iter().map(|r| format!("{} {}", r.method(), r.path())).collect()
    }

    /// The requests the stand-in got after its first `n`.
    fn since(home: &Home, n: usize) -> Vec<String> {
        lines(home)[n..].to_vec()
    }

    /// Frames and a moment: what is on its way arrives, and what a thread would send is sent.
    fn settle(h: &mut Harness) {
        for _ in 0..8 {
            h.run_steps(2);
            std::thread::sleep(Duration::from_millis(8));
        }
    }

    /// Frames until the stand-in got `n` requests.
    fn asked_for(h: &mut Harness, home: &Home, n: usize) {
        for _ in 0..600 {
            h.run_steps(1);
            if home.asked.lock().unwrap().len() >= n {
                return settle(h);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the stand-in got {:?}, and {n} requests were to come", lines(home));
    }

    fn count(h: &Harness, words: &str) -> usize {
        h.query_all_by_label_contains(words).count()
    }

    fn shown(h: &Harness, words: &str) -> bool {
        count(h, words) > 0
    }

    fn press(h: &mut Harness, label: &str) {
        h.get_by_label(label).click_accesskit();
        h.run_steps(3);
    }

    fn pages() -> Vec<View> {
        View::all().map(|(v, _)| v).collect()
    }

    fn installed(h: &Harness, id: &str) -> Option<Manifest> {
        h.state().installed_plugins().into_iter().find(|m| m.id == id)
    }

    // With nobody signed in the app asks no server anything by itself: not as it
    // starts, not on a timer, not when a page is opened. Its start, every page (with no game and with a game from a
    // save file), every timer made due, and every way the app's own code reaches for the account: the stand-in, which
    // is pixelart.studio here, gets no request at all. The plugins that are installed stay listed, say who wrote
    // them, and can be chosen for an export; the catalogue is one plain sentence, and so is posting on the Share
    // page: the rules for posted games are not read either, and nothing of a posted game is asked. What goes out
    // then goes out because somebody pressed a button that says so: the sign-in.
    #[test]
    fn signed_out_the_app_asks_no_server_anything() {
        let home = home(vec![ours("itch-butler"), ours("steamworks"), upload("1.1.0")], false);
        put(&home, &ours("itch-butler"));
        put(&home, &upload("1.0.0"));
        let mut h = start(&home);
        assert!(!h.state().signed_in());
        let walk = |h: &mut Harness| {
            for v in pages() {
                h.state_mut().view = v;
                settle(h);
                // (half a minute, a rest, ten minutes: every timer of the app is due)
                h.state_mut().age();
                settle(h);
            }
        };
        walk(&mut h);
        assert_eq!(lines(&home), Vec::<String>::new(), "the start and the pages");

        // the plugin page: what is installed, grouped as the catalogue groups it, and one plain sentence
        h.state_mut().view = View::Store;
        settle(&mut h);
        assert!(shown(&h, SENTENCE) && h.query_by_label("Sign in").is_some());
        for words in ["Installed", "Stores", "Upload and hosting", "itch.io upload", "My upload", "by pixelart.studio", "by Ann Example", COMMUNITY, "Licence: MIT", "Licence: free, like the Engine"] {
            assert!(shown(&h, words), "“{words}” is not on the plugin page");
        }
        assert!(shown(&h, "Programs it may run: butler · Environment variables it is given: BUTLER_API_KEY") && shown(&h, "Programs it may run: steamcmd · Environment variables it is given: MYTOOL_KEY"));
        // (no look of an error, nothing of the catalogue, and no word of where plugins come from)
        assert!(h.state().error.is_none() && h.state().status.is_empty() && h.state().plugins.categories.is_none());
        for words in ["cannot be reached", "Check for updates", "A newer version", "Search", "registry", "pull request"] {
            assert!(!shown(&h, words), "“{words}” is on the plugin page of somebody who is not signed in");
        }

        // a game from a save file: it opens and its pages work, and still nothing is asked
        h.state_mut().open_file(game_file(&home));
        until(&mut h, "the game is open", |e| e.file_only() && e.game_open());
        walk(&mut h);
        // (the installed plugins are there to choose for an export)
        h.state_mut().view = View::Export;
        settle(&mut h);
        assert!(h.query_by_label("itch.io upload").is_some() && h.query_by_label("My upload").is_some());
        press(&mut h, "My upload");
        assert_eq!(h.state().prefs.plugin.as_deref(), Some("my-upload"));
        assert!(shown(&h, "MYTOOL_KEY (kept in the keychain)"));
        // (the Share page of a game of the maker's own says in one plain sentence that sharing needs the sign-in, with
        // the way there: no rules are read, there is nothing to share with and nothing about players)
        h.state_mut().file.as_mut().unwrap().opened = false;
        h.state_mut().press_play();
        h.state_mut().view = View::Share;
        settle(&mut h);
        assert!(shown(&h, POSTING) && h.query_by_label("Sign in").is_some());
        assert!(h.state().post_rules.is_none() && !h.state().post_rules_busy && h.state().post_rules_error.is_none());
        for words in ["All the rules", "I have read the rules", "Share the new version", "What players told you", "Your name, as players see it", "Take the game down"] {
            assert!(!shown(&h, words), "“{words}” is on the Share page of somebody who is not signed in");
        }
        assert_eq!(lines(&home), Vec::<String>::new(), "a game from a save file");

        // what the app's own code would reach for: none of it leaves this machine with nobody signed in
        let steam: Manifest = serde_json::from_value(ours("steamworks").0).unwrap();
        let e = h.state_mut();
        e.refresh();
        e.look();
        e.fetch_me();
        e.fetch_projects();
        e.fetch_project();
        e.make_game(Default::default());
        e.check_plugins(true);
        e.load_categories();
        e.open_listing(Shown::Category("stores".into()), 1);
        e.want_plugin("steamworks");
        e.install(steam);
        e.work.dirty.insert("scripts/main.lua".into());
        e.save();
        // (and for a posted game: its rules, a post with a yes that was given once, what players told, a take-down)
        let open = e.project.as_ref().unwrap().id.clone();
        e.prefs.posted.insert(open, "g1".into());
        e.post_yes = 7;
        e.fetch_rules();
        e.publish();
        e.fetch_feedback();
        e.feedback_done(None);
        e.unpost();
        settle(&mut h);
        until(&mut h, "the post came back unsent", |e| !e.publishing && !e.unposting && !e.post_feedback_busy);
        assert!(h.state().post_rules.is_none() && h.state().prefs.posted.len() == 1, "signed out, something of a posted game changed");
        h.state_mut().view = View::Settings;
        settle(&mut h);
        press(&mut h, "Use"); // (another server named in the settings is not asked anything either)
        settle(&mut h);
        std::thread::sleep(Duration::from_millis(300));
        settle(&mut h);
        assert_eq!(lines(&home), Vec::<String>::new(), "what the app's own code reaches for");
        assert!(installed(&h, "steamworks").is_none() && installed(&h, "my-upload").is_some_and(|m| m.version == "1.0.0"));
        // (and the client itself sends nothing without a key, whoever calls it)
        let c = h.state().client.clone();
        assert!(c.me().is_err() && c.store_categories().is_err() && c.store_check(&[("my-upload".into(), "1.0.0".into())]).is_err() && c.store_file("my-upload", "plugin.lua").is_err());
        assert!(c.rules().is_err() && c.posted_games().is_err() && c.feedback("g1", None).is_err() && c.feedback_seen("g1").is_err() && c.unpost("g1").is_err());
        assert_eq!(lines(&home), Vec::<String>::new());

        // a press on what says it goes online does: "Sign in" on the Share page leads to the sign-in, and that asks
        h.state_mut().open_file(game_file(&home));
        until(&mut h, "the game is open", |e| e.file_only() && e.game_open() && !e.empty_game());
        h.state_mut().file.as_mut().unwrap().opened = false;
        h.state_mut().press_play();
        h.state_mut().view = View::Share;
        settle(&mut h);
        press(&mut h, "Sign in");
        settle(&mut h);
        assert!(h.state().view == View::SignIn);
        assert_eq!(lines(&home), Vec::<String>::new(), "the way to the sign-in asks nothing yet");
        press(&mut h, "Open the browser");
        asked_for(&mut h, &home, 1);
        assert_eq!(lines(&home), ["POST /api/app/connect"]);
        assert!(home.asked.lock().unwrap().iter().all(|r| r.auth.is_empty()), "a key went along, and nobody is signed in");
    }

    // Signed in, the Share page speaks to the server the app is signed in to and to no other: the rules come from
    // its /games/rules.txt, and what is posted, read, marked and taken down goes to its /api/app/games with the key
    // of the sign-in. Every refusal the server words itself is shown in its words; a key of the site of before that
    // is still kept is removed and sent nowhere.
    #[test]
    fn signed_in_posting_goes_to_the_server_signed_in_to_and_nowhere_else() {
        const CLOSED: &str = "Posting games on pixelart.studio is not open yet.";
        const VIEWER: &str = "Who only views a team posts no game and reads none of its feedback: ask the team's owner for a seat.";
        const BLOCKED: &str = "The stand-in's own words: this team cannot post.";
        let home = home(vec![], true);
        // (two keys an earlier app kept: one of the site games were posted to before, one of a model of the maker's own)
        std::fs::write(home.dir.join("secrets.json"), json!({"team-key": KEY, "minigames-key": "mgk_old", "own-ai-key": "sk-old"}).to_string()).unwrap();
        // (and its settings: the maker's name is kept, the ids of games on the other site are not)
        std::fs::write(home.dir.join("settings.json"), json!({"server": home.base, "lang": "en", "minigames": {"file-1800000000": "old1"}, "minigames_by": "Ann", "own_ai": true, "own_base_url": "https://model.example/v1", "own_model": "m"}).to_string()).unwrap();
        let mut h = start(&home);
        assert!(h.state().signed_in());
        let kept: Value = serde_json::from_slice(&std::fs::read(home.dir.join("secrets.json")).unwrap()).unwrap();
        assert!(kept.get("minigames-key").is_none() && kept["team-key"] == KEY, "the key of before is still kept");
        assert!(kept.get("own-ai-key").is_none(), "the key of a model is still kept, and nothing reads it");
        assert!(h.state().prefs.posted_by == "Ann" && h.state().prefs.posted.is_empty());
        until(&mut h, "the account is here", |e| e.me.is_some() && e.listed);
        h.state_mut().open_file(game_file(&home));
        until(&mut h, "the game is open", |e| e.game_open());
        // (a game of the maker's own that lives in its file)
        h.state_mut().file.as_mut().unwrap().opened = false;
        h.state_mut().press_play();
        let n = lines(&home).len();
        h.state_mut().view = View::Share;
        until(&mut h, "the rules are read", |e| e.post_rules.is_some());
        assert_eq!(since(&home, n), ["GET /games/rules.txt"]);
        press(&mut h, "All the rules");
        assert!(shown(&h, &format!("{}/games/rules.txt", home.base)) && !shown(&h, POSTING));
        // (no key field, and no word of a second key)
        for words in ["mgk_", "Get a key", "Key"] {
            assert!(h.query_by_label(words).is_none(), "“{words}” is on the Share page");
        }
        // what the server refuses in its own words is shown in them: posting closed, a viewer's key, a blocked team
        let open = h.state().project.as_ref().unwrap().id.clone();
        for (kind, words) in [("closed", CLOSED), ("key", VIEWER), ("blocked", BLOCKED)] {
            let n = lines(&home).len();
            let e = h.state_mut();
            e.prefs.posted.insert(open.clone(), kind.into());
            e.post_feedback_error = None;
            e.fetch_feedback();
            until(&mut h, "it is refused", |e| e.post_feedback_error.is_some());
            let no = h.state().post_feedback_error.clone().unwrap();
            assert_eq!((no.kind.as_str(), no.words.as_str(), no.said), (kind, words, true));
            h.run_steps(3);
            assert!(shown(&h, words), "“{words}” is not shown");
            assert_eq!(since(&home, n), ["GET /api/app/games".to_string(), format!("GET /api/app/games/{kind}/feedback")]);
        }
        // every request went to the stand-in the app is signed in to; all but the public rules and our own games carried its key, and
        // the key of before went nowhere
        let asked = home.asked.lock().unwrap();
        assert!(asked.iter().all(|r| r.auth == if ["/games/rules.txt", "/api/app/ours"].contains(&r.at()) { String::new() } else { format!("Bearer {KEY}") }), "{:?}", asked.iter().map(|r| (&r.line, &r.auth)).collect::<Vec<_>>());
        assert!(!asked.iter().any(|r| r.auth.contains("mgk_") || r.path().contains("community")));
    }

    // The mirror, signed in: the start asks for the account and nothing of the catalogue (nothing is installed to
    // ask about). The plugin page asks for the categories and nothing else; a category for its own page, two plugins
    // at a time here; a search is a request of its own; a plugin's entry is asked for when Install is pressed, and its
    // code only after the yes. The dialog says before that who wrote it, its licence, the programs it may run and
    // the environment it is given. The list of everything is never asked for.
    #[test]
    fn signed_in_the_catalogue_comes_category_by_category() {
        let shop = theirs("shop-push", "Shop push", "0.3.0", "stores", &["steamcmd"], &[], UPLOAD_LUA);
        let home = home(vec![ours("itch-butler"), ours("steamworks"), shop, upload("1.0.0")], true);
        let mut h = start(&home);
        assert!(h.state().signed_in());
        until(&mut h, "the account is here", |e| e.me.is_some() && e.listed);
        settle(&mut h);
        let start = lines(&home);
        assert!(start.contains(&"GET /api/app/me".to_string()) && start.contains(&"GET /api/projects".to_string()), "{start:?}");
        assert!(!start.iter().any(|l| l.contains("/store")), "the catalogue was asked at the start: {start:?}");

        // the page opens on the categories: one request
        let n = lines(&home).len();
        h.state_mut().view = View::Store;
        until(&mut h, "the categories are here", |e| e.plugins.categories.is_some());
        settle(&mut h);
        assert_eq!(since(&home, n), ["GET /api/app/store/categories"]);
        for c in registry::Rules::embedded().categories {
            assert!(shown(&h, &c.name) && shown(&h, &c.about), "{} is not shown with its line", c.name);
        }
        assert!(shown(&h, "3 plugins") && shown(&h, "1 plugin") && count(&h, "0 plugins") == 3);
        assert!(shown(&h, "Nothing is installed yet.") && !shown(&h, "itch.io upload") && !shown(&h, SENTENCE));

        // a category: its own page, and the next page when it is asked for
        let n = lines(&home).len();
        press(&mut h, "Stores");
        until(&mut h, "the category is here", |e| e.plugins.list.as_ref().is_some_and(|l| !l.busy && !l.page.plugins.is_empty()));
        assert_eq!(since(&home, n), ["GET /api/app/store/categories/stores?page=1"]);
        assert!(shown(&h, "itch.io upload") && shown(&h, "Steam upload (stub)") && !shown(&h, "Shop push") && shown(&h, "Page 1 of 2"));
        assert_eq!((count(&h, "by pixelart.studio"), count(&h, COMMUNITY)), (2, 0));
        press(&mut h, "Next");
        until(&mut h, "the second page is here", |e| e.plugins.list.as_ref().is_some_and(|l| !l.busy && l.page.page == 2));
        assert_eq!(since(&home, n), ["GET /api/app/store/categories/stores?page=1", "GET /api/app/store/categories/stores?page=2"]);
        assert!(shown(&h, "Shop push") && !shown(&h, "itch.io upload") && shown(&h, "by Ann Example") && shown(&h, COMMUNITY) && shown(&h, "Page 2 of 2"));
        press(&mut h, "All categories");
        assert!(h.state().plugins.list.is_none() && shown(&h, "Notifying"));

        // a search: a request of its own
        let n = lines(&home).len();
        h.state_mut().plugins.words = "upload".into();
        press(&mut h, "Search");
        until(&mut h, "the search is back", |e| e.plugins.list.as_ref().is_some_and(|l| !l.busy && l.page.total > 0));
        assert_eq!(since(&home, n), ["GET /api/app/store/search?q=upload&page=1"]);
        assert_eq!(h.state().plugins.list.as_ref().unwrap().page.total, 3); // (itch.io upload, Steam upload, My upload)
        h.state_mut().plugins.words = "My upload".into();
        press(&mut h, "Search");
        until(&mut h, "the search is back", |e| e.plugins.list.as_ref().is_some_and(|l| !l.busy && l.page.total == 1));
        assert_eq!(since(&home, n).last().unwrap(), "GET /api/app/store/search?q=My%20upload&page=1");
        assert!(shown(&h, "My upload") && shown(&h, "by Ann Example") && shown(&h, COMMUNITY) && shown(&h, "Licence: MIT"));
        // (so far no plugin's entry and no plugin's code was asked for)
        assert!(!lines(&home).iter().any(|l| l.contains("/plugins/") || l.ends_with(".lua")), "{:?}", lines(&home));

        // Install: the plugin's entry comes, and the question; the code only after the yes
        let n = lines(&home).len();
        press(&mut h, "Install");
        until(&mut h, "the question is asked", |e| e.plugins.ask.is_some());
        assert_eq!(since(&home, n), ["GET /api/app/store/plugins/my-upload"]);
        for words in ["Install this plugin?", "Programs it may run: steamcmd", "Environment variables it is given: MYTOOL_KEY", "You enter these values under Export.", "sees that export's folder and can write only there", "A program it starts can do whatever you can on this computer."] {
            assert!(shown(&h, words), "the question does not say “{words}”");
        }
        // (the row behind the question says who wrote it too: with the question it stands there twice)
        assert_eq!((count(&h, "by Ann Example"), count(&h, COMMUNITY), count(&h, "Licence: MIT"), count(&h, "by pixelart.studio")), (2, 2, 2, 0));
        assert!(installed(&h, "my-upload").is_none() && !home.dir.join("plugins").exists());
        press(&mut h, "Yes, install");
        until(&mut h, "it is installed", |e| e.plugins.busy.is_empty() && e.status.contains("My upload"));
        assert_eq!(since(&home, n), ["GET /api/app/store/plugins/my-upload", "GET /api/app/store/my-upload/plugin.lua"]);
        assert_eq!(h.state().error, None);
        assert_eq!(std::fs::read_to_string(home.dir.join("plugins/my-upload/plugin.lua")).unwrap(), UPLOAD_LUA);
        let m = installed(&h, "my-upload").expect("it is installed");
        assert!(m.verify(UPLOAD_LUA.as_bytes()).is_ok() && !m.ours && !m.from_folder() && m.author == "Ann Example" && m.permissions.exec == ["steamcmd"]);
        // (it stands under Installed in its category, and its row in the catalogue says so instead of offering it)
        assert!(shown(&h, "Upload and hosting") && h.query_all_by_label("Installed").count() == 2 && h.query_by_label("Install").is_none());

        // one of ours: the question says so, and a No installs nothing
        let n = lines(&home).len();
        h.state_mut().want_plugin("itch-butler");
        until(&mut h, "the question is asked", |e| e.plugins.ask.is_some());
        for words in ["by pixelart.studio", "Licence: free, like the Engine", "Programs it may run: butler", "Environment variables it is given: BUTLER_API_KEY"] {
            assert!(shown(&h, words), "the question does not say “{words}”");
        }
        // (nothing of the community's sentence came with it: it stands where it stood, with My upload)
        assert_eq!(count(&h, COMMUNITY), 2);
        press(&mut h, "Cancel");
        settle(&mut h);
        assert!(h.state().plugins.ask.is_none() && installed(&h, "itch-butler").is_none());
        assert_eq!(since(&home, n), ["GET /api/app/store/plugins/itch-butler"]);

        // every request carried the key (our own games are open to everybody), none asked for the list of everything, and none was about posted games
        let all = lines(&home);
        assert!(home.asked.lock().unwrap().iter().all(|r| r.auth == format!("Bearer {KEY}") || r.at() == "/api/app/ours"));
        assert!(!all.iter().any(|l| l == "GET /api/app/store" || l.starts_with("GET /api/app/store?") || l.contains("/games")), "{all:?}");
    }

    // What the catalogue hands out is not believed: code that does not match the hash its entry names, code or
    // permissions that break the rules every plugin is under, an entry for another plugin than the one asked for and
    // one for a newer Engine are refused in a sentence, and nothing is written.
    #[test]
    fn what_does_not_match_or_breaks_the_rules_is_not_installed() {
        let mut tampered = theirs("tampered", "Tampered", "1.0.0", "checks", &[], &[], NOTES_LUA);
        tampered.1 = format!("{NOTES_LUA}plugin.log(\"and one line more\")\n");
        let shell = theirs("shell-out", "Shell out", "1.0.0", "checks", &["bash"], &[], "plugin.exec(\"bash\", { \"-c\", \"true\" })\n");
        let loads = theirs("loads-code", "Loads code", "1.0.0", "checks", &[], &[], "load(\"return 1\")()\n");
        let unread = theirs("runs-unread", "Runs unread", "1.0.0", "checks", &["curl"], &[], "plugin.exec(\"curl\", {})\n");
        let unnamed = theirs("runs-unnamed", "Runs unnamed", "1.0.0", "checks", &[], &[], "plugin.exec(\"steamcmd\", {})\n");
        let mut other = notes();
        other.0["served_as"] = "another".into();
        let mut future = theirs("too-new", "Too new", "1.0.0", "checks", &[], &[], NOTES_LUA);
        future.0["engine"] = "99.0.0".into();
        let home = home(vec![tampered, shell, loads, unread, unnamed, other, future], true);
        let mut h = start(&home);
        until(&mut h, "the account is here", |e| e.me.is_some());
        h.state_mut().view = View::Store;
        for (id, words) in [
            ("tampered", "does not match the store's hash"),
            ("shell-out", "is a shell, an interpreter or a launcher"),
            ("loads-code", "“load” is used, and a plugin's Lua does not have it"),
            ("runs-unnamed", "the plugin runs “steamcmd”, which manifest.json does not name"),
        ] {
            h.state_mut().want_plugin(id);
            until(&mut h, "the question is asked", |e| e.plugins.ask.is_some());
            press(&mut h, "Yes, install");
            until(&mut h, "it is refused", |e| e.plugins.busy.is_empty() && e.error.is_some());
            let said = h.state().error.clone().unwrap();
            assert!(said.contains(words), "{id}: {said}");
            assert!(installed(&h, id).is_none() && !home.dir.join("plugins").join(id).exists(), "{id} was written");
            h.state_mut().error = None;
        }
        for (id, words) in [("another", "another plugin than the one asked for"), ("too-new", "This plugin needs a newer Engine: 99.0.0"), ("nobody", "There is no such plugin."), ("runs-unread", "not on the Engine's list of reviewed ones: curl")] {
            h.state_mut().want_plugin(id);
            until(&mut h, "it is refused", |e| e.plugins.busy.is_empty() && e.error.is_some());
            let said = h.state().error.clone().unwrap();
            assert!(said.contains(words) && h.state().plugins.ask.is_none(), "{id}: {said}");
            h.state_mut().error = None;
        }
        assert!(h.state().installed_plugins().is_empty() && !home.dir.join("plugins").exists());
    }

    // A newer version is said and never installed by itself. One that may do nothing more than the installed one
    // installs on a press; one that may do more asks again and names what is new, and a No leaves the old one. The
    // catalogue is asked only about the plugins that came from it, by id and version, and not again on every visit
    // to the page.
    #[test]
    fn a_newer_version_asks_again_only_where_it_may_do_more() {
        let home = home(vec![ours("itch-butler"), upload("1.1.0")], true);
        put(&home, &upload("1.0.0"));
        // (one loaded from a folder lies beside it: the catalogue never hears of it)
        let mut own: Manifest = serde_json::from_value(notes().0).unwrap();
        own.folder = "/somewhere/build-notes".into();
        write_plugin(&home.dir.join("plugins/build-notes"), &own, NOTES_LUA.as_bytes()).unwrap();
        let mut h = start(&home);
        until(&mut h, "the catalogue's word is here", |e| e.plugins.latest.contains_key("my-upload") && e.me.is_some() && e.listed);
        settle(&mut h);
        let check = home.asked.lock().unwrap().iter().find(|r| r.at() == "/api/app/store/check").cloned().expect("the check");
        assert_eq!(serde_json::from_slice::<Value>(&check.body).unwrap(), json!({"installed": [{"id": "my-upload", "version": "1.0.0"}]}));
        assert_eq!(lines(&home).iter().filter(|l| l.contains("/store")).collect::<Vec<_>>(), ["POST /api/app/store/check"]);
        assert!(h.state().status.contains("newer version"), "{}", h.state().status);
        let since = |home: &Home, n: usize| lines(home)[n..].iter().filter(|l| l.contains("/store")).cloned().collect::<Vec<_>>();

        // the page says it; the catalogue was asked a moment ago and is not asked again
        let n = lines(&home).len();
        h.state_mut().view = View::Store;
        until(&mut h, "the categories are here", |e| e.plugins.categories.is_some());
        settle(&mut h);
        assert_eq!(since(&home, n), ["GET /api/app/store/categories"]);
        assert!(shown(&h, "A newer version is there: 1.1.0") && shown(&h, "It may do nothing more than the one you have."));
        assert_eq!(installed(&h, "my-upload").unwrap().version, "1.0.0", "it was installed by itself");
        press(&mut h, "Update");
        until(&mut h, "it is updated", |e| e.plugins.busy.is_empty() && e.status.contains("My upload"));
        assert!(h.state().plugins.ask.is_none() && h.state().error.is_none());
        assert_eq!(since(&home, n)[1..], ["GET /api/app/store/plugins/my-upload", "GET /api/app/store/my-upload/plugin.lua"]);
        assert_eq!(installed(&h, "my-upload").unwrap().version, "1.1.0");
        h.run_steps(3);
        assert!(!shown(&h, "A newer version is there"));

        // a version that may do more: said on the page with what is new, and asked again before it is installed
        home.shelf.lock().unwrap()[1] = theirs("my-upload", "My upload", "1.2.0", "hosting", &["steamcmd", "butler"], &["MYTOOL_KEY", "ZIP_KEY"], ZIP_LUA);
        let n = lines(&home).len();
        press(&mut h, "Check for updates");
        until(&mut h, "the catalogue's word is here", |e| !e.plugins.checking && e.plugins.latest.get("my-upload").is_some_and(|l| l.version == "1.2.0"));
        assert_eq!(since(&home, n), ["POST /api/app/store/check"]);
        assert!(h.state().status.contains("Newer versions are there"), "{}", h.state().status);
        for words in ["A newer version is there: 1.2.0", "It may do more than the one you have. You are asked again before it is installed.", "New programs it may run: butler", "New environment variables it is given: ZIP_KEY"] {
            assert!(shown(&h, words), "the page does not say “{words}”");
        }
        press(&mut h, "Update");
        until(&mut h, "the question is asked", |e| e.plugins.ask.is_some());
        let ask = h.state().plugins.ask.as_ref().unwrap();
        assert_eq!(ask.why, Why::Update { from: "1.1.0".into(), more: Permissions { exec: vec!["butler".into()], env: vec!["ZIP_KEY".into()] } });
        for words in ["Update this plugin?", "It may do more than the version you have: 1.1.0", "Programs it may run: steamcmd, butler", "Environment variables it is given: MYTOOL_KEY, ZIP_KEY"] {
            assert!(shown(&h, words), "the question does not say “{words}”");
        }
        assert_eq!((count(&h, "New programs it may run: butler"), count(&h, "New environment variables it is given: ZIP_KEY")), (2, 2));
        assert_eq!(since(&home, n)[1..], ["GET /api/app/store/plugins/my-upload"], "the code came before the yes");
        press(&mut h, "Cancel");
        settle(&mut h);
        assert_eq!(installed(&h, "my-upload").unwrap().version, "1.1.0");
        assert!(shown(&h, "A newer version is there: 1.2.0"));
        press(&mut h, "Update");
        until(&mut h, "the question is asked", |e| e.plugins.ask.is_some());
        press(&mut h, "Yes, update");
        until(&mut h, "it is updated", |e| e.plugins.busy.is_empty() && e.status.contains("My upload"));
        let m = installed(&h, "my-upload").unwrap();
        assert_eq!((m.version.as_str(), m.permissions.exec.join(" ").as_str(), m.permissions.env.join(" ").as_str()), ("1.2.0", "steamcmd butler", "MYTOOL_KEY ZIP_KEY"));
        assert!(m.verify(ZIP_LUA.as_bytes()).is_ok());

        // the page opened again asks nothing; after ten minutes it asks once, about the same one plugin
        let n = lines(&home).len();
        for _ in 0..2 {
            h.state_mut().view = View::Help;
            settle(&mut h);
            h.state_mut().view = View::Store;
            settle(&mut h);
        }
        assert_eq!(since(&home, n), Vec::<String>::new());
        h.state_mut().view = View::Help;
        settle(&mut h);
        h.state_mut().plugins.age(Instant::now().checked_sub(Duration::from_secs(3600)).unwrap());
        h.state_mut().view = View::Store;
        until(&mut h, "the catalogue is asked again", |e| !e.plugins.checking && e.plugins.latest.contains_key("my-upload"));
        settle(&mut h);
        assert_eq!(since(&home, n), ["POST /api/app/store/check"]);
        let last = home.asked.lock().unwrap().last().cloned().unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&last.body).unwrap(), json!({"installed": [{"id": "my-upload", "version": "1.2.0"}]}));
        assert!(!lines(&home).iter().any(|l| l.contains("build-notes") || l == "GET /api/app/store"));
    }

    // A plugin the catalogue withdrew: whoever has it installed is told in words, with the catalogue's reason, and
    // it does not run until they decided. That holds over a new start of the app, signed out and without a network.
    // "Remove it" takes it off the machine; "Keep it" lets it run again. The catalogue no longer offers it.
    #[test]
    fn a_withdrawn_plugin_does_not_run_until_its_owner_decided() {
        let home = home(vec![upload("1.0.0"), notes()], true);
        put(&home, &upload("1.0.0"));
        put(&home, &notes());
        for (m, _) in home.shelf.lock().unwrap().iter_mut() {
            m["withdrawn"] = REASON.into();
        }
        let mut h = start(&home);
        until(&mut h, "the catalogue's word is here", |e| e.plugin_held("my-upload") && e.plugin_held("build-notes") && e.me.is_some() && e.listed);
        settle(&mut h);
        let said = h.state().status.clone();
        assert!(said.starts_with("Withdrawn from the catalogue: Build notes, My upload. What was withdrawn does not run until you decide."), "{said}");
        // (kept in the settings: it holds at the next start too)
        let kept: Value = serde_json::from_slice(&std::fs::read(home.dir.join("settings.json")).unwrap()).unwrap();
        assert_eq!(kept["plugin_notes"]["build-notes"], json!({"withdrawn": REASON, "kept": false}));

        // the page says it with the reason, and the catalogue offers neither any more
        h.state_mut().view = View::Store;
        until(&mut h, "the categories are here", |e| e.plugins.categories.is_some());
        settle(&mut h);
        assert_eq!((count(&h, "The catalogue withdrew this plugin."), count(&h, &format!("The reason it gives: “{REASON}”")), count(&h, "It does not run until you decide.")), (2, 2, 2));
        assert_eq!(count(&h, "0 plugins"), registry::Rules::embedded().categories.len());
        h.state_mut().want_plugin("build-notes");
        until(&mut h, "it is refused", |e| e.plugins.busy.is_empty() && e.error.is_some());
        assert_eq!(h.state().error.as_deref(), Some(format!("This plugin was withdrawn: {REASON}").as_str()));
        assert!(h.state().plugins.ask.is_none());
        h.state_mut().error = None;

        // an export with it chosen is built, and the plugin does not run
        h.state_mut().open_file(game_file(&home));
        until(&mut h, "the game is open", |e| e.file_only() && e.game_open());
        h.state_mut().press_play(); // (a game from a file is not exported before)
        let export = |h: &mut Harness| {
            let e = h.state_mut();
            e.prefs.targets = ["web".to_string()].into();
            e.prefs.plugin = Some("build-notes".into());
            e.export();
            until(h, "the export is over", |e| !e.exporting);
            h.state().export_log.clone()
        };
        let log = export(&mut h);
        assert!(log.iter().any(|l| l.starts_with("Web")) && log.contains(&held_words("Build notes")), "{log:#?}");
        assert!(!log.iter().any(|l| l.contains("Notes for Moon")), "it ran: {log:#?}");
        h.state_mut().view = View::Export;
        settle(&mut h);
        assert!(shown(&h, "The catalogue withdrew this plugin. It does not run until you decide.") && h.query_by_label("Open Plugins to decide").is_some());
        drop(h);

        // another start, nobody signed in: it is still held, and no server is asked
        sign(&home, false);
        let n = lines(&home).len();
        let mut h = start(&home);
        h.state_mut().view = View::Store;
        settle(&mut h);
        assert!(!h.state().signed_in() && h.state().plugin_held("build-notes") && h.state().plugin_held("my-upload"));
        assert_eq!((count(&h, "The catalogue withdrew this plugin."), count(&h, "It does not run until you decide.")), (2, 2));
        h.state_mut().open_file(game_file(&home));
        until(&mut h, "the game is open", |e| e.file_only() && e.game_open());
        h.state_mut().press_play(); // (a game from a file is not exported before)
        let log = export(&mut h);
        assert!(log.contains(&held_words("Build notes")) && !log.iter().any(|l| l.contains("Notes for Moon")), "{log:#?}");

        // the decision: one is removed, the other kept, and the kept one runs again
        h.state_mut().view = View::Store;
        settle(&mut h);
        // (My upload stands first: its category comes before that of Build notes)
        h.query_all_by_label("Remove it").min_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y)).expect("Remove it").click_accesskit();
        h.run_steps(3);
        assert!(installed(&h, "my-upload").is_none() && !home.dir.join("plugins/my-upload").exists() && !h.state().prefs.plugin_notes.contains_key("my-upload"));
        press(&mut h, "Keep it");
        assert!(!h.state().plugin_held("build-notes") && shown(&h, "You decided to keep it.") && !shown(&h, "It does not run until you decide."));
        assert_eq!(h.state().prefs.plugin_notes["build-notes"], Note { withdrawn: REASON.into(), kept: true });
        let log = export(&mut h);
        assert!(log.iter().any(|l| l == "Notes for Moon") && !log.contains(&held_words("Build notes")), "{log:#?}");
        assert_eq!(lines(&home)[n..], Vec::<String>::new(), "a server was asked with nobody signed in");
        drop(h);

        // the catalogue takes it back in: nothing is left to decide
        home.shelf.lock().unwrap()[1].0["withdrawn"] = "".into();
        sign(&home, true);
        let mut h = start(&home);
        until(&mut h, "the catalogue's word is here", |e| e.plugins.latest.contains_key("build-notes"));
        settle(&mut h);
        assert!(h.state().prefs.plugin_notes.is_empty() && !h.state().plugin_held("build-notes"));
        h.state_mut().view = View::Store;
        settle(&mut h);
        assert!(!shown(&h, "The catalogue withdrew this plugin.") && shown(&h, "Build notes"));
    }

    // "Load a plugin from a folder…", for whoever writes one: the folder is read by the registry's own check, and what
    // that finds is listed instead of loading anything. A folder that passes goes through the same question, which
    // says that nobody tested it, whatever its manifest claims. It runs in the same sandbox, is marked in the list, is
    // read again on a press, and the catalogue never hears of it. All of it with nobody signed in and no request.
    #[test]
    fn a_plugin_is_loaded_from_a_folder_through_the_same_check_and_question() {
        let home = home(vec![], false);
        let folder = |id: &str, manifest: Value, code: &str| {
            let dir = home.dir.join("work").join(id);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("manifest.json"), serde_json::to_string_pretty(&manifest).unwrap() + "\n").unwrap();
            std::fs::write(dir.join("plugin.lua"), code).unwrap();
            std::fs::write(dir.join("README.md"), "# A plugin of the tests\n\nWrites a file listing what was built into the export. Needs nothing installed.\n").unwrap();
            dir
        };
        let manifest = |id: &str, exec: &[&str]| json!({"id": id, "name": "Build notes", "version": "0.1.0", "about": "Writes a file listing what was built into the export.", "author": "Ann Example", "licence": "MIT", "category": "checks", "permissions": {"exec": exec, "env": []}});
        let good = folder("build-notes", manifest("build-notes", &[]), NOTES_LUA);
        let mut h = start(&home);
        h.state_mut().view = View::Store;
        settle(&mut h);

        // a folder that breaks the rules: what the check finds is listed, and nothing is loaded
        let bad = folder("shell-out", manifest("shell-out", &["bash"]), "os.execute(\"true\")\nplugin.exec(\"bash\", { \"-c\", \"true\" })\n");
        press(&mut h, "Load a plugin from a folder…");
        assert!(shown(&h, "Nobody has tested a plugin that is loaded this way, and nothing updates it."));
        h.state_mut().plugins.folder.as_mut().expect("the window").path = bad.to_string_lossy().to_string();
        press(&mut h, "Check and load");
        let found = h.state().plugins.folder.as_ref().expect("the window stays").found.clone();
        assert!(found.iter().any(|f| f.contains("“bash” is a shell, an interpreter or a launcher")) && found.iter().any(|f| f.contains("“os” is used, and a plugin's Lua does not have it")), "{found:#?}");
        assert!(shown(&h, "This folder cannot be loaded yet.") && shown(&h, "is a shell, an interpreter or a launcher") && h.state().plugins.ask.is_none());
        // (one that says it is ours is not believed either)
        let mut claims = manifest("our-notes", &[]);
        claims["author"] = "pixelart.studio".into();
        h.state_mut().plugins.folder.as_mut().unwrap().path = folder("our-notes", claims, NOTES_LUA).to_string_lossy().to_string();
        press(&mut h, "Check and load");
        let found = h.state().plugins.folder.as_ref().unwrap().found.clone();
        assert!(found.len() == 1 && found[0].contains("It is not listed in plugins/OURS"), "{found:#?}");
        // (and a folder that is none)
        h.state_mut().plugins.folder.as_mut().unwrap().path = home.dir.join("work/nothing-here").to_string_lossy().to_string();
        press(&mut h, "Check and load");
        assert!(!h.state().plugins.folder.as_ref().unwrap().found.is_empty() && h.state().plugins.ask.is_none());
        assert!(h.state().installed_plugins().is_empty());

        // a folder that passes: the same question, marked as tested by nobody
        h.state_mut().plugins.folder.as_mut().unwrap().path = good.to_string_lossy().to_string();
        press(&mut h, "Check and load");
        assert!(h.state().plugins.folder.is_none());
        let ask = h.state().plugins.ask.as_ref().expect("the question");
        assert!(ask.why == Why::Folder && ask.m.from_folder() && !ask.m.ours);
        for words in [
            "Load this plugin from its folder?",
            "Loaded from a folder on this computer. Nobody has tested or reviewed it.",
            "Its own manifest names as its author: Ann Example",
            "Licence: MIT",
            "Programs it may run: none",
            "Environment variables it is given: none",
            "Load it only if you wrote it yourself or trust who did.",
        ] {
            assert!(shown(&h, words), "the question does not say “{words}”");
        }
        assert!(!shown(&h, "by pixelart.studio") && !shown(&h, COMMUNITY) && installed(&h, "build-notes").is_none());
        press(&mut h, "Yes, load");
        let m = installed(&h, "build-notes").expect("it is loaded");
        assert!(m.from_folder() && Path::new(&m.folder) == good.canonicalize().unwrap() && m.verify(NOTES_LUA.as_bytes()).is_ok());
        assert!(h.state().status.contains("Build notes"), "{}", h.state().status);
        h.run_steps(3);
        assert!(shown(&h, "from a folder") && shown(&h, "Loaded from a folder on this computer. Nobody has tested or reviewed it.") && shown(&h, "Checks and reports"));

        // it runs after an export, in the same sandbox
        h.state_mut().open_file(game_file(&home));
        until(&mut h, "the game is open", |e| e.file_only() && e.game_open());
        h.state_mut().press_play(); // (a game from a file is not exported before)
        let e = h.state_mut();
        e.prefs.targets = ["web".to_string()].into();
        e.prefs.plugin = Some("build-notes".into());
        e.export();
        until(&mut h, "the export is over", |e| !e.exporting);
        assert!(h.state().export_log.iter().any(|l| l == "Notes for Moon"), "{:#?}", h.state().export_log);

        // its author changes it and loads it again: the question again, then the new code
        let changed = format!("{NOTES_LUA}plugin.log(\"second draft\")\n");
        std::fs::write(good.join("plugin.lua"), &changed).unwrap();
        h.state_mut().view = View::Store;
        settle(&mut h);
        press(&mut h, "Load again");
        assert!(h.state().plugins.ask.as_ref().is_some_and(|a| a.why == Why::Folder) && installed(&h, "build-notes").unwrap().verify(NOTES_LUA.as_bytes()).is_ok());
        press(&mut h, "Yes, load");
        assert!(installed(&h, "build-notes").unwrap().verify(changed.as_bytes()).is_ok());
        // (a draft that broke is not loaded over the one that works)
        std::fs::write(good.join("plugin.lua"), "require(\"socket\")\n").unwrap();
        press(&mut h, "Load again");
        assert!(h.state().plugins.ask.is_none() && h.state().plugins.folder.as_ref().is_some_and(|f| f.found.iter().any(|l| l.contains("“require” is used"))));
        press(&mut h, "Cancel");
        assert!(installed(&h, "build-notes").unwrap().verify(changed.as_bytes()).is_ok());
        assert_eq!(lines(&home), Vec::<String>::new(), "loading from a folder asked a server");

        // signed in, the catalogue is asked about what came from it: this one did not
        h.state_mut().use_key(KEY.into());
        until(&mut h, "the account is here", |e| e.me.is_some() && e.listed);
        h.state_mut().check_plugins(true);
        settle(&mut h);
        assert!(h.state().status.contains("Nothing from the catalogue is installed."), "{}", h.state().status);
        assert!(!lines(&home).iter().any(|l| l.contains("/store")), "{:?}", lines(&home));
        assert!(!shown(&h, "Check for updates"));
    }

    // What the maker typed for one plugin's variable is that plugin's: another plugin that names the same variable gets
    // nothing until it is typed for it, a value of the time when they were shared is not used, and what a plugin had
    // goes with it (removed, a variable its next version no longer names, another folder under the same id).
    #[test]
    fn a_value_belongs_to_the_plugin_it_was_entered_for() {
        let home = home(vec![], false);
        let mut h = start(&home);
        h.step();
        h.state().secrets.set("plugin:MYTOOL_KEY", "from-before").unwrap();
        put(&home, &upload("1.0.0"));
        put(&home, &theirs("other-tool", "Other tool", "1.0.0", "hosting", &["other"], &["MYTOOL_KEY", "OTHER_KEY"], UPLOAD_LUA));
        let (mine, other) = (installed(&h, "my-upload").unwrap(), installed(&h, "other-tool").unwrap());
        assert!(h.state().plugin_env(&mine).is_empty(), "the value of before is asked for again");

        // (typed as the page Export keeps it)
        h.state_mut().open_file(game_file(&home));
        h.state_mut().view = View::Export;
        h.state_mut().prefs.plugin = Some("my-upload".into());
        settle(&mut h);
        let field = h.get_all_by_role(egui::accesskit::Role::PasswordInput).last().expect("the field for MYTOOL_KEY");
        field.focus();
        h.run_steps(2);
        h.get_all_by_role(egui::accesskit::Role::PasswordInput).last().unwrap().type_text("typed-for-mine");
        h.run_steps(3);
        assert_eq!(h.state().plugin_env(&mine)["MYTOOL_KEY"], "typed-for-mine");
        assert!(h.state().plugin_env(&other).is_empty(), "{:?}", h.state().plugin_env(&other).keys());

        for k in ["MYTOOL_KEY", "OTHER_KEY"] {
            h.state().secrets.set(&secret_name("other-tool", k), "typed-for-other").unwrap();
        }
        h.state_mut().remove_plugin("my-upload");
        assert!(h.state().plugin_env(&mine).is_empty(), "removed, and its value stayed");
        assert_eq!(h.state().plugin_env(&other).len(), 2);

        // (its author's next draft names one variable less; a plugin of the same id from another folder is another one)
        let from = |folder: &str, env: &[&str]| Manifest { folder: folder.into(), ..serde_json::from_value(theirs("other-tool", "Other tool", "1.1.0", "hosting", &["other"], env, UPLOAD_LUA).0).unwrap() };
        let load = |h: &mut Harness, m: Manifest| {
            h.state_mut().plugins.ask = Some(Ask { m, why: Why::Folder, code: Some(UPLOAD_LUA.into()) });
            h.run_steps(2);
            press(h, "Yes, load");
        };
        write_plugin(&home.dir.join("plugins/other-tool"), &from("/a", &["MYTOOL_KEY", "OTHER_KEY"]), UPLOAD_LUA.as_bytes()).unwrap();
        load(&mut h, from("/a", &["MYTOOL_KEY"]));
        assert_eq!(h.state().plugin_env(&other).into_iter().collect::<Vec<_>>(), [("MYTOOL_KEY".to_string(), "typed-for-other".to_string())]);
        load(&mut h, from("/b", &["MYTOOL_KEY"]));
        assert!(h.state().plugin_env(&other).is_empty());
    }

    // Every sentence of the plugin page is in the German catalog, the categories' names and lines too (they are the
    // registry's, plugins/CATEGORIES.json), and the lines with a number keep it. (The catalog is read here; the
    // language spoken is not changed.)
    #[test]
    fn the_plugin_page_speaks_german() {
        let cat: std::collections::HashMap<String, String> = serde_json::from_str(include_str!("../i18n/de.json")).unwrap();
        let said = |text: &str| cat.get(text).cloned().unwrap_or_default();
        let categories = registry::Rules::embedded().categories;
        assert!(categories.len() >= 3 && categories.len() <= registry::MAX_CATEGORIES);
        for c in &categories {
            assert!(!said(&c.name).is_empty(), "the category {} has no German name", c.id);
            assert!(!said(&c.about).is_empty() && said(&c.about) != c.about, "the category {} has no German line", c.id);
        }
        for (english, german) in [
            (SENTENCE, "Den Plugin-Katalog siehst du, sobald du angemeldet bist. Was du installiert hast, bleibt hier und läuft auch ohne ihn."),
            (COMMUNITY, "Aus der Community. Wir haben es durchgesehen, aber nicht geschrieben."),
            ("by pixelart.studio", "von pixelart.studio"),
            ("{1} plugins", "{1} Plugins"),
            ("{1} plugin", "{1} Plugin"),
            ("Page {1} of {2}", "Seite {1} von {2}"),
            ("Yes, install", "Ja, installieren"),
            ("Yes, update", "Ja, aktualisieren"),
            ("Yes, load", "Ja, laden"),
            ("Keep it", "Behalten"),
            ("Remove it", "Entfernen"),
        ] {
            assert_eq!(said(english), german);
        }
        for english in [
            "Install this plugin?",
            "Update this plugin?",
            "Load this plugin from its folder?",
            "Licence:",
            "Programs it may run:",
            "Environment variables it is given:",
            "New programs it may run:",
            "New environment variables it is given:",
            "You enter these values under Export. They stay in your keychain and are handed to the plugin's programs, never to its code.",
            "Its own code runs after an export, sees that export's folder and can write only there.",
            "A program it starts can do whatever you can on this computer.",
            "It may do more than the version you have:",
            "It may do more than the one you have. You are asked again before it is installed.",
            "The catalogue withdrew this plugin.",
            "The reason it gives:",
            "It does not run until you decide.",
            "You decided to keep it. It runs as before, and nobody looks after it any more.",
            "Loaded from a folder on this computer. Nobody has tested or reviewed it.",
            "Load it only if you wrote it yourself or trust who did.",
            "Load a plugin from a folder…",
            "Check for updates",
            "All categories",
            "Without a category",
        ] {
            assert!(!said(english).is_empty() && said(english) != english, "{english}");
        }
    }
}
