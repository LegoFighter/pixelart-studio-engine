use pxs_api::store::{sha256_hex, Manifest};
use pxs_export::{export, plugin, unpack, Target};
use pxs_runtime::sheet::Image;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pxs-export-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn game(dir: &Path) {
    std::fs::create_dir_all(dir.join("atlas")).unwrap();
    std::fs::create_dir_all(dir.join("scripts")).unwrap();
    std::fs::write(dir.join("game.json"), r#"{"name":"Tiny Game","version":"1.2.0","assets":[{"name":"dot","anims":[{"name":"default","image":"atlas/dot.png","meta":"atlas/dot.json"}]}]}"#).unwrap();
    std::fs::write(dir.join("atlas/dot.png"), Image { w: 2, h: 2, rgba: vec![255; 16] }.to_png()).unwrap();
    std::fs::write(dir.join("atlas/dot.json"), r#"{"cell":[2,2]}"#).unwrap();
    std::fs::write(dir.join("scripts/main.lua"), "function init() sprite.new('dot', 1, 1) end").unwrap();
}

fn names(archive: &Path) -> Vec<String> {
    let into = archive.with_extension("x");
    unpack(archive, &into).unwrap();
    let mut out = vec![];
    fn walk(root: &Path, d: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            if e.path().is_dir() {
                walk(root, &e.path(), out)
            } else {
                out.push(e.path().strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"))
            }
        }
    }
    walk(&into, &into, &mut out);
    out.sort();
    out
}

#[test]
fn linux_windows_and_mac_exports_hold_the_player_the_game_and_the_notices() {
    let d = tmp("targets");
    game(&d.join("game"));
    let player = d.join("pxs-player");
    std::fs::write(&player, b"\x7fELF player").unwrap();
    let out = d.join("out");
    let l = export(&d.join("game"), Target::LinuxX86_64, Some(&player), &out).unwrap();
    assert!(l.archive.ends_with("tiny-game-1.2.0-linux-x86_64.tar.gz"));
    assert_eq!(
        names(&l.archive),
        ["tiny-game/HOW TO START.txt", "tiny-game/LICENSES/letters.txt", "tiny-game/LICENSES/lua.txt", "tiny-game/LICENSES/runtime.txt", "tiny-game/data/atlas/dot.json", "tiny-game/data/atlas/dot.png", "tiny-game/data/game.json", "tiny-game/data/scripts/main.lua", "tiny-game/tiny-game"]
    );
    let w = export(&d.join("game"), Target::WindowsX86_64, Some(&player), &out).unwrap();
    assert!(names(&w.archive).contains(&"tiny-game/tiny-game.exe".to_string()));
    let m = export(&d.join("game"), Target::MacOS, Some(&player), &out).unwrap();
    let mac = names(&m.archive);
    assert!(mac.contains(&"Tiny Game.app/Contents/MacOS/pxs-player".to_string()), "{mac:?}");
    assert!(mac.contains(&"Tiny Game.app/Contents/Resources/data/game.json".to_string()));
    assert!(export(&d.join("game"), Target::LinuxAarch64, None, &out).unwrap_err().contains("no player"));
    // the mark its saves go by goes along where the folder has one, and only one that reads as a mark
    for (mark, along) in [("0a1b2c3d", true), ("../../elsewhere", false)] {
        std::fs::write(d.join("game/save.id"), mark).unwrap();
        let l = export(&d.join("game"), Target::LinuxX86_64, Some(&player), &out).unwrap();
        assert_eq!(l.files.contains(&"tiny-game/data/save.id".to_string()), along, "{mark}");
    }
}

// The version is a part of the archive's name and no way out of the export's folder, whatever stands in game.json; an
// ordinary one stands there as it is.
#[test]
fn a_version_stays_in_the_archives_name() {
    let d = tmp("version");
    game(&d.join("game"));
    let out = d.join("out/exports");
    // (the folder the way out would lead through is there)
    std::fs::create_dir_all(out.join("tiny-game-1")).unwrap();
    for (version, name) in [
        ("1.2.0", "tiny-game-1.2.0-web.zip"),
        ("1.0.0-beta+7_a", "tiny-game-1.0.0-beta+7_a-web.zip"),
        ("1/../../../escaped", "tiny-game-1-..-..-..-escaped-web.zip"),
        ("1\\..\\escaped", "tiny-game-1-..-escaped-web.zip"),
        ("C:\n\u{0}x", "tiny-game-C---x-web.zip"),
        ("..", "tiny-game-0-web.zip"),
        ("", "tiny-game-0-web.zip"),
    ] {
        std::fs::write(d.join("game/game.json"), serde_json::json!({"name": "Tiny Game", "version": version}).to_string()).unwrap();
        let e = export(&d.join("game"), Target::Web, None, &out).unwrap();
        assert_eq!(e.archive, out.join(name), "{version:?}");
        assert!(e.archive.is_file(), "{version:?}");
    }
    std::fs::write(d.join("game/game.json"), serde_json::json!({"name": "n".repeat(4000), "version": "1".repeat(4000)}).to_string()).unwrap();
    export(&d.join("game"), Target::Web, None, &out).expect("a long name is cut");
    assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2, "something was written beside the exports");
}

// The name and the version stand in the macOS export's Info.plist as text and write no entry of their own into it; the
// name of the app's folder leads nowhere else.
#[test]
fn a_name_is_text_in_the_mac_exports_plist() {
    let d = tmp("plist");
    game(&d.join("game"));
    let player = d.join("pxs-player");
    std::fs::write(&player, b"player").unwrap();
    let names = [
        ("Tiny Game", "1.2.0", "Tiny Game", "Tiny Game"),
        ("Moon</string><key>Added</key><string>1", "2</string><key>Added</key>", "Moon--string--key-Added--key--string-1", "Moon&lt;/string&gt;&lt;key&gt;Added&lt;/key&gt;&lt;string&gt;1"),
        ("Tom & \"Jerry\"'s\u{1}", "1", "Tom & -Jerry-'s-", "Tom &amp; &quot;Jerry&quot;&apos;s "),
        ("../../up", "1", "-..-up", "../../up"),
        ("..", "1", "Game", ".."),
    ];
    for (name, version, folder, text) in names {
        std::fs::write(d.join("game/game.json"), serde_json::json!({"name": name, "version": version}).to_string()).unwrap();
        let e = export(&d.join("game"), Target::MacOS, Some(&player), &d.join("out")).unwrap();
        assert!(e.files.iter().all(|f| f.starts_with(&format!("{folder}.app/Contents/"))), "{name}: {:?}", e.files);
        let into = d.join("open");
        let _ = std::fs::remove_dir_all(&into);
        unpack(&e.archive, &into).unwrap();
        let plist = std::fs::read_to_string(into.join(format!("{folder}.app/Contents/Info.plist"))).unwrap();
        assert!(plist.contains(&format!("<key>CFBundleName</key><string>{text}</string>")), "{plist}");
        assert_eq!((plist.matches("<key>").count(), plist.contains("<key>Added")), (9, false), "{plist}");
    }
}

#[test]
fn px_files_and_the_engine_folder_never_leave() {
    let d = tmp("px");
    game(&d.join("game"));
    std::fs::write(d.join("game/atlas/secret.px"), "model").unwrap();
    let player = d.join("p");
    std::fs::write(&player, b"x").unwrap();
    let e = export(&d.join("game"), Target::LinuxX86_64, Some(&player), &d.join("out")).err().unwrap();
    assert!(e.contains("never exported"), "{e}");
    assert!(pxs_export::check_name("game/world.px").is_err());
    assert!(pxs_export::check_name("scripts/game/x.lua").is_err());
}

#[test]
fn a_broken_game_is_not_exported() {
    let d = tmp("broken");
    game(&d.join("game"));
    std::fs::write(d.join("game/scripts/main.lua"), "this is not lua (").unwrap();
    let player = d.join("p");
    std::fs::write(&player, b"x").unwrap();
    assert!(export(&d.join("game"), Target::LinuxX86_64, Some(&player), &d.join("out")).is_err());
}

#[test]
fn compiled_models_travel_with_the_game() {
    let d = tmp("models");
    let g = d.join("game");
    game(&g);
    std::fs::create_dir_all(g.join("models")).unwrap();
    let drone = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../pxs-runtime/tests/data/lamp-drone.pxm")).unwrap();
    std::fs::write(g.join("models/drone.pxm"), &drone).unwrap();
    let json = r#"{"name":"Tiny Game","version":"1.2.0","assets":[
        {"name":"dot","anims":[{"name":"default","image":"atlas/dot.png","meta":"atlas/dot.json"}]},
        {"name":"drone","model":"models/drone.pxm"}]}"#;
    std::fs::write(g.join("game.json"), json).unwrap();
    let player = d.join("p");
    std::fs::write(&player, b"x").unwrap();
    let l = export(&g, Target::LinuxX86_64, Some(&player), &d.join("out")).unwrap();
    assert!(names(&l.archive).contains(&"tiny-game/data/models/drone.pxm".to_string()));
    // a model that does not read, with no sheets to fall back on, is a broken game
    std::fs::write(g.join("models/drone.pxm"), b"not a model").unwrap();
    assert!(export(&g, Target::LinuxX86_64, Some(&player), &d.join("out")).unwrap_err().contains("models/drone.pxm"));
}

