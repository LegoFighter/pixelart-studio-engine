//! The plugin registry: the folder `plugins/` of this repository, where a plugin arrives by pull request. One folder
//! per plugin (`manifest.json`, `plugin.lua`,
//! `README.md`), a fixed list of categories, the list of the plugins written by pixelart.studio, and an index made
//! from all of it, which is what the server hands out.
//!
//! This is the gate: `check_folder` decides from a static read whether a plugin may be in the registry, `try_out`
//! runs it once against a made-up export with stand-in programs, `check_registry` looks at the registry's own files,
//! and `index` writes `index.json` (same folders, same bytes). `cargo test --workspace` runs all of it over
//! `plugins/` (tests/registry.rs; there is no CI runner, the test is the gate), `scripts/check-plugins.sh [<id>]`
//! runs it for a reviewer, and the app uses the static part before it loads a plugin from a folder or installs one
//! the catalogue handed out. Every finding is a sentence that tells the plugin's author what to change.
//!
//! For authors: `plugins/README.md`, `plugins/MANIFEST.md`, `plugins/CONTRIBUTING.md`.

use crate::plugin;
use pxs_api::store::{sha256_hex, version, Manifest, Permissions};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The three files a plugin is, and how large each may be.
pub const MANIFEST: &str = "manifest.json";
pub const CODE: &str = "plugin.lua";
pub const README: &str = "README.md";
pub const FILES: [(&str, usize); 3] = [(README, 32 << 10), (MANIFEST, 16 << 10), (CODE, 256 << 10)];

/// The registry's own files beside the plugins' folders.
pub const OWN: [&str; 7] = [".gitattributes", "CATEGORIES.json", "CONTRIBUTING.md", "MANIFEST.md", "OURS", "README.md", "index.json"];

/// Ids no plugin may have: the server's addresses under /api/app/store/ are named so, or the name would mislead.
pub const RESERVED: [&str; 12] = ["all", "categories", "check", "index", "installed", "new", "official", "ours", "plugins", "search", "store", "withdrawn"];

/// The licences a plugin's own code may be under (SPDX names): each lets the registry and the app pass the plugin on.
pub const LICENCES: [&str; 10] = ["0BSD", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "CC0-1.0", "ISC", "MIT", "MPL-2.0", "Unlicense", "Zlib"];
/// What the plugins written by pixelart.studio say instead: they are free like the Engine, under The Unlicense
/// (`LICENSE`). The name stays as it was: manifests, the index and older apps know it.
pub const OUR_LICENCE: &str = "LicenseRef-pixelart-studio-Engine";
/// The author of the plugins listed in `OURS`, and of no other.
pub const US: &str = "pixelart.studio";

/// Where a plugin may run (`targets`); none named: everywhere.
pub const TARGETS: [&str; 6] = ["linux", "linux-x86_64", "linux-aarch64", "windows-x86_64", "macos", "web"];

/// What a manifest may say, and nothing else.
const KEYS: [&str; 19] = [
    "id", "name", "version", "kind", "about", "author", "licence", "homepage", "category", "engine", "targets", "permissions", "settings", "entry", "files", "private", "stub",
    "price_credits", "withdrawn",
];
/// What the index or the app writes, never an author.
const NOT_YOURS: [&str; 4] = ["sha256", "ours", "folder", "file_list"];
/// What must be there.
const NEEDED: [&str; 8] = ["id", "name", "version", "about", "author", "licence", "category", "permissions"];

/// How long the words may be, and how many of a thing there may be.
pub const MAX_ID: usize = 40;
pub const MAX_NAME: usize = 40;
pub const MAX_ABOUT: usize = 300;
pub const MAX_AUTHOR: usize = 60;
pub const MAX_EXEC: usize = 8;
pub const MAX_ENV: usize = 16;
pub const MAX_SETTINGS: usize = 16;
pub const MAX_CATEGORIES: usize = 12;

/// Names a plugin's Lua must not use: the sandbox does not give them (`crate::plugin`), or they would hide from a
/// reader what the plugin runs.
const GONE: [&str; 16] = ["os", "io", "require", "package", "debug", "coroutine", "load", "loadstring", "loadfile", "dofile", "getfenv", "setfenv", "collectgarbage", "_G", "_ENV", "rawset"];
/// What `plugin.` has.
const API: [&str; 5] = ["settings", "export", "exec", "write", "log"];
/// Environment a plugin may not ask for: the sandbox sets these itself, or they change which code a program loads.
const ENV_REFUSED: [&str; 9] = ["PATH", "HOME", "USERPROFILE", "SYSTEMROOT", "TMPDIR", "TEMP", "TMP", "IFS", "SHELL"];

/// A category of the catalogue (`CATEGORIES.json`): every plugin has exactly one.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Category {
    pub id: String,
    pub name: String,
    pub about: String,
}

/// What a plugin is held against beside itself: the categories there are, and the plugins that are ours.
#[derive(Clone, Debug, Default)]
pub struct Rules {
    pub categories: Vec<Category>,
    pub ours: BTreeSet<String>,
}

fn ours_of(text: &str) -> BTreeSet<String> {
    text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(String::from).collect()
}

impl Rules {
    /// The registry as this Engine was built with it: the app groups installed plugins by these categories and
    /// checks a folder against them, without asking anybody.
    pub fn embedded() -> Rules {
        Rules { categories: serde_json::from_str(include_str!("../../../plugins/CATEGORIES.json")).unwrap_or_default(), ours: ours_of(include_str!("../../../plugins/OURS")) }
    }

