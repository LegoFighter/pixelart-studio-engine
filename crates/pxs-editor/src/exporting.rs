//! An export as the editor runs it: the game from memory into a folder, each target, then the chosen plugin.

use crate::app::Editor;
use crate::i18n::tr;
use pxs_export::Target;
use std::collections::BTreeMap;
use std::path::PathBuf;

pub fn run(
    src: pxs_runtime::MemSource,
    // what stays the same for this game, whatever it is called (its saves in the desktop player go by it)
    game: &str,
    targets: Vec<Target>,
    plugin: Option<String>,
    settings: BTreeMap<String, String>,
    env: BTreeMap<String, String>,
    out: PathBuf,
    // the folder of the installed plugins (named by the caller: this runs on a thread of its own)
    plugins: PathBuf,
    // where a program lies that the Engine fetched itself (butler): the plugin finds it there
    bins: Vec<PathBuf>,
) -> Result<Vec<String>, String> {
    if targets.is_empty() {
        return Err("Choose at least one platform.".into());
    }
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let work = out.join(format!(".game-{stamp}"));
    lay(&src, game, &work)?;
    let mut log = vec![];
    let players = Editor::players();
    let mut made = vec![];
    for t in targets {
        match pxs_export::export(&work, t, pxs_export::player_for(&players, t).as_deref(), &out) {
            Ok(e) => {
                log.push(format!("{}: {}", t.label(), e.archive.display()));
                made.push((t, e.archive));
            }
            Err(e) => log.push(format!("{}: {e}", t.label())),
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    if let Some(id) = plugin {
        let (m, code) = pxs_export::plugin::installed(&plugins, &id).ok_or("the chosen plugin is not installed")?;
        let def: pxs_runtime::GameDef = serde_json::from_slice(src.0.get("game.json").ok_or("no game.json")?).map_err(|e| e.to_string())?;
        for (t, archive) in made {
            if !m.targets.is_empty() && !m.targets.iter().any(|x| x == t.key() || (x == "linux" && t.key().starts_with("linux"))) {
                continue;
            }
            let info = pxs_export::plugin::ExportInfo { dir: unpacked(&archive)?, archive, target: t.key().into(), name: def.name.clone(), version: def.version.clone() };
            log.push(format!("— {} for {}", m.name, t.label()));
            let r = pxs_export::plugin::run(&m, &code, &settings, &env, &info, &bins);
            log.extend(r.log);
            if !r.ok {
                log.push(format!("{} did not finish.", m.name));
            }
        }
    }
    Ok(log)
}

/// Unpacks an archive beside itself and gives the folder a store gets: the one the archive holds.
pub fn unpacked(archive: &std::path::Path) -> Result<PathBuf, String> {
    // (by the archive's whole name: a version has dots too, and two systems must not land in one folder. What an earlier
    // export left there goes first, or files the game no longer has would be sent along)
    let mut dir = archive.as_os_str().to_owned();
    dir.push(".dir");
    let _ = std::fs::remove_dir_all(&dir);
    let dir = pxs_export::unpack(archive, std::path::Path::new(&dir))?;
    let inner: Vec<_> = std::fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten().collect();
    Ok(if inner.len() == 1 && inner[0].path().is_dir() { inner[0].path() } else { dir })
}

/// Packs the game for one system, or for the web, and says where it lies.
pub fn one(src: &pxs_runtime::MemSource, game: &str, target: Target, out: &std::path::Path) -> Result<PathBuf, String> {
    let work = out.join(format!(".game-{}-{}", std::process::id(), target.key()));
    let _ = std::fs::remove_dir_all(&work);
    let made = lay(src, game, &work).and_then(|()| pxs_export::export(&work, target, pxs_export::player_for(&Editor::players(), target).as_deref(), out));
    let _ = std::fs::remove_dir_all(&work);
    made.map(|e| e.archive)
}

/// Lays the game's files into a folder, for an export of it.
fn lay(src: &pxs_runtime::MemSource, game: &str, work: &std::path::Path) -> Result<(), String> {
    for (k, v) in &src.0 {
        pxs_export::check_name(k)?;
        let p = work.join(pxs_runtime::game::clean(k).ok_or("a file outside the game")?);
        std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(p, v).map_err(|e| e.to_string())?;
    }
    std::fs::write(work.join(pxs_runtime::saves::ID_FILE), pxs_runtime::saves::id(game)).map_err(|e| e.to_string())
}

/// The way to a cover for a game whose card names none: a second of the title, then five of the game, acting.
pub fn any_shot() -> pxs_runtime::Shot {
    let key = |from, to| pxs_runtime::ShotKey { key: "z".into(), from, to };
    // (held from the second second on: most games show more of themselves while the player acts)
    pxs_runtime::Shot { at: 360, keys: vec![key(60, 66), key(120, 360)] }
}

/// A picture of the game at its best moment: it runs here without a window and is played as its card says, which
/// whoever writes the game writes. The title when it stops before that, none
/// when it does not get so far.
pub fn cover(src: &pxs_runtime::MemSource) -> Option<Vec<u8>> {
    let def: Option<pxs_runtime::GameDef> = src.0.get("game.json").and_then(|b| serde_json::from_slice(b).ok());
    let shot = def.and_then(|d| d.shot()).unwrap_or_else(any_shot);
    // (the same chances every time: the same picture)
    let mut rt = pxs_runtime::Runtime::load_seeded(std::rc::Rc::new(pxs_runtime::MemSource(src.0.clone())), Some(0)).ok()?;
    let mut input = pxs_runtime::Input::default();
    let mut last = None;
    for i in 0..shot.at {
        for k in &shot.keys {
            if k.to == i {
                input.key_up(&k.key);
            }
            if k.from == i {
                input.key_down(&k.key);
            }
        }
        rt.frame(1.0 / 60.0, &mut input);
        rt.take_sounds();
        rt.take_log();
        if rt.error.is_some() {
            break;
        }
        if i == 50 || i + 1 == shot.at {
            last = Some(picture(&rt));
        }
    }
    last
}

/// Whether a picture is nothing but one colour.
pub fn blank(png: &[u8]) -> bool {
    pxs_runtime::sheet::Image::from_png(png).is_ok_and(|i| i.rgba.chunks_exact(4).all(|p| p == &i.rgba[..4]))
}

/// What the game shows now, as a PNG in its own pixels.
pub fn picture(rt: &pxs_runtime::Runtime) -> Vec<u8> {
    let (w, h, _) = rt.size();
    let mut f = pxs_runtime::Frame::new(w, h);
    rt.render(&mut f);
    f.image().to_png()
}

/// Why a game with sound files is not posted, in the Engine's own words with the files' names, at most five of them;
/// none where the game has none. (The end of the list is in the language chosen already, so the sentence around it is
/// found in the catalog whatever the names are.)
pub fn sounds_said<'a>(files: impl Iterator<Item = &'a String>) -> Option<String> {
    let names: Vec<&str> = files.map(String::as_str).filter(|f| pxs_api::is_sound(f)).collect();
    if names.is_empty() {
        return None;
    }
    let mut list = names.iter().take(5).copied().collect::<Vec<_>>().join(", ");
    if names.len() > 5 {
        list += &format!(" {}", tr(&format!("and {} more", names.len() - 5)));
    }
    Some(format!("This game has sound files ({list}). A posted game makes its sounds in code with the synthesizer: take the files out before posting."))
}

/// The open game as it goes to pixelart.studio: what its maker has in hand, and what they say about it.
#[derive(Default)]
pub struct Post {
    /// the game as it lies here. No file of it is sent: the server takes the files it has saved
    pub src: pxs_runtime::MemSource,
    /// the project it is of on the server, and its assets as they are here
    pub project: String,
    pub assets: Vec<pxs_api::PlayAsset>,
    /// the game to replace, where it was posted from here before
    pub id: Option<String>,
    /// the picture its maker chose; none: one is taken now
    pub cover: Option<Vec<u8>>,
    pub by: String,
    pub about: String,
    /// the version of the rules the maker read and said yes to; 0: no yes
    pub rules: u32,
}

/// What the app says where the project on the server is not what the maker has in hand.
pub const MOVED: &str = "The project changed on pixelart.studio meanwhile. Look at the game in Play once more, then post.";

impl Post {
    /// What stands in the way of this post before anything is saved or sent: nobody signed in, no yes to the rules, an
    /// idea card that does not hold or is not whole, sound files. (The server refuses such a game too.)
    pub fn stands(&self, client: &pxs_api::Client) -> Result<pxs_runtime::GameDef, String> {
        if client.key.is_none() {
            return Err(pxs_api::client::SIGNED_OUT.into());
        }
        if self.rules == 0 {
            return Err("Read the rules and say yes to them first.".into());
        }
        let def: pxs_runtime::GameDef = serde_json::from_slice(self.src.0.get("game.json").ok_or("no game.json")?).map_err(|e| e.to_string())?;
        let lacks = match def.idea() {
            Some(Err(e)) => return Err(format!("The idea card in game.json does not hold: {e}.")),
            Some(Ok(idea)) => idea.missing(),
            None => pxs_runtime::Idea::default().missing(),
        };
        if !lacks.is_empty() {
            return Err(format!("A game is posted with a whole idea card. Still missing: {}.", crate::share::parts_said(&lacks)));
        }
        match sounds_said(self.src.0.keys()) {
            Some(why) => Err(why),
            None => Ok(def),
        }
    }

    /// Whether what the server has saved is what the maker has in hand: every file, and every asset in the same drawing.
    fn is(&self, there: &pxs_api::PlayState) -> bool {
        // (what stands under these names in the game is drawn from the assets, and none of it is taken from the save)
        let text = |k: &str| !k.starts_with("atlas/") && !k.starts_with("models/");
        let here: BTreeMap<&str, String> = self.src.0.iter().filter(|(k, _)| text(k)).map(|(k, v)| (k.as_str(), pxs_api::store::sha256_hex(v))).collect();
        let saved: BTreeMap<&str, String> = there.files.iter().filter(|f| text(&f.path)).map(|f| (f.path.as_str(), f.sha256.clone())).collect();
        let sorted = |list: &[pxs_api::PlayAsset]| {
            let mut list = list.to_vec();
            list.sort();
            list
        };
        here == saved && sorted(&self.assets) == sorted(&there.assets)
    }

    /// Posts the game on the server the app is signed in to (`client`), once it is saved there: the server is asked for
    /// the state its project is in, and that state is posted if it is what the maker has in hand. The game runs here
    /// for its picture; what does not even start is not posted.
    pub fn send(mut self, client: &pxs_api::Client) -> Result<pxs_api::posting::Posted, pxs_api::posting::Refused> {
        let def = self.stands(client)?;
        let there = client.play_state(&self.project)?;
        if there.state.is_empty() || !self.is(&there) {
            return Err(MOVED.into());
        }
        pxs_runtime::Runtime::load(std::rc::Rc::new(pxs_runtime::MemSource(self.src.0.clone())))?;
        // (one the maker chose goes whatever its size, and the server says if it is too big; the Engine's own is left out)
        let cover = self.cover.take().or_else(|| self::cover(&self.src).filter(|c| c.len() <= pxs_api::posting::MOST_COVER));
        // (nothing said about it: what its writer said)
        let written = def.labels().map(|(_, a)| a).unwrap_or_default();
        let about = if self.about.trim().is_empty() { written.as_str() } else { self.about.as_str() };
        let post = pxs_api::posting::Post { project: &self.project, state: &there.state, title: &def.name, by: self.by.trim(), about: about.trim(), rules: self.rules, cover: cover.as_deref() };
        match client.post_game(self.id.as_deref(), &post) {
            // (the game is not there any more: its maker's side took it away, and it is posted anew. One the operator
            // took down is still there for its maker: the server takes the new version and says in its answer that
            // the game is down and why, see Posted::down)
            Err(e) if e.kind == "missing" && self.id.is_some() => client.post_game(None, &post),
            r => r,
        }
    }
}

/// Understands "for windows and linux, upload to itch user/game" well enough to set an export up: no model, no
/// credits; it only ticks what it recognises and says what it did.
pub fn setup_from_words(words: &str, prefs: &mut crate::app::Prefs, installed: &[pxs_api::store::Manifest]) -> Vec<String> {
    let w = words.to_lowercase();
    let mut said = vec![];
    let mut set = |t: Target, on: bool, said: &mut Vec<String>| {
        if on {
            prefs.targets.insert(t.key().to_string());
            said.push(format!("{} on", t.label()));
        }
    };
    let all = w.contains("everywhere") || w.contains("all platforms") || w.contains("every platform");
    set(Target::WindowsX86_64, all || w.contains("windows"), &mut said);
    set(Target::MacOS, all || w.contains("mac"), &mut said);
    let linux = all || w.contains("linux") || w.contains("steam deck");
    set(Target::LinuxX86_64, linux, &mut said);
    set(Target::LinuxAarch64, all || w.contains("arm") || w.contains("raspberry"), &mut said);
    for m in installed {
        let hit = (m.id.contains("itch") && w.contains("itch")) || (m.id.contains("steam") && w.contains("steam"));
        if hit {
            prefs.plugin = Some(m.id.clone());
            said.push(format!("then {}", m.name));
            if let Some(tok) = w.split_whitespace().find(|t| t.contains('/') && !t.starts_with("http")) {
                if let Some(s) = m.settings.iter().find(|s| s.key == "target") {
                    prefs.plugin_settings.entry(m.id.clone()).or_default().insert(s.key.clone(), tok.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '/' && c != '-' && c != '_').to_string());
                    said.push(format!("to {tok}"));
                }
            }
        }
    }
    if said.is_empty() {
        said.push("Nothing recognised: name platforms (Windows, macOS, Linux) and a store (itch.io, Steam).".into());
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHOLE: &str = r#","idea":{"goal":"Reach the far shore.","action":"Row and bail.","resistance":"The boat fills.","twist":"Every stroke lets water in."}"#;

    /// A game that shows one red picture, with what stands in `more` in its game.json.
    fn red(more: &str) -> pxs_runtime::MemSource {
        let mut m = pxs_runtime::MemSource::default();
        m.0.insert("game.json".into(), format!(r#"{{"name":"T","width":64,"height":36{more}}}"#).into_bytes());
        m.0.insert("scripts/main.lua".into(), b"function draw() gfx.rect(0,0,64,36,'#ff0000') end".to_vec());
        m
    }

    /// What the server says of a project that has this saved.
    fn saved(m: &pxs_runtime::MemSource) -> String {
        let files: Vec<_> = m.0.iter().map(|(k, v)| serde_json::json!({ "path": k, "sha256": pxs_api::store::sha256_hex(v) })).collect();
        serde_json::json!({ "project": "p1", "files": files, "state": "5a", "assets": [] }).to_string()
    }

    // Nothing goes to the server (a stand-in on this machine) without the yes to the rules, without a whole idea
    // card, with one that does not hold, or while nobody is signed in: each is said here, before anything is saved or
    // asked. The maker's name may stay empty: the server then takes the account's.
    #[test]
    fn nothing_is_posted_without_the_yes_a_whole_idea_card_or_the_sign_in() {
        let state = saved(&red(WHOLE));
        let (base, asked) = crate::stub::site(move |r| match (r.method(), r.at()) {
            ("GET", "/api/projects/p1/play") => (200, "application/json", state.clone()),
            ("POST", "/api/app/games") => (201, "application/json", r#"{"id":"g1","title":"T","by":"Account","url":"https://games.example/games/m/g1"}"#.to_string()),
            _ => (500, "text/plain", String::new()),
        });
        let signed = pxs_api::Client::new(&base, Some("pxs_test".into()));
        let post = |c: &pxs_api::Client, src: pxs_runtime::MemSource, by: &str, rules: u32| Post { src, project: "p1".into(), by: by.into(), rules, ..Default::default() }.send(c);
        let no = post(&signed, red(WHOLE), "Maker", 0).unwrap_err();
        assert!(no.kind.is_empty() && !no.said && no.words.contains("rules") && no.words.contains("yes"), "{no:?}");
        // no card: every part is named; half a card: what it lacks; a card that names a game and not the difference
        let none = post(&signed, red(""), "Maker", 7).unwrap_err();
        assert!(none.words.contains("whole idea card") && none.words.contains("Goal, Action, Resistance, Twist"), "{none:?}");
        let half = post(&signed, red(r#","idea":{"goal":"Reach the far shore.","action":"Row and bail.","like":["A Known Game"]}"#), "Maker", 7).unwrap_err();
        assert!(half.words.contains("Still missing: Resistance, Twist, Differs."), "{half:?}");
        let long = format!(r#","idea":{{"goal":"{}"}}"#, "x".repeat(201));
        let broken = post(&signed, red(&long), "Maker", 7).unwrap_err();
        assert!(broken.words.contains("idea card") && broken.words.contains("idea.goal"), "{broken:?}");
        // a sound file, wherever it lies and however its name is written: named, and nothing is sent
        for file in ["sounds/hit.wav", "sounds/notes.json", "scripts/theme.ogg", "Loop.MP3"] {
            let mut m = red(WHOLE);
            m.0.insert(file.into(), vec![0; 60]);
            let loud = post(&signed, m, "Maker", 7).unwrap_err();
            assert!(!loud.said && loud.words.starts_with(&format!("This game has sound files ({file}). ")), "{loud:?}");
        }
        // nobody signed in: whatever else holds
        let out_of = pxs_api::Client::new(&base, None);
        assert_eq!(post(&out_of, red(WHOLE), "Maker", 7).unwrap_err().words, pxs_api::client::SIGNED_OUT);
        assert!(asked.lock().unwrap().is_empty(), "something was asked: {:?}", asked.lock().unwrap());
        // and with all of it the game goes, to the server signed in to, with the key, as the project in its state: its
        // picture is taken here, and no file of the game is in the request
        let g = post(&signed, red(WHOLE), " ", 7).unwrap();
        assert_eq!((g.id.as_str(), g.by.as_str(), g.page()), ("g1", "Account", Some("https://games.example/games/m/g1")));
        {
            let asked = asked.lock().unwrap();
            assert_eq!(asked.iter().map(|r| r.line.as_str()).collect::<Vec<_>>(), ["GET /api/projects/p1/play HTTP/1.1", "POST /api/app/games HTTP/1.1"]);
            assert_eq!(asked[1].auth, "Bearer pxs_test");
            let png = pxs_api::base64(&cover(&red(WHOLE)).unwrap());
            assert_eq!(serde_json::from_slice::<serde_json::Value>(&asked[1].body).unwrap(), serde_json::json!({ "project": "p1", "state": "5a", "title": "T", "about": "", "rules": 7, "cover": png }));
        }
        // a game that does not even start is not posted, though it is saved like this
        let mut broken = red(WHOLE);
        broken.0.insert("scripts/main.lua".into(), b"function draw(".to_vec());
        let state = saved(&broken);
        let (base, asked) = crate::stub::site(move |_| (200, "application/json", state.clone()));
        assert!(!post(&pxs_api::Client::new(&base, Some("pxs_test".into())), broken, "Maker", 7).unwrap_err().words.is_empty());
        assert_eq!(asked.lock().unwrap().iter().filter(|r| r.method() == "POST").count(), 0);
    }

    // A new version of a game that is not there any more (its maker's side took it away) is posted anew. One the
    // operator took down is still there for its maker: the server takes the new version, the game stays down, and
    // the answer says why in the operator's words. Nothing is posted in its place.
    #[test]
    fn a_game_the_operator_took_down_is_not_posted_anew() {
        const WHY: &str = "The stand-in's operator says why.";
        let state = saved(&red(WHOLE));
        let (base, asked) = crate::stub::site(move |r| match (r.method(), r.at()) {
            ("GET", "/api/projects/p1/play") => (200, "application/json", state.clone()),
            ("POST", "/api/app/games/gone") => (404, "application/json", r#"{"error":"missing"}"#.to_string()),
            ("POST", "/api/app/games/down") => (200, "application/json", serde_json::json!({"id": "down", "title": "T", "by": "Maker", "url": "https://games.example/games/m/down", "removedAt": 1798000000000i64, "removedWhy": WHY}).to_string()),
            ("POST", "/api/app/games") => (201, "application/json", r#"{"id":"g2","title":"T","by":"Maker","url":"https://games.example/games/m/g2","removedAt":0,"removedWhy":""}"#.to_string()),
            _ => (500, "text/plain", String::new()),
        });
        let c = pxs_api::Client::new(&base, Some("pxs_test".into()));
        let lines = || asked.lock().unwrap().iter().filter(|r| r.method() == "POST").map(|r| r.path().to_string()).collect::<Vec<_>>();
        let post = |id: &str| Post { src: red(WHOLE), project: "p1".into(), id: Some(id.into()), by: "Maker".into(), rules: 7, ..Default::default() }.send(&c).unwrap();
        let g = post("down");
        assert_eq!((g.id.as_str(), g.down().as_deref()), ("down", Some(WHY)));
        assert_eq!(lines(), ["/api/app/games/down"], "a game that was taken down was posted anew");
        let g = post("gone");
        assert_eq!((g.id.as_str(), g.down()), ("g2", None));
        assert_eq!(lines()[1..], ["/api/app/games/gone", "/api/app/games"]);
    }

    /// PXS_COVER_GAME=<dir> PXS_COVER_OUT=<png>: a look at the cover of a real game.
    #[test]
    fn a_cover_shows_the_game() {
        let mut m = pxs_runtime::MemSource::default();
        m.0.insert("game.json".into(), br#"{"name":"T","width":64,"height":36,"main":"scripts/main.lua"}"#.to_vec());
        m.0.insert("scripts/main.lua".into(), b"local on=false function update() if input.pressed('action') then on=true end end function draw() gfx.rect(0,0,64,36,on and '#00ff00' or '#ff0000') end".to_vec());
        let img = pxs_runtime::sheet::Image::from_png(&cover(&m).expect("a cover")).unwrap();
        assert_eq!((img.w, img.h, &img.rgba[..3]), (64, 36, &[0u8, 255, 0][..]));
        // (a card that says where: before the key, the title; the labels are read, and an edit of game.json keeps them)
        let with = br##"{"name":"T","width":64,"height":36,"main":"scripts/main.lua","card":{"category":"action","genre":{"en":"Boss shooter"},"about":"Shoot.","shot":{"at":40,"keys":[{"key":"z","from":60,"to":70}]}}}"##;
        m.0.insert("game.json".into(), with.to_vec());
        let img = pxs_runtime::sheet::Image::from_png(&cover(&m).expect("a cover")).unwrap();
        assert_eq!(&img.rgba[..3], &[255u8, 0, 0][..]);
        let def: pxs_runtime::GameDef = serde_json::from_slice(with).unwrap();
        assert_eq!(def.labels(), Some(("Boss shooter · action".into(), "Shoot.".into())));
        assert!(serde_json::to_string(&def).unwrap().contains(r#""at":40"#));
        if let (Ok(dir), Ok(out)) = (std::env::var("PXS_COVER_GAME"), std::env::var("PXS_COVER_OUT")) {
            let mut m = pxs_runtime::MemSource::default();
            for (k, p) in pxs_export::game_files(std::path::Path::new(&dir)).unwrap() {
                m.0.insert(k, std::fs::read(p).unwrap());
            }
            std::fs::write(out, cover(&m).unwrap()).unwrap();
        }
    }
}