fn itch() -> (Manifest, Vec<u8>) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/itch-butler");
    let code = std::fs::read(root.join("plugin.lua")).unwrap();
    let mut m: Manifest = serde_json::from_slice(&std::fs::read(root.join("manifest.json")).unwrap()).unwrap();
    m.sha256 = sha256_hex(&code);
    (m, code)
}

#[cfg(unix)]
#[test]
fn the_itch_plugin_pushes_the_export_with_butler() {
    use std::os::unix::fs::PermissionsExt;
    let d = tmp("itch");
    let bin = d.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let rec = d.join("args.txt");
    std::fs::write(bin.join("butler"), format!("#!/bin/sh\necho \"$@\" > {}\necho \"key=$BUTLER_API_KEY home=${{HOME:+set}} secret=$SECRET\" >> {}\necho pushed\n", rec.display(), rec.display())).unwrap();
    std::fs::set_permissions(bin.join("butler"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let (m, code) = itch();
    let export = plugin::ExportInfo { dir: d.join("tiny-game"), archive: d.join("a.tar.gz"), target: "linux-x86_64".into(), name: "Tiny Game".into(), version: "1.2.0".into() };
    std::fs::create_dir_all(&export.dir).unwrap();
    let settings = BTreeMap::from([("target".to_string(), "someone/tiny-game".to_string())]);
    let env = BTreeMap::from([("BUTLER_API_KEY".to_string(), "k123".to_string())]);
    unsafe { std::env::set_var("SECRET", "must-not-pass") };
    let r = plugin::run(&m, &code, &settings, &env, &export, &[bin.clone()]);
    assert!(r.ok, "{:?}", r.log);
    let args = std::fs::read_to_string(&rec).unwrap();
    assert!(args.starts_with(&format!("push {} someone/tiny-game:linux-x86_64 --userversion 1.2.0", export.dir.display())), "{args}");
    assert!(args.contains("key=k123"), "the key the manifest names goes along");
    assert!(args.contains("secret=\n") || args.trim_end().ends_with("secret="), "other environment does not: {args}");
    assert!(r.log.iter().any(|l| l.contains("https://someone.itch.io/tiny-game")));
}

#[test]
fn a_plugin_may_run_only_what_its_manifest_names_and_must_match_its_hash() {
    let d = tmp("perm");
    let (mut m, _) = itch();
    let code = b"plugin.exec('rm', {'-rf', '/'})".to_vec();
    m.sha256 = sha256_hex(&code);
    let export = plugin::ExportInfo { dir: d.clone(), archive: d.join("a"), target: "linux-x86_64".into(), name: "x".into(), version: "1".into() };
    let settings = BTreeMap::from([("target".to_string(), "a/b".to_string())]);
    let r = plugin::run(&m, &code, &settings, &BTreeMap::new(), &export, &[]);
    assert!(!r.ok);
    assert!(r.log.last().unwrap().contains("may not run"), "{:?}", r.log);
    let (m2, _) = itch();
    let r = plugin::run(&m2, b"tampered", &settings, &BTreeMap::new(), &export, &[]);
    assert!(!r.ok && r.log.last().unwrap().contains("hash"));
    let code = b"plugin.write('../../escape.txt', 'x')".to_vec();
    let mut m3 = m2.clone();
    m3.sha256 = sha256_hex(&code);
    let r = plugin::run(&m3, &code, &settings, &BTreeMap::new(), &export, &[]);
    assert!(!r.ok && r.log.last().unwrap().contains("outside"));
    let r = plugin::run(&m2, &itch().1, &BTreeMap::new(), &BTreeMap::new(), &export, &[]);
    assert!(!r.ok && r.log.last().unwrap().contains("must be set"), "{:?}", r.log);
}

// The web export is a folder for any web server: the page, the player (the runtime as WebAssembly), the game's files
// under data/ with a list of them, the notices.
#[test]
fn a_web_export_holds_the_page_the_player_and_the_game() {
    let dir = tmp("web-game");
    game(&dir);
    let out = tmp("web-out");
    let e = export(&dir, Target::Web, None, &out).unwrap();
    let files = names(&e.archive);
    for want in ["index.html", "player.js", "glide.js", "pxs-web.js", "pxs_web.wasm", "pxs_web.simd.wasm", "data/game.json", "data/manifest.json", "LICENSES/lua.txt", "LICENSES/letters.txt"] {
        assert!(files.iter().any(|f| f.ends_with(want)), "{want} missing: {files:?}");
    }
    assert!(!files.iter().any(|f| f.ends_with(".px")));
}

/// Two games of one title on one address must not share a save: the page is told the game's own mark, the one the
/// desktop player keeps its save under. A folder without a mark says none, and the page goes by its address.
#[test]
fn a_web_export_names_the_mark_its_save_is_kept_under() {
    let of = |dir: &Path, out: &str| {
        let e = export(dir, Target::Web, None, &tmp(out)).unwrap();
        let mut z = zip::ZipArchive::new(std::fs::File::open(&e.archive).unwrap()).unwrap();
        let at = z.file_names().find(|n| n.ends_with("data/manifest.json")).unwrap().to_string();
        let list: serde_json::Value = serde_json::from_reader(z.by_name(&at).unwrap()).unwrap();
        assert!(list["files"].as_array().unwrap().iter().all(|f| f != "save.id"), "{list}");
        list["save"].as_str().map(String::from)
    };
    let (one, two, none) = (tmp("save-one"), tmp("save-two"), tmp("save-none"));
    for d in [&one, &two, &none] {
        game(d);
    }
    let (a, b) = (pxs_runtime::saves::id("project 1"), pxs_runtime::saves::id("project 2"));
    std::fs::write(one.join(pxs_runtime::saves::ID_FILE), &a).unwrap();
    std::fs::write(two.join(pxs_runtime::saves::ID_FILE), &b).unwrap();
    assert_ne!(a, b);
    assert_eq!((of(&one, "save-one-out"), of(&two, "save-two-out"), of(&none, "save-none-out")), (Some(a), Some(b), None));
}

/// What the game's Lua reads (`data/`, the story) goes into every export; what maker and agent agreed on (`design/`)
/// stays with the maker.
#[test]
fn the_story_travels_and_the_design_stays() {
    let d = tmp("story");
    let g = d.join("game");
    game(&g);
    for (at, text) in [("data/story.json", r#"{"characters":[{"id":"runa","name":"Runa"}]}"#), ("design/art.json", r#"{"mood":"fog"}"#), ("design/mechanic.json", r#"{"win":"all bells ring"}"#)] {
        std::fs::create_dir_all(g.join(at).parent().unwrap()).unwrap();
        std::fs::write(g.join(at), text).unwrap();
    }
    let player = d.join("p");
    std::fs::write(&player, b"x").unwrap();
    for target in [Target::LinuxX86_64, Target::Web] {
        let l = export(&g, target, Some(&player), &d.join("out")).unwrap();
        let all = names(&l.archive);
        assert!(all.iter().any(|n| n.ends_with("data/data/story.json")), "{all:?}");
        assert!(!all.iter().any(|n| n.contains("design") || n.contains("mechanic")), "{all:?}");
    }
}