    /// The registry in a folder.
    pub fn read(dir: &Path) -> Result<Rules, String> {
        let text = std::fs::read_to_string(dir.join("CATEGORIES.json")).map_err(|e| format!("CATEGORIES.json: {e}"))?;
        let categories = serde_json::from_str(&text).map_err(|e| format!("CATEGORIES.json does not read as a list of {{id, name, about}}: {e}"))?;
        let ours = ours_of(&std::fs::read_to_string(dir.join("OURS")).map_err(|e| format!("OURS: {e}"))?);
        Ok(Rules { categories, ours })
    }
}

/// Whether a name may be a plugin's id (and so its folder): a-z, 0-9 and single dashes between them.
pub fn id_ok(id: &str) -> bool {
    (2..=MAX_ID).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') && !id.starts_with('-') && !id.ends_with('-') && !id.contains("--")
}

/// A mail address somewhere in a text, if there is one.
pub fn mail_in(text: &str) -> Option<&str> {
    let b = text.as_bytes();
    let local = |c: u8| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'%' | b'+' | b'-');
    let host = |c: u8| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-');
    for (i, _) in b.iter().enumerate().filter(|(_, c)| **c == b'@') {
        let from = (0..i).rev().take_while(|&j| local(b[j])).last().unwrap_or(i);
        let to = (i + 1..b.len()).take_while(|&j| host(b[j])).last().map_or(i + 1, |j| j + 1);
        let domain = text[i + 1..to].trim_end_matches(['.', '-']);
        let tld = domain.rsplit('.').next().unwrap_or("");
        if from < i && domain.contains('.') && tld.len() >= 2 && tld.bytes().all(|c| c.is_ascii_alphabetic()) && !domain.starts_with('.') {
            return Some(&text[from..i + 1 + domain.len()]);
        }
    }
    None
}

/// Whether a text claims to be pixelart.studio's own.
fn claims_us(text: &str) -> bool {
    let plain: String = text.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    plain.contains("pixelart") || plain.contains("official")
}

fn chars(s: &str) -> usize {
    s.chars().count()
}

// --- the manifest

/// What is wrong with a manifest's permissions: the programs and the environment it names.
pub fn check_permissions(p: &Permissions) -> Vec<String> {
    let mut out = vec![];
    if p.exec.len() > MAX_EXEC {
        out.push(format!("{MANIFEST}: permissions.exec names {} programs; {MAX_EXEC} are the most. Split the plugin, or run fewer.", p.exec.len()));
    }
    if p.env.len() > MAX_ENV {
        out.push(format!("{MANIFEST}: permissions.env names {} variables; {MAX_ENV} are the most.", p.env.len()));
    }
    let mut seen = BTreeSet::new();
    for e in &p.exec {
        if let Some(why) = plugin::refused(e) {
            out.push(format!("{MANIFEST}: permissions.exec: {why}."));
        }
        if !seen.insert(e.as_str()) {
            out.push(format!("{MANIFEST}: permissions.exec names “{e}” twice: once is enough."));
        }
    }
    let mut seen = BTreeSet::new();
    for e in &p.env {
        if e.contains(['*', '?', '[']) {
            out.push(format!("{MANIFEST}: permissions.env: “{e}” is a pattern. Name each variable by itself: a plugin never gets a group of them."));
        } else if e.is_empty() || e.len() > 64 || !e.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_') || e.as_bytes()[0].is_ascii_digit() {
            out.push(format!("{MANIFEST}: permissions.env: “{e}” is no variable's name. Write it in capitals, digits and _ (like BUTLER_API_KEY)."));
        } else if ENV_REFUSED.contains(&e.as_str()) || e.starts_with("LD_") || e.starts_with("DYLD_") {
            out.push(format!("{MANIFEST}: permissions.env: “{e}” decides which programs and libraries run. No plugin gets it: take it out."));
        }
        if !seen.insert(e.as_str()) {
            out.push(format!("{MANIFEST}: permissions.env names “{e}” twice: once is enough."));
        }
    }
    out
}

/// What is wrong with the programs of a plugin that is to stand in the registry, or that the catalogue hands out: each
/// must be on the list of reviewed programs. (A plugin somebody loads from a folder of their own may name others:
/// `check_folder` does not ask this.)
pub fn check_programs(p: &Permissions) -> Vec<String> {
    let known: Vec<&str> = plugin::PROGRAMS.iter().map(|(name, _)| *name).collect();
    let other = p.exec.iter().filter(|e| plugin::refused(e).is_none() && !plugin::reviewed(e));
    other
        .map(|e| {
            format!(
                "{MANIFEST}: permissions.exec: “{e}” is not on the list of reviewed programs ({}). Ask for it first, in a pull request of its own that adds it to PROGRAMS in crates/pxs-export/src/plugin.rs: MANIFEST.md says how.",
                known.join(", ")
            )
        })
        .collect()
}

fn text_field<'a>(v: &'a serde_json::Value, key: &str, out: &mut Vec<String>) -> Option<&'a str> {
    match v.get(key) {
        None => None,
        Some(serde_json::Value::String(s)) => Some(s),
        Some(_) => {
            out.push(format!("{MANIFEST}: “{key}” must be text in quotes."));
            None
        }
    }
}

