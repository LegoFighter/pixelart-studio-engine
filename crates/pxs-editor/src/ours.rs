//! Our own games, to look at before one begins a game of one's own: played, read, never changed and never
//! copied. The server says which there are and hands out their save files (`/api/app/ours`, open to everybody); an
//! app that is not signed in asks for them when somebody presses "Our games", never by itself.
//!
//! One is opened like a save file and lies in memory alone (`GameFile::ours`): `set_file`, `delete_file` and `save` leave
//! it as it is, whatever asks them to. That it is ours comes from the way it came here, `open_ours`, and never from a word in a
//! file; so it may run at once, which a stranger's file may not (savefile.rs).

use crate::app::{Editor, Msg, View};
use crate::clip::Still;
use crate::i18n::tr;
use crate::leaving::Way;
use crate::theme;
use crate::wall::{Read, Tile};
use egui::{pos2, vec2, Align2, Rect, UiBuilder, Ui};
use pxs_api::OurGame;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// Under the open game.
const SAYS: &str = "This is one of our own games. Play it and look around: nothing here can be changed.";
/// The row on the wall: its line of words, and its pictures.
const LINE: f32 = 52.0;
const HIGH: f32 = 126.0;

#[derive(Default)]
pub struct Ours {
    pub rows: Vec<OurGame>,
    /// the server is being asked, or was in this run of the app
    asked: bool,
    /// the game that is on its way
    coming: Option<String>,
}

pub enum Came {
    List(Result<Vec<OurGame>, String>),
    Game(String, Result<Arc<Vec<u8>>, String>),
}

impl Editor {
    /// The open game is one of ours, to look at.
    pub fn only_look(&self) -> bool {
        self.file.as_ref().is_some_and(|f| f.ours)
    }

    /// How much of the wall's page the row takes.
    pub fn ours_high(&self) -> f32 {
        LINE + if self.ours.rows.is_empty() { 0.0 } else { HIGH + 18.0 }
    }

    pub fn ask_ours(&mut self) {
        if !std::mem::replace(&mut self.ours.asked, true) {
            let client = self.client.clone();
            self.jobs.spawn(move || Msg::Ours(Came::List(client.ours().map_err(|e| e.message))));
        }
    }

    /// The row at the foot of the wall.
    pub fn ours_row(&mut self, ui: &mut Ui, all: Rect) {
        // (PXS_OURS: a picture of the row, or with an id of that game)
        if self.signed_in() || std::env::var("PXS_OURS").is_ok() {
            self.ask_ours();
        }
        ui.painter().rect_filled(all, 0.0, theme::GROUND);
        let ui = &mut ui.new_child(UiBuilder::new().max_rect(all).id_salt("ours"));
        let (x, y) = (all.min.x + crate::head::SIDE, all.min.y + LINE / 2.0);
        let words = tr("Our games");
        if self.ours.rows.is_empty() {
            let mut ui = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(x, all.min.y + 10.0), all.max)));
            if theme::link(&mut ui, "Our games").clicked() {
                self.ask_ours();
            }
            return;
        }
        let said = theme::words(ui.painter(), pos2(x, y), Align2::LEFT_CENTER, &words, 16.0, theme::strong(), theme::INK.now());
        let more = theme::cut(ui.painter(), &tr("To play and look around in before you begin yours."), 14.0, theme::strong(), all.max.x - said.max.x - 34.0);
        theme::words(ui.painter(), pos2(said.max.x + 14.0, y), Align2::LEFT_CENTER, &more, 14.0, theme::strong(), theme::SECOND.now());
        for (i, g) in self.ours.rows.clone().into_iter().enumerate() {
            let wide = (HIGH * 16.0 / 9.0).round();
            let rect = Rect::from_min_size(pos2(x + i as f32 * wide, all.min.y + LINE), vec2(wide, HIGH));
            let t = Tile { key: format!("ours:{}", g.id), name: g.name.clone(), from: String::new(), file: None, played: 0, cover: g.version.clone(), ours: true };
            if self.small_tile(ui, rect, &t) {
                self.open_ours(&g.id);
            }
        }
    }

    pub fn open_ours(&mut self, id: &str) {
        if self.only_look() && self.file.as_ref().is_some_and(|f| f.path == place(id)) {
            self.view = View::Play;
            return;
        }
        self.ours.coming = Some(id.to_string());
        let (client, id) = (self.client.clone(), id.to_string());
        self.jobs.spawn(move || {
            let save = client.our_file(&id, "game.pxge").map(Arc::new).map_err(|e| e.message);
            Msg::Ours(Came::Game(id, save))
        });
    }

    pub fn ours_came(&mut self, came: Came) {
        match came {
            Came::List(Ok(rows)) => {
                self.ours.rows = rows;
                if let Some(id) = std::env::var("PXS_OURS").ok().filter(|id| !id.is_empty()) {
                    self.open_ours(&id);
                }
            }
            Came::List(Err(e)) => {
                // (the wall asks again when it is pressed; signed in, when the app is started anew)
                self.ours.asked = self.signed_in();
                self.console.push(e.clone());
                if !self.signed_in() {
                    self.error = Some(e);
                }
            }
            // (whoever went elsewhere meanwhile stays there)
            Came::Game(id, save) if self.ours.coming.as_ref() == Some(&id) && self.view == View::Games => {
                self.ours.coming = None;
                match save {
                    Ok(save) => self.go(Way::Ours(id, save)),
                    Err(e) => self.error = Some(e),
                }
            }
            Came::Game(..) => {}
        }
    }

    /// Opens one, as a way from the open game (leaving.rs).
    pub fn open_ours_now(&mut self, id: &str, save: &[u8]) {
        match pxs_pxge::read(save) {
            Ok(game) => {
                self.open_alone(place(id), game, pxs_pxge::seal(save).unwrap_or_default(), false, true);
                if let Some(view) = std::env::var("PXS_OURS").ok().and_then(|_| std::env::var("PXS_VIEW").ok()).and_then(|v| View::from_name(&v)) {
                    self.view = view;
                }
            }
            Err(e) => self.error = Some(crate::savefile::read_words(&e)),
        }
    }

    /// Says that the open game is ours, where a maker's own page has the line of their AI.
    pub fn ours_line(&self, ui: &mut Ui, room: Rect) {
        let mut ui = ui.new_child(UiBuilder::new().max_rect(room).id_salt("ours line").layout(egui::Layout::left_to_right(egui::Align::Center)));
        ui.label(said());
    }
}

