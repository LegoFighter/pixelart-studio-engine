//! itch.io, on Share: the open game goes to its page there, in the browser and, where the maker wants, as a download for
//! computers. The first time is led: only the step that is next stands there. From then on it is one press.
//!
//! What goes there is sent by butler, itch.io's own program (pxs_export::butler), and by the same way as the plugin
//! `itch-butler` sends it. The Engine fetches it when the maker presses the button that says so, and asks itch.io
//! nothing before a press either. No account at pixelart.studio is needed for any of it.

use crate::app::{Editor, Msg, data_dir};
use crate::i18n::tr;
use crate::mcp::Going;
use crate::theme::{self, muted};
use egui::{RichText, Ui, vec2};
use pxs_export::Target;
use pxs_export::butler::{self, Place, Trouble, Wrong};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The channel of the version for the browser. (itch.io reads from a channel's name for which computer a file is.)
const WEB: &str = "html5";

/// Where a game lives on itch.io, as this computer remembers it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Page {
    /// "someone/moon-garden"
    pub page: String,
    /// when it was sent last, in seconds (0: it never was)
    pub sent: i64,
    /// the computers it goes to besides the browser (`Target::key`)
    pub also: BTreeSet<String>,
    /// the maker is done with what is ticked once on itch.io
    pub told: bool,
}

/// The part as it stands while the app runs.
#[derive(Default)]
pub struct Itch {
    /// it was unfolded
    pub open: bool,
    /// the step that stood there last, and whether something was wrong: Share scrolls to a new one, once
    seen: Option<(Step, bool)>,
    tool: Tool,
    /// somebody is signed in at itch.io here; `out`: itch.io itself said that this holds no more
    signed: bool,
    out: bool,
    busy: Option<Busy>,
    /// the job that runs: what an earlier one, stopped by now, still says is not heard
    n: u64,
    stop: Arc<AtomicBool>,
    /// the address as it is typed, and whether another one is given
    field: String,
    change: bool,
    /// what the last press came to, and whether that is bad news
    said: Option<(String, bool)>,
    /// the page is not this account's: signing in as somebody else may help
    whose: bool,
}

/// The app closes: butler is told to end, or it would go on waiting for a browser nobody looks at.
impl Drop for Itch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if self.busy.is_some() {
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
    }
}

/// butler on this computer, as far as it was looked for.
#[derive(Default, PartialEq)]
enum Tool {
    #[default]
    Unknown,
    Looking,
    Missing,
    There(PathBuf),
}

enum Busy {
    /// butler comes: how much is here, and how much it is
    Fetching(u64, Option<u64>),
    /// the maker is in the browser: the page to say yes at, once butler named it
    SigningIn(Option<String>),
    /// a game goes up: what is packed or sent, in words, and how far that is (none: it is being packed)
    Sending { what: String, far: Option<f32> },
}

/// What the jobs tell.
pub enum News {
    Tool(Option<PathBuf>),
    Got(u64, Option<u64>),
    Fetched(Result<PathBuf, Trouble>),
    Page(String),
    SignedIn(Result<(), Trouble>),
    Far(String, Option<f32>),
    /// whether itch.io had it already (false), for the game with this id at this page
    Sent { game: String, page: String, result: Result<bool, Trouble> },
}

/// What is next.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Looking,
    Get,
    SignIn,
    Where,
    Ready,
    /// it was sent before: one press
    Again,
}

/// butler's place on this computer. (A test has a home of its own, with nothing of this machine's in it.)
pub fn place() -> Place {
    let own = data_dir().join("tools").join("butler");
    #[cfg(test)]
    if let Some(d) = crate::TEST_DIR.with_borrow(Clone::clone) {
        let source = std::fs::read_to_string(d.join("butler-source")).unwrap_or_else(|_| "http://127.0.0.1:1".into());
        return Place { own, path: vec![d.join("bin")], home: d, source, server: None };
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default();
    Place { own, path: pxs_export::plugin::path(), home, source: butler::SOURCE.into(), server: None }
}

/// The channel a version for a computer goes to.
fn channel(t: Target) -> &'static str {
    match t {
        Target::LinuxX86_64 => "linux",
        Target::LinuxAarch64 => "linux-arm64",
        Target::WindowsX86_64 => "windows",
        Target::MacOS => "mac",
        Target::Web => WEB,
    }
}

/// What is wrong, and what helps, in the maker's words. `page`: where the game should go.
fn words(t: &Trouble, page: &str) -> String {
    let at = butler::address(page);
    match t {
        Trouble::Stopped => String::new(),
        Trouble::NoNetwork => tr("itch.io cannot be reached. Is this computer online? Then try again."),
        Trouble::SignedOut => tr("You are not signed in at itch.io any more. Sign in once more."),
        Trouble::NoPage => tr("itch.io finds no page of yours at {1}. Is the address right, and did you save the page there?").replace("{1}", &at),
        Trouble::NotYours => tr("The page {1} belongs to another account. Give the address of a page of your own, or sign in with that account.").replace("{1}", &at),
        Trouble::Busy => tr("itch.io is still working on what you sent last. Try again in a minute."),
        Trouble::NoBuild => tr("itch.io has no butler for this kind of computer. Take the game for “your own website” instead, and upload it at itch.io yourself."),
        Trouble::Other(e) => tr("That did not work: {1}").replace("{1}", e),
    }
}

/// How far something is, as a bar of whole pixels.
fn bar(ui: &mut Ui, far: Option<f32>) {
    const N: usize = 40;
    let (rect, _) = ui.allocate_exact_size(vec2(N as f32 * 10.0 - 2.0, 10.0), egui::Sense::hover());
    let full = (far.unwrap_or(0.0) * N as f32).round() as usize;
    for i in 0..N {
        let at = rect.min + vec2(i as f32 * 10.0, 0.0);
        ui.painter().rect_filled(egui::Rect::from_min_size(at, vec2(8.0, 10.0)), 0.0, if i < full { theme::PRESS.now() } else { theme::RISE.now() });
    }
}

fn text(ui: &mut Ui, words: &str) {
    ui.add(egui::Label::new(RichText::new(tr(words)).size(16.0)).wrap());
}

