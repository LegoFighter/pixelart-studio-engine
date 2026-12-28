//! A maker's whole way through the app, from the first start with nothing to a posted game's page, with a stand-in for
//! the AI that speaks to the app as the real ones do (over the bridge's own door). What each stop protects stands
//! beside it. PXS_PICTURES=<dir> leaves a picture of every stop (PXS_PICTURES_LANG, PXS_PICTURES_SIZE=<w>x<h>).

use crate::app::{Editor, View};
use crate::builds::tests::{Fake, Harness, until, world};
use crate::i18n::tr;
use egui_kittest::kittest::Queryable;
use pxs_runtime::sheet::Image;
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::time::Duration;

/// The app with nobody signed in and no game, as it is after the double click.
pub fn begin(f: &Fake, (w, h): (f32, f32)) -> Harness {
    crate::TEST_DIR.set(Some(f.dir.clone()));
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(w, h)).with_accessibility_check(false).renderer(crate::raster::seen::Seen).build_eframe(|cc| Editor::new(cc, None, None));
    let dead = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    h.state_mut().client = pxs_api::Client::new(&format!("http://{dead}"), None);
    if let Ok(l) = std::env::var("PXS_PICTURES_LANG") {
        crate::i18n::set(&l);
        crate::theme::apply(&h.ctx);
    }
    until(&mut h, "the games were looked for", |e| e.files.read);
    h.run_steps(3);
    h
}

fn size() -> (f32, f32) {
    std::env::var("PXS_PICTURES_SIZE").ok().and_then(|v| v.split_once('x').map(|(w, h)| (w.parse().unwrap(), h.parse().unwrap()))).unwrap_or((1400.0, 860.0))
}

/// How many pixels a picture has to a point of the window: 1, or what PXS_PICTURES_SCALE says.
pub fn scale() -> f32 {
    std::env::var("PXS_PICTURES_SCALE").ok().and_then(|k| k.parse().ok()).unwrap_or(1.0)
}

pub fn shot(h: &Harness, name: &str) -> Image {
    let s = h.ctx.content_rect().size() * h.ctx.pixels_per_point();
    let i = crate::raster::seen::picture(&h.ctx, h.output(), s.x.round() as u32, s.y.round() as u32);
    if let Ok(dir) = std::env::var("PXS_PICTURES") {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(format!("{dir}/{name}.png"), i.to_png()).unwrap();
    }
    i
}

fn press(h: &mut Harness, label: &str) {
    let label = tr(label);
    h.get_by_label(&label).click_accesskit();
    h.run_steps(3);
}

fn shown(h: &Harness, words: &str) -> bool {
    h.query_all_by_label_contains(words).next().is_some()
}