pub fn said() -> egui::RichText {
    egui::RichText::new(tr(SAYS)).size(15.0).color(theme::SECOND)
}

/// What stands for its file: it lies nowhere on this computer.
fn place(id: &str) -> PathBuf {
    PathBuf::from(format!("ours/{id}"))
}

/// The picture of one for the wall.
pub fn picture(client: &pxs_api::Client, key: &str) -> Read {
    let id = key.trim_start_matches("ours:");
    Read::Picture(key.to_string(), client.our_file(id, "cover.png").ok().and_then(|p| Still::of(&p)))
}

// --- for an agent, without opening one

type Files = Arc<BTreeMap<String, Vec<u8>>>;

/// One's files by name; none: there is no such game.
pub fn files(client: &pxs_api::Client, id: &str) -> Result<Option<Files>, String> {
    // (read file by file, but fetched once)
    static KEPT: Mutex<Vec<(String, Files)>> = Mutex::new(vec![]);
    let key = format!("{} {id}", client.base);
    if let Some((_, f)) = KEPT.lock().unwrap().iter().find(|(k, _)| *k == key) {
        return Ok(Some(f.clone()));
    }
    if !client.ours().map_err(|e| e.message)?.iter().any(|g| g.id == id) {
        return Ok(None);
    }
    let save = client.our_file(id, "game.pxge").map_err(|e| e.message)?;
    let files: Files = Arc::new(pxs_pxge::read(&save).map_err(|e| e.to_string())?.files);
    KEPT.lock().unwrap().push((key, files.clone()));
    Ok(Some(files))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builds::tests::{until, world};
    use crate::mcp::{answer, our_games, Ask, ONLY_LOOK};
    use crate::savefile::tests::signed_out;
    use egui_kittest::kittest::Queryable;
    use std::io::{Read as _, Write as _};
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A server with one game of ours, and how often it was asked.
    fn server(save: Vec<u8>) -> (String, Arc<AtomicUsize>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let (at, asked) = (format!("http://{}", l.local_addr().unwrap()), Arc::new(AtomicUsize::new(0)));
        let n = asked.clone();
        std::thread::spawn(move || {
            for mut s in l.incoming().flatten() {
                n.fetch_add(1, Ordering::SeqCst);
                let (mut head, mut b) = (vec![], [0; 1]);
                while !head.ends_with(b"\r\n\r\n") && s.read(&mut b).is_ok_and(|n| n > 0) {
                    head.push(b[0]);
                }
                let head = String::from_utf8_lossy(&head).to_string();
                assert!(!head.to_lowercase().contains("authorization"), "no key goes with it");
                let list = br#"{"games":[{"id":"tin-moon","name":"Tin Moon","line":"You walk on it.","size":1,"version":"0a"}]}"#.to_vec();
                let (code, body) = match head.split(' ').nth(1).unwrap_or("") {
                    "/api/app/ours" => (200, list),
                    "/api/app/ours/tin-moon/game.pxge" => (200, save.clone()),
                    _ => (404, vec![]),
                };
                let _ = s.write_all(&[format!("HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).into_bytes(), body].concat());
            }
        });
        (at, asked)
    }

    fn save() -> Vec<u8> {
        let files = [("game.json", r#"{"name":"Tin Moon","width":64,"height":64,"entry":"main.lua"}"#), ("scripts/main.lua", "function update(dt) end\nfunction draw() end\n")];
        let files = files.into_iter().map(|(n, t)| (n.to_string(), t.as_bytes().to_vec())).collect();
        pxs_pxge::write(&pxs_pxge::Game { header: pxs_pxge::Header { name: "Tin Moon".into(), ..Default::default() }, files, ..Default::default() }).unwrap()
    }

    #[test]
    fn a_game_of_ours_is_played_and_read_and_never_changed() {
        let (at, asked) = server(save());
        let f = world();
        let mut h = signed_out(&f, None);
        h.state_mut().client = pxs_api::Client::new(&at, None);
        h.state_mut().view = View::Games;
        h.run_steps(5);
        assert_eq!(asked.load(Ordering::SeqCst), 0, "not signed in, it asks nobody by itself");
        h.get_by_label("Our games").click();
        until(&mut h, "our games are there", |e| !e.ours.rows.is_empty());
        h.run_steps(2);
        h.get_by_label("Tin Moon").click();
        until(&mut h, "the game is open", |e| e.only_look());
        h.run_steps(3);
        let e = h.state_mut();
        assert!(e.view == View::Play && e.game_open() && !e.waits_for_play() && e.unsaved().is_empty(), "it is ours: it need not wait for Play");
        assert!(!e.can_save_to(), "it is saved nowhere");
        // nothing changes it, whoever asks
        let was = e.work.files.clone();
        e.set_file("scripts/main.lua", b"x".to_vec());
        e.delete_file("scripts/main.lua");
        e.script_text = "x".into();
        e.save_script_text();
        e.save();
        e.save_to_file(f.dir.join("files").join("copy.pxge"));
        assert!(e.work.files == was && e.unsaved().is_empty() && e.work.dirty.is_empty());
        for ask in [Ask::Write { path: "scripts/main.lua".into(), text: "x".into() }, Ask::Design { part: "mechanic".into(), with: Some(serde_json::json!({"win": "x"})), replace: true }, Ask::Run, Ask::Listen { done: vec![] }] {
            assert_eq!(answer(e, ask).err().as_deref(), Some(ONLY_LOOK));
        }
        for ask in [Ask::Game, Ask::Read("scripts/main.lua".into()), Ask::Source, Ask::Look, Ask::Log(5), Ask::Design { part: "mechanic".into(), with: None, replace: false }] {
            if let Err(e) = answer(h.state_mut(), ask) {
                panic!("{e}");
            }
        }
        h.run_steps(5);
        assert!(!f.dir.join("files").join("copy.pxge").exists() && h.state().work.files == was);
        // what is there to press: the parts, but nothing that shares or marks
        assert!(h.query_by_label("Share").is_none() && h.query_by_label("Show it").is_none() && h.query_by_label("Core Mechanic").is_some());
        h.state_mut().view = View::Scripts;
        h.run_steps(3);
        assert!(h.query_by_label("Save").is_none());
        // (the wall keeps no word of it among one's own)
        h.state_mut().played();
        assert!(h.state().prefs.played.keys().all(|k| !k.contains("tin-moon")));
    }

    /// Against a real server (PXS_SERVER), by hand: `cargo test -p pxs-editor ours -- --ignored`.
    #[test]
    #[ignore]
    fn the_servers_own_games_read() {
        let client = pxs_api::Client::new(&std::env::var("PXS_SERVER").unwrap(), None);
        for g in client.ours().unwrap() {
            assert!(files(&client, &g.id).unwrap().unwrap().contains_key("scripts/main.lua") && Still::of(&client.our_file(&g.id, "cover.png").unwrap()).is_some(), "{}", g.id);
        }
        assert!(client.our_file("lightning-herder", "game.pxge").is_err());
    }

    #[test]
    fn an_agent_reads_one_without_opening_it() {
        let (at, asked) = server(save());
        let client = pxs_api::Client::new(&at, None);
        assert!(our_games(&client).unwrap().contains("tin-moon: Tin Moon. You walk on it."));
        let got = files(&client, "tin-moon").unwrap().unwrap();
        assert!(got["scripts/main.lua"].starts_with(b"function update"));
        let n = asked.load(Ordering::SeqCst);
        assert!(files(&client, "tin-moon").unwrap().is_some() && asked.load(Ordering::SeqCst) == n, "fetched once");
        assert!(files(&client, "somebodys-game").unwrap().is_none());
    }
}