impl Editor {
    fn itch_page(&self) -> Option<&Page> {
        self.prefs.itch.get(&self.game_id())
    }

    pub fn itch_step(&self) -> Step {
        let (i, page) = (&self.itch, self.itch_page());
        if i.tool == Tool::Missing {
            Step::Get
        } else if i.out {
            Step::SignIn
        } else if i.change {
            Step::Where
        } else if page.is_some_and(|p| p.sent > 0) {
            // (whether butler and the sign-in are still there shows when it is pressed)
            Step::Again
        } else if !matches!(i.tool, Tool::There(_)) {
            Step::Looking
        } else if !i.signed {
            Step::SignIn
        } else if page.is_none_or(|p| p.page.is_empty()) {
            Step::Where
        } else {
            Step::Ready
        }
    }

    /// Whether the part stands on Share: it was unfolded, or this game is on itch.io already.
    pub fn itch_shown(&self) -> bool {
        self.itch.open || self.itch_page().is_some_and(|p| p.sent > 0)
    }

    /// "itch.io" was pressed.
    pub fn open_itch(&mut self) {
        if self.waits_for_play() {
            self.error = Some(tr(crate::savefile::WAITS));
            return;
        }
        self.itch.open = true;
        self.look_for_butler();
    }

    /// Looks whether butler is on this computer. (It is started for that, and asks nobody anything.)
    fn look_for_butler(&mut self) {
        let place = place();
        self.itch.signed = place.signed_in();
        if matches!(self.itch.tool, Tool::Unknown | Tool::Missing) && self.itch.busy.is_none() {
            self.itch.tool = Tool::Looking;
            let n = self.itch.n;
            self.jobs.spawn(move || Msg::Itch { n, news: News::Tool(place.find()) });
        }
    }

    /// Begins something that takes a while: its number, and what stops it.
    fn itch_job(&mut self, busy: Busy) -> (u64, Arc<AtomicBool>) {
        self.itch.n += 1;
        self.itch.stop = Arc::default();
        (self.itch.busy, self.itch.said, self.itch.whose) = (Some(busy), None, false);
        (self.itch.n, self.itch.stop.clone())
    }

    fn stop_itch(&mut self) {
        self.itch.stop.store(true, Ordering::Relaxed);
        self.itch.busy = None;
        self.itch.n += 1;
    }

    fn get_butler(&mut self) {
        let place = place();
        let (n, stop) = self.itch_job(Busy::Fetching(0, None));
        let (tx, ctx) = self.jobs.sender();
        self.jobs.spawn(move || {
            let mut last = u64::MAX;
            let got = place.fetch(&mut |got, of| {
                if last != got >> 18 {
                    last = got >> 18;
                    let _ = tx.send(Msg::Itch { n, news: News::Got(got, of) });
                    ctx.request_repaint();
                }
                !stop.load(Ordering::Relaxed)
            });
            Msg::Itch { n, news: News::Fetched(got) }
        });
    }

    fn sign_in_at_itch(&mut self) {
        let place = place();
        let (n, stop) = self.itch_job(Busy::SigningIn(None));
        let (tx, ctx) = self.jobs.sender();
        self.jobs.spawn(move || {
            let Some(prog) = place.find() else { return Msg::Itch { n, news: News::Tool(None) } };
            let done = place.sign_in(&prog, &stop, &mut |page| {
                let _ = tx.send(Msg::Itch { n, news: News::Page(page.into()) });
                ctx.request_repaint();
            });
            Msg::Itch { n, news: News::SignedIn(done) }
        });
    }

    /// Sends the game as it is now: for the browser, and for the computers the maker chose.
    fn send_to_itch(&mut self) {
        if self.waits_for_play() {
            self.error = Some(tr(crate::savefile::WAITS));
            return;
        }
        if self.newest_is_broken() {
            self.itch.said = Some((tr("The newest change does not run yet. Your AI can see why."), true));
            return;
        }
        let (game, Some(page)) = (self.game_id(), self.itch_page().cloned().filter(|p| !p.page.is_empty())) else { return };
        self.save_script_text();
        let (src, place) = (self.game_source(), place());
        let version = pxs_deck::facts::def(&self.work.files).map(|d| d.version).unwrap_or_default();
        let name = self.project.as_ref().map(|p| p.name.clone()).unwrap_or_default();
        // (what stands on the screen while it goes, in the language chosen)
        let mut all = vec![(Target::Web, name.clone())];
        all.extend(crate::share::computers().into_iter().filter(|(t, _)| page.also.contains(t.key())).map(|(t, n)| (t, tr("{1} for {2}").replace("{1}", &name).replace("{2}", &n))));
        let (n, stop) = self.itch_job(Busy::Sending { what: all[0].1.clone(), far: None });
        let (tx, ctx) = self.jobs.sender();
        let work = data_dir().join("tools").join("itch");
        // (what an earlier one left that was stopped, or whose app was closed in the middle)
        let _ = std::fs::remove_dir_all(&work);
        let work = work.join(n.to_string());
        self.jobs.spawn(move || {
            let Some(prog) = place.find() else { return Msg::Itch { n, news: News::Tool(None) } };
            let mut news = false;
            let result = all.into_iter().try_for_each(|(t, what)| {
                let tell = |far: Option<f32>| {
                    let _ = tx.send(Msg::Itch { n, news: News::Far(what.clone(), far) });
                    ctx.request_repaint();
                };
                tell(None);
                let dir = crate::exporting::one(&src, &game, t, &work).and_then(|a| crate::exporting::unpacked(&a)).map_err(Trouble::Other)?;
                if stop.load(Ordering::Relaxed) {
                    return Err(Trouble::Stopped);
                }
                let mut last = 101;
                tell(Some(0.0));
                news |= place.push(&prog, &dir, &page.page, channel(t), &version, &stop, &mut |far| {
                    let percent = (far * 100.0) as u32;
                    if percent != last {
                        last = percent;
                        tell(Some(far));
                    }
                })?;
                Ok(())
            });
            let _ = std::fs::remove_dir_all(&work);
            Msg::Itch { n, news: News::Sent { game, page: page.page, result: result.map(|()| news) } }
        });
    }