/// Reads a manifest as its author wrote it and says what is wrong with it. `folder`: the name of the folder it lies
/// in. The manifest comes back when it reads at all, so that the code can be held against it.
pub fn check_manifest(text: &str, folder: &str, rules: &Rules) -> (Option<Manifest>, Vec<String>) {
    let mut out = vec![];
    let v: serde_json::Value = match serde_json::from_str(text) {
        Ok(v @ serde_json::Value::Object(_)) => v,
        Ok(_) => return (None, vec![format!("{MANIFEST} must be one JSON object: {{ \"id\": …, \"name\": … }}.")]),
        Err(e) => return (None, vec![format!("{MANIFEST} does not read as JSON: {e}. Fix that place.")]),
    };
    for key in v.as_object().into_iter().flat_map(|o| o.keys()) {
        if key == "license" {
            out.push(format!("{MANIFEST}: write “licence” (with a c), not “license”."));
        } else if key == "summary" || key == "description" {
            out.push(format!("{MANIFEST}: the summary is called “about”, not “{key}”."));
        } else if NOT_YOURS.contains(&key.as_str()) {
            out.push(format!("{MANIFEST}: take “{key}” out: the registry writes it, not the plugin."));
        } else if !KEYS.contains(&key.as_str()) {
            out.push(format!("{MANIFEST}: “{key}” is no field of a manifest (plugins/MANIFEST.md lists them). Take it out or fix its spelling."));
        }
    }
    for key in NEEDED {
        if v.get(key).is_none() {
            out.push(format!("{MANIFEST}: “{key}” is missing. Add it (plugins/MANIFEST.md says what it is)."));
        }
    }
    for (key, most) in [("name", MAX_NAME), ("about", MAX_ABOUT), ("author", MAX_AUTHOR), ("withdrawn", MAX_ABOUT)] {
        if let Some(s) = text_field(&v, key, &mut out) {
            let least = if key == "about" || key == "withdrawn" { 20 } else { 2 };
            if chars(s.trim()) < least || chars(s) > most || s.trim() != s || s.chars().any(char::is_control) {
                out.push(format!("{MANIFEST}: “{key}” must be {least} to {most} characters on one line, without spaces at its ends (it has {}).", chars(s)));
            }
        }
    }
    let ours = rules.ours.contains(folder);
    let id = text_field(&v, "id", &mut out).unwrap_or("");
    if !id.is_empty() && id != folder {
        out.push(format!("{MANIFEST}: “id” is “{id}”, but the folder is called “{folder}”. Give both the same name."));
    }
    if let Some(ver) = text_field(&v, "version", &mut out) {
        if version(ver).is_none() || ver.contains(['-', '+']) {
            out.push(format!("{MANIFEST}: “version” is “{ver}”. Write it as MAJOR.MINOR.PATCH in digits, like 1.0.0."));
        }
    }
    if let Some(author) = text_field(&v, "author", &mut out) {
        if author.contains("://") || author.contains("www.") {
            out.push(format!("{MANIFEST}: “author” is a name to show, not an address. A link belongs in “homepage”."));
        }
        if ours && author != US {
            out.push(format!("{MANIFEST}: this plugin is listed in plugins/OURS, so its “author” is “{US}”."));
        }
        if !ours && claims_us(author) {
            out.push(format!("{MANIFEST}: “author” says the plugin is pixelart.studio's own. It is not listed in plugins/OURS: write your own name."));
        }
    }
    if !ours && (claims_us(text_field(&v, "name", &mut vec![]).unwrap_or("")) || claims_us(id)) {
        out.push(format!("{MANIFEST}: the name or the id says “pixelart” or “official”. Only the plugins listed in plugins/OURS may: choose another name."));
    }
    if let Some(l) = text_field(&v, "licence", &mut out) {
        let fine = if ours { l == OUR_LICENCE || LICENCES.contains(&l) } else { LICENCES.contains(&l) };
        if !fine {
            out.push(format!("{MANIFEST}: “licence” is “{l}”. Name the licence of your plugin's code as one of: {}.", LICENCES.join(", ")));
        }
    }
    if let Some(h) = text_field(&v, "homepage", &mut out) {
        let rest = h.strip_prefix("https://").unwrap_or("");
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        if rest.is_empty() || h.len() > 200 || h.chars().any(|c| c.is_whitespace() || c.is_control()) || !host.contains('.') || host.contains(['@', ':']) {
            out.push(format!("{MANIFEST}: “homepage” must be an https:// address of a page (no login in it, no port), or left out."));
        }
    }
    if let Some(c) = text_field(&v, "category", &mut out) {
        if !rules.categories.iter().any(|k| k.id == c) {
            let all: Vec<&str> = rules.categories.iter().map(|k| k.id.as_str()).collect();
            out.push(format!("{MANIFEST}: “category” is “{c}”. Choose the one that fits best of: {}. (A new category is a pull request of its own to plugins/CATEGORIES.json.)", all.join(", ")));
        }
    }
    if let Some(e) = text_field(&v, "engine", &mut out) {
        match version(e) {
            Some(_) if e.contains(['-', '+']) => out.push(format!("{MANIFEST}: “engine” is “{e}”. Write the oldest Engine it runs with as MAJOR.MINOR.PATCH, or leave it out.")),
            Some(_) if pxs_api::store::newer(e, pxs_api::VERSION) => out.push(format!("{MANIFEST}: “engine” asks for Engine {e}, which does not exist yet (this is {}).", pxs_api::VERSION)),
            Some(_) => {}
            None => out.push(format!("{MANIFEST}: “engine” is “{e}”. Write the oldest Engine it runs with as MAJOR.MINOR.PATCH, or leave it out.")),
        }
    }
    if let Some(k) = text_field(&v, "kind", &mut out) {
        if k != "publish" {
            out.push(format!("{MANIFEST}: “kind” is “{k}”. Leave it out: the category says what a plugin is for."));
        }
    }
    if let Some(e) = text_field(&v, "entry", &mut out) {
        if e != CODE {
            out.push(format!("{MANIFEST}: “entry” is “{e}”. A plugin's code is {CODE}: leave “entry” out."));
        }
    }
    if v.get("files").is_some_and(|f| *f != serde_json::json!([CODE])) {
        out.push(format!("{MANIFEST}: “files” may only be [\"{CODE}\"]. Leave it out: a plugin is its three files."));
    }
    if v.get("private").is_some_and(|p| *p != serde_json::json!(false)) {
        out.push(format!("{MANIFEST}: “private” must be false or left out: the registry is for everybody."));
    }
    if v.get("price_credits").is_some_and(|p| *p != serde_json::json!(0)) {
        out.push(format!("{MANIFEST}: “price_credits” must be 0 or left out: nothing in the registry is sold."));
    }
    if v.get("stub").is_some_and(|s| !s.is_boolean()) {
        out.push(format!("{MANIFEST}: “stub” is true or false (true: a first version that does not do everything yet)."));
    }
    match v.get("targets") {
        None => {}
        Some(serde_json::Value::Array(list)) => {
            for t in list {
                if !t.as_str().is_some_and(|t| TARGETS.contains(&t)) {
                    out.push(format!("{MANIFEST}: “targets” names {t}. It knows: {}. Leave “targets” out for a plugin that runs after every export.", TARGETS.join(", ")));
                }
            }
        }
        Some(_) => out.push(format!("{MANIFEST}: “targets” must be a list, like [\"linux-x86_64\", \"web\"].")),
    }
    match v.get("permissions") {
        None => {}
        Some(p) => {
            for part in ["exec", "env"] {
                match p.get(part) {
                    Some(serde_json::Value::Array(list)) if list.iter().all(|x| x.is_string()) => {}
                    Some(_) => out.push(format!("{MANIFEST}: permissions.{part} must be a list of names in quotes.")),
                    None => out.push(format!("{MANIFEST}: permissions.{part} is missing. Write \"{part}\": [] when the plugin needs none.")),
                }
            }
            if let Some(more) = p.as_object().and_then(|o| o.keys().find(|k| *k != "exec" && *k != "env")) {
                out.push(format!("{MANIFEST}: permissions.{more} does not exist. A plugin's permissions are “exec” and “env”."));
            }
        }
    }
    match v.get("settings") {
        None => {}
        Some(serde_json::Value::Array(list)) => {
            if list.len() > MAX_SETTINGS {
                out.push(format!("{MANIFEST}: {} settings are too many to ask of a person; {MAX_SETTINGS} are the most.", list.len()));
            }
            let mut seen = BTreeSet::new();
            for s in list {
                let key = s.get("key").and_then(|k| k.as_str()).unwrap_or("");
                if key.is_empty() || key.len() > 32 || !key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') || !key.as_bytes()[0].is_ascii_lowercase() {
                    out.push(format!("{MANIFEST}: a setting's “key” is “{key}”. Write it in a-z, digits and _, starting with a letter (like app_id)."));
                    continue;
                }
                if !seen.insert(key.to_string()) {
                    out.push(format!("{MANIFEST}: two settings have the key “{key}”. Give each its own."));
                }
                let label = s.get("label").and_then(|l| l.as_str()).unwrap_or("");
                if label.trim().is_empty() || chars(label) > 80 {
                    out.push(format!("{MANIFEST}: the setting “{key}” needs a “label” of up to 80 characters: the words a person reads beside the field."));
                }
                if s.get("secret").is_some_and(|x| *x != serde_json::json!(false)) {
                    out.push(format!("{MANIFEST}: the setting “{key}” says “secret”. Settings are kept as plain text: a key or a password belongs in permissions.env, which the Engine keeps in the keychain."));
                }
                let said = |k: &str| s.get(k).and_then(|x| x.as_str()).is_some_and(|x| !x.trim().is_empty());
                if s.get("required") == Some(&serde_json::json!(true)) && !said("default") && !said("example") {
                    out.push(format!("{MANIFEST}: the setting “{key}” is required and has no “example”. Add a value as somebody would type it: the field shows it as a hint, and the check runs your plugin with it."));
                }
                for k in ["default", "example"] {
                    if s.get(k).is_some_and(|x| !x.is_null() && x.as_str().is_none_or(|x| chars(x) > 200 || x.chars().any(char::is_control))) {
                        out.push(format!("{MANIFEST}: the setting “{key}”: “{k}” must be text of up to 200 characters on one line."));
                    }
                }
                if let Some(more) = s.as_object().and_then(|o| o.keys().find(|k| !["key", "label", "required", "default", "secret", "example"].contains(&k.as_str()))) {
                    out.push(format!("{MANIFEST}: the setting “{key}” has “{more}”, which a setting does not have (key, label, required, default, example)."));
                }
            }
        }
        Some(_) => out.push(format!("{MANIFEST}: “settings” must be a list of {{ \"key\": …, \"label\": … }}.")),
    }
    let m: Option<Manifest> = serde_json::from_value(v).ok();
    match &m {
        Some(m) => out.extend(check_permissions(&m.permissions)),
        None if out.is_empty() => out.push(format!("{MANIFEST} does not read as a manifest: check that every field has the kind of value plugins/MANIFEST.md shows.")),
        None => {}
    }
    (m, out)
}

