//! The way of a maker's AI to the Engine. The AI's program (the Claude app, Cursor, Claude Code, Codex) starts this
//! same binary with `--mcp` and speaks MCP with it over its standard input and output; what it asks of the game goes on
//! to the Engine that is open on this computer, over its local MCP (mcp.rs). So the program is told once where the
//! Engine is, and never an address or a key: those are new at every start of the Engine, which leaves them in a file of
//! its data folder that only this person's programs can read (`NOTE`).
//!
//! What needs no game and no server (its tools, the guide, the book of examples) the bridge answers itself, also while no
//! Engine is open. It opens none and starts nothing.

use serde_json::{Value, json};
use std::ffi::OsStr;
use std::io::{BufRead, Read, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The name an AI's program knows the Engine by.
pub const NAME: &str = "pixelart-engine";
/// Where the Engine that is open says how it is reached.
const NOTE: &str = "ai.json";
/// The longest an answer may take: `listen` waits 50 seconds.
const LONG: Duration = Duration::from_secs(120);

/// Why nothing answers: no Engine is open, or the one that is open takes no AI yet.
fn closed(dir: &Path) -> String {
    match crate::link::runs(dir) {
        true => "The pixelart.studio Engine is open on this computer, but it takes no AI yet. Ask your person to open its settings and press “Connect your AI” there (or “Switch it on again”, if one was connected before): as soon as that page is open it answers. Then call this again.",
        false => "The pixelart.studio Engine is not open on this computer. Ask your person to open it, then call this again. The guide and the book of examples answer without it.",
    }
    .into()
}

// --- the Engine's side

/// Says how the open Engine is reached; readable for this person alone.
pub fn note(dir: &Path, port: u16, token: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut o = std::fs::OpenOptions::new();
    o.create(true).write(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    let path = dir.join(NOTE);
    // (one left by a start before may have other rights: it is made anew)
    let _ = std::fs::remove_file(&path);
    o.open(path)?.write_all(json!({ "port": port, "token": token }).to_string().as_bytes())
}

/// What stands in the note: the port and the token.
#[cfg(test)]
pub fn noted(dir: &Path) -> Option<(u16, String)> {
    let v: Value = serde_json::from_slice(&std::fs::read(dir.join(NOTE)).ok()?).ok()?;
    Some((v["port"].as_u64()? as u16, v["token"].as_str()?.to_string()))
}

/// The Engine closes, or its MCP is switched off.
pub fn forget(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(NOTE));
}

// --- the AI's side

/// `--mcp`: speaks MCP until the input ends.
pub fn run(dir: &Path) {
    let out = Arc::new(Mutex::new(std::io::stdout()));
    speak(std::io::stdin().lock(), move |answer| {
        let mut out = out.lock().unwrap();
        let _ = writeln!(out, "{answer}");
        let _ = out.flush();
    }, dir);
}

/// One message a line, as the MCP's standard input has it. What goes to the Engine goes on a thread of its own: while it
/// listens for a minute, it can be asked other things.
fn speak(input: impl BufRead, say: impl Fn(Value) + Send + Clone + 'static, dir: &Path) {
    let mut client = String::new();
    let mut threads = vec![];
    for line in input.lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let asked: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
        let method = asked.get("method").and_then(Value::as_str).unwrap_or("").to_string();
        if method == "initialize" {
            client = asked.pointer("/params/clientInfo/name").and_then(Value::as_str).unwrap_or("").chars().filter(|c| c.is_ascii_graphic()).take(60).collect();
            // (the Engine hears at once that an AI is there: the page that waits for it goes on)
            let (dir, client) = (dir.to_path_buf(), client.clone());
            std::thread::spawn(move || ask(&dir, &client, r#"{"jsonrpc":"2.0","id":0,"method":"ping"}"#));
        }
        let here = asked.pointer("/params/name").and_then(Value::as_str).is_some_and(|t| crate::mcp::needs_no_engine(t, asked.pointer("/params/arguments").unwrap_or(&Value::Null)));
        if method != "tools/call" || here {
            if let Some(answer) = crate::mcp::alone(line.as_bytes()) {
                say(answer);
            }
            continue;
        }
        let (dir, client, say) = (dir.to_path_buf(), client.clone(), say.clone());
        let id = asked.get("id").cloned();
        threads.push(std::thread::spawn(move || {
            let answer = ask(&dir, &client, &line).unwrap_or_else(|why| json!({ "jsonrpc": "2.0", "id": id, "result": { "content": [{ "type": "text", "text": why }], "isError": true } }));
            if id.is_some() {
                say(answer);
            }
        }));
        threads.retain(|t| !t.is_finished());
    }
    for t in threads {
        let _ = t.join();
    }
}

/// Asks the Engine that is open; in words why there is no answer.
fn ask(dir: &Path, client: &str, body: &str) -> Result<Value, String> {
    let shut = || closed(dir);
    let note: Value = std::fs::read(dir.join(NOTE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or_else(shut)?;
    let (port, token) = (note["port"].as_u64().and_then(|p| u16::try_from(p).ok()).ok_or_else(shut)?, note["token"].as_str().ok_or_else(shut)?);
    let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).map_err(|_| shut())?;
    let gone = |_| "The Engine did not answer. Is its window open, and not minimized?".to_string();
    s.set_read_timeout(Some(LONG)).map_err(gone)?;
    write!(s, "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {token}\r\nX-Client: {client}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).map_err(gone)?;
    let mut all = vec![];
    s.read_to_end(&mut all).map_err(gone)?;
    let at = all.windows(4).position(|w| w == b"\r\n\r\n").ok_or_else(|| gone(std::io::ErrorKind::InvalidData.into()))?;
    if !all.starts_with(b"HTTP/1.1 200") {
        // (another program has the port of an Engine that was closed without a word)
        return Err(shut());
    }
    serde_json::from_slice(&all[at + 4..]).map_err(|e| gone(e.into()))
}

// --- what is told to the AI's program

/// This app as a program that is started. (Inside an AppImage the binary lies in a folder that is gone after it.)
fn exe() -> String {
    std::env::var_os("APPIMAGE").map(PathBuf::from).or_else(|| std::env::current_exe().ok()).unwrap_or_else(|| "pixelart-studio-engine".into()).to_string_lossy().into_owned()
}

/// Its arguments: the data folder goes along where another than the usual one is in use, for a program started by
/// another one does not have to know of it.
fn args() -> Vec<String> {
    let own = std::env::var_os("PXS_DATA_DIR").is_some() || std::env::var_os("XDG_DATA_HOME").is_some();
    let mut out = vec!["--mcp".to_string()];
    out.extend(own.then(|| crate::app::data_dir().to_string_lossy().into_owned()));
    out
}

fn quoted(s: &str) -> String {
    let plain = s.chars().all(|c| c.is_alphanumeric() || "/._-:\\+@~".contains(c));
    if plain { s.to_string() } else if cfg!(windows) { format!("\"{s}\"") } else { format!("'{}'", s.replace('\'', "'\\''")) }
}

fn line(start: &str) -> String {
    let all: Vec<String> = std::iter::once(exe()).chain(args()).map(|a| quoted(&a)).collect();
    format!("{start} {NAME} -- {}", all.join(" "))
}

/// The line that adds the Engine to Claude Code, and to Codex, for everything this person does with them.
pub fn claude_line() -> String {
    line("claude mcp add -s user")
}
pub fn codex_line() -> String {
    line("codex mcp add")
}

/// The link that adds it to Cursor, which asks first.
pub fn cursor_link() -> String {
    let config = json!({ "command": exe(), "args": args() }).to_string();
    let config: String = pxs_api::base64(config.as_bytes()).bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    format!("cursor://anysphere.cursor-deeplink/mcp/install?name={NAME}&config={config}")
}

/// What the Claude app is handed: a bundle (.mcpb, a zip) that holds nothing but the Engine's name, its picture and how
/// it is started.
fn manifest() -> Value {
    let (exe, args) = (exe(), args());
    json!({
        "manifest_version": "0.3",
        "name": NAME,
        "display_name": "pixelart.studio Engine",
        "version": pxs_api::VERSION,
        "description": "Build your game together with Claude: it writes the game, and the Engine on this computer shows it to you.",
        "author": { "name": "pixelart.studio", "url": "https://pixelart.studio" },
        "icon": "icon.png",
        "server": { "type": "binary", "entry_point": exe, "mcp_config": { "command": exe, "args": args, "env": {} } },
        "tools_generated": true,
        "compatibility": { "platforms": ["darwin", "win32", "linux"] },
    })
}

pub fn bundle(dir: &Path) -> Result<PathBuf, String> {
    let path = dir.join("pixelart-studio-engine.mcpb");
    let icon = pxs_runtime::sheet::Image { w: 256, h: 256, rgba: crate::icon::rgba(256) }.to_png();
    let words = |e: String| crate::i18n::tr("The file for Claude could not be written.") + " " + &e;
    std::fs::create_dir_all(dir).map_err(|e| words(e.to_string()))?;
    pxs_export::zip_of(&path, &[("manifest.json", serde_json::to_vec_pretty(&manifest()).unwrap()), ("icon.png", icon)]).map_err(words)?;
    Ok(path)
}

/// Opens a page in the browser. (Like everything that starts another program: not in a test.)
pub fn web(url: &str) {
    if !cfg!(test) {
        let _ = webbrowser::open(url);
    }
}

/// Opens a file or a link with whatever the system has for it.
pub fn open(what: impl AsRef<OsStr>) {
    if cfg!(test) {
        return;
    }
    let program = if cfg!(target_os = "macos") { "open" } else if cfg!(windows) { "explorer" } else { "xdg-open" };
    if let Ok(mut child) = std::process::Command::new(program).arg(what).spawn() {
        std::thread::spawn(move || child.wait());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builds::tests::{until, world};
    use crate::savefile::tests::signed_out;

    // An AI's program that starts the bridge has the tools at once, is told what to do while no Engine is open, and
    // reaches the game once one is. The Engine knows its name from then on.
    #[test]
    fn an_ai_reaches_the_open_game() {
        let f = world();
        let mut h = signed_out(&f, None);
        let dir = f.dir.clone();
        let talk = |dir: &Path, lines: &[Value]| -> Vec<Value> {
            let said = Arc::new(Mutex::new(vec![]));
            let (all, to) = (lines.iter().map(|l| l.to_string() + "\n").collect::<String>(), said.clone());
            speak(std::io::Cursor::new(all), move |v| to.lock().unwrap().push(v), dir);
            let mut said = Arc::try_unwrap(said).unwrap().into_inner().unwrap();
            said.sort_by_key(|v| v["id"].as_i64());
            said
        };
        let hello = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18", "clientInfo": { "name": "claude-ai", "version": "1" } } });
        let game = json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "game", "arguments": {} } });
        let lines = [hello, json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }), json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }), game, json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "name": "guide", "arguments": { "topic": "index" } } })];
        let said = talk(&dir, &lines);
        assert_eq!(said.len(), 4);
        assert_eq!(said[0]["result"]["protocolVersion"], "2025-06-18");
        assert!(said[1]["result"]["tools"].as_array().unwrap().iter().any(|t| t["name"] == "listen"));
        assert!(said[2]["result"]["isError"] == true && said[2]["result"]["content"][0]["text"].as_str().unwrap().contains("not open"));
        assert!(said[3]["result"]["content"][0]["text"].as_str().unwrap().len() > 100, "the guide needs no Engine");

        // the maker connects one, with a new game open
        h.state_mut().make_game(crate::newgame::Drawn { own: true, title: "Tin Moon".into(), ..Default::default() });
        h.run_steps(3);
        // (the page that connects one lets it in while it is open, whatever was pressed on it; whoever leaves it and nobody
        // came has let nobody in)
        assert!(h.state().view == crate::app::View::Connect && dir.join(NOTE).exists() && !h.state().prefs.mcp);
        h.state_mut().view = crate::app::View::Play;
        h.run_steps(2);
        assert!(!dir.join(NOTE).exists() && !h.state().mcp.on());
        h.state_mut().view = crate::app::View::Connect;
        h.run_steps(2);
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&dir.join(NOTE).metadata().unwrap().permissions()) & 0o777, 0o600);
        let at = dir.clone();
        let there = std::thread::spawn(move || talk(&at, &lines));
        until(&mut h, "the AI is known", |e| e.prefs.ai == "claude-ai");
        for _ in 0..4000 { // (it is done in a moment; a busy computer takes longer)
            if there.is_finished() {
                break;
            }
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(5));
        }
        let said = there.join().unwrap();
        let text = said[2]["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("Tin Moon") && text.contains("THE LOOK FIRST, THEN SOMETHING TO PLAY"), "{text}");
        h.run_steps(2);
        let e = h.state_mut();
        assert!(e.view == crate::app::View::Play && e.ai_name() == "Claude", "the page went on: {:?}", e.view);
        assert!(e.prefs.mcp && e.mcp.on(), "it came once: it is let in from then on");
        // switched off, nothing is left behind
        e.set_mcp(false);
        assert!(!dir.join(NOTE).exists());
    }

    // The bridge tells an Engine that is closed from one that is open and takes no AI: the maker does something else about
    // each.
    #[test]
    fn it_says_what_is_missing() {
        let f = world();
        let why = || ask(&f.dir, "claude-ai", "{}").unwrap_err();
        assert!(why().contains("is not open on this computer") && !why().contains("Connect your AI"), "{}", why());
        let open = crate::link::alone(&f.dir).unwrap();
        assert!(why().contains("is open on this computer") && why().contains("press “Connect your AI”"), "{}", why());
        drop(open);
        assert!(why().contains("is not open"));
        // (a note of an Engine that was closed without a word leads nowhere)
        note(&f.dir, 9, "old").unwrap();
        assert!(why().contains("is not open"));
    }

    // Our own whole games come from pixelart.studio, and the open Engine asks there: the bridge has nobody to ask, and
    // must not wait for one. The guide and the book it answers itself.
    #[test]
    fn our_own_games_go_to_the_open_engine() {
        let (base, _seen) = crate::stub::site(|asked| match asked.at() {
            "/api/app/ours" => (200, "application/json", r#"{"games":[{"id":"tide-broker","name":"Tide Broker","line":"Buy the tide."}]}"#.to_string()),
            _ => (404, "application/json", "{}".to_string()),
        });
        let f = world();
        let tool = |name: &str, args: Value| json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
        let talk = |line: Value| {
            let (say, said) = std::sync::mpsc::channel();
            let at = std::time::Instant::now();
            speak(std::io::Cursor::new(line.to_string() + "\n"), move |v| say.send(v).unwrap(), &f.dir);
            assert!(at.elapsed() < Duration::from_secs(10), "{line} took {:?}", at.elapsed());
            said.recv().unwrap()["result"]["content"][0]["text"].as_str().unwrap().to_string()
        };
        // closed: said at once
        assert!(talk(tool("examples", json!({ "words": "our games" }))).contains("is not open"));
        assert!(talk(tool("example", json!({ "name": "tide-broker" }))).contains("is not open"));
        assert!(talk(tool("examples", json!({ "words": "cloud" }))).contains("book of examples"));
        assert!(talk(tool("example", json!({ "name": "lightning-herder/lightning-bolt" }))).contains("lightning"));
        assert!(talk(tool("guide", json!({}))).contains("## The game folder"));
        // open: from the server
        let open = crate::mcp::tests::open_engine(&f.dir, &base);
        let list = talk(tool("examples", json!({ "words": "Our games" })));
        assert!(list.contains("tide-broker: Tide Broker. Buy the tide."), "{list}");
        drop(open);
    }

    // What the programs are handed starts this very app.
    #[test]
    fn the_programs_are_told_where_the_engine_is() {
        let f = world();
        crate::TEST_DIR.set(Some(f.dir.clone()));
        let me = exe();
        let m = manifest();
        assert!(m["server"]["mcp_config"]["command"] == me.as_str() && m["server"]["mcp_config"]["args"][0] == "--mcp" && m["manifest_version"] == "0.3");
        assert!(claude_line().starts_with("claude mcp add -s user pixelart-engine -- ") && claude_line().contains("--mcp"));
        assert!(codex_line().starts_with("codex mcp add pixelart-engine -- "));
        assert!(cursor_link().starts_with("cursor://anysphere.cursor-deeplink/mcp/install?name=pixelart-engine&config="));
        let zip = std::fs::read(bundle(&f.dir).unwrap()).unwrap();
        assert!(zip.starts_with(b"PK"));
        assert_eq!(quoted("/opt/a b/engine"), if cfg!(windows) { "\"/opt/a b/engine\"".to_string() } else { "'/opt/a b/engine'".to_string() });
    }
}
