//! Store plugins: Lua run after an export, in a sandbox. A plugin may run only the programs its manifest names
//! (found on PATH), with only the environment it names, and write only inside the export's folder.
//!
//! The API: plugin.settings (table), plugin.export {dir, archive, target, name, version}, plugin.exec(cmd, args) →
//! code, output; plugin.write(path, text); plugin.log(text).
//!
//! What the sandbox does not give: `os`, `io`, `package`/`require`, `debug`, `coroutine` (those libraries are never
//! opened), and of Lua's base library `load`, `loadstring`, `loadfile` and `dofile` (taken out here: they would read
//! files from anywhere and run compiled chunks, which Lua does not check). A plugin's own code is read as text only,
//! never as a compiled chunk. And no manifest can name a shell or an interpreter as a program (`refused`): through
//! one, "only the programs its manifest names" would mean every program on the machine.

//!
//! What the sandbox cannot do is hold back a program once it runs: that one can do whatever the person at the machine
//! can. So a plugin of the registry names only programs of one short list that was read and agreed on (`PROGRAMS`); a
//! plugin its author loads from a folder may name others; and the app says it plainly before either is installed.

use mlua::chunk::ChunkMode;
use mlua::{Lua, LuaOptions, StdLib, Table, Value};
use pxs_api::store::Manifest;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub struct ExportInfo {
    pub dir: PathBuf,
    pub archive: PathBuf,
    pub target: String,
    pub name: String,
    pub version: String,
}

pub struct Run {
    pub log: Vec<String>,
    pub ok: bool,
}

/// What Lua's base library offers that a plugin does not get: the games' list (`pxs-runtime`), there is no other.
pub use pxs_runtime::TAKEN_OUT;

/// Programs no manifest may name, whoever wrote it: shells, interpreters and launchers that run whatever they are
/// handed. The one list: the registry's check reads it (and writes it into the index for the server's test), and
/// the sandbox refuses them again when a plugin runs.
pub const SHELLS: &[&str] = &[
    // shells
    "sh", "bash", "dash", "zsh", "fish", "ksh", "mksh", "csh", "tcsh", "ash", "busybox", "nu", "elvish", "xonsh",
    "cmd", "command", "powershell", "pwsh",
    // interpreters
    "python", "pypy", "py", "node", "nodejs", "deno", "bun", "perl", "ruby", "lua", "luajit", "php", "tclsh", "wish",
    "osascript", "wscript", "cscript", "mshta", "java", "javaw", "awk", "gawk", "mawk", "nawk", "make", "gmake",
    // programs that start other programs
    "env", "xargs", "find", "nohup", "timeout", "nice", "setsid", "sudo", "su", "doas", "pkexec", "runas", "start",
    "open", "xdg-open", "rundll32", "wsl",
];

/// The programs a plugin of the registry may name: each a known tool that does one thing with what it is handed, that
/// people install from its maker. A program that is started is not held back by the sandbox, so this list is short, and
/// a new one comes onto it by a pull request of its own (`plugins/MANIFEST.md` says how). The registry's check reads
/// it, the app before it installs a plugin of the catalogue, and `run`.
pub const PROGRAMS: &[(&str, &str)] = &[
    ("butler", "itch.io's own upload tool"),
    ("steamcmd", "Valve's own tool for uploading builds to Steam"),
];

/// Whether a program is on that list.
pub fn reviewed(cmd: &str) -> bool {
    PROGRAMS.iter().any(|(name, _)| *name == cmd)
}

/// Why a manifest may not name this program, or None when it may: a plain name is asked for (no path, no spaces, no
/// arguments), and none of `SHELLS` (also not as `python3`, `lua5.4` or `bash.exe`).
pub fn refused(cmd: &str) -> Option<String> {
    if cmd.is_empty() || cmd.len() > 40 {
        return Some(format!("“{cmd}” is no program's name (1 to 40 characters)"));
    }
    if cmd.contains(['/', '\\']) || cmd.starts_with(['.', '-']) {
        return Some(format!("“{cmd}” is a path: name the program alone, it is found on PATH"));
    }
    if cmd.chars().any(char::is_whitespace) {
        return Some(format!("“{cmd}” holds a space: name the program alone, its arguments belong in the Lua"));
    }
    if !cmd.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+')) {
        return Some(format!("“{cmd}” holds other characters than letters, digits, . _ - +"));
    }
    let low = cmd.to_ascii_lowercase();
    let low = [".exe", ".cmd", ".bat", ".com", ".ps1"].iter().find_map(|e| low.strip_suffix(e)).unwrap_or(&low);
    let base = low.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    if SHELLS.contains(&low) || SHELLS.contains(&base) {
        return Some(format!("“{cmd}” is a shell, an interpreter or a launcher: it would run anything, so no plugin may name it"));
    }
    None
}

/// The Lua a plugin runs in: tables, strings, math and utf8, and the base library without what loads code.
pub fn sandbox() -> mlua::Result<Lua> {
    let lua = Lua::new_with(StdLib::TABLE | StdLib::STRING | StdLib::MATH | StdLib::UTF8, LuaOptions::default())?;
    for name in TAKEN_OUT {
        lua.globals().set(name, Value::Nil)?;
    }
    Ok(lua)
}

/// The folders of PATH.
pub fn path() -> Vec<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect()
}

/// Finds a program in the first of these folders that has it.
pub(crate) fn which(cmd: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    let names: Vec<String> = if cfg!(windows) { vec![format!("{cmd}.exe"), format!("{cmd}.cmd"), cmd.into()] } else { vec![cmd.into()] };
    dirs.iter().flat_map(|d| names.iter().map(|n| d.join(n))).find(|p| p.is_file())
}