// --- the Lua

#[derive(Debug, PartialEq)]
enum Tok {
    Name(String),
    /// a string's text as written, and whether it holds an escape
    Str(String, bool),
    Sym(char),
    /// `..` and `...`
    Dots,
    Number,
}

/// How many `=` a long bracket has when one opens at `i` (`[[`, `[==[`), with the place after it.
fn long_open(b: &[u8], i: usize) -> Option<(usize, usize)> {
    if b.get(i) != Some(&b'[') {
        return None;
    }
    let eq = b[i + 1..].iter().take_while(|c| **c == b'=').count();
    (b.get(i + 1 + eq) == Some(&b'[')).then_some((eq, i + 2 + eq))
}

fn long_close(b: &[u8], from: usize, eq: usize) -> usize {
    let mut i = from;
    while i < b.len() {
        if b[i] == b']' && b[i + 1..].iter().take_while(|c| **c == b'=').count() == eq && b.get(i + 1 + eq) == Some(&b']') {
            return i;
        }
        i += 1;
    }
    b.len()
}

/// The code as its words, without comments: enough for a reader of names and calls, no parser.
fn tokens(code: &str) -> Vec<(Tok, usize)> {
    let b = code.as_bytes();
    let (mut out, mut i, mut line) = (vec![], 0, 1);
    if b.first() == Some(&b'#') {
        i = b.iter().position(|c| *c == b'\n').unwrap_or(b.len());
    }
    while i < b.len() {
        let c = b[i];
        if c == b'\n' {
            line += 1;
            i += 1;
        } else if c.is_ascii_whitespace() {
            i += 1;
        } else if c == b'-' && b.get(i + 1) == Some(&b'-') {
            let end = match long_open(b, i + 2) {
                Some((eq, from)) => (long_close(b, from, eq) + eq + 2).min(b.len()),
                None => b[i..].iter().position(|c| *c == b'\n').map_or(b.len(), |n| i + n),
            };
            line += b[i..end].iter().filter(|c| **c == b'\n').count();
            i = end;
        } else if let Some((eq, from)) = long_open(b, i) {
            let end = long_close(b, from, eq);
            out.push((Tok::Str(String::from_utf8_lossy(&b[from..end]).to_string(), false), line));
            let after = (end + eq + 2).min(b.len());
            line += b[i..after].iter().filter(|c| **c == b'\n').count();
            i = after;
        } else if c == b'"' || c == b'\'' {
            let (mut j, mut escaped) = (i + 1, false);
            while j < b.len() && b[j] != c && b[j] != b'\n' {
                if b[j] == b'\\' {
                    escaped = true;
                    j += 1;
                }
                j += 1;
            }
            let j = j.min(b.len());
            out.push((Tok::Str(String::from_utf8_lossy(&b[i + 1..j]).to_string(), escaped), line));
            i = (j + 1).min(b.len());
        } else if c.is_ascii_alphabetic() || c == b'_' {
            let end = b[i..].iter().position(|c| !(c.is_ascii_alphanumeric() || *c == b'_')).map_or(b.len(), |n| i + n);
            out.push((Tok::Name(code[i..end].to_string()), line));
            i = end;
        } else if c.is_ascii_digit() {
            let end = b[i..].iter().position(|c| !(c.is_ascii_alphanumeric() || *c == b'.')).map_or(b.len(), |n| i + n);
            out.push((Tok::Number, line));
            i = end;
        } else if c == b'.' && b.get(i + 1) == Some(&b'.') {
            out.push((Tok::Dots, line));
            i += if b.get(i + 2) == Some(&b'.') { 3 } else { 2 };
        } else {
            out.push((Tok::Sym(c as char), line));
            i += 1;
        }
    }
    out
}