    pub fn itch_news(&mut self, n: u64, news: News) {
        // (what reached itch.io did, also when the maker pressed Stop a moment too late)
        if let News::Sent { game, page, result: Ok(_) } = &news
            && let Some(p) = self.prefs.itch.get_mut(game).filter(|p| p.page == *page)
        {
            p.sent = crate::savefile::now().max(1);
            self.save_prefs();
        }
        if n != self.itch.n {
            return;
        }
        let i = &mut self.itch;
        match news {
            News::Tool(t) => {
                i.busy = None;
                i.tool = t.map_or(Tool::Missing, Tool::There);
            }
            News::Got(got, of) => i.busy = Some(Busy::Fetching(got, of)),
            News::Page(url) => {
                crate::bridge::web(&url);
                i.busy = Some(Busy::SigningIn(Some(url)));
            }
            News::Far(what, far) => i.busy = Some(Busy::Sending { what, far }),
            News::Fetched(r) => {
                i.busy = None;
                match r {
                    Ok(p) => i.tool = Tool::There(p),
                    Err(t) => i.said = Some((words(&t, ""), true)),
                }
            }
            News::SignedIn(r) => {
                i.busy = None;
                match r {
                    Ok(()) => (i.signed, i.out) = (true, false),
                    Err(Trouble::SignedOut) => i.said = Some((tr("The sign-in at itch.io did not come through. Try again."), true)),
                    Err(t) => i.said = Some((words(&t, ""), true)),
                }
            }
            News::Sent { page, result, .. } => {
                i.busy = None;
                match result {
                    Ok(true) => (i.open, i.said) = (true, Some((tr("Your newest version is there."), false))),
                    Ok(false) => i.said = Some((tr("Nothing has changed since the last time: your newest version is there."), false)),
                    Err(t) => {
                        i.out |= t == Trouble::SignedOut;
                        i.whose = matches!(t, Trouble::NoPage | Trouble::NotYours);
                        i.said = Some((words(&t, &page), true));
                    }
                }
            }
        }
    }

    /// The address the maker typed becomes this game's, or they read what is wrong with it.
    fn take_address(&mut self) {
        match butler::page(&self.itch.field) {
            Ok(page) => {
                let p = self.prefs.itch.entry(self.game_id()).or_default();
                if p.page != page {
                    // (another page: what was sent and ticked, was at the one before)
                    *p = Page { page, also: std::mem::take(&mut p.also), ..Default::default() };
                }
                (self.itch.change, self.itch.said, self.itch.whose, self.itch.open) = (false, None, false, true);
                self.itch.field.clear();
                self.save_prefs();
            }
            Err(w) => {
                let words = match w {
                    Wrong::Itchs => tr("That is a page of itch.io's own. Press “View page” there and take the address your game's page has."),
                    Wrong::NoGame => tr("The game's name is still missing. The whole address looks like this: {1}").replace("{1}", "someone.itch.io/moon-garden"),
                    Wrong::Other => tr("That is no address of a page on itch.io. One looks like this: {1}").replace("{1}", "someone.itch.io/moon-garden"),
                };
                self.itch.said = Some((words, true));
            }
        }
    }

    /// The game got another number (share.rs, `moved_up`): its page stays its page.
    pub fn itch_moved(&mut self, from: &str, to: &str) {
        if let Some(p) = self.prefs.itch.remove(from) {
            self.prefs.itch.insert(to.into(), p);
            self.save_prefs();
        }
    }

    /// Another game is opened: the part is folded, and what runs goes on.
    pub fn itch_left(&mut self) {
        let i = &mut self.itch;
        (i.open, i.change, i.out, i.said, i.whose, i.seen) = (false, false, false, None, false, None);
        i.field.clear();
    }

    /// The newest change to the game does not run: it is not sent like that.
    fn newest_is_broken(&self) -> bool {
        self.newest.behind.is_some() || self.newest.broke.is_some()
    }

    pub fn itch_view(&mut self, ui: &mut Ui) {
        if !self.itch_shown() {
            return;
        }
        ui.add_space(20.0);
        let r = ui.vertical(|ui| {
            ui.set_width(ui.available_width().min(660.0));
            self.itch_part(ui);
        });
        // (a game that is there already has its button here all the time: nothing moves for that)
        let step = Some((self.itch_step(), self.itch.said.as_ref().is_some_and(|(_, bad)| *bad)));
        if std::mem::replace(&mut self.itch.seen, step) != step && self.itch.open {
            r.response.scroll_to_me(None);
        }
    }

