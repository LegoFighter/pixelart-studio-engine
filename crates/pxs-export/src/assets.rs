//! Brings a project's assets into a game folder: each asset's sheet and its extra movements, as the server draws
//! them, under atlas/, its compiled model where it has one under models/ (the runtime draws it from that, the sheets
//! stay for a runtime that cannot), and the list of them in game.json.

use pxs_api::cache::Cache;
use pxs_api::{AssetRow, Client};
use pxs_runtime::{AnimDef, AssetDef, GameDef};
use std::path::Path;

/// The name an asset has in the game: its slug, else its id.
pub fn game_name(a: &AssetRow) -> String {
    if a.slug.is_empty() { a.id.clone() } else { a.slug.clone() }
}

fn cached(cache: Option<&Cache>, key: &str, fetch: impl FnOnce() -> Result<Vec<u8>, String>) -> Result<Vec<u8>, String> {
    if let Some(c) = cache {
        if let Some(d) = c.get(key) {
            return Ok(d);
        }
    }
    let d = fetch()?;
    if let Some(c) = cache {
        let _ = c.put(key, &d);
    }
    Ok(d)
}

/// Writes the sheets of `assets` into `dir/atlas` and their models into `dir/models`, and gives their entries for
/// game.json.
pub fn fetch(client: &Client, project: &str, assets: &[AssetRow], dir: &Path, cache: Option<&Cache>) -> Result<Vec<AssetDef>, String> {
    std::fs::create_dir_all(dir.join("atlas")).map_err(|e| e.to_string())?;
    let mut out = vec![];
    for a in assets {
        let name = game_name(a);
        let mut anims = vec![];
        let mut one = |anim: &str, file: &str, get: &dyn Fn() -> Result<(Vec<u8>, Vec<u8>), String>| -> Result<(), String> {
            let key = format!("{project}/{}/{anim}", a.id);
            let png = cached(cache, &format!("{key}.png"), || get().map(|g| g.0))?;
            let json = cached(cache, &format!("{key}.json"), || get().map(|g| g.1))?;
            std::fs::write(dir.join(format!("atlas/{file}.png")), &png).map_err(|e| e.to_string())?;
            std::fs::write(dir.join(format!("atlas/{file}.json")), &json).map_err(|e| e.to_string())?;
            anims.push(AnimDef { name: anim.into(), image: format!("atlas/{file}.png"), meta: format!("atlas/{file}.json") });
            Ok(())
        };
        one("default", &name, &|| client.sheet(project, &a.id).map_err(|e| e.to_string()))?;
        for m in &a.moves {
            let file = format!("{name}--{m}");
            one(m, &file, &|| client.move_sheet(project, &a.id, m).map_err(|e| e.to_string()))?;
        }
        let mut model = None;
        if a.model {
            // (a model that cannot be had leaves the asset on its sheets)
            let key = format!("{project}/{}/model.pxm", a.id);
            let got = cache.and_then(|c| c.get(&key)).or_else(|| {
                let m = client.model(project, &a.id).ok().flatten()?;
                if let Some(c) = cache {
                    let _ = c.put(&key, &m);
                }
                Some(m)
            });
            if let Some(m) = got {
                std::fs::create_dir_all(dir.join("models")).map_err(|e| e.to_string())?;
                std::fs::write(dir.join(format!("models/{name}.pxm")), &m).map_err(|e| e.to_string())?;
                model = Some(format!("models/{name}.pxm"));
            }
        }
        out.push(AssetDef { name, anims, model });
    }
    Ok(out)
}

/// Puts `assets` into the game's game.json (made if there is none), keeping everything else.
pub fn merge(dir: &Path, name: &str, assets: Vec<AssetDef>) -> Result<GameDef, String> {
    let path = dir.join("game.json");
    let mut def: GameDef = match std::fs::read(&path) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("game.json: {e}"))?,
        Err(_) => serde_json::from_value(serde_json::json!({ "name": name })).unwrap(),
    };
    for a in assets {
        if let Some(old) = def.assets.iter_mut().find(|o| o.name == a.name) {
            *old = a;
        } else {
            def.assets.push(a);
        }
    }
    std::fs::write(&path, serde_json::to_vec_pretty(&def).unwrap()).map_err(|e| e.to_string())?;
    Ok(def)
}