/// What is wrong with a plugin's code, held against its manifest: it must read as Lua text in the sandbox's Lua, use
/// nothing the sandbox does not give, and run exactly the programs the manifest names, each written out as a plain
/// string (as far as a read without running can tell; when the plugin runs, the sandbox is what holds).
pub fn check_code(m: &Manifest, code: &[u8]) -> Vec<String> {
    if code.starts_with(b"\x1b") {
        return vec![format!("{CODE} is a compiled chunk. Hand in the Lua as text: nobody can read a compiled chunk, and the Engine does not run one.")];
    }
    let Ok(text) = std::str::from_utf8(code) else { return vec![format!("{CODE} is not UTF-8 text. Save it as UTF-8.")] };
    let mut out = vec![];
    let parsed = plugin::sandbox().and_then(|lua| lua.load(text).set_mode(mlua::chunk::ChunkMode::Text).set_name(format!("@{CODE}")).into_function().map(|_| ()));
    if let Err(e) = parsed {
        out.push(format!("{CODE} does not read as Lua 5.4: {}. Fix that line.", e.to_string().lines().next().unwrap_or_default()));
    }
    let toks = tokens(text);
    let tok = |i: usize| toks.get(i).map(|t| &t.0);
    let after_dot = |i: usize| i > 0 && matches!(tok(i - 1), Some(Tok::Sym('.' | ':')));
    let mut run: BTreeSet<String> = BTreeSet::new();
    for (i, (t, line)) in toks.iter().enumerate() {
        let Tok::Name(name) = t else { continue };
        if after_dot(i) {
            continue;
        }
        if GONE.contains(&name.as_str()) {
            let why = match name.as_str() {
                "_G" | "_ENV" | "rawset" | "getfenv" | "setfenv" => "it reaches names by a detour, so a reader cannot see what the plugin uses",
                _ => "a plugin's Lua does not have it",
            };
            out.push(format!("{CODE}:{line}: “{name}” is used, and {why}. A plugin has plugin.settings, plugin.export, plugin.exec, plugin.write, plugin.log and Lua's string, table, math and utf8. Take it out (or rename your variable)."));
            continue;
        }
        if name != "plugin" {
            continue;
        }
        let part = match (tok(i + 1), tok(i + 2)) {
            (Some(Tok::Sym('.')), Some(Tok::Name(part))) => part.as_str(),
            _ => {
                out.push(format!("{CODE}:{line}: “plugin” is passed on or renamed here. Write plugin.exec(…), plugin.write(…) and the others out where they are used, so that a reader sees what the plugin does."));
                continue;
            }
        };
        if !API.contains(&part) {
            out.push(format!("{CODE}:{line}: plugin.{part} does not exist. There are plugin.settings, plugin.export, plugin.exec, plugin.write and plugin.log."));
            continue;
        }
        if part != "exec" {
            continue;
        }
        // (the string is the whole first argument: `plugin.exec("a", …)`, `plugin.exec("a")` or `plugin.exec "a"`,
        // and nothing is put to it afterwards)
        let program = match (tok(i + 3), tok(i + 4), tok(i + 5)) {
            (Some(Tok::Sym('(')), Some(Tok::Str(s, false)), Some(Tok::Sym(',' | ')'))) => s,
            (Some(Tok::Str(s, false)), next, _) if !matches!(next, Some(Tok::Dots)) => s,
            _ => {
                out.push(format!("{CODE}:{line}: write the program plugin.exec runs as a plain string, like plugin.exec(\"butler\", {{…}}): not a variable, not put together, no escapes, not under another name. A reader must see which program runs."));
                continue;
            }
        };
        if !m.permissions.exec.contains(program) {
            out.push(format!("{CODE}:{line}: the plugin runs “{program}”, which {MANIFEST} does not name. Add it to permissions.exec, or do not run it."));
        }
        run.insert(program.clone());
    }
    for named in m.permissions.exec.iter().filter(|e| !run.contains(*e)) {
        out.push(format!("{MANIFEST}: permissions.exec names “{named}”, which {CODE} never runs. Take it out: a plugin asks only for what it uses."));
    }
    out
}