    fn itch_part(&mut self, ui: &mut Ui) {
        let step = self.itch_step();
        let page = self.itch_page().cloned().unwrap_or_default();
        let head = match step {
            Step::Again => "It is on itch.io.",
            Step::Ready if self.itch.busy.is_none() && !self.itch.said.as_ref().is_some_and(|(_, bad)| *bad) => "Everything is ready.",
            _ => "Put it on itch.io",
        };
        theme::headline(ui, head, 30.0);
        ui.add_space(2.0);
        if matches!(step, Step::Looking | Step::Get | Step::SignIn | Step::Where) && page.sent == 0 && !self.itch.change {
            ui.label(muted("The first time takes a minute and is led step by step. After that it is one press."));
            ui.add_space(8.0);
        }
        if matches!(step, Step::Ready | Step::Again) {
            self.itch_address(ui, step, &page);
        }
        if self.itch.busy.is_some() {
            self.itch_waits(ui);
            return;
        }
        if step != Step::Where {
            self.itch_said(ui, step);
        }
        match step {
            Step::Looking => {
                theme::waiting(ui, self.show.paused);
                self.look_for_butler();
            }
            Step::Get => {
                text(ui, "Games go there with butler, a small program of itch.io's own. It costs nothing and is about 11 MB.");
                ui.add_space(12.0);
                if theme::press(ui, "Get butler").clicked() {
                    self.get_butler();
                }
            }
            Step::SignIn => {
                text(ui, "Your browser opens itch.io. Sign in there, or make an account (it costs nothing), and allow butler to send your games.");
                ui.add_space(12.0);
                if theme::press(ui, "Sign in at itch.io").clicked() {
                    self.sign_in_at_itch();
                }
            }
            Step::Where => {
                self.itch_where(ui);
                self.itch_said(ui, step);
            }
            Step::Ready => {
                self.itch_also(ui, &page);
                if theme::press(ui, "Put it on itch.io").clicked() {
                    self.send_to_itch();
                }
            }
            Step::Again if !page.told => {
                text(ui, "One last thing, only this once: press “Edit game” there, tick “This file will be played in the browser” beside your file, and save.");
                ui.add_space(4.0);
                ui.add(egui::Label::new(muted("While the page is a draft, only you see it. Choose “Public” there when everybody may play.")).wrap());
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if theme::press(ui, "Open the page").clicked() {
                        crate::bridge::web(&butler::address(&page.page));
                    }
                    ui.add_space(8.0);
                    if theme::link(ui, "Done").clicked() {
                        self.prefs.itch.entry(self.game_id()).or_default().told = true;
                        self.itch.said = None;
                        self.save_prefs();
                    }
                });
            }
            Step::Again => {
                self.itch_also(ui, &page);
                if theme::press(ui, "Send the newest version").clicked() {
                    self.send_to_itch();
                }
            }
        }
        // (the way back, as long as nothing of this game is there)
        if step != Step::Again {
            ui.add_space(10.0);
            if theme::link(ui, "Not now").clicked() {
                self.itch_left();
            }
        }
    }

    /// Where the game is, and when it went there last.
    fn itch_address(&mut self, ui: &mut Ui, step: Step, page: &Page) {
        let url = butler::address(&page.page);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            if theme::link_in(ui, url.trim_start_matches("https://"), 15.0, theme::PRESS.now(), theme::INK.now()).clicked() {
                crate::bridge::web(&url);
            }
            if self.itch.busy.is_some() {
                return;
            }
            if step == Step::Again {
                ui.label(muted(tr("Last sent: {1}").replace("{1}", &crate::versions::ago(page.sent))));
            }
            if (step == Step::Ready || page.told) && !self.itch.whose && theme::link(ui, "Another address").clicked() {
                (self.itch.change, self.itch.field, self.itch.said) = (true, url.clone(), None);
            }
        });
        ui.add_space(8.0);
    }

    /// What runs, how far it is, and the way to stop it.
    fn itch_waits(&mut self, ui: &mut Ui) {
        let mut again = None;
        match &self.itch.busy {
            Some(Busy::Fetching(got, of)) => {
                let mb = |n: u64| ((n + 500_000) / 1_000_000).to_string();
                bar(ui, of.map(|of| *got as f32 / of.max(1) as f32));
                ui.add_space(4.0);
                ui.label(match of {
                    Some(of) => tr("butler is on its way: {1} of {2} MB").replace("{1}", &mb(*got)).replace("{2}", &mb(*of)),
                    None => tr("butler is on its way."),
                });
            }
            Some(Busy::SigningIn(page)) => {
                text(ui, "Sign in at itch.io in your browser and allow butler to send your games. Then come back here.");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    theme::waiting(ui, self.show.paused);
                    ui.label(muted("Waiting for you in the browser."));
                });
                again = page.clone();
            }
            Some(Busy::Sending { what, far }) => {
                bar(ui, *far);
                ui.add_space(4.0);
                ui.label(match far {
                    None => tr("{1} is being packed.").replace("{1}", what),
                    Some(far) => tr("{1} is on its way to itch.io: {2} %").replace("{1}", what).replace("{2}", &((far * 100.0) as u32).to_string()),
                });
            }
            None => {}
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            if let Some(url) = again && theme::link(ui, "Open the page again").clicked() {
                crate::bridge::web(&url);
            }
            if theme::link(ui, "Stop").clicked() {
                self.stop_itch();
            }
        });
    }

    /// What the last press came to, and what helps where that is another address or another account.
    fn itch_said(&mut self, ui: &mut Ui, step: Step) {
        let Some((said, bad)) = &self.itch.said else { return };
        if said.is_empty() || step == Step::Again && !bad && self.itch_page().is_some_and(|p| !p.told) {
            return;
        }
        ui.add(egui::Label::new(RichText::new(said).size(15.0).color(if *bad { theme::BAD } else { theme::INK })).wrap());
        if self.itch.whose && matches!(step, Step::Ready | Step::Again) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 18.0;
                if theme::link(ui, "Another address").clicked() {
                    (self.itch.change, self.itch.field, self.itch.said) = (true, self.itch_page().map(|p| butler::address(&p.page)).unwrap_or_default(), None);
                }
                if theme::link(ui, "Sign in with another account").clicked() {
                    (self.itch.out, self.itch.said) = (true, None);
                }
            });
        }
        ui.add_space(8.0);
    }

    fn itch_where(&mut self, ui: &mut Ui) {
        // (one thing to press stands out: the page is made first, and once an address is typed it is taken)
        let typed = !self.itch.field.trim().is_empty();
        if !self.itch.change {
            text(ui, "Your game needs a page there: give it a title, choose “HTML” under “Kind of project”, and save.");
            ui.add_space(8.0);
            if if typed { theme::plain(ui, "Make the page") } else { theme::gold(ui, "Make the page") }.clicked() {
                crate::bridge::web(butler::NEW_PAGE);
            }
            ui.add_space(18.0);
        }
        text(ui, if self.itch.change { "The address of your game's page:" } else { "Then press “View page” there, and put the address of that page in here:" });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut self.itch.field).hint_text("https://someone.itch.io/moon-garden").char_limit(300).desired_width(380.0).margin(egui::Margin::symmetric(10, 8)));
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let go = if typed { theme::gold(ui, "Go on") } else { theme::plain(ui, "Go on") };
            if go.clicked() || enter {
                self.take_address();
            }
        });
        ui.add_space(4.0);
    }

    /// The computers it goes to as well, as a download beside the game: only what this Engine can pack.
    fn itch_also(&mut self, ui: &mut Ui, page: &Page) {
        let all = crate::share::computers();
        if all.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            ui.label(muted("Also as a download for:"));
            for (t, name) in all {
                let mut on = page.also.contains(t.key());
                if ui.checkbox(&mut on, name).changed() {
                    let also = &mut self.prefs.itch.entry(self.game_id()).or_default().also;
                    if on { also.insert(t.key().into()) } else { also.remove(t.key()) };
                    self.save_prefs();
                }
            }
        });
        ui.add_space(12.0);
    }
}

