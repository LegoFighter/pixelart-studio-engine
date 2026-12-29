//! Exports: a game folder (game.json, sheets, models, the maker's Lua) next to the player for a platform, as one
//! archive. An export never holds .px or anything of the px engine's source: only rendered sheets, compiled models
//! (numbers, drawn by the runtime) and the maker's own files.

pub mod assets;
pub mod butler;
pub mod plugin;
pub mod registry;

use pxs_runtime::saves::{read_id, ID_FILE};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    LinuxAarch64,
    LinuxX86_64,
    WindowsX86_64,
    MacOS,
    Web,
}

impl Target {
    pub const ALL: [Target; 5] = [Target::LinuxX86_64, Target::LinuxAarch64, Target::WindowsX86_64, Target::MacOS, Target::Web];

    pub fn key(self) -> &'static str {
        match self {
            Target::LinuxAarch64 => "linux-aarch64",
            Target::LinuxX86_64 => "linux-x86_64",
            Target::WindowsX86_64 => "windows-x86_64",
            Target::MacOS => "macos",
            Target::Web => "web",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Target::LinuxAarch64 => "Linux (ARM64)",
            Target::LinuxX86_64 => "Linux (x86-64)",
            Target::WindowsX86_64 => "Windows",
            Target::MacOS => "macOS",
            Target::Web => "Web",
        }
    }

    pub fn from_key(k: &str) -> Option<Target> {
        Target::ALL.into_iter().find(|t| t.key() == k)
    }

    /// The Rust target the player is built for.
    pub fn triple(self) -> &'static str {
        match self {
            Target::LinuxAarch64 => "aarch64-unknown-linux-gnu",
            Target::LinuxX86_64 => "x86_64-unknown-linux-gnu",
            Target::WindowsX86_64 => "x86_64-pc-windows-gnu",
            Target::MacOS => "universal-apple-darwin",
            Target::Web => "wasm32-unknown-emscripten",
        }
    }

    pub fn player_file(self) -> &'static str {
        match self {
            Target::WindowsX86_64 => "pxs-player.exe",
            _ => "pxs-player",
        }
    }

    /// The target of the machine the editor runs on.
    pub fn host() -> Option<Target> {
        match (std::env::consts::OS, std::env::consts::ARCH) {
            ("linux", "aarch64") => Some(Target::LinuxAarch64),
            ("linux", "x86_64") => Some(Target::LinuxX86_64),
            ("windows", "x86_64") => Some(Target::WindowsX86_64),
            ("macos", _) => Some(Target::MacOS),
            _ => None,
        }
    }
}