// --- one folder

/// The names of the plugins' folders in a registry, sorted.
pub fn plugin_ids(dir: &Path) -> Vec<String> {
    let mut ids: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().to_string()).collect();
    ids.sort();
    ids
}

/// Everything a read of one plugin's folder finds wrong; nothing: it may be in the registry, once `try_out` runs it
/// too. `dir` is the plugin's own folder, whose name is its id.
pub fn check_folder(dir: &Path, rules: &Rules) -> Vec<String> {
    let folder = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let mut out = vec![];
    if !id_ok(&folder) {
        out.push(format!("The folder is called “{folder}”. A plugin's id, and so its folder, is 2 to {MAX_ID} characters of a-z, 0-9 and single dashes between them (like itch-butler): rename it."));
    } else if RESERVED.contains(&folder.as_str()) {
        out.push(format!("“{folder}” cannot be a plugin's id: the catalogue uses that word itself. Choose another."));
    }
    let Ok(listing) = std::fs::read_dir(dir) else { return vec![format!("{} is no folder that can be read.", dir.display())] };
    let mut names: Vec<(String, bool)> = listing.flatten().map(|e| (e.file_name().to_string_lossy().to_string(), std::fs::symlink_metadata(e.path()).is_ok_and(|m| m.is_file()))).collect();
    names.sort();
    for (name, plain) in &names {
        if !FILES.iter().any(|(f, _)| f == name) {
            out.push(format!("{name}: a plugin is three files, {MANIFEST}, {CODE} and {README}. Take “{name}” out (pictures, programs, archives and more folders have no place in a plugin)."));
        } else if !plain {
            out.push(format!("{name} must be a plain file, not a folder or a link."));
        }
    }
    let mut texts: BTreeMap<&str, String> = BTreeMap::new();
    for (name, most) in FILES {
        if !names.iter().any(|(n, plain)| n == name && *plain) {
            if !names.iter().any(|(n, _)| n == name) {
                out.push(format!("{name} is missing. Add it."));
            }
            continue;
        }
        let Ok(data) = std::fs::read(dir.join(name)) else {
            out.push(format!("{name} cannot be read."));
            continue;
        };
        if data.len() > most {
            out.push(format!("{name} has {} bytes; {most} are the most. Make it smaller.", data.len()));
            continue;
        }
        if name == CODE && data.starts_with(b"\x1b") {
            texts.insert(name, String::new()); // (said by check_code)
            continue;
        }
        match String::from_utf8(data) {
            Ok(text) => {
                if text.contains('\r') {
                    out.push(format!("{name} has Windows line ends (CR LF). Save it with plain line ends (LF), so that its hash is the same on every machine."));
                } else if text.chars().any(|c| c.is_control() && c != '\n' && c != '\t') {
                    out.push(format!("{name} holds control characters. Save it as plain text."));
                }
                if let Some(mail) = mail_in(&text) {
                    out.push(format!("{name} holds a mail address ({mail}). Take it out: an author is a name to show, and whoever wants to be reached gives a “homepage”."));
                }
                texts.insert(name, text);
            }
            Err(_) => out.push(format!("{name} is not UTF-8 text. Save it as UTF-8.")),
        }
    }
    if let Some(readme) = texts.get(README) {
        if chars(readme.trim()) < 80 {
            out.push(format!("{README} is too short to help anybody. Say what the plugin does, which programs must be installed, and which settings it asks for."));
        }
    }
    if let Some(text) = texts.get(MANIFEST) {
        let (m, found) = check_manifest(text, &folder, rules);
        out.extend(found);
        // (code that is no text at all was said above)
        if let (Some(m), true) = (m, texts.contains_key(CODE)) {
            match std::fs::read(dir.join(CODE)) {
                Ok(code) if code.len() <= FILES[2].1 => out.extend(check_code(&m, &code)),
                _ => {}
            }
        }
    }
    out
}

/// A plugin's manifest and code as the app takes them from a folder: checked first by `check_folder`.
pub fn read_folder(dir: &Path) -> Result<(Manifest, Vec<u8>), String> {
    let m: Manifest = serde_json::from_slice(&std::fs::read(dir.join(MANIFEST)).map_err(|e| format!("{MANIFEST}: {e}"))?).map_err(|e| format!("{MANIFEST}: {e}"))?;
    let code = std::fs::read(dir.join(CODE)).map_err(|e| format!("{CODE}: {e}"))?;
    Ok((Manifest { sha256: sha256_hex(&code), ..m }, code))
}