// --- what the tool `itch` of the local MCP answers (for the AI)

impl Editor {
    /// How the game stands on itch.io, or what is missing, in words the AI can pass on; with `send` the game goes there. It
    /// never sets anything up: it unfolds the part on Share, where the maker finds the next step.
    pub fn itch_for_the_ai(&mut self, send: bool) -> (String, Going) {
        if self.empty_game() {
            return ("There is no game yet that could go to itch.io.".into(), Going::Not);
        }
        if let Some(owner) = self.theirs() {
            return (format!("This game is shared with your person{}: its owner puts it on itch.io.", if owner.is_empty() { String::new() } else { format!(" by {owner}") }), Going::Not);
        }
        let not = if send { "Nothing was sent. " } else { "" };
        let page = self.itch_page().cloned().unwrap_or_default();
        let at = butler::address(&page.page);
        let place = format!("in the Engine on the page “{}”, under “{}”", tr("Share"), tr("Put it on itch.io"));
        match &self.itch.busy {
            Some(Busy::Sending { what, far }) => {
                let far = far.map_or("being packed".into(), |f| format!("{} % there", (f * 100.0) as u32));
                return (format!("{what} is on its way to itch.io ({far}). Ask again, without send, how it went."), Going::Sends);
            }
            Some(_) => return (format!("{not}Your person is setting it up just now, {place}."), Going::Not),
            None => {}
        }
        // (the words on the screen after the last try, with what helps)
        let last = self.itch.said.as_ref().filter(|(_, bad)| *bad).map(|(w, _)| format!(" The Engine says about the last try: “{w}”")).unwrap_or_default();
        let step = self.itch_step();
        if matches!(step, Step::Get | Step::SignIn | Step::Where) {
            self.itch.open = true;
        }
        let once = "This part is theirs to do, and the Engine leads them through it, one step at a time; it takes about a minute, once.";
        match step {
            Step::Looking => {
                self.look_for_butler();
                ("The Engine is looking what is there.".into(), Going::Looks)
            }
            Step::Get => (format!("{not}It is not set up yet. Next your person gets itch.io's own small program for sending games (butler, free, about 11 MB): {place}, press “{}”. {once}{last}", tr("Get butler")), Going::Not),
            Step::SignIn => (format!("{not}Your person is not signed in at itch.io here. Next: {place}, press “{}”; their browser opens, and there they sign in or make a free account. {once}{last}", tr("Sign in at itch.io")), Going::Not),
            Step::Where => (format!("{not}The game has no page on itch.io yet that the Engine knows. Next: {place}, press “{}”, choose HTML as the kind of project there and save, then put the address of the page into the field in the Engine. {once}{last}", tr("Make the page")), Going::Not),
            Step::Ready | Step::Again if send => {
                self.send_to_itch();
                match &self.itch.said {
                    Some((why, true)) => (format!("Nothing was sent. The Engine says: “{why}”"), Going::Not),
                    _ => ("It is on its way.".into(), Going::Sends),
                }
            }
            Step::Ready => (format!("Everything is set up for {at}, and the game was not sent there yet. It goes there when your person presses “{}” on the page “{}”, or asks you to: then call itch with send: true.{last}", tr("Put it on itch.io"), tr("Share")), if last.is_empty() { Going::Done } else { Going::Not }),
            Step::Again => {
                let said = self.itch.said.as_ref().filter(|(_, bad)| !bad).map(|(w, _)| format!(" {w}")).unwrap_or_default();
                let once = if page.told { "" } else { " One thing your person does there by hand, once: “Edit game”, tick “This file will be played in the browser” beside the file, save. While the page is a draft, only they see it; “Public” opens it to everybody." };
                (format!("The game is on itch.io: {at} (sent last: {}).{said}{once} A newer version goes there when your person asks for it.{last}", crate::versions::ago(page.sent)), if last.is_empty() { Going::Done } else { Going::Not })
            }
        }
    }
}

// A home of the test's own with a stand-in for butler in it: a shell script that writes down how it was called and
// answers in butler's lines. Its archive comes from a server on this machine. With PXS_PICTURES every step leaves its
// picture (tour.rs).
#[cfg(test)]
mod tests {
    #![cfg(unix)]
    use super::*;
    use crate::app::View;
    use crate::builds::tests::{Fake, Harness, until, world};
    use crate::tour::begin;
    use egui_kittest::kittest::Queryable;
    use std::collections::BTreeMap;
    use std::io::{Read, Write};
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    pub const SCRIPT: &str = r#"#!/bin/sh
echo "$@" >> "$HOME/calls"
keys="$HOME/.config/itch"
[ "$(uname)" = Darwin ] && keys="$HOME/Library/Application Support/itch"
case "$*" in
  -V) echo "v15.32.0, built on a day" ;;
  *logout*) rm "$keys/butler_creds" ;;
  *login*)
    [ -t 0 ] || { echo '{"type":"error","message":"No credentials and stdin is not a terminal - terminating."}'; exit 1; }
    echo '{"type":"login","uri":"https://itch.io/user/oauth?client_id=butler"}'
    [ -f "$HOME/never" ] && exec sleep 60
    mkdir -p "$keys"; echo key > "$keys/butler_creds" ;;
  *push*)
    ls "$4" | tr '\n' ' ' >> "$HOME/calls"; echo >> "$HOME/calls"
    if [ -f "$HOME/says" ]; then printf '{"type":"error","message":"%s"}\n' "$(cat "$HOME/says")"; exit 1; fi
    echo '{"type":"progress","progress":0.43}'
    [ -f "$HOME/slow" ] && exec sleep 60
    if [ -f "$HOME/same" ]; then echo '{"type":"result","value":{"skipped":true}}'; else echo '{"type":"result","value":{"buildId":1}}'; fi ;;
