//! Writes a ported game as a save file (.pxge) that the Engine opens and `pxs-player <file>` plays.
//!
//!   cargo run -p pxs-port --example pack -- <game> <out.pxge>
//!
//! It goes the way the Engine's editor goes when it saves a game to its file: the files of the game's folder, the
//! head with the game's name and the Engine's version, the picture the game's card leads to (its shot, played here
//! without a window) and the cuts of its preview, written by `pxs_pxge::write` and put in place by `pxs_pxge::write_file`. The maker and the
//! project stay empty: the game was not made in the editor.
use pxs_port::{game_dir, game_files, plain};
use pxs_pxge::clip::{film, Clip};
use pxs_runtime::{preview, Frame, GameDef, Input, MemSource};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

/// The game's cover: its card's shot played to its step, as a PNG in the game's own pixels.
fn cover(game: &str) -> Result<Vec<u8>, String> {
    let def: pxs_runtime::GameDef = serde_json::from_slice(&std::fs::read(game_dir(game).join("game.json")).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let shot = def.shot().ok_or("the game's card has no shot")?;
    let mut rt = plain(game)?;
    let mut input = Input::default();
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
        if let Some(e) = &rt.error {
            return Err(format!("the game stopped on the way to its cover: {e}"));
        }
    }
    let (w, h, _) = rt.size();
    let mut f = Frame::new(w, h);
    rt.render(&mut f);
    Ok(f.image().to_png())
}

/// The game's clip: the run its card's preview describes, played here, the pictures of its cuts and the keys held.
fn clip(files: &BTreeMap<String, Vec<u8>>) -> Result<Clip, String> {
    let def: GameDef = serde_json::from_slice(&files["game.json"]).map_err(|e| e.to_string())?;
    let p = def.preview().ok_or("the game's card has no preview")??;
    let mut stopped = Ok(());
    let clip = film(def.width as usize, def.height as usize, |w| {
        let mut cut = usize::MAX;
        stopped = preview::play(Rc::new(MemSource(files.clone())), &p, |m| {
            if m.cut != cut {
                w.cut();
                cut = m.cut;
            }
            w.picture(&m.picture.px, preview::held(m.input), m.mouse.then_some((m.input.mouse.0 as u16, m.input.mouse.1 as u16)));
            !w.full()
        });
    });
    stopped.and(clip.ok_or("the clip does not fit".into()))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [game, out] = args.as_slice() else {
        eprintln!("usage: pack <game> <out.pxge>");
        std::process::exit(2);
    };
    let files = game_files(&game_dir(game)).unwrap_or_else(|e| panic!("{e}"));
    let def: serde_json::Value = serde_json::from_slice(&files["game.json"]).expect("game.json");
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let header = pxs_pxge::Header { engine: env!("CARGO_PKG_VERSION").into(), name: def["name"].as_str().unwrap_or(game).into(), created: now, saved: now, ..Default::default() };
    let picture = cover(game).unwrap_or_else(|e| panic!("{e}"));
    let clip = clip(&files).unwrap_or_else(|e| panic!("{e}"));
    let bytes = pxs_pxge::write(&pxs_pxge::Game { header, picture, clip: clip.bytes().to_vec(), files }).unwrap_or_else(|e| panic!("{e}"));
    let path = std::path::Path::new(out);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    }
    pxs_pxge::write_file(path, &bytes).unwrap_or_else(|e| panic!("{e}"));
    let back = pxs_pxge::read_file(path).unwrap_or_else(|e| panic!("the file does not read back: {e}"));
    println!("{clip:?}");
    println!("{out}: {} bytes, {} files, \"{}\", Engine {}, fingerprint {}", bytes.len(), back.files.len(), back.header.name, back.header.engine, pxs_pxge::hex(&back.header.fingerprint));
}
