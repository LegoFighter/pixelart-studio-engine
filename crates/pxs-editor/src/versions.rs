//! Earlier versions of a game, on this computer: every state that ran is kept, at most one for each ten minutes, so that
//! nothing an AI writes over is lost. They lie in the app's data folder, a save file each (pxs-pxge) with the game's own
//! files and a picture of it, and the gear's page shows them (gear.rs). Going back is a change like any other: what stood
//! there before is kept as a version too, and a game that is on pixelart.studio is saved there as always.

use crate::app::{Editor, Msg, View};
use crate::clip::Still;
use crate::i18n::tr;
use std::path::{Path, PathBuf};

/// How long one version takes up what is written, in seconds, and how many are kept of a game.
const SPAN: i64 = 600;
const MOST: usize = 40;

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
    /// when the version that is being filled began, and the files it has
    began: Option<i64>,
    last: Option<[u8; 32]>,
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

/// A game got another number: its versions go with it.
pub fn moved(from: &str, to: &str) {
    let _ = std::fs::rename(dir(from), dir(to));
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
        let files_now = self.work.files.clone();
        let print = pxs_pxge::fingerprint(&files_now);
        if self.versions.last == Some(print) {
            return;
        }
        let now = crate::savefile::now();
        let began = *match &mut self.versions.began {
            Some(b) if now - *b < SPAN => b,
            b => b.insert(now),
        };
        self.versions.last = Some(print);
        let (game, src) = (self.game_id(), self.game_source());
        let name = self.project.as_ref().map(|p| p.name.clone()).unwrap_or_default();
        let dir = dir(&game);
        self.jobs.spawn(move || {
            // (the one kept last holds the very same: the game was only opened again)
            let same = files(&dir).first().and_then(|p| pxs_pxge::peek_file(p).ok()).is_some_and(|(h, _)| h.fingerprint == print);
            if !same {
                let picture = crate::exporting::cover(&src).and_then(crate::savefile::small).unwrap_or_default();
                let header = pxs_pxge::Header { engine: pxs_api::VERSION.into(), name: crate::savefile::clean(&name, pxs_pxge::limits::GAME_NAME), created: began, saved: now, ..Default::default() };
                if let Ok(bytes) = pxs_pxge::write(&pxs_pxge::Game { header, picture, clip: vec![], files: files_now }) {
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = pxs_pxge::write_file(&dir.join(format!("{began}.{}", pxs_pxge::EXTENSION)), &bytes);
                }
                for old in files(&dir).into_iter().skip(MOST) {
                    let _ = std::fs::remove_file(old);
                }
            }
            Msg::Versions { game, all: read(&dir) }
        });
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
}