/// What the AI's program sends, on a thread of its own as it would, while the window goes on.
pub fn ai(h: &mut Harness, method: &str, params: Value) -> Value {
    let (url, auth) = h.state().mcp.address().expect("the AI's door is open");
    let at = url.trim_start_matches("http://").trim_end_matches("/mcp").to_string();
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string();
    let asks = std::thread::spawn(move || {
        let mut s = std::net::TcpStream::connect(&at).unwrap();
        write!(s, "POST /mcp HTTP/1.1\r\nHost: {at}\r\n{auth}\r\nX-Client: claude-ai\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        let mut all = String::new();
        s.read_to_string(&mut all).unwrap();
        serde_json::from_str::<Value>(all.split_once("\r\n\r\n").unwrap().1).unwrap()
    });
    while !asks.is_finished() {
        h.run_steps(1);
        std::thread::sleep(Duration::from_millis(5));
    }
    h.run_steps(2);
    asks.join().unwrap()["result"].clone()
}

pub fn tool(h: &mut Harness, name: &str, args: Value) -> Value {
    ai(h, "tools/call", json!({ "name": name, "arguments": args }))
}

fn text(r: &Value) -> String {
    r["content"].as_array().unwrap().iter().filter_map(|c| c["text"].as_str()).collect::<Vec<_>>().join("\n")
}

/// The little game the stand-in writes: a lamp on a hill, a boat that comes and goes.
pub const MAIN: &str = r##"
local t = 0
function init() lamp = { x = 250, y = 60 } boat = 60 end
function update(dt) t = t + dt if input.down("right") then boat = boat + 1 end if input.down("left") then boat = boat - 1 end end
function draw()
  gfx.clear("#1a2342")
  for y = 0, 7 do gfx.rect(0, y * 14, 384, 14, ({"#141a38","#182046","#1f2a57","#283668","#34457a","#44588c","#5a6f9e","#7888ae"})[y + 1]) end
  gfx.rect(0, 112, 384, 104, "#10304a")
  for i = 0, 40 do gfx.rect((i * 53 + math.floor(t * 9)) % 384, 118 + i * 23 % 92, 9, 1, "#2c5f7d") end
  gfx.rect(220, 104, 164, 20, "#24402f") gfx.rect(236, 98, 148, 8, "#355c3c")
  gfx.rect(lamp.x, lamp.y, 14, 40, "#e8dcc8") gfx.rect(lamp.x, lamp.y + 12, 14, 8, "#c23b3b") gfx.rect(lamp.x + 2, lamp.y - 8, 10, 8, "#ffd66b")
  gfx.rect(boat, 146, 34, 8, "#7a4a2a") gfx.rect(boat + 4, 154, 26, 3, "#54321d") gfx.rect(boat + 16, 124, 2, 22, "#c9b48e") gfx.rect(boat + 18, 126, 12, 14, "#f1e6cf")
end
"##;

#[test]
fn a_maker_comes_all_the_way() {
    let f = world();
    let mut h = begin(&f, size());
    // the first thing is the one thing to press, in the middle of the window; nothing was asked of anybody
    assert!(h.state().view == View::Games && h.state().tiles().is_empty());
    let first = h.get_by_label(&tr("New game")).rect();
    assert!(first.area() > 0.5 * h.ctx.content_rect().area(), "the first page is one button: {first:?}");
    shot(&h, "01-first");
    // one press, and the cards lie there
    press(&mut h, "New game");
    assert!(h.state().view == View::New);
    let cards = |h: &Harness| h.query_all_by_label_contains(&tr("Draw again")).count();
    assert_eq!(cards(&h), 3);
    std::thread::sleep(Duration::from_millis(900));
    h.run_steps(2);
    shot(&h, "02-cards");
    press(&mut h, "Make this");
    // the game is there (its file is written), and the way to an AI comes before it, once
    assert!(h.state().view == View::Connect && h.state().file_only() && h.state().empty_game());
    let name = h.state().project.as_ref().unwrap().name.clone();
    shot(&h, "03-connect");
    press(&mut h, "Open Claude");
    shot(&h, "04-connect-waits");
    ai(&mut h, "initialize", json!({ "protocolVersion": "2025-06-18", "clientInfo": { "name": "claude-ai", "version": "1" } }));
    until(&mut h, "the page goes on by itself", |e| e.view == View::Play);
    h.run_steps(2);
    let say = tr("Open my game “{1}” in the pixelart.studio Engine. Ask me how it should look, then build a first small step of it.").replace("{1}", &name);
    assert!(shown(&h, &say), "the sentence for the AI is not there");
    shot(&h, "05-tell");
    // the AI looks: it has the cards, and is told how to begin
    let game = text(&tool(&mut h, "game", json!({})));
    assert!(game.contains("begun_with") && game.contains("THE LOOK FIRST, THEN SOMETHING TO PLAY"), "{game}");
    shot(&h, "06-at-work");
    tool(&mut h, "design", json!({ "part": "art", "with": { "mood": "Dusk over cold water, one warm lamp.", "view": "side", "never": "Pure black", "palette": ["night #1a2342 the sky", "sea #10304a", "lamp #ffd66b", "stone #e8dcc8"] } }));
    let mut def: Value = serde_json::from_slice(&h.state().work.files["game.json"]).unwrap();
    def["idea"] = json!({ "goal": "Row every lost boat home before the lamp burns down.", "action": "You row, and carry oil up to the lamp.", "resistance": "The tide turns every minute.", "twist": "The light pulls the boats, and you too.", "differs": "Nobody steers: you move the light." });
    tool(&mut h, "write", json!({ "path": "game.json", "text": serde_json::to_string_pretty(&def).unwrap() }));
    let r = tool(&mut h, "write", json!({ "path": "scripts/main.lua", "text": MAIN }));
    assert!(r["isError"] != true, "{r}");
    // it runs by itself, as it is written: the maker presses nothing
    until(&mut h, "the game runs", |e| e.view == View::Play && e.play.is_some());
    for _ in 0..30 {
        h.run_steps(1);
    }
    assert_eq!(h.state().play.as_ref().unwrap().rt.error, None);
    let size = |h: &Harness| h.state().stage_rect();
    let place = size(&h).expect("the game's place");
    shot(&h, "07-plays");
    // a change that does not run: the last good one goes on, and one line says so
    tool(&mut h, "write", json!({ "path": "scripts/main.lua", "text": MAIN.replace("function draw()", "function draw() nothing.at.all()") }));
    until(&mut h, "the change was tried", |e| e.newest_is_behind());
    h.run_steps(3);
    assert!(h.state().play.as_ref().is_some_and(|p| p.rt.error.is_none()), "the good one stopped");
    assert!(shown(&h, &tr("The newest change does not run yet. Your AI can see why.")));
    shot(&h, "08-last-good");
    tool(&mut h, "write", json!({ "path": "scripts/main.lua", "text": MAIN }));
    until(&mut h, "it runs again", |e| !e.newest_is_behind());

    // "Show it": the game holds, and stays where and as large as it was; a press marks a place, a few words go with it
    press(&mut h, "Show it");
    assert_eq!(size(&h), Some(place), "the picture moved");
    shot(&h, "09-show");
    let tap = |h: &mut Harness, x: f32, y: f32| {
        let at = place.lerp_inside(egui::vec2(x, y));
        h.hover_at(at);
        h.drag_at(at);
        h.drop_at(at);
        h.run_steps(3);
    };
    tap(&mut h, 0.67, 0.27);
    assert_eq!(size(&h), Some(place), "the picture moved for the words");
    h.key_down(egui::Key::A);
    h.input_mut().events.push(egui::Event::Text(tr("The lamp is too small")));
    h.run_steps(2);
    shot(&h, "10-words");
    press(&mut h, "Done");
    assert_eq!(h.state().notes.len(), 1, "no place was marked");
    assert_eq!(size(&h), Some(place));
    h.run_steps(3);
    shot(&h, "11-marked");
    // the AI gets the place, the words, the picture and the state, and the mark goes once it says that it is done
    let r = tool(&mut h, "listen", json!({ "wait": 0 }));
    let said = text(&r);
    assert!(said.contains(&tr("The lamp is too small")) && r["content"].as_array().unwrap().iter().any(|c| c["type"] == "image"), "{said}");
    let n = h.state().notes[0].n;
    tool(&mut h, "listen", json!({ "wait": 0, "done": [n] }));
    assert!(h.state().notes.is_empty());

    // the three pages and the rest, as they are now
    for (view, name) in [(View::ArtDirection, "12-art"), (View::CoreMechanic, "13-mechanic"), (View::Story, "14-story"), (View::Share, "15-share"), (View::Settings, "16-gear"), (View::SignIn, "17-sign-in"), (View::Games, "18-wall")] {
        h.state_mut().view = view;
        for _ in 0..12 {
            h.run_steps(2);
            std::thread::sleep(Duration::from_millis(60));
        }
        shot(&h, name);
    }
    // the game is still open behind the wall, and there is nothing to lose: its file has it all
    let file = h.state().file.as_ref().unwrap().path.clone();
    until(&mut h, "the file is written", |e| e.work.dirty.is_empty() && !e.files.writing);
    assert_eq!(pxs_pxge::read_file(&file).unwrap().files["scripts/main.lua"], MAIN.as_bytes());
}

/// The page that waits for the browser, with the code to compare, and the one before it.
#[test]
fn signing_in_shows_the_code() {
    let f = world();
    let mut h = begin(&f, size());
    h.state_mut().view = View::SignIn;
    h.run_steps(3);
    shot(&h, "30-sign-in");
    let c = pxs_api::Connect { code: "AB-12".into(), verify_url: "https://pixelart.studio/app/connect".into(), poll_token: "t".into(), interval: 600, expires_in: 600 };
    h.state().jobs.sender().0.send(crate::app::Msg::ConnectStarted(Ok(c))).unwrap();
    h.run_steps(3);
    assert!(h.state().signin.is_some() && shown(&h, "AB-12") && shown(&h, &tr("Open the page again")));
    shot(&h, "31-sign-in-waits");
}