// --- running it once

/// The made-up export a plugin is tried on.
pub const TRY_NAME: &str = "Made-up Game";
pub const TRY_VERSION: &str = "1.2.3";

/// Waits until a program just written can be started. Another thread that starts a program of its own at that moment
/// holds the file open for writing until its child is under way, and Linux starts no file that is open for writing.
#[cfg(unix)]
fn startable(program: &Path) {
    for _ in 0..200 {
        match std::process::Command::new(program).output() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => std::thread::sleep(std::time::Duration::from_millis(10)),
            _ => return,
        }
    }
}

/// Runs a plugin once as it would run after an export: against a made-up export in a folder of its own, with a
/// stand-in for every program its manifest names put first on PATH (each prints one line and ends with 0), the
/// settings set to their `example` (else their `default`), and every variable of `permissions.env` set to a made-up
/// value. The plugin's log when it ends without a Lua error; else what went wrong, as a sentence for its author.
/// Nothing real is run: a plugin can run only what its manifest names, and each of those is a stand-in here.
pub fn try_out(dir: &Path) -> Result<Vec<String>, String> {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let (mut m, code) = read_folder(dir)?;
    // (its author tries it, as when it is loaded from this folder: whether its programs are on the list of the registry
    // is `check_programs`' to say)
    m.folder = dir.to_string_lossy().to_string();
    let work = std::env::temp_dir().join(format!("pxs-plugin-try-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&work);
    let result = (|| -> Result<Vec<String>, String> {
        let io = |e: std::io::Error| format!("the made-up export could not be written: {e}");
        let (bin, export) = (work.join("bin"), work.join("made-up-game"));
        std::fs::create_dir_all(&bin).map_err(io)?;
        std::fs::create_dir_all(export.join("data")).map_err(io)?;
        std::fs::write(export.join("data/game.json"), format!(r#"{{"name":"{TRY_NAME}","version":"{TRY_VERSION}"}}"#)).map_err(io)?;
        std::fs::write(export.join("pixelart-player"), b"a stand-in for the player").map_err(io)?;
        let target = m.targets.first().cloned().unwrap_or_else(|| "linux-x86_64".into());
        let archive = work.join(format!("made-up-game-{target}.tar.gz"));
        std::fs::write(&archive, b"a stand-in for the archive").map_err(io)?;
        for name in &m.permissions.exec {
            if plugin::refused(name).is_some() {
                continue; // (the sandbox refuses it; no stand-in is written under such a name)
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let p = bin.join(name);
                std::fs::write(&p, format!("#!/bin/sh\necho \"stand-in for {name}: $*\"\n")).map_err(io)?;
                std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).map_err(io)?;
                startable(&p);
            }
            #[cfg(not(unix))]
            std::fs::write(bin.join(format!("{name}.cmd")), format!("@echo stand-in for {name}: %*\r\n")).map_err(io)?;
        }
        let settings: BTreeMap<String, String> = m.settings.iter().filter_map(|s| Some((s.key.clone(), s.example.clone().or_else(|| s.default.clone())?))).collect();
        let env: BTreeMap<String, String> = m.permissions.env.iter().map(|k| (k.clone(), "made-up-value".to_string())).collect();
        let info = plugin::ExportInfo { dir: export, archive, target, name: TRY_NAME.into(), version: TRY_VERSION.into() };
        let run = plugin::run(&m, &code, &settings, &env, &info, &[bin]);
        if run.ok {
            return Ok(run.log);
        }
        let last = run.log.last().cloned().unwrap_or_default();
        Err(format!(
            "{CODE} did not get through a made-up export (settings at their “example”, each program a stand-in that prints one line and ends with 0): {last}. Make it run through with these.",
        ))
    })();
    let _ = std::fs::remove_dir_all(&work);
    result
}

// --- the registry's own files, and the index

/// What is wrong with the registry beside its plugins: its categories, its list of ours, files that do not belong.
pub fn check_registry(dir: &Path) -> Vec<String> {
    let mut out = vec![];
    let rules = match Rules::read(dir) {
        Ok(r) => r,
        Err(e) => return vec![e],
    };
    if rules.categories.is_empty() || rules.categories.len() > MAX_CATEGORIES {
        out.push(format!("CATEGORIES.json holds {} categories; it is 1 to {MAX_CATEGORIES} (a handful that a person takes in at a glance).", rules.categories.len()));
    }
    let mut seen = BTreeSet::new();
    for c in &rules.categories {
        if !id_ok(&c.id) || !seen.insert(&c.id) {
            out.push(format!("CATEGORIES.json: “{}” is no id of its own (a-z, 0-9, dashes; each once).", c.id));
        }
        if !(3..=30).contains(&chars(&c.name)) || !(20..=120).contains(&chars(&c.about)) {
            out.push(format!("CATEGORIES.json: “{}” needs a name of 3 to 30 characters and one line of 20 to 120 that says what its plugins do.", c.id));
        }
    }
    let ids = plugin_ids(dir);
    for id in &rules.ours {
        if !ids.contains(id) {
            out.push(format!("OURS lists “{id}”, and there is no such plugin."));
        }
    }
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| !e.path().is_dir()) {
        let name = e.file_name().to_string_lossy().to_string();
        if !OWN.contains(&name.as_str()) {
            out.push(format!("{name} does not belong in plugins/. Beside the plugins' folders there are only: {}.", OWN.join(", ")));
        }
    }
    for id in &ids {
        let m = std::fs::read(dir.join(id).join(MANIFEST)).ok().and_then(|b| serde_json::from_slice::<Manifest>(&b).ok());
        out.extend(m.iter().flat_map(|m| check_programs(&m.permissions)).map(|f| format!("{id}: {f}")));
    }
    // (two plugins that show under the same name could not be told apart in the catalogue)
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    for id in &ids {
        let name = std::fs::read(dir.join(id).join(MANIFEST)).ok().and_then(|b| serde_json::from_slice::<Manifest>(&b).ok()).map(|m| m.name.trim().to_lowercase());
        if let Some(other) = name.and_then(|n| names.insert(n, id.clone())) {
            out.push(format!("{id} and {other} have the same name. Give one of them another."));
        }
    }
    out
}

#[derive(Serialize)]
struct IndexRules<'a> {
    reserved: &'a [&'a str],
    refused_exec: &'a [&'a str],
    /// the files a plugin is, each with the most bytes it may have
    files: BTreeMap<&'a str, usize>,
}

