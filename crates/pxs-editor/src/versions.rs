//! Earlier versions of a game, on this computer: every state that ran is kept, at most one for each ten minutes, so that
//! nothing an AI writes over is lost. They lie in the app's data folder, a save file each (pxs-pxge) with the game's own
//! files and a picture of it, and the gear's page shows them (gear.rs). They are written one after the other on a thread:
//! the newest state is the one that stays, and one that could not be written is tried again. Going back is a change like any other: what stood
//! there before is kept as a version too, and a game that is on pixelart.studio is saved there as always.

use crate::app::{Editor, Msg, View};
use crate::clip::Still;
use crate::i18n::tr;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

/// How long one version takes up what is written, in seconds, and how many are kept of a game.
const SPAN: i64 = 600;
const MOST: usize = 40;
/// What the maker is told when a version could not be written.
const NOT_KEPT: &str = "Your game as it is now could not be kept under Earlier versions. Is there still room on your disk?";

/// An earlier state of a game, as its file says.
pub struct Version {
    pub path: PathBuf,
    pub saved: i64,
    pub still: Option<Still>,
}

/// Those of the open game.
#[derive(Default)]
pub struct Versions {
    /// none: not read yet
    pub all: Option<Vec<Version>>,
    asked: bool,
    /// when the version that is being filled began, and the files it has, once they are written
    began: Option<i64>,
    last: Option<[u8; 32]>,
    /// the newest state on its way to the disk
    coming: Option<[u8; 32]>,
    /// the maker was told that one could not be written
    told: bool,
    /// the next write waits for this (a test's)
    #[cfg(test)]
    hold: Option<std::sync::Arc<std::sync::Mutex<()>>>,
}

/// A state of a game on its way to the disk. Of each game one is written at a time (`Editor::keeping`): two at once
/// would write the same file, and the older one might be done last.
pub struct Keep {
    game: String,
    dir: PathBuf,
    name: String,
    print: [u8; 32],
    began: i64,
    saved: i64,
    files: std::collections::BTreeMap<String, Vec<u8>>,
    src: pxs_runtime::MemSource,
    #[cfg(test)]
    hold: Option<std::sync::Arc<std::sync::Mutex<()>>>,
}

impl Keep {
    fn write(self) -> Msg {
        #[cfg(test)]
        if let Some(h) = &self.hold {
            drop(h.lock());
        }
        let (game, dir, print) = (self.game.clone(), self.dir.clone(), self.print);
        // (the one kept last holds the very same: the game was only opened again)
        let same = files(&dir).first().and_then(|p| pxs_pxge::peek_file(p).ok()).is_some_and(|(h, _)| h.fingerprint == print);
        let failed = if same { None } else { self.into_file().err().map(|e| e.to_string()) };
        Msg::Kept { game, print, failed, all: read(&dir) }
    }

    fn into_file(self) -> Result<(), pxs_pxge::Error> {
        let picture = crate::exporting::cover(&self.src).and_then(crate::savefile::small).unwrap_or_default();
        let header = pxs_pxge::Header { engine: pxs_api::VERSION.into(), name: crate::savefile::clean(&self.name, pxs_pxge::limits::GAME_NAME), created: self.began, saved: self.saved, ..Default::default() };
        let bytes = pxs_pxge::write(&pxs_pxge::Game { header, picture, clip: vec![], files: self.files })?;
        std::fs::create_dir_all(&self.dir).map_err(|e| pxs_pxge::Error::Io(e.to_string()))?;
        pxs_pxge::write_file(&self.dir.join(format!("{}.{}", self.began, pxs_pxge::EXTENSION)), &bytes)?;
        for old in files(&self.dir).into_iter().skip(MOST) {
            let _ = std::fs::remove_file(old);
        }
        Ok(())
    }
}

fn dir(game: &str) -> PathBuf {
    crate::app::data_dir().join("versions").join(pxs_runtime::saves::safe_name(game))
}

/// The files of a folder of versions, the latest first.
fn files(dir: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == pxs_pxge::EXTENSION)).collect()).unwrap_or_default();
    all.sort();
    all.reverse();
    all
}

fn read(dir: &Path) -> Vec<Version> {
    files(dir).into_iter().filter_map(|path| pxs_pxge::peek_file(&path).ok().map(|(h, p)| Version { path, saved: h.saved, still: Still::of(&p) })).collect()
}

/// How long ago that was, as one says it.
pub fn ago(then: i64) -> String {
    let s = (crate::savefile::now() - then).max(0);
    let some = |n: i64, one: &str, many: &str| if n == 1 { tr(one) } else { tr(many).replace("{1}", &n.to_string()) };
    match s {
        0..60 => tr("just now"),
        60..3600 => some(s / 60, "1 minute ago", "{1} minutes ago"),
        3600..86_400 => some(s / 3600, "1 hour ago", "{1} hours ago"),
        _ => some(s / 86_400, "1 day ago", "{1} days ago"),
    }
}