/// A program as the Engine starts one, for a plugin and for Share (butler.rs): of the Engine's environment it sees
/// only what a program needs to run at all.
pub(crate) fn command(prog: &Path) -> std::process::Command {
    let mut c = std::process::Command::new(prog);
    c.env_clear();
    for k in ["PATH", "HOME", "USERPROFILE", "SYSTEMROOT", "TMPDIR", "TEMP", "TMP"] {
        if let Some(v) = std::env::var_os(k) {
            c.env(k, v);
        }
    }
    // (Windows would open a black window for it: CREATE_NO_WINDOW)
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    c
}

/// Runs a plugin. `env` are values for the environment variables the manifest names (e.g. an API key from the
/// keychain); `bins` are folders searched before PATH: where a program lies that the Engine fetched itself (butler.rs).
pub fn run(m: &Manifest, code: &[u8], settings: &BTreeMap<String, String>, env: &BTreeMap<String, String>, export: &ExportInfo, bins: &[PathBuf]) -> Run {
    let log = Arc::new(Mutex::new(Vec::<String>::new()));
    let result = (|| -> mlua::Result<()> {
        m.verify(code).map_err(mlua::Error::runtime)?;
        for s in &m.settings {
            if s.required && settings.get(&s.key).is_none_or(|v| v.trim().is_empty()) {
                return Err(mlua::Error::runtime(format!("“{}” must be set", if s.label.is_empty() { &s.key } else { &s.label })));
            }
        }
        let lua = sandbox()?;
        let p = lua.create_table()?;
        let st = lua.create_table()?;
        for s in &m.settings {
            let v = settings.get(&s.key).cloned().or_else(|| s.default.clone()).unwrap_or_default();
            st.set(s.key.as_str(), v)?;
        }
        p.set("settings", st)?;
        let ex = lua.create_table()?;
        ex.set("dir", export.dir.to_string_lossy().to_string())?;
        ex.set("archive", export.archive.to_string_lossy().to_string())?;
        ex.set("target", export.target.clone())?;
        ex.set("name", export.name.clone())?;
        ex.set("version", export.version.clone())?;
        p.set("export", ex)?;
        let l = log.clone();
        p.set("log", lua.create_function(move |_, t: String| {
            l.lock().unwrap().push(t);
            Ok(())
        })?)?;
        let root = export.dir.clone();
        p.set(
            "write",
            lua.create_function(move |_, (rel, text): (String, String)| {
                let clean = pxs_runtime::game::clean(&rel).ok_or_else(|| mlua::Error::runtime(format!("write: {rel} is outside the export")))?;
                let to = root.join(clean);
                if let Some(d) = to.parent() {
                    std::fs::create_dir_all(d).map_err(mlua::Error::external)?;
                }
                std::fs::write(to, text).map_err(mlua::Error::external)
            })?,
        )?;
        let allowed = m.permissions.exec.clone();
        let from_folder = m.from_folder();
        let env_names = m.permissions.env.clone();
        let env = env.clone();
        let bins = [bins.to_vec(), path()].concat();
        let l = log.clone();
        let cwd = export.dir.clone();
        p.set(
            "exec",
            lua.create_function(move |_, (cmd, args): (String, Option<Table>)| {
                if !allowed.contains(&cmd) {
                    return Err(mlua::Error::runtime(format!("exec: this plugin may not run “{cmd}”")));
                }
                // (whatever a manifest says: never a shell or an interpreter)
                if let Some(why) = refused(&cmd) {
                    return Err(mlua::Error::runtime(format!("exec: {why}")));
                }
                // (a plugin of the catalogue: only what was read and agreed on)
                if !from_folder && !reviewed(&cmd) {
                    return Err(mlua::Error::runtime(format!("exec: “{cmd}” is not on this Engine's list of reviewed programs (a newer Engine may have it)")));
                }
                let prog = which(&cmd, &bins).ok_or_else(|| {
                    let or = if cmd == "butler" { "; the Engine gets it for you: Share, itch.io" } else { "" };
                    mlua::Error::runtime(format!("“{cmd}” is not installed (it must be on PATH{or})"))
                })?;
                let mut argv: Vec<String> = vec![];
                if let Some(t) = args {
                    for v in t.sequence_values::<String>() {
                        argv.push(v?);
                    }
                }
                let mut c = command(&prog);
                c.args(&argv).current_dir(&cwd);
                for k in &env_names {
                    if let Some(v) = env.get(k) {
                        c.env(k, v);
                    }
                }
                l.lock().unwrap().push(format!("$ {cmd} {}", argv.join(" ")));
                let out = c.output().map_err(mlua::Error::external)?;
                let text = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
                for line in text.lines() {
                    l.lock().unwrap().push(line.to_string());
                }
                Ok((out.status.code().unwrap_or(-1), text))
            })?,
        )?;
        lua.globals().set("plugin", p)?;
        // (as text only: a compiled chunk is not checked by Lua and is never run)
        lua.load(code).set_mode(ChunkMode::Text).set_name(format!("@{}/{}", m.id, m.entry)).exec()
    })();
    let mut lines = log.lock().unwrap().clone();
    let ok = match result {
        Ok(()) => true,
        Err(e) => {
            lines.push(format!("error: {}", e.to_string().lines().next().unwrap_or_default()));
            false
        }
    };
    Run { log: lines, ok }
}

/// Whether a plugin's folder exists in the installed plugins.
pub fn installed(dir: &Path, id: &str) -> Option<(Manifest, Vec<u8>)> {
    let m: Manifest = serde_json::from_slice(&std::fs::read(dir.join(id).join("plugin.json")).ok()?).ok()?;
    // (what is kept for a plugin is kept under its id: a folder never answers for another one)
    if m.id != id {
        return None;
    }
    let code = std::fs::read(dir.join(id).join(&m.entry)).ok()?;
    Some((m, code))
}