#[derive(Serialize)]
struct IndexFile {
    path: String,
    sha256: String,
    size: usize,
}

#[derive(Serialize)]
struct IndexPlugin {
    id: String,
    name: String,
    version: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    kind: String,
    about: String,
    author: String,
    ours: bool,
    licence: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    homepage: String,
    category: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    engine: String,
    targets: Vec<String>,
    permissions: Permissions,
    settings: Vec<pxs_api::store::Setting>,
    entry: String,
    /// of the entry
    sha256: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    stub: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    withdrawn: String,
    file_list: Vec<IndexFile>,
}

#[derive(Serialize)]
struct Index<'a> {
    format: u32,
    rules: IndexRules<'a>,
    categories: &'a [Category],
    plugins: Vec<IndexPlugin>,
}

/// `index.json` as the folders make it: the categories, every plugin's manifest with whether it is ours, and each of
/// its files with its sha256 and size. The same folders give the same bytes; a test fails when the file in the
/// repository is not what this writes. The server serves from a copy of it (and of the files it names).
pub fn index(dir: &Path) -> Result<String, String> {
    let rules = Rules::read(dir)?;
    let mut plugins = vec![];
    for id in plugin_ids(dir) {
        let at = dir.join(&id);
        let m: Manifest = serde_json::from_slice(&std::fs::read(at.join(MANIFEST)).map_err(|e| format!("{id}/{MANIFEST}: {e}"))?).map_err(|e| format!("{id}/{MANIFEST}: {e}"))?;
        let mut file_list = vec![];
        for (name, _) in FILES {
            let data = std::fs::read(at.join(name)).map_err(|e| format!("{id}/{name}: {e}"))?;
            file_list.push(IndexFile { path: name.to_string(), sha256: sha256_hex(&data), size: data.len() });
        }
        let sha256 = file_list.iter().find(|f| f.path == CODE).map(|f| f.sha256.clone()).unwrap_or_default();
        plugins.push(IndexPlugin {
            ours: rules.ours.contains(&id),
            id,
            name: m.name,
            version: m.version,
            kind: m.kind,
            about: m.about,
            author: m.author,
            licence: m.licence,
            homepage: m.homepage,
            category: m.category,
            engine: m.engine,
            targets: m.targets,
            permissions: m.permissions,
            settings: m.settings,
            entry: CODE.to_string(),
            sha256,
            stub: m.stub,
            withdrawn: m.withdrawn,
            file_list,
        });
    }
    let rules_out = IndexRules { reserved: &RESERVED, refused_exec: plugin::SHELLS, files: FILES.iter().copied().collect() };
    let index = Index { format: 1, rules: rules_out, categories: &rules.categories, plugins };
    Ok(serde_json::to_string_pretty(&index).map_err(|e| e.to_string())? + "\n")
}

/// Where the registry is in this repository.
pub fn here() -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins");
    dir.canonicalize().unwrap_or(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mail_addresses_are_found_and_other_ats_are_not() {
        assert_eq!(mail_in("write to someone@example.org, please"), Some("someone@example.org"));
        assert_eq!(mail_in("Ann <ann.b+plugins@mail.sub.example.org>"), Some("ann.b+plugins@mail.sub.example.org"));
        assert_eq!(mail_in("ends with one: a@b.example."), Some("a@b.example"));
        for none in ["@someone on itch.io", "user@localhost", "a @ b.c", "price @ 3.50", "no at all", "x@y.1"] {
            assert_eq!(mail_in(none), None, "{none}");
        }
    }

    #[test]
    fn the_words_of_lua_are_read_without_its_comments() {
        let toks = tokens("#!x\nlocal s = plugin.settings -- os.exit()\n--[==[ io.open ]==]\nplugin.exec('a\\tb', {\"x\"}) [[os]] .. 1.5e3");
        let names: Vec<&str> = toks.iter().filter_map(|(t, _)| if let Tok::Name(n) = t { Some(n.as_str()) } else { None }).collect();
        assert_eq!(names, ["local", "s", "plugin", "settings", "plugin", "exec"]);
        assert!(toks.contains(&(Tok::Str("a\\tb".into(), true), 4)) && toks.contains(&(Tok::Str("os".into(), false), 4)) && toks.contains(&(Tok::Dots, 4)));
    }

    #[test]
    fn ids_are_lowercase_words_with_dashes() {
        for ok in ["itch-butler", "steamworks", "s3", "my-upload-2"] {
            assert!(id_ok(ok), "{ok}");
        }
        for bad in ["a", "Itch", "my_upload", "my upload", "-x", "x-", "a--b", "ünï", "a.b", &"x".repeat(41)] {
            assert!(!id_ok(bad), "{bad}");
        }
    }
}