esac
"#;

    fn put(f: &Fake) {
        std::fs::create_dir_all(f.dir.join("bin")).unwrap();
        let p = f.dir.join("bin/butler");
        std::fs::write(&p, SCRIPT).unwrap();
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Whoever used this home signed in at itch.io before.
    fn signed(f: &Fake) {
        let keys = f.dir.join(if cfg!(target_os = "macos") { "Library/Application Support/itch" } else { ".config/itch" });
        std::fs::create_dir_all(&keys).unwrap();
        std::fs::write(keys.join("butler_creds"), "key").unwrap();
    }

    /// The stand-in for itch.io's builds: it hands out an archive with the script in it, and counts who asks.
    fn builds(f: &Fake) -> Arc<std::sync::atomic::AtomicUsize> {
        let made = f.dir.join("made.zip");
        pxs_export::zip_of(&made, &[("butler", SCRIPT.into()), ("7z.so", vec![1; 40_000])]).unwrap();
        let body = std::fs::read(&made).unwrap();
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        std::fs::write(f.dir.join("butler-source"), format!("http://{}", l.local_addr().unwrap())).unwrap();
        let asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let n = asked.clone();
        std::thread::spawn(move || {
            for s in l.incoming() {
                let mut s = s.unwrap();
                n.fetch_add(1, Ordering::SeqCst);
                let (mut head, mut b) = (vec![], [0u8; 1]);
                while !head.ends_with(b"\r\n\r\n") && s.read(&mut b).is_ok_and(|n| n == 1) {
                    head.push(b[0]);
                }
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = s.write_all(&body);
            }
        });
        asked
    }

    /// (drawing one takes a while: only for who asked for them)
    fn shot(h: &Harness, name: &str) {
        if std::env::var_os("PXS_PICTURES").is_some() {
            crate::tour::shot(h, name);
        }
    }

    fn calls(f: &Fake) -> String {
        std::fs::read_to_string(f.dir.join("calls")).unwrap_or_default()
    }

    /// The app on Share, with a game of the maker's own that runs, and nobody signed in anywhere.
    fn on_share(f: &Fake) -> Harness {
        let size = std::env::var("PXS_PICTURES_SIZE").ok().and_then(|v| v.split_once('x').map(|(w, h)| (w.parse().unwrap(), h.parse().unwrap())));
        let mut h = begin(f, size.unwrap_or((1360.0, 860.0)));
        let path = f.dir.join("files/Moon Garden.pxge");
        if !path.exists() {
            let def = serde_json::json!({ "name": "Moon Garden", "version": "0.3.0", "width": 384, "height": 216,
                "idea": { "goal": "Row every lost boat home before the lamp burns down.", "action": "You row, and carry oil up to the lamp.", "resistance": "The tide turns every minute.", "twist": "The light pulls the boats, and you too.", "differs": "Nobody steers: you move the light." } });
            let files = BTreeMap::from([("game.json".to_string(), def.to_string().into_bytes()), ("scripts/main.lua".into(), crate::tour::MAIN.as_bytes().to_vec())]);
            let head = pxs_pxge::Header { engine: pxs_api::VERSION.into(), name: "Moon Garden".into(), created: 1_800_000_000, saved: 1_800_000_000, ..Default::default() };
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            pxs_pxge::write_file(&path, &pxs_pxge::write(&pxs_pxge::Game { header: head, picture: vec![], clip: vec![], files }).unwrap()).unwrap();
        }
        h.state_mut().open_file(path);
        until(&mut h, "the game is open", |e| e.file_only() && e.game_open());
        h.state_mut().file.as_mut().unwrap().opened = false;
        h
    }

    fn played(f: &Fake) -> Harness {
        let mut h = on_share(f);
        h.state_mut().press_play();
        for _ in 0..40 {
            h.run_steps(1);
        }
        h.state_mut().view = View::Share;
        settle(&mut h);
        h
    }

    fn settle(h: &mut Harness) {
        for _ in 0..10 {
            h.run_steps(2);
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
    }

    fn press(h: &mut Harness, words: &str) {
        // (a heading may say the same as the button below it)
        h.query_all_by_label(&tr(words)).last().unwrap_or_else(|| panic!("nothing to press: {words}")).click_accesskit();
        h.run_steps(3);
    }

    fn shown(h: &Harness, words: &str) -> bool {
        h.query_all_by_label_contains(&tr(words)).next().is_some()
    }

    fn step(h: &mut Harness, step: Step) {
        until(h, "the step is next", |e| e.itch.busy.is_none() && e.itch_step() == step);
        settle(h);
    }

    fn typed(h: &mut Harness, words: &str) {
        h.state_mut().itch.field = words.into();
        h.run_steps(2);
        press(h, "Go on");
    }

    #[test]
    fn the_first_time_is_led_and_then_it_is_one_press() {
        let f = world();
        let asked = builds(&f);
        // a game out of a file is played once first, as for everything on Share
        let mut h = on_share(&f);
        h.state_mut().view = View::Share;
        h.run_steps(4);
        press(&mut h, "itch.io");
        assert_eq!(h.state().error, Some(tr(crate::savefile::WAITS)));
        assert!(!h.state().itch_shown());
        h.state_mut().error = None;
        h.state_mut().press_play();
        for _ in 0..40 {
            h.run_steps(1);
        }
        h.state_mut().view = View::Share;
        settle(&mut h);
        shot(&h, "50-share");
        assert!(!shown(&h, "Put it on itch.io"));

        press(&mut h, "itch.io");
        step(&mut h, Step::Get);
        shot(&h, "51-get");
        assert!(shown(&h, "Get butler") && h.query_by_label("itch.io").is_none());
        // (nothing was fetched or started so far: the maker has not pressed)
        assert!(asked.load(Ordering::SeqCst) == 0 && calls(&f).is_empty());
        press(&mut h, "Get butler");
        step(&mut h, Step::SignIn);
        assert_eq!((asked.load(Ordering::SeqCst), calls(&f).as_str()), (1, "-V\n"));
        shot(&h, "53-sign-in");
        h.state_mut().itch.busy = Some(Busy::Fetching(4_200_000, Some(10_900_000)));
        h.run_steps(2);
        shot(&h, "52-fetching");
        h.state_mut().itch.busy = None;

        // the browser is somewhere else and nobody comes: it can be stopped, and begun again
        std::fs::write(f.dir.join("never"), "").unwrap();
        h.run_steps(2);
        press(&mut h, "Sign in at itch.io");
        until(&mut h, "the page is known", |e| matches!(&e.itch.busy, Some(Busy::SigningIn(Some(p))) if p.starts_with("https://itch.io/")));
        settle(&mut h);
        shot(&h, "54-waits");
        assert!(shown(&h, "Open the page again"));
        press(&mut h, "Stop");
        assert!(h.state().itch.busy.is_none() && h.state().itch_step() == Step::SignIn);
        std::fs::remove_file(f.dir.join("never")).unwrap();
        press(&mut h, "Sign in at itch.io");
        step(&mut h, Step::Where);
        shot(&h, "55-where");
        typed(&mut h, "https://itch.io/game/edit/123");
        assert!(shown(&h, "That is a page of itch.io's own. Press “View page” there and take the address your game's page has."));
        shot(&h, "56-wrong");
        typed(&mut h, "https://someone.itch.io/moon-garden?secret=x");
        assert!(h.state().itch_step() == Step::Ready && h.query_by_label("someone.itch.io/moon-garden").is_some());
        shot(&h, "57-ready");

        // on its way, stopped, and there
        std::fs::write(f.dir.join("slow"), "").unwrap();
        press(&mut h, "Put it on itch.io");
        until(&mut h, "it is on its way", |e| matches!(&e.itch.busy, Some(Busy::Sending { far: Some(f), .. }) if *f > 0.4));
        settle(&mut h);
        shot(&h, "58-sending");
        press(&mut h, "Stop");
        std::fs::remove_file(f.dir.join("slow")).unwrap();
        settle(&mut h);
        assert!(h.state().itch_step() == Step::Ready && h.state().itch.said.is_none());
        std::fs::remove_file(f.dir.join("calls")).unwrap();
        press(&mut h, "Put it on itch.io");
        step(&mut h, Step::Again);
        shot(&h, "59-once");
        assert!(shown(&h, "One last thing, only this once: press “Edit game” there, tick “This file will be played in the browser” beside your file, and save."));
        // (the browser's version alone, whole, with the page at its top)
        let said = calls(&f);
        let push: Vec<&str> = said.lines().collect();
        assert!(push.len() == 2 && push[0].starts_with("--json push --if-changed ") && push[0].ends_with(" someone/moon-garden:html5 --userversion=0.3.0"), "{said}");
        for want in ["index.html", "player.js", "data"] {
            assert!(push[1].split(' ').any(|n| n == want), "{want}: {said}");
        }
        until(&mut h, "what was packed is gone", |_| std::fs::read_dir(f.dir.join("tools/itch")).unwrap().count() == 0);
        press(&mut h, "Done");
        shot(&h, "60-again");
        assert!(h.query_by_label(&tr("Send the newest version")).is_some() && shown(&h, &tr("Last sent: {1}").replace("{1}", &tr("just now"))));
        press(&mut h, "Send the newest version");
        until(&mut h, "it was sent again", |e| e.itch.busy.is_none());
        assert_eq!(calls(&f).lines().count(), 4);
        settle(&mut h);
        shot(&h, "61-sent-again");
        std::fs::write(f.dir.join("same"), "").unwrap();
        press(&mut h, "Send the newest version");
        until(&mut h, "nothing was new", |e| e.itch.busy.is_none());
        h.run_steps(2);
        assert!(shown(&h, "Nothing has changed since the last time: your newest version is there."));
        drop(h);

        // the next day: Share has the one button, and until it is pressed nothing is started and nobody asked
        let before = calls(&f);
        let mut h = played(&f);
        settle(&mut h);
        assert!(h.query_by_label(&tr("Send the newest version")).is_some());
        assert_eq!((calls(&f), asked.load(Ordering::SeqCst)), (before, 1));
    }

    #[test]
    fn what_goes_wrong_is_said_with_what_helps() {
        let f = world();
        put(&f);
        signed(&f);
        let mut h = played(&f);
        press(&mut h, "itch.io");
        // (butler and the sign-in are there already: the address is the first question)
        step(&mut h, Step::Where);
        typed(&mut h, "someone/moon-garden");
        let mut n = 70;
        for (says, words, next) in [
            ("dial tcp: lookup api.itch.io: no such host", "itch.io cannot be reached. Is this computer online? Then try again.", Step::Ready),
            ("itch.io API error (400): /wharf/builds: invalid target (bad game)", "itch.io finds no page of yours at {1}. Is the address right, and did you save the page there?", Step::Ready),
            ("itch.io API error (403): /wharf/builds: forbidden", "The page {1} belongs to another account. Give the address of a page of your own, or sign in with that account.", Step::Ready),
            ("channel html5's latest build is still processing, try again later", "itch.io is still working on what you sent last. Try again in a minute.", Step::Ready),
            ("the sky fell", "That did not work: the sky fell", Step::Ready),
            ("itch.io API error (401): /wharf/status: invalid key", "You are not signed in at itch.io any more. Sign in once more.", Step::SignIn),
        ] {
            std::fs::write(f.dir.join("says"), says).unwrap();
            press(&mut h, "Put it on itch.io");
            until(&mut h, "it was refused", |e| e.itch.busy.is_none());
            settle(&mut h);
            shot(&h, &format!("{n}-wrong"));
            n += 1;
            let words = tr(words).replace("{1}", "https://someone.itch.io/moon-garden");
            assert!(h.state().itch.said == Some((words.clone(), true)) && shown(&h, &words), "{says}: {:?}", h.state().itch.said);
            assert_eq!(h.state().itch_step(), next);
        }
        assert_eq!(h.state().prefs.itch.values().next().unwrap().sent, 0);
        // signed in once more: the game, its page and the button are where they were
        std::fs::remove_file(f.dir.join("says")).unwrap();
        press(&mut h, "Sign in at itch.io");
        step(&mut h, Step::Ready);
        press(&mut h, "Put it on itch.io");
        step(&mut h, Step::Again);
        press(&mut h, "Done");
        // butler is gone meanwhile: that step comes back, and the page is still known
        std::fs::remove_file(f.dir.join("bin/butler")).unwrap();
        press(&mut h, "Send the newest version");
        step(&mut h, Step::Get);
        let asked = builds(&f);
        press(&mut h, "Get butler");
        step(&mut h, Step::Again);
        assert_eq!(asked.load(Ordering::SeqCst), 1);
        // no network for the program itself
        let _ = std::fs::remove_dir_all(f.dir.join("tools"));
        std::fs::remove_file(f.dir.join("butler-source")).unwrap();
        press(&mut h, "Send the newest version");
        step(&mut h, Step::Get);
        press(&mut h, "Get butler");
        until(&mut h, "it did not come", |e| e.itch.busy.is_none());
        h.run_steps(2);
        assert!(shown(&h, "itch.io cannot be reached. Is this computer online? Then try again."));
    }

    // The maker's AI, over the door it really uses: it says what is missing and sets nothing up; it sends when it is asked
    // to, and hears how it went.
    #[test]
    fn the_makers_ai_says_what_is_missing_and_sends_on_their_word() {
        let f = world();
        let asked = builds(&f);
        let mut h = played(&f);
        h.state_mut().set_mcp(true);
        let ask = |h: &mut Harness, send: bool| {
            let r = crate::tour::tool(h, "itch", if send { serde_json::json!({ "send": true }) } else { serde_json::json!({}) });
            (r["content"][0]["text"].as_str().unwrap().to_string(), r["isError"] == true)
        };
        for send in [false, true] {
            let (says, wrong) = ask(&mut h, send);
            assert!(says.contains(&tr("Get butler")) && says.contains("theirs to do") && wrong == send, "{says}");
        }
        assert!(asked.load(Ordering::SeqCst) == 0 && h.state().itch.open, "it fetched something by itself");
        put(&f);
        let (says, _) = ask(&mut h, false);
        assert!(says.contains(&tr("Get butler")), "{says}");
        h.state_mut().open_itch();
        let (says, wrong) = ask(&mut h, true);
        assert!(wrong && says.contains(&tr("Sign in at itch.io")), "{says}");
        signed(&f);
        h.state_mut().open_itch();
        let (says, wrong) = ask(&mut h, true);
        assert!(wrong && says.starts_with("Nothing was sent.") && says.contains(&tr("Make the page")), "{says}");
        assert!(!calls(&f).contains("push") && !calls(&f).contains("login"), "{}", calls(&f));
        h.state_mut().itch.field = "someone/moon-garden".into();
        h.state_mut().take_address();
        // (asked how it stands it sends nothing; told to, it does)
        let (says, wrong) = ask(&mut h, false);
        assert!(!wrong && says.contains("send: true") && says.contains("https://someone.itch.io/moon-garden") && !calls(&f).contains("push"), "{says}");
        std::fs::write(f.dir.join("says"), "itch.io API error (400): /wharf/builds: invalid target (bad game)").unwrap();
        let (says, wrong) = ask(&mut h, true);
        assert!(wrong && says.contains(&tr("itch.io finds no page of yours at {1}. Is the address right, and did you save the page there?").replace("{1}", "https://someone.itch.io/moon-garden")), "{says}");
        std::fs::remove_file(f.dir.join("says")).unwrap();
        let (says, wrong) = ask(&mut h, true);
        assert!(!wrong && says.contains("The game is on itch.io") && says.contains("This file will be played in the browser"), "{says}");
        assert_eq!(calls(&f).matches("push").count(), 2);
        // a change that does not run is not sent
        h.state_mut().newest.behind = Some("scripts/main.lua:1: no".into());
        let (says, wrong) = ask(&mut h, true);
        assert!(wrong && says.contains(&tr("The newest change does not run yet. Your AI can see why.")) && calls(&f).matches("push").count() == 2, "{says}");
    }

    #[test]
    fn the_plugin_finds_the_butler_that_was_fetched() {
        let f = world();
        builds(&f);
        crate::TEST_DIR.set(Some(f.dir.clone()));
        let place = place();
        place.fetch(&mut |_, _| true).unwrap();
        let plugins = f.dir.join("plugins");
        let (m, code) = pxs_export::registry::read_folder(&pxs_export::registry::here().join("itch-butler")).unwrap();
        std::fs::create_dir_all(plugins.join(&m.id)).unwrap();
        std::fs::write(plugins.join(&m.id).join("plugin.json"), serde_json::to_vec(&m).unwrap()).unwrap();
        std::fs::write(plugins.join(&m.id).join(&m.entry), code).unwrap();
        let src = pxs_runtime::MemSource(BTreeMap::from([("game.json".to_string(), br#"{"name":"Moon","version":"1.0","width":64,"height":32}"#.to_vec()), ("scripts/main.lua".into(), b"function draw() end".to_vec())]).into_iter().collect());
        let settings = BTreeMap::from([("target".to_string(), "someone/moon".to_string())]);
        // (a butler of this machine's own would go first: then this test has nothing to say)
        if !pxs_export::plugin::path().iter().any(|d| d.join("butler").exists()) {
            let log = crate::exporting::run(src, "g", vec![Target::Web], Some(m.id.clone()), settings, BTreeMap::new(), f.dir.join("out"), plugins, place.bins()).unwrap();
            assert!(log.iter().any(|l| l.starts_with("$ butler push")) && !log.iter().any(|l| l.contains("not installed")), "{log:#?}");
        }
    }

    #[test]
    fn a_systems_archive_is_unpacked_into_a_folder_of_its_own() {
        let f = world();
        let dir: &Path = &f.dir;
        let of = |name: &str, file: &str| {
            let p = dir.join(name);
            pxs_export::zip_of(&p, &[(file, vec![1])]).unwrap();
            crate::exporting::unpacked(&p).unwrap()
        };
        let (web, windows) = (of("moon-1.0-web.zip", "moon/index.html"), of("moon-1.0-windows-x86_64.zip", "moon/moon.exe"));
        assert!(web != windows && !web.join("moon.exe").exists() && windows.join("moon.exe").exists());
        // (and what an earlier version had is not in it any more)
        assert!(!of("moon-1.0-web.zip", "moon/other.html").join("index.html").exists());
    }
}