impl Editor {
    /// Keeps the open game as it is now: it ran.
    pub fn keep_version(&mut self) {
        if !self.game_open() || self.empty_game() {
            return;
        }
        let print = pxs_pxge::fingerprint(&self.work.files);
        if self.versions.coming.or(self.versions.last) == Some(print) {
            return;
        }
        let now = crate::savefile::now();
        let began = *match &mut self.versions.began {
            Some(b) if now - *b < SPAN => b,
            b => b.insert(now),
        };
        self.versions.coming = Some(print);
        let game = self.game_id();
        let keep = Keep {
            dir: dir(&game),
            name: self.project.as_ref().map(|p| p.name.clone()).unwrap_or_default(),
            print,
            began,
            saved: now,
            files: self.work.files.clone(),
            src: self.game_source(),
            game: game.clone(),
            #[cfg(test)]
            hold: self.versions.hold.take(),
        };
        let Some(waiting) = self.keeping.get_mut(&game) else {
            self.keeping.insert(game, VecDeque::new());
            self.jobs.spawn(move || keep.write());
            return;
        };
        // (one that still waits to be written into the same file is not wanted any more)
        if waiting.back().is_some_and(|w| w.began == began) {
            waiting.pop_back();
        }
        waiting.push_back(keep);
    }

    /// A version was written, or was not (and why): the next one of its game goes, and the page has the new list.
    pub fn version_kept(&mut self, game: String, print: [u8; 32], failed: Option<String>, all: Vec<Version>) {
        match self.keeping.get_mut(&game).and_then(VecDeque::pop_front) {
            Some(next) => self.jobs.spawn(move || next.write()),
            None => drop(self.keeping.remove(&game)),
        }
        if let Some(why) = &failed {
            self.console.push(format!("earlier versions: {why}"));
        }
        if game != self.game_id() {
            return;
        }
        if self.versions.coming == Some(print) {
            self.versions.coming = None;
        }
        // (what was not written is tried again the next time the game runs, and said once until one is written)
        if failed.is_none() {
            (self.versions.last, self.versions.told) = (Some(print), false);
        } else if self.error.is_none() && !std::mem::replace(&mut self.versions.told, true) {
            self.error = Some(tr(NOT_KEPT));
        }
        self.versions.all = Some(all);
    }

    /// The open game got another number: its versions go with it. (One on its way still goes to the old place: that
    /// state is kept anew the next time it runs.)
    pub fn versions_moved(&mut self, from: &str, to: &str) {
        let _ = std::fs::rename(dir(from), dir(to));
        self.versions.coming = None;
    }

    /// Reads them once, for the page that shows them.
    pub fn want_versions(&mut self) {
        if std::mem::replace(&mut self.versions.asked, true) {
            return;
        }
        let (game, dir) = (self.game_id(), dir(&self.game_id()));
        self.jobs.spawn(move || Msg::Versions { game, all: read(&dir) });
    }

    pub fn versions_seen(&mut self, game: String, all: Vec<Version>) {
        if game == self.game_id() {
            self.versions.all = Some(all);
        }
    }