/// Where player binaries are found: `<dir>/<target key>/pxs-player[.exe]`.
pub fn player_for(players: &[PathBuf], t: Target) -> Option<PathBuf> {
    for dir in players {
        let p = dir.join(t.key()).join(t.player_file());
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

/// The game's files that go into an export: game.json, atlas/, models/, scripts/, sounds/, data/ and a cover.png
/// where the folder has one; never .px, never game/.
pub fn game_files(game_dir: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let mut out = vec![];
    if !game_dir.join("game.json").is_file() {
        return Err(format!("{} has no game.json", game_dir.display()));
    }
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) -> Result<(), String> {
        let mut entries: Vec<_> = std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten().collect();
        entries.sort_by_key(|e| e.path());
        for e in entries {
            let p = e.path();
            let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
            if p.is_dir() {
                walk(root, &p, out)?;
            } else {
                out.push((rel, p));
            }
        }
        Ok(())
    }
    walk(game_dir, game_dir, &mut out)?;
    // (what is not here stays with the maker: design/ holds what maker and agent agreed on, no player needs it)
    let dirs = ["atlas/", "models/", "scripts/", "sounds/", "data/"];
    out.retain(|(rel, _)| rel == "game.json" || rel == "cover.png" || dirs.iter().any(|d| rel.starts_with(d)));
    for (rel, _) in &out {
        check_name(rel)?;
    }
    Ok(out)
}

/// Refuses what must never leave: .px sources, the engine's folder.
pub fn check_name(rel: &str) -> Result<(), String> {
    let low = rel.to_ascii_lowercase();
    if low.ends_with(".px") || low.starts_with("game/") || low.contains("/game/") {
        return Err(format!("{rel}: engine files are never exported"));
    }
    Ok(())
}

pub const LUA_LICENSE: &str = "Lua 5.4 — Copyright © 1994–2026 Lua.org, PUC-Rio.\n\nPermission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the \"Software\"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:\n\nThe above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.\n\nTHE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.\n";

pub const RUNTIME_NOTICE: &str = "This game runs on the pixelart.studio Engine runtime (Alpha).\nThe runtime is by pixelart.studio and it is free (The Unlicense): use it, copy it, change it, pass it on and sell it as you like, with this game or without it. It comes without any warranty, as far as the law allows. Two parts in it are of others: Lua (lua.txt) and the letters of Chinese and Korean (letters.txt).\nThe game's own code, data and art belong to its maker.\n";

/// The licence of the Chinese and Korean letters in the runtime's fonts, which goes wherever they go.
pub const LETTERS_LICENSE: &str = pxs_runtime::han::LICENSE;

/// One file of an export, by its place in the archive.
struct Entry {
    path: String,
    data: Vec<u8>,
    exec: bool,
}

#[derive(Debug)]
pub struct Exported {
    pub archive: PathBuf,
    pub files: Vec<String>,
}

/// The most characters a name taken from game.json has in a file's name.
const NAME_MOST: usize = 80;

fn slug(name: &str) -> String {
    let s: String = name.chars().take(NAME_MOST).map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let s = s.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
    if s.is_empty() { "game".into() } else { s }
}

/// A game's version as a part of a file's name: letters, digits and `. _ + -`, everything else a dash. It stands in
/// game.json as its maker wrote it, and leads nowhere but into the name.
fn version_name(version: &str) -> String {
    let s: String = version.chars().take(NAME_MOST).map(|c| if c.is_ascii_alphanumeric() || "._+-".contains(c) { c } else { '-' }).collect();
    let s = s.trim_matches(['.', '-']);
    if s.is_empty() { "0".into() } else { s.into() }
}

/// A text of game.json as the text of an XML element: its signs escaped, and without what XML does not take.
fn xml(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars().take(NAME_MOST) {
        match c {
            '&' => out += "&amp;",
            '<' => out += "&lt;",
            '>' => out += "&gt;",
            '"' => out += "&quot;",
            '\'' => out += "&apos;",
            c if c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}') => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// The game's name as the name of its folder in a macOS export, without what a file's name cannot have.
fn app_name(name: &str) -> String {
    let s: String = name.chars().take(NAME_MOST).map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { '-' } else { c }).collect();
    let s = s.trim_matches(|c: char| c == '.' || c.is_whitespace());
    if s.is_empty() { "Game".into() } else { s.into() }
}

fn info_plist(name: &str, id: &str, version: &str) -> String {
    let (name, id, version) = (xml(name), xml(id), xml(version));
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>{name}</string>
<key>CFBundleDisplayName</key><string>{name}</string>
<key>CFBundleIdentifier</key><string>{id}</string>
<key>CFBundleVersion</key><string>{version}</string>
<key>CFBundleShortVersionString</key><string>{version}</string>
<key>CFBundleExecutable</key><string>pxs-player</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSMinimumSystemVersion</key><string>11.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
"#
    )
}

/// The text beside the game that says how it is started.
const START: &str = "HOW TO START.txt";

/// Exports the game in `game_dir` for `target` into `out_dir`, with the player binary `player`. The desktop player keeps
/// a game's save under its title and the mark in the folder's `save.id` (`pxs_runtime::saves::id`), which goes along; so
/// does the web player.
pub fn export(game_dir: &Path, target: Target, player: Option<&Path>, out_dir: &Path) -> Result<Exported, String> {
    let def: pxs_runtime::GameDef =
        serde_json::from_slice(&std::fs::read(game_dir.join("game.json")).map_err(|e| e.to_string())?).map_err(|e| format!("game.json: {e}"))?;
    // (the game must load before it is exported: a broken game.json or sheet is found here, not by the players)
    pxs_runtime::Runtime::load(std::rc::Rc::new(pxs_runtime::DirSource(game_dir.to_path_buf())))?;
    let name = slug(&def.name);
    let base = format!("{name}-{}-{}", version_name(&def.version), target.key());
    let mut entries = vec![];
    if target == Target::Web {
        return finish(web_entries(game_dir, &def, &name)?, out_dir, &base, target);
    }
    let player = player.ok_or_else(|| format!("There is no player for {} in this installation.", target.label()))?;
    let (root, data, bin) = match target {
        Target::MacOS => {
            let app = format!("{}.app/Contents", app_name(&def.name));
            entries.push(Entry { path: format!("{app}/Info.plist"), data: info_plist(&def.name, &format!("studio.pixelart.game.{name}"), &def.version).into_bytes(), exec: false });
            (String::new(), format!("{app}/Resources/data"), format!("{app}/MacOS/pxs-player"))
        }
        _ => {
            let root = format!("{name}/");
            let bin = format!("{root}{}", if target == Target::WindowsX86_64 { format!("{name}.exe") } else { name.clone() });
            (root.clone(), format!("{root}data"), bin)
        }
    };
    if target != Target::MacOS {
        entries.push(Entry { path: format!("{root}{START}"), data: how_to_start(target, &def.name, bin.trim_start_matches(&root)).into_bytes(), exec: false });
    }
    entries.push(Entry { path: bin, data: std::fs::read(player).map_err(|e| format!("{}: {e}", player.display()))?, exec: true });
    for (rel, path) in game_files(game_dir)? {
        entries.push(Entry { path: format!("{data}/{rel}"), data: std::fs::read(&path).map_err(|e| e.to_string())?, exec: false });
    }
    if let Some(id) = std::fs::read(game_dir.join(ID_FILE)).ok().and_then(|b| read_id(&b)) {
        entries.push(Entry { path: format!("{data}/{ID_FILE}"), data: id.into_bytes(), exec: false });
    }
    let lic = if target == Target::MacOS { format!("{}.app/Contents/Resources/LICENSES", app_name(&def.name)) } else { format!("{root}LICENSES") };
    entries.push(Entry { path: format!("{lic}/lua.txt"), data: LUA_LICENSE.into(), exec: false });
    entries.push(Entry { path: format!("{lic}/letters.txt"), data: LETTERS_LICENSE.into(), exec: false });
    entries.push(Entry { path: format!("{lic}/runtime.txt"), data: RUNTIME_NOTICE.into(), exec: false });
    for e in &entries {
        check_name(e.path.trim_start_matches(&data).trim_start_matches('/'))?;
    }
    finish(entries, out_dir, &base, target)
}

/// The web player, built from crates/pxs-web (`crates/pxs-web/build-web.sh`): the runtime as WebAssembly, the page and
/// the script that runs it.
const WEB_PLAYER: [(&str, &[u8]); 7] = [
    ("player.js", include_bytes!("../web/player.js")),
    ("glide.js", include_bytes!("../web/glide.js")),
    ("player.css", include_bytes!("../web/player.css")),
    ("pxs-web.js", include_bytes!("../web/pxs-web.js")),
    ("pxs_web.wasm", include_bytes!("../web/pxs_web.wasm")),
    ("pxs_web.simd.wasm", include_bytes!("../web/pxs_web.simd.wasm")),
    ("index.html", include_bytes!("../web/index.html")),
];

/// The line under the picture of a web export: what game.json says the keys do, else what they are in most games.
fn keys_line(def: &pxs_runtime::GameDef) -> String {
    let said = |n: &str| def.controls.get(n).map(|s| s.plain()).filter(|s| !s.is_empty());
    let mut out: Vec<String> = vec![];
    if ["left", "right", "up", "down"].iter().any(|n| said(n).is_some()) {
        out.push("Arrows or WASD move".into());
    }
    for (name, key) in [("action", "Space"), ("back", "Esc"), ("start", "Enter")] {
        out.extend(said(name).map(|s| format!("{key}: {s}")));
    }
    let own = def.controls.keys().filter_map(|n| Some((n.strip_prefix("key:")?, said(n)?)));
    out.extend(own.map(|(k, s)| format!("{}{}: {s}", k.chars().take(1).flat_map(char::to_uppercase).collect::<String>(), k.chars().skip(1).collect::<String>())));
    out.truncate(8);
    let line = match def.touch.as_deref() {
        _ if !out.is_empty() => out.join(" · "),
        Some("tap") => "Played with the mouse or a finger".into(),
        _ => "Arrows or WASD move · Space or Z acts · Esc goes back".into(),
    };
    line.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// What stands beside the game in its archive for whoever gets it.
fn how_to_start(target: Target, title: &str, bin: &str) -> String {
    match target {
        Target::Web => format!("{title}\n\nThis is a web page. It plays from a web address, not by a double click on index.html.\n\n- On itch.io: make a new project, choose HTML as its kind, pack what is in this folder as a ZIP (index.html at the\n  top), upload it, and tick \"This file will be played in the browser\". The pixelart.studio Engine sends it there for\n  you: Share, itch.io.\n- On a website of your own: put the whole folder there and open its index.html.\n- Or press Share in the pixelart.studio Engine: then the game gets its address by itself.\n"),
        Target::WindowsX86_64 => format!("{title}\n\nUnpack the whole folder first, then start {bin} with a double click. It needs nothing else, and no installation.\n\nWindows may say that it does not know the program: \"More info\", then \"Run anyway\".\n"),
        _ => format!("{title}\n\nUnpack the folder, then start \"{bin}\" in it with a double click, or in a terminal with ./{bin}. It needs nothing\nelse, and no installation.\n"),
    }
}

/// A web export: a folder to put on any web server (or a page of one) as it is; open index.html.
fn web_entries(game_dir: &Path, def: &pxs_runtime::GameDef, name: &str) -> Result<Vec<Entry>, String> {
    let root = format!("{name}/");
    let mut entries = vec![];
    for (file, data) in WEB_PLAYER {
        let data = if file == "index.html" {
            let title = def.name.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
            String::from_utf8_lossy(data).replace("{{TITLE}}", &title).replace("{{KEYS}}", &keys_line(def)).into_bytes()
        } else {
            data.to_vec()
        };
        entries.push(Entry { path: format!("{root}{file}"), data, exec: false });
    }
    entries.push(Entry { path: format!("{root}{START}"), data: how_to_start(Target::Web, &def.name, "").into_bytes(), exec: false });
    let mut listed = vec![];
    for (rel, path) in game_files(game_dir)? {
        entries.push(Entry { path: format!("{root}data/{rel}"), data: std::fs::read(&path).map_err(|e| e.to_string())?, exec: false });
        listed.push(rel);
    }
    let mut manifest = serde_json::json!({ "files": listed });
    // (the mark the page keeps the game's save under: two games of one title on one address have a save each)
    if let Some(id) = std::fs::read(game_dir.join(ID_FILE)).ok().and_then(|b| read_id(&b)) {
        manifest["save"] = id.into();
    }
    entries.push(Entry { path: format!("{root}data/manifest.json"), data: serde_json::to_vec(&manifest).unwrap(), exec: false });
    entries.push(Entry { path: format!("{root}LICENSES/lua.txt"), data: LUA_LICENSE.into(), exec: false });
    entries.push(Entry { path: format!("{root}LICENSES/letters.txt"), data: LETTERS_LICENSE.into(), exec: false });
    entries.push(Entry { path: format!("{root}LICENSES/runtime.txt"), data: RUNTIME_NOTICE.into(), exec: false });
    for e in &entries {
        check_name(e.path.trim_start_matches(&root).trim_start_matches("data/"))?;
    }
    Ok(entries)
}

fn finish(entries: Vec<Entry>, out_dir: &Path, base: &str, target: Target) -> Result<Exported, String> {
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let archive = match target {
        Target::LinuxAarch64 | Target::LinuxX86_64 => {
            let p = out_dir.join(format!("{base}.tar.gz"));
            let f = std::fs::File::create(&p).map_err(|e| e.to_string())?;
            let gz = flate2::write::GzEncoder::new(f, flate2::Compression::default());
            let mut t = tar::Builder::new(gz);
            for e in &entries {
                let mut h = tar::Header::new_gnu();
                h.set_size(e.data.len() as u64);
                h.set_mode(if e.exec { 0o755 } else { 0o644 });
                h.set_mtime(0);
                h.set_cksum();
                t.append_data(&mut h, &e.path, &e.data[..]).map_err(|e| e.to_string())?;
            }
            t.into_inner().and_then(|gz| gz.finish()).map_err(|e| e.to_string())?;
            p
        }
        _ => {
            let p = out_dir.join(format!("{base}.zip"));
            let f = std::fs::File::create(&p).map_err(|e| e.to_string())?;
            let mut z = zip::ZipWriter::new(f);
            for e in &entries {
                let o = zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated)
                    .unix_permissions(if e.exec { 0o755 } else { 0o644 });
                z.start_file(e.path.as_str(), o).map_err(|e| e.to_string())?;
                z.write_all(&e.data).map_err(|e| e.to_string())?;
            }
            z.finish().map_err(|e| e.to_string())?;
            p
        }
    };
    Ok(Exported { archive, files: entries.into_iter().map(|e| e.path).collect() })
}

/// A zip of these files, by their names in it.
pub fn zip_of(path: &Path, files: &[(&str, Vec<u8>)]) -> Result<(), String> {
    let mut z = zip::ZipWriter::new(std::fs::File::create(path).map_err(|e| e.to_string())?);
    for (name, data) in files {
        z.start_file(*name, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated)).map_err(|e| e.to_string())?;
        z.write_all(data).map_err(|e| e.to_string())?;
    }
    z.finish().map(|_| ()).map_err(|e| e.to_string())
}

/// Unpacks an export next to itself (for plugins that upload a folder) and gives the folder.
pub fn unpack(archive: &Path, into: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(into).map_err(|e| e.to_string())?;
    let name = archive.file_name().unwrap().to_string_lossy().to_string();
    if name.ends_with(".tar.gz") {
        let f = std::fs::File::open(archive).map_err(|e| e.to_string())?;
        tar::Archive::new(flate2::read::GzDecoder::new(f)).unpack(into).map_err(|e| e.to_string())?;
    } else {
        let f = std::fs::File::open(archive).map_err(|e| e.to_string())?;
        zip::ZipArchive::new(f).and_then(|mut z| z.extract(into)).map_err(|e| e.to_string())?;
    }
    Ok(into.to_path_buf())
}
