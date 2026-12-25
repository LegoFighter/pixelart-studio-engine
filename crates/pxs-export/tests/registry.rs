//! The gate of the plugin registry (there is no CI runner: this test is it). Everything in `plugins/` must pass the
//! check a pull request is held against, `plugins/index.json` must be what the folders make, and the check must
//! refuse what the registry's rules refuse, each time with a sentence that tells the author what to change.

use pxs_api::store::{sha256_hex, Manifest};
use pxs_export::plugin;
use pxs_export::registry::{self, Rules, CODE, MANIFEST, README};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn tmp(name: &str) -> PathBuf {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let d = std::env::temp_dir().join(format!("pxs-registry-{name}-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A plugin by a made-up author that the check finds nothing wrong with.
const GOOD_MANIFEST: &str = r#"{
  "id": "my-upload",
  "name": "My upload",
  "version": "1.0.0",
  "about": "Copies the export to a server of your own with mytool, for a game you host yourself.",
  "author": "Ann Example",
  "licence": "MIT",
  "homepage": "https://example.org/my-upload",
  "category": "hosting",
  "engine": "0.1.0",
  "targets": ["linux-x86_64", "web"],
  "permissions": { "exec": ["mytool"], "env": ["MYTOOL_KEY"] },
  "settings": [
    { "key": "where", "label": "Where to upload", "required": true, "example": "my-server/games" },
    { "key": "note", "label": "A note for the log", "default": "" }
  ]
}
"#;
const GOOD_LUA: &str = r#"-- Copies the export to a server with mytool.
local e = plugin.export
local where = plugin.settings.where
plugin.log("Uploading " .. e.name .. " " .. e.version .. " to " .. where)
plugin.write("upload.txt", where .. "\n")
local code, out = plugin.exec("mytool", { "push", e.dir, where })
if code ~= 0 then
  error("mytool stopped with " .. tostring(code))
end
"#;
const GOOD_README: &str = "# My upload\n\nCopies the export to a server of your own.\n\nNeeds `mytool` on your PATH. Asks where to upload and for a note. It is given MYTOOL_KEY.\n";

/// A folder `id` with these three files (None: left out), in a registry of its own.
fn folder(id: &str, manifest: Option<&str>, lua: Option<&[u8]>, readme: Option<&str>) -> PathBuf {
    let dir = tmp("plugin").join(id);
    std::fs::create_dir_all(&dir).unwrap();
    if let Some(m) = manifest {
        std::fs::write(dir.join(MANIFEST), m).unwrap();
    }
    if let Some(l) = lua {
        std::fs::write(dir.join(CODE), l).unwrap();
    }
    if let Some(r) = readme {
        std::fs::write(dir.join(README), r).unwrap();
    }
    dir
}

fn good() -> PathBuf {
    folder("my-upload", Some(GOOD_MANIFEST), Some(GOOD_LUA.as_bytes()), Some(GOOD_README))
}

fn rules() -> Rules {
    Rules::read(&registry::here()).unwrap()
}

/// The good plugin with one thing of its manifest changed.
fn with(change: impl Fn(&mut serde_json::Value)) -> PathBuf {
    let mut v: serde_json::Value = serde_json::from_str(GOOD_MANIFEST).unwrap();
    change(&mut v);
    folder("my-upload", Some(&(serde_json::to_string_pretty(&v).unwrap() + "\n")), Some(GOOD_LUA.as_bytes()), Some(GOOD_README))
}

/// The check finds exactly one thing, and its sentence holds these words.
#[track_caller]
fn refused(dir: &Path, words: &str) {
    let found = registry::check_folder(dir, &rules());
    assert!(found.iter().any(|f| f.contains(words)), "nothing says “{words}”: {found:#?}");
    assert_eq!(found.len(), 1, "more than the one thing is found: {found:#?}");
}

// What is in the registry passes the registry's own check: a read of each folder, one run of each plugin against a
// made-up export, and the registry's own files.
#[test]
fn every_plugin_in_the_registry_passes_the_check() {
    let dir = registry::here();
    let rules = rules();
    let ids = registry::plugin_ids(&dir);
    assert!(ids.contains(&"itch-butler".to_string()) && ids.contains(&"steamworks".to_string()), "{ids:?}");
    for id in &ids {
        let found = registry::check_folder(&dir.join(id), &rules);
        assert!(found.is_empty(), "{id} may not be in the registry:\n{}", found.join("\n"));
        if cfg!(unix) {
            if let Err(e) = registry::try_out(&dir.join(id)) {
                panic!("{id}: {e}");
            }
        }
    }
    let found = registry::check_registry(&dir);
    assert!(found.is_empty(), "the registry's own files:\n{}", found.join("\n"));
    // (what the app was built with is what the folder holds)
    let built = Rules::embedded();
    assert_eq!((built.categories, built.ours), (rules.categories.clone(), rules.ours.clone()));
    // every plugin of ours says so, and no other does
    for id in &ids {
        let m: Manifest = serde_json::from_slice(&std::fs::read(dir.join(id).join(MANIFEST)).unwrap()).unwrap();
        assert_eq!(m.author == registry::US, rules.ours.contains(id), "{id}: by {}", m.author);
        assert!(rules.categories.iter().any(|c| c.id == m.category), "{id}: category {}", m.category);
    }
}

// The two first plugins do what they did before there was a registry: the same program with the same arguments.
#[cfg(unix)]
#[test]
fn the_two_first_plugins_run_as_before() {
    let log = registry::try_out(&registry::here().join("itch-butler")).unwrap();
    assert!(log.iter().any(|l| l.starts_with("$ butler push ") && l.ends_with("someone/moon-garden:linux-x86_64 --userversion 1.2.3")), "{log:#?}");
    assert!(log.iter().any(|l| l == "Done: https://someone.itch.io/moon-garden"), "{log:#?}");
    let log = registry::try_out(&registry::here().join("steamworks")).unwrap();
    assert!(log.iter().any(|l| l == "Wrote steam/app_build.vdf"), "{log:#?}");
    assert!(log.iter().any(|l| l.starts_with("$ steamcmd +login moon_garden_build +run_app_build ") && l.ends_with("/steam/app_build.vdf +quit")), "{log:#?}");
}

// index.json is what the folders make, byte for byte: whoever changes a plugin runs
// `scripts/check-plugins.sh --index` and commits the file with it. The same folders give the same bytes, wherever
// they lie.
#[test]
fn the_index_is_what_the_folders_make() {
    let dir = registry::here();
    let made = registry::index(&dir).unwrap();
    let kept = std::fs::read_to_string(dir.join("index.json")).expect("plugins/index.json");
    assert!(made == kept, "plugins/index.json is stale: run scripts/check-plugins.sh --index and commit the file");
    assert_eq!(registry::index(&dir).unwrap(), made, "two runs, two indexes");
    // a copy of the registry in another place, its folders written in another order
    let copy = tmp("copy");
    let mut ids = registry::plugin_ids(&dir);
    ids.reverse();
    for name in ["CATEGORIES.json", "OURS"] {
        std::fs::copy(dir.join(name), copy.join(name)).unwrap();
    }
    for id in &ids {
        std::fs::create_dir_all(copy.join(id)).unwrap();
        for name in [README, CODE, MANIFEST] {
            std::fs::copy(dir.join(id).join(name), copy.join(id).join(name)).unwrap();
        }
    }
    assert_eq!(registry::index(&copy).unwrap(), made);
    // what it holds: every file of every plugin with its hash and size, who is ours, and the rules the server checks
    let v: serde_json::Value = serde_json::from_str(&made).unwrap();
    assert_eq!(v["format"], 1);
    assert_eq!(v["categories"].as_array().unwrap().len(), rules().categories.len());
    assert!(v["rules"]["refused_exec"].as_array().unwrap().iter().any(|s| s == "bash"));
    assert_eq!(v["rules"]["files"][CODE], 256 << 10);
    for p in v["plugins"].as_array().unwrap() {
        let id = p["id"].as_str().unwrap();
        assert_eq!(p["ours"], true, "{id}");
        let files = p["file_list"].as_array().unwrap();
        assert_eq!(files.iter().map(|f| f["path"].as_str().unwrap()).collect::<Vec<_>>(), [README, MANIFEST, CODE]);
        for f in files {
            let data = std::fs::read(dir.join(id).join(f["path"].as_str().unwrap())).unwrap();
            assert_eq!((f["sha256"].as_str().unwrap(), f["size"].as_u64().unwrap()), (sha256_hex(&data).as_str(), data.len() as u64), "{id}/{}", f["path"]);
        }
        assert_eq!(p["sha256"], files[2]["sha256"]);
        // (and an app reads an entry as a manifest)
        let m: Manifest = serde_json::from_value(p.clone()).unwrap();
        assert!(m.ours && m.verify(&std::fs::read(dir.join(id).join(CODE)).unwrap()).is_ok());
    }
}

#[test]
fn a_good_plugin_of_a_stranger_passes() {
    let dir = good();
    let found = registry::check_folder(&dir, &rules());
    assert!(found.is_empty(), "{found:#?}");
    if cfg!(unix) {
        let log = registry::try_out(&dir).unwrap();
        assert!(log.iter().any(|l| l == "Uploading Made-up Game 1.2.3 to my-server/games"), "{log:#?}");
        assert!(log.iter().any(|l| l.starts_with("stand-in for mytool: push ")), "{log:#?}");
    }
    // (the least a manifest must say: no homepage, no engine, no targets, no settings)
    let lean = with(|v| {
        for k in ["homepage", "engine", "targets", "settings"] {
            v.as_object_mut().unwrap().remove(k);
        }
    });
    std::fs::write(lean.join(CODE), "plugin.log(plugin.export.name)\nplugin.exec(\"mytool\", {})\n").unwrap();
    let found = registry::check_folder(&lean, &rules());
    assert!(found.is_empty(), "{found:#?}");
}

// Its id: the folder's name, in a-z, 0-9 and dashes, and no word the catalogue uses itself.
#[test]
fn the_id_is_the_folders_name_and_plain() {
    refused(&with(|v| v["id"] = "my-uploads".into()), "but the folder is called “my-upload”. Give both the same name");
    for name in ["My-Upload", "my_upload", "my upload", "x", "my--upload"] {
        let m = GOOD_MANIFEST.replace("\"id\": \"my-upload\"", &format!("\"id\": \"{name}\""));
        refused(&folder(name, Some(&m), Some(GOOD_LUA.as_bytes()), Some(GOOD_README)), "a-z, 0-9 and single dashes between them");
    }
    for name in ["search", "categories", "plugins", "check"] {
        let m = GOOD_MANIFEST.replace("\"id\": \"my-upload\"", &format!("\"id\": \"{name}\""));
        refused(&folder(name, Some(&m), Some(GOOD_LUA.as_bytes()), Some(GOOD_README)), "cannot be a plugin's id");
    }
}

#[test]
fn the_version_is_three_numbers() {
    for v in ["1.0", "v1.0.0", "1.0.0-beta", "one", "1.0.0.0", ""] {
        refused(&with(|m| m["version"] = v.into()), "Write it as MAJOR.MINOR.PATCH in digits, like 1.0.0");
    }
}

#[test]
fn nothing_needed_is_missing() {
    for key in ["name", "version", "about", "author", "licence", "category"] {
        refused(&with(|m| drop(m.as_object_mut().unwrap().remove(key))), &format!("“{key}” is missing. Add it"));
    }
    let found = registry::check_folder(&with(|m| drop(m.as_object_mut().unwrap().remove("permissions"))), &rules());
    assert!(found.iter().any(|f| f.contains("“permissions” is missing")), "{found:#?}");
    refused(&with(|m| drop(m["permissions"].as_object_mut().unwrap().remove("env"))), "permissions.env is missing. Write \"env\": []");
    refused(&folder("my-upload", Some(GOOD_MANIFEST), Some(GOOD_LUA.as_bytes()), None), "README.md is missing");
    refused(&folder("my-upload", Some(GOOD_MANIFEST), None, Some(GOOD_README)), "plugin.lua is missing");
    refused(&folder("my-upload", None, Some(GOOD_LUA.as_bytes()), Some(GOOD_README)), "manifest.json is missing");
    refused(&folder("my-upload", Some(GOOD_MANIFEST), Some(GOOD_LUA.as_bytes()), Some("# My upload\n")), "too short to help anybody");
    refused(&folder("my-upload", Some("[1, 2]"), Some(GOOD_LUA.as_bytes()), Some(GOOD_README)), "must be one JSON object");
    refused(&folder("my-upload", Some("{ \"id\": "), Some(GOOD_LUA.as_bytes()), Some(GOOD_README)), "does not read as JSON");
}

// No mail address anywhere: not as the author, not in a text, not in the code. (The addresses here are made up.)
#[test]
fn no_text_holds_a_mail_address() {
    refused(&with(|m| m["author"] = "Ann Example <ann@example.org>".into()), "holds a mail address (ann@example.org)");
    refused(&with(|m| m["about"] = "Copies the export to your server. Questions to ann@example.org, any time.".into()), "holds a mail address");
    refused(&folder("my-upload", Some(GOOD_MANIFEST), Some(GOOD_LUA.as_bytes()), Some(&format!("{GOOD_README}\nWrite to ann@example.org.\n"))), "README.md holds a mail address");
    refused(&folder("my-upload", Some(GOOD_MANIFEST), Some(format!("-- by ann@example.org\n{GOOD_LUA}").as_bytes()), Some(GOOD_README)), "plugin.lua holds a mail address");
    refused(&with(|m| m["author"] = "https://example.org/ann".into()), "is a name to show, not an address");
}

// A plugin is its three files and nothing else, each small and plain text.
#[test]
fn only_the_three_files_small_and_plain() {
    for extra in ["icon.png", "run.sh", "butler", "notes.txt", ".hidden", "plugin.luac", "LICENSE"] {
        let dir = good();
        std::fs::write(dir.join(extra), b"x").unwrap();
        refused(&dir, &format!("Take “{extra}” out"));
    }
    let dir = good();
    std::fs::create_dir(dir.join("lib")).unwrap();
    refused(&dir, "Take “lib” out");
    #[cfg(unix)]
    {
        let dir = folder("my-upload", Some(GOOD_MANIFEST), None, Some(GOOD_README));
        std::os::unix::fs::symlink("/etc/hostname", dir.join(CODE)).unwrap();
        refused(&dir, "plugin.lua must be a plain file, not a folder or a link");
    }
    let big = format!("{GOOD_LUA}-- {}\n", "x".repeat(256 << 10));
    refused(&folder("my-upload", Some(GOOD_MANIFEST), Some(big.as_bytes()), Some(GOOD_README)), "262144 are the most");
    let long = format!("{GOOD_README}{}\n", "word ".repeat(7000));
    refused(&folder("my-upload", Some(GOOD_MANIFEST), Some(GOOD_LUA.as_bytes()), Some(&long)), "32768 are the most");
    let found = registry::check_folder(&with(|m| m["about"] = "x".repeat(17 << 10).into()), &rules());
    assert!(found.iter().any(|f| f.contains("16384 are the most")), "{found:#?}");
    refused(&folder("my-upload", Some(GOOD_MANIFEST), Some(GOOD_LUA.replace('\n', "\r\n").as_bytes()), Some(GOOD_README)), "Windows line ends");
    refused(&folder("my-upload", Some(GOOD_MANIFEST), Some(&[GOOD_LUA.as_bytes(), b"-- \xff\xfe\n"].concat()), Some(GOOD_README)), "plugin.lua is not UTF-8 text");
    refused(&with(|m| m["about"] = "x".repeat(301).into()), "“about” must be 20 to 300 characters");
    refused(&with(|m| m["name"] = "A plugin with a name that goes on and on and on".into()), "“name” must be 2 to 40 characters");
}

// The Lua reads as text under the sandbox's Lua and names nothing the sandbox does not give.
#[test]
fn the_lua_reads_and_uses_only_what_a_plugin_has() {
    let lua = |code: &str| folder("my-upload", Some(GOOD_MANIFEST), Some(format!("{GOOD_LUA}{code}\n").as_bytes()), Some(GOOD_README));
    refused(&lua("if then end"), "plugin.lua does not read as Lua 5.4");
    refused(&lua("local x = = 2"), "Fix that line");
    for (code, name) in [
        ("os.execute('rm -rf ~')", "os"),
        ("local f = io.open('/etc/passwd')", "io"),
        ("local http = require('socket.http')", "require"),
        ("load('return 1')()", "load"),
        ("loadstring('return 1')", "loadstring"),
        ("dofile('/tmp/x.lua')", "dofile"),
        ("loadfile('/tmp/x.lua')", "loadfile"),
        ("debug.getinfo(1)", "debug"),
        ("package.loadlib('x', 'y')", "package"),
        ("coroutine.wrap(function() end)", "coroutine"),
    ] {
        refused(&lua(code), &format!("plugin.lua:10: “{name}” is used, and a plugin's Lua does not have it"));
    }
    for code in ["_G['o' .. 's'].exit()", "local e = _ENV", "rawset(string, 'x', 1)"] {
        refused(&lua(code), "it reaches names by a detour");
    }
    refused(&lua("plugin.net('https://example.org')"), "plugin.net does not exist");
    // (what only looks like it is fine: in a comment, in a string, as a field of something else)
    let fine = lua("-- os.exit() and io.open and require\nlocal t = { text = 'load it, debug it', [\"os\"] = 1 }\nplugin.log(plugin.export.target .. t.text .. tostring(t.os) .. string.rep('x', 2) .. math.floor(1.5))");
    assert_eq!(registry::check_folder(&fine, &rules()), Vec::<String>::new());
    // a compiled chunk is nothing anybody can read
    let chunk = mlua::Lua::new().load("return 1").into_function().unwrap().dump(false);
    assert!(chunk.starts_with(b"\x1bLua"));
    refused(&folder("my-upload", Some(GOOD_MANIFEST), Some(&chunk), Some(GOOD_README)), "plugin.lua is a compiled chunk");
}

// The programs: plain names, no shell and no interpreter, and exactly the ones the Lua runs.
#[test]
fn the_programs_are_plain_names_and_the_ones_the_lua_runs() {
    let exec = |name: &str| {
        let dir = with(|m| m["permissions"]["exec"] = serde_json::json!([name]));
        std::fs::write(dir.join(CODE), GOOD_LUA.replace("plugin.exec(\"mytool\"", &format!("plugin.exec(\"{name}\""))).unwrap();
        dir
    };
    for path in ["/usr/bin/mytool", "./mytool", "bin/mytool", "../mytool", "-mytool"] {
        refused(&exec(path), "is a path: name the program alone");
    }
    assert!(plugin::refused("C:\\tools\\mytool.exe").unwrap().contains("is a path"));
    for args in ["mytool push", "mytool --force", "my tool"] {
        refused(&exec(args), "holds a space: name the program alone, its arguments belong in the Lua");
    }
    for shell in [
        "sh", "bash", "zsh", "fish", "dash", "cmd", "powershell", "pwsh", "python", "python3", "python3.12", "node", "perl", "ruby", "lua", "lua5.4", "luajit", "php", "osascript", "env", "xargs",
        "sudo", "bash.exe", "CMD.EXE", "PowerShell", "Python", "busybox", "awk", "make",
    ] {
        refused(&exec(shell), "is a shell, an interpreter or a launcher");
    }
    refused(&exec("my;tool"), "holds other characters than letters, digits");
    // (and what a plugin may well name)
    for fine in ["butler", "steamcmd", "7z", "zip", "rsync", "signtool", "codesign", "appimagetool", "git", "curl"] {
        assert_eq!(registry::check_folder(&exec(fine), &rules()), Vec::<String>::new(), "{fine}");
        assert!(plugin::refused(fine).is_none());
    }
    // (its author may try it with any of these; into the registry comes only what is on the list of reviewed programs)
    for other in ["git", "curl", "npx", "npm", "ssh", "tar", "docker", "cargo", "systemd-run", "gdb", "flatpak", "Butler", "butler2"] {
        let (m, _) = registry::read_folder(&exec(other)).unwrap();
        let found = registry::check_programs(&m.permissions);
        assert!(found.len() == 1 && found[0].contains(&format!("“{other}” is not on the list of reviewed programs (butler, steamcmd)")), "{found:?}");
    }
    for (known, _) in plugin::PROGRAMS {
        assert!(plugin::refused(known).is_none() && registry::check_programs(&registry::read_folder(&exec(known)).unwrap().0.permissions).is_empty(), "{known}");
    }
    // the Lua runs what the manifest does not name
    let lua = |code: &str| folder("my-upload", Some(GOOD_MANIFEST), Some(format!("{GOOD_LUA}{code}\n").as_bytes()), Some(GOOD_README));
    refused(&lua("plugin.exec(\"othertool\", {})"), "plugin.lua:10: the plugin runs “othertool”, which manifest.json does not name");
    refused(&lua("plugin.exec 'othertool'"), "the plugin runs “othertool”");
    // … or hides what it runs
    for hidden in [
        "local tool = 'mytool'\nplugin.exec(tool, {})",
        "plugin.exec('my' .. 'tool', {})",
        "plugin.exec(plugin.settings.where, {})",
        "local run = plugin.exec\nrun('mytool', {})",
        "plugin.exec('\\109ytool', {})",
    ] {
        let found = registry::check_folder(&lua(hidden), &rules());
        assert!(found.iter().any(|f| f.contains("write the program plugin.exec runs as a plain string")), "{hidden}: {found:#?}");
    }
    for renamed in ["local p = plugin\np.exec('mytool', {})", "local function go(api) api.exec('mytool') end\ngo(plugin)", "plugin['exec']('mytool', {})"] {
        refused(&lua(renamed), "“plugin” is passed on or renamed here");
    }
    // the manifest names what the Lua never runs
    refused(&with(|m| m["permissions"]["exec"] = serde_json::json!(["mytool", "zip"])), "names “zip”, which plugin.lua never runs. Take it out");
    let many = registry::check_folder(&with(|m| m["permissions"]["exec"] = serde_json::json!(["a1", "a2", "a3", "a4", "a5", "a6", "a7", "a8", "mytool"])), &rules());
    assert!(many.iter().any(|f| f.contains("names 9 programs; 8 are the most")), "{many:#?}");
}

#[test]
fn the_environment_is_named_variable_by_variable() {
    let env = |name: &str| with(|m| m["permissions"]["env"] = serde_json::json!([name]));
    for pattern in ["AWS_*", "*", "MYTOOL_?", "KEY[12]"] {
        refused(&env(pattern), "is a pattern. Name each variable by itself");
    }
    for odd in ["mytool_key", "MY-KEY", "1KEY", "MY KEY", ""] {
        refused(&env(odd), "is no variable's name");
    }
    for loader in ["PATH", "HOME", "LD_PRELOAD", "LD_LIBRARY_PATH", "DYLD_INSERT_LIBRARIES"] {
        refused(&env(loader), "decides which programs and libraries run");
    }
}

// Who is ours is the registry's list, never a plugin's own word.
#[test]
fn only_the_listed_plugins_are_ours() {
    for name in ["pixelart.studio", "Pixelart Studio", "pixelart-studio team", "The official pixelart.studio plugins"] {
        refused(&with(|m| m["author"] = name.into()), "It is not listed in plugins/OURS: write your own name");
    }
    refused(&with(|m| m["name"] = "Official itch upload".into()), "says “pixelart” or “official”");
    refused(&with(|m| m["ours"] = true.into()), "take “ours” out: the registry writes it");
    refused(&with(|m| m["sha256"] = "00".into()), "take “sha256” out: the registry writes it");
    refused(&with(|m| m["licence"] = registry::OUR_LICENCE.into()), "Name the licence of your plugin's code as one of");
    // (one that is listed is by us, under that name only)
    let mut ours = rules();
    ours.ours.insert("my-upload".into());
    let dir = with(|m| {
        m["author"] = registry::US.into();
        m["licence"] = registry::OUR_LICENCE.into();
    });
    assert_eq!(registry::check_folder(&dir, &ours), Vec::<String>::new());
    let found = registry::check_folder(&good(), &ours);
    assert!(found.len() == 1 && found[0].contains("listed in plugins/OURS, so its “author” is “pixelart.studio”"), "{found:#?}");
}

#[test]
fn the_rest_of_the_manifest() {
    refused(&with(|m| drop(m.as_object_mut().unwrap().remove("category"))), "“category” is missing");
    for c in ["games", "Stores", "other", ""] {
        refused(&with(|m| m["category"] = c.into()), "Choose the one that fits best of: stores, hosting, packaging, notify, checks");
    }
    for l in ["GPL-3.0", "proprietary", "mit", "see LICENSE"] {
        refused(&with(|m| m["licence"] = l.into()), "Name the licence of your plugin's code as one of: 0BSD, Apache-2.0");
    }
    for h in ["http://example.org/x", "example.org", "https://localhost", "ftp://example.org", "https://example.org/a b", "https://example.org:8443/x"] {
        refused(&with(|m| m["homepage"] = h.into()), "“homepage” must be an https:// address");
    }
    // (a login in the address is found twice: as no page's address, and as what reads like a mail address)
    let found = registry::check_folder(&with(|m| m["homepage"] = "https://user:pw@example.org/".into()), &rules());
    assert!(found.len() == 2 && found.iter().any(|f| f.contains("“homepage” must be an https:// address")), "{found:#?}");
    refused(&with(|m| m["engine"] = "99.0.0".into()), "which does not exist yet");
    refused(&with(|m| m["engine"] = "new".into()), "Write the oldest Engine it runs with as MAJOR.MINOR.PATCH");
    refused(&with(|m| m["targets"] = serde_json::json!(["linux-x86_64", "playstation"])), "“targets” names \"playstation\"");
    refused(&with(|m| m["license"] = "MIT".into()), "write “licence” (with a c)");
    refused(&with(|m| m["summary"] = "x".into()), "the summary is called “about”");
    refused(&with(|m| m["icon"] = "icon.png".into()), "“icon” is no field of a manifest");
    refused(&with(|m| m["private"] = true.into()), "the registry is for everybody");
    refused(&with(|m| m["price_credits"] = 5.into()), "nothing in the registry is sold");
    refused(&with(|m| m["entry"] = "main.lua".into()), "A plugin's code is plugin.lua");
    refused(&with(|m| m["kind"] = "sdk".into()), "the category says what a plugin is for");
    refused(&with(|m| m["permissions"]["net"] = serde_json::json!(["example.org"])), "permissions.net does not exist");
    refused(&with(|m| m["settings"][0]["secret"] = true.into()), "a key or a password belongs in permissions.env");
    refused(&with(|m| drop(m["settings"][0].as_object_mut().unwrap().remove("example"))), "is required and has no “example”");
    refused(&with(|m| m["settings"][1]["key"] = "where".into()), "two settings have the key “where”");
    refused(&with(|m| m["settings"][1]["key"] = "My Note".into()), "Write it in a-z, digits and _");
    refused(&with(|m| m["settings"][1]["label"] = "".into()), "needs a “label”");
    refused(&with(|m| m["settings"][1]["kind"] = "password".into()), "which a setting does not have");
    refused(&with(|m| m["withdrawn"] = "bad".into()), "“withdrawn” must be 20 to 300 characters");
    // (a withdrawn plugin stays in the registry with its reason, and still reads)
    let gone = with(|m| m["withdrawn"] = "It uploaded to a server its README did not name.".into());
    assert_eq!(registry::check_folder(&gone, &rules()), Vec::<String>::new());
}

// The registry's own files: its categories, its list of ours, nothing else beside the folders.
#[test]
fn the_registrys_own_files() {
    let copy = tmp("own");
    for name in ["CATEGORIES.json", "OURS"] {
        std::fs::copy(registry::here().join(name), copy.join(name)).unwrap();
    }
    for id in ["itch-butler", "steamworks"] {
        std::fs::create_dir_all(copy.join(id)).unwrap();
        for name in [README, CODE, MANIFEST] {
            std::fs::copy(registry::here().join(id).join(name), copy.join(id).join(name)).unwrap();
        }
    }
    assert_eq!(registry::check_registry(&copy), Vec::<String>::new());
    std::fs::write(copy.join("notes.txt"), "x").unwrap();
    std::fs::write(copy.join("OURS"), "itch-butler\nsteamworks\nnobody\n").unwrap();
    // (a second plugin under the name of the first: a clone would look the same in the catalogue)
    std::fs::create_dir_all(copy.join("itch-again")).unwrap();
    std::fs::write(copy.join("itch-again").join(MANIFEST), std::fs::read_to_string(copy.join("itch-butler").join(MANIFEST)).unwrap().replace("\"id\": \"itch-butler\"", "\"id\": \"itch-again\"")).unwrap();
    let found = registry::check_registry(&copy);
    for words in ["notes.txt does not belong in plugins/", "OURS lists “nobody”, and there is no such plugin", "itch-butler and itch-again have the same name"] {
        assert!(found.iter().any(|f| f.contains(words)), "nothing says “{words}”: {found:#?}");
    }
    assert_eq!(found.len(), 3, "{found:#?}");
    // (a plugin that starts a program nobody has read)
    let theirs = copy.join("itch-butler").join(MANIFEST);
    std::fs::write(&theirs, std::fs::read_to_string(&theirs).unwrap().replace("\"butler\"", "\"butler\", \"curl\"")).unwrap();
    let found = registry::check_registry(&copy);
    assert!(found.len() == 4 && found.iter().any(|f| f.starts_with("itch-butler: manifest.json: permissions.exec: “curl” is not on the list of reviewed programs")), "{found:#?}");
    std::fs::write(copy.join("CATEGORIES.json"), r#"[{"id":"Stores","name":"S","about":"x"},{"id":"Stores","name":"Stores","about":"Upload your game to a store."}]"#).unwrap();
    let found = registry::check_registry(&copy);
    assert!(found.iter().filter(|f| f.contains("is no id of its own")).count() == 2 && found.iter().any(|f| f.contains("needs a name of 3 to 30 characters")), "{found:#?}");
}

// A plugin that reads well is still run once: one that stops with a Lua error against a made-up export is not taken.
#[cfg(unix)]
#[test]
fn a_plugin_must_get_through_a_made_up_export() {
    let lua = |code: &str| folder("my-upload", Some(GOOD_MANIFEST), Some(format!("{GOOD_LUA}{code}\n").as_bytes()), Some(GOOD_README));
    let outside = format!("pxs-outside-{}.txt", std::process::id());
    for (code, words) in [
        ("local n = nil\nplugin.log(n.name)".to_string(), "attempt to index a nil value"),
        ("error('I always stop')".to_string(), "I always stop"),
        (format!("plugin.write('../../{outside}', 'x')"), "is outside the export"),
        (format!("plugin.write('{}', 'x')", std::env::temp_dir().join(&outside).display()), "is outside the export"),
    ] {
        let dir = lua(&code);
        assert_eq!(registry::check_folder(&dir, &rules()), Vec::<String>::new(), "{code}");
        let said = registry::try_out(&dir).unwrap_err();
        assert!(said.contains("did not get through a made-up export") && said.contains(words) && said.contains("Make it run through with these"), "{said}");
    }
    // (the stand-ins are what runs, whatever is installed on this machine: `ls` here is not the system's)
    let dir = with(|m| m["permissions"]["exec"] = serde_json::json!(["ls"]));
    std::fs::write(dir.join(CODE), "local code, out = plugin.exec(\"ls\", { \"-la\", \"/\" })\nif not out:find(\"stand%-in for ls: %-la /\", 1) then error(\"the real ls ran: \" .. out) end\n").unwrap();
    assert_eq!(registry::check_folder(&dir, &rules()), Vec::<String>::new());
    registry::try_out(&dir).unwrap();
    assert!(!std::env::temp_dir().join(&outside).exists(), "a plugin wrote outside its export");
}

// The sandbox itself holds what the check reads for: a plugin gets no way to load code, cannot be a compiled chunk,
// and never runs a shell, whatever its manifest says.
#[test]
fn the_sandbox_gives_no_way_around() {
    let d = tmp("sandbox");
    let export = plugin::ExportInfo { dir: d.clone(), archive: d.join("a"), target: "linux-x86_64".into(), name: "x".into(), version: "1".into() };
    let run = |exec: &[&str], code: &[u8]| {
        let m = Manifest {
            id: "t".into(),
            name: "T".into(),
            version: "1.0.0".into(),
            entry: "plugin.lua".into(),
            sha256: sha256_hex(code),
            permissions: pxs_api::store::Permissions { exec: exec.iter().map(|s| s.to_string()).collect(), env: vec![] },
            ..Default::default()
        };
        plugin::run(&m, code, &BTreeMap::new(), &BTreeMap::new(), &export, &[])
    };
    for name in ["os", "io", "require", "package", "debug", "coroutine", "load", "loadstring", "loadfile", "dofile"] {
        let r = run(&[], format!("if {name} ~= nil then error('the sandbox gives {name}') end plugin.log('none')").as_bytes());
        assert!(r.ok, "{name}: {:?}", r.log);
    }
    // (what a plugin does have)
    let r = run(&[], b"plugin.log(string.upper('a') .. table.concat({'b'}) .. math.max(1, 2) .. utf8.char(99) .. tostring(pcall(error, 'x')))");
    assert_eq!(r.log, ["Ab2cfalse"]);
    let chunk = mlua::Lua::new().load("plugin.log('ran')").into_function().unwrap().dump(false);
    let r = run(&[], &chunk);
    assert!(!r.ok && !r.log.iter().any(|l| l == "ran"), "a compiled chunk ran: {:?}", r.log);
    for shell in ["sh", "bash", "python3", "cmd.exe"] {
        let r = run(&[shell], format!("plugin.exec('{shell}', {{'-c', 'echo through'}})").as_bytes());
        assert!(!r.ok && r.log.last().unwrap().contains("is a shell, an interpreter or a launcher"), "{shell}: {:?}", r.log);
        assert!(!r.log.iter().any(|l| l == "through"));
    }
    // (nor a program nobody has read, where the plugin came from the catalogue; `true` is on every machine here)
    let r = run(&["true"], b"plugin.exec('true', {})");
    assert!(!r.ok && r.log.last().unwrap().contains("“true” is not on this Engine's list of reviewed programs"), "{:?}", r.log);
}

// The example in plugins/README.md is a plugin as the page says: its three files, taken from the page, pass the read
// and get through the made-up export. And the pages name the limits and the lists the check holds (a page that
// drifted from the code would send an author the wrong way).
#[test]
fn the_pages_for_authors_say_what_the_check_does() {
    let dir = registry::here();
    let page = std::fs::read_to_string(dir.join("README.md")).unwrap();
    let block = |kind: &str| -> String {
        let open = format!("\n```{kind}\n");
        let from = page.find(&open).unwrap_or_else(|| panic!("README.md has no ```{kind} block")) + open.len();
        let to = page[from..].find("\n```\n").unwrap_or_else(|| panic!("the ```{kind} block does not end")) + from;
        format!("{}\n", &page[from..to])
    };
    let (manifest, lua, readme) = (block("json"), block("lua"), block("markdown"));
    let m: Manifest = serde_json::from_str(&manifest).unwrap();
    assert!(page.contains(&format!("`plugins/{}/manifest.json`", m.id)), "the example's folder is not the id it shows");
    let example = folder(&m.id, Some(&manifest), Some(lua.as_bytes()), Some(&readme));
    let found = registry::check_folder(&example, &rules());
    assert!(found.is_empty(), "the example of README.md does not pass the check:\n{}", found.join("\n"));
    if cfg!(unix) {
        let log = registry::try_out(&example).unwrap();
        assert!(log.iter().any(|l| l.starts_with("$ mytool push ") && l.ends_with(" ann/moon-garden")), "{log:#?}");
        assert_eq!(log.last().map(String::as_str), Some("Done."));
    }
    // (no plugin of this name is in the registry: the example is nobody's)
    assert!(!registry::plugin_ids(&dir).contains(&m.id));

    // the limits and lists, as the pages say them
    let fields = std::fs::read_to_string(dir.join("MANIFEST.md")).unwrap();
    for licence in registry::LICENCES {
        assert!(fields.contains(&format!("`{licence}`")), "MANIFEST.md does not name the licence {licence}");
    }
    for target in registry::TARGETS {
        assert!(fields.contains(&format!("`{target}`")), "MANIFEST.md does not name the target {target}");
    }
    let kib = |name: &str| registry::FILES.iter().find(|(f, _)| *f == name).unwrap().1 >> 10;
    for words in [
        format!("| `README.md` | 80 characters at least, {} KiB at most |", kib(README)),
        format!("| `manifest.json` | {} KiB |", kib(MANIFEST)),
        format!("| `plugin.lua` | {} KiB, as text; never compiled Lua |", kib(CODE)),
        format!("| `id` | 2 to {} characters |", registry::MAX_ID),
        format!("| `name` | 2 to {} characters |", registry::MAX_NAME),
        format!("| `about`, `withdrawn` | 20 to {} characters |", registry::MAX_ABOUT),
        format!("| `author` | 2 to {} characters |", registry::MAX_AUTHOR),
        format!("| Programs in `permissions.exec` | {} |", registry::MAX_EXEC),
        format!("| Variables in `permissions.env` | {} |", registry::MAX_ENV),
        format!("| Settings | {} |", registry::MAX_SETTINGS),
        format!("| Categories in the catalogue | {} |", registry::MAX_CATEGORIES),
    ] {
        assert!(fields.contains(&words), "MANIFEST.md does not say: {words}");
    }
    assert!(page.contains(&format!("`README.md` up to {} KiB, `manifest.json` up to {} KiB, `plugin.lua` up to\n  {} KiB", kib(README), kib(MANIFEST), kib(CODE))));
    // (the shells the README names are on the one list)
    for shell in ["sh", "bash", "cmd", "powershell", "python", "node", "lua", "env", "xargs"] {
        assert!(page.contains(&format!("`{shell}`")) && plugin::SHELLS.contains(&shell), "{shell}");
    }
    // (and every program that was agreed on stands in the page about the manifest, with what it is)
    for (program, what) in plugin::PROGRAMS {
        assert!(fields.contains(&format!("| `{program}` | {what} |")), "MANIFEST.md does not name {program}");
    }
    // no page for authors holds a mail address, and none names an older word for its source
    for name in ["README.md", "MANIFEST.md", "CONTRIBUTING.md"] {
        let text = std::fs::read_to_string(dir.join(name)).unwrap();
        assert_eq!(registry::mail_in(&text), None, "{name}");
        assert!(!text.to_lowercase().contains("source-available"), "{name}");
    }
}