    /// The game is as it was then. It keeps the name it has now.
    pub fn go_back(&mut self, path: &Path) {
        let game = match pxs_pxge::read_file(path) {
            Ok(g) => g,
            Err(e) => {
                self.error = Some(crate::savefile::read_words(&e));
                return;
            }
        };
        self.versions.began = None;
        self.keep_version();
        self.versions.began = None;
        let gone: Vec<String> = self.work.files.keys().filter(|p| !game.files.contains_key(*p)).cloned().collect();
        for p in gone {
            self.delete_file(&p);
        }
        for (p, d) in game.files {
            self.set_file(&p, d);
        }
        self.adopt_name();
        self.script_text.clear();
        self.sync_game();
        self.save_written();
        self.written();
        self.view = View::Play;
        self.say_once("This is your game as it was then. What it was before is kept as well.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builds::tests::{until, world};
    use crate::savefile::tests::signed_out;
    use egui_kittest::kittest::Queryable;

    // What ran is kept; going back brings the files of then, keeps the name of now, and keeps what it replaces.
    #[test]
    fn nothing_that_ran_is_lost() {
        let f = world();
        let mut h = signed_out(&f, None);
        h.state_mut().make_game(crate::newgame::Drawn { own: true, title: "Tin Moon".into(), ..Default::default() });
        h.run_steps(2);
        let draws = |c: &str| format!("function draw() gfx.rect(0, 0, 40, 40, \"{c}\") end\n").into_bytes();
        let write = |h: &mut crate::builds::tests::Harness, c: &str| {
            let e = h.state_mut();
            e.view = View::Play;
            e.versions.began = None; // (ten minutes later)
            e.set_file("scripts/main.lua", draws(c));
            e.set_file("scripts/extra.lua", format!("-- {c}\n").into_bytes());
            e.save_written();
            e.written();
            h.state_mut().run_newest();
        };
        write(&mut h, "#ff0000");
        until(&mut h, "the first version", |e| e.versions.all.as_ref().is_some_and(|v| v.len() == 1));
        std::thread::sleep(std::time::Duration::from_millis(1100)); // (a version is called after its second)
        write(&mut h, "#00ff00");
        until(&mut h, "the second version", |e| e.versions.all.as_ref().is_some_and(|v| v.len() == 2));
        let e = h.state_mut();
        e.rename(e.work.project.clone(), "Copper Moon".into());
        let first = e.versions.all.as_ref().unwrap().last().unwrap();
        assert!(first.still.is_some(), "a picture of it");
        let path = first.path.clone();
        std::thread::sleep(std::time::Duration::from_millis(1100));
        e.go_back(&path);
        assert_eq!(h.state().work.files["scripts/main.lua"], draws("#ff0000"));
        assert_eq!((h.state().project.as_ref().unwrap().name.as_str(), h.state().name_in_game().as_deref()), ("Copper Moon", Some("Copper Moon")));
        until(&mut h, "what it was before", |e| e.versions.all.as_ref().is_some_and(|v| v.len() == 3) && !e.files.writing && !e.to_save());
        let kept = pxs_pxge::read_file(&h.state().versions.all.as_ref().unwrap()[0].path).unwrap();
        assert_eq!(kept.files["scripts/main.lua"], draws("#00ff00"));
        assert_eq!(pxs_pxge::read_file(&h.state().file.as_ref().unwrap().path).unwrap().files["scripts/main.lua"], draws("#ff0000"), "and it is saved");
    }

    fn runs(h: &mut crate::builds::tests::Harness, lua: &str) {
        let e = h.state_mut();
        e.open_script("scripts/main.lua".into());
        e.script_text = lua.into();
        e.start_play();
        assert!(e.play.is_some(), "{:?}", e.console);
    }

    // The first of three states takes long to write. The others wait for it, the newest takes the place of the one
    // before it, and in the end the file of these ten minutes holds the newest.
    #[test]
    fn a_slow_write_does_not_go_over_a_newer_one() {
        let f = world();
        let mut h = signed_out(&f, None);
        h.state_mut().make_game(crate::newgame::Drawn { own: true, title: "Tin Moon".into(), ..Default::default() });
        h.run_steps(2);
        let slow = std::sync::Arc::new(std::sync::Mutex::new(()));
        let held = slow.lock().unwrap();
        h.state_mut().versions.hold = Some(slow.clone());
        for n in 1..=3 {
            runs(&mut h, &format!("-- {n}\nfunction draw() end\n"));
        }
        let game = h.state().game_id();
        let waiting: Vec<&[u8]> = h.state().keeping[&game].iter().map(|k| k.files["scripts/main.lua"].as_slice()).collect();
        assert_eq!(waiting, [b"-- 3\nfunction draw() end\n"]);
        std::thread::sleep(std::time::Duration::from_millis(200));
        h.run_steps(2);
        assert!(h.state().versions.all.is_none() && files(&dir(&game)).is_empty(), "a later one went first");
        drop(held);
        until(&mut h, "both are written", |e| e.keeping.is_empty());
        let all = files(&dir(&game));
        assert_eq!((all.len(), h.state().versions.all.as_ref().unwrap().len()), (1, 1));
        assert!(pxs_pxge::read_file(&all[0]).unwrap().files["scripts/main.lua"].starts_with(b"-- 3"));
        assert_eq!(h.state().error, None);
    }

    // A version that cannot be written is said once and not taken for kept: the same state is written as soon as it can
    // be.
    #[test]
    fn a_version_that_was_not_written_is_tried_again() {
        let f = world();
        let mut h = signed_out(&f, None);
        h.state_mut().make_game(crate::newgame::Drawn { own: true, title: "Tin Moon".into(), ..Default::default() });
        h.run_steps(2);
        // (a file stands where the folder should be)
        let dir = dir(&h.state().game_id());
        std::fs::create_dir_all(dir.parent().unwrap()).unwrap();
        std::fs::write(&dir, b"").unwrap();
        const LUA: &str = "function draw() gfx.clear() end\n";
        runs(&mut h, LUA);
        until(&mut h, "it is said", |e| e.error.is_some());
        assert!(h.query_by_label(NOT_KEPT).is_some(), "{:?}", h.state().error);
        for (code, words) in crate::i18n::all().filter(|(code, _)| *code != "en") {
            assert!(words.get(NOT_KEPT).is_some_and(|w| !w.is_empty() && w != NOT_KEPT), "{code}");
        }
        assert!(h.state().console.iter().any(|l| l.starts_with("earlier versions: ")));
        h.state_mut().error = None;
        runs(&mut h, LUA);
        until(&mut h, "it was tried again", |e| e.keeping.is_empty() && e.console.iter().filter(|l| l.starts_with("earlier versions: ")).count() == 2);
        assert_eq!(h.state().error, None, "said twice");
        std::fs::remove_file(&dir).unwrap();
        runs(&mut h, LUA);
        until(&mut h, "it is kept", |e| e.versions.all.as_ref().is_some_and(|v| v.len() == 1));
        assert!(h.state().versions.last.is_some() && !h.state().versions.told);
    }
}
