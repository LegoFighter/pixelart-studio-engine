//! The machine check of the book: every example is drawn by the runtime, headless, with the arguments its original
//! was photographed with, and compared with that photograph pixel by pixel. An example without an entry in its game's
//! `differences.json` must be the same in every pixel. An entry states how many pixels differ and by how much, with
//! what it comes from and the reason; the check holds the example to exactly those numbers, so nothing gets worse or
//! better unnoticed. The runtime's `gfx` draws what pixel-core drew, fractions included, so an entry is an example
//! that keeps a cheaper way than its original's (one: the bench's lamp of Matchbox Rally).
//!
//! An example is a part a whole game is later built from, so the check also holds it to what a game needs of it: a
//! function is drawn with further calls the original's run recorded (other arguments, other paths through it), each
//! against its own photograph; it draws the same on a later frame; it leaves the pen as it found it (blend, target,
//! layer, world) and makes no global; and within a game a colour's name means one colour.
//!
//! No Node here: the pictures and arguments are files of this repository (`book/<game>/<name>.png|json`), written by
//! `tools/book` from the games' own TypeScript.
//!
//! The examples in the manner of our large games have no such original (their `.json` says `"original": "engine"`):
//! they are written for the book, a person looks at what the Engine draws from them and approves it, and that picture
//! is what they are held to from then on. `BOOK_APPROVE=<game>/<name>,… cargo test -p pxs-book --test check approve`
//! writes it.
//!
//! `BOOK_SHEETS=<folder> cargo test -p pxs-book --test check contact_sheets` writes one contact sheet a game,
//! original beside engine, for the eye. `BOOK_COST=<file> cargo test --release -p pxs-book --test check cost` writes
//! what a frame of each example costs in the runtime's renderer.

use pxs_book::Example;
use pxs_runtime::gfx::{Align, Rgba, TextStyle};
use pxs_runtime::runtime::STEP;
use pxs_runtime::sheet::Image;
use pxs_runtime::{Frame, Input, MemSource, Runtime};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;

fn book() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("book")
}

fn read_json(path: &PathBuf) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// The last part of an example's name: `lightning-bolt` of `lightning-herder/lightning-bolt`.
fn stem(e: &Example) -> &str {
    e.name.rsplit('/').next().unwrap_or(&e.name)
}

/// One photograph of an original: the calls it was taken with, and where its picture lies on the surface.
struct Shot {
    calls: Vec<Value>,
    at: (u32, u32),
    size: (u32, u32),
    png: Vec<u8>,
}

/// What an example was photographed with. The first shot is the example's picture; the others are further calls of
/// the original's run, there so the port is the whole function and not the one call.
struct Fixture {
    surface: (u32, u32),
    background: String,
    shots: Vec<Shot>,
}

fn fixture(e: &Example) -> Result<Fixture, String> {
    let v = read_json(&book().join(format!("{}.json", e.name)))?;
    let pair = |v: &Value, k: &str| -> Result<(u32, u32), String> {
        let a = v[k].as_array().filter(|a| a.len() == 2).ok_or(format!("{}.json: no {k}", e.name))?;
        Ok((a[0].as_u64().unwrap_or(0) as u32, a[1].as_u64().unwrap_or(0) as u32))
    };
    let shot = |v: &Value, png: Vec<u8>| -> Result<Shot, String> { Ok(Shot { calls: v["calls"].as_array().cloned().ok_or(format!("{}.json: no calls", e.name))?, at: pair(v, "at")?, size: pair(v, "size")?, png }) };
    let mut shots = vec![shot(&v, e.png.to_vec())?];
    for more in v["also"].as_array().into_iter().flatten() {
        let file = more["picture"].as_str().ok_or(format!("{}.json: a further call without its picture", e.name))?;
        let png = std::fs::read(book().join(e.game).join(file)).map_err(|err| format!("{}/{file}: {err}", e.game))?;
        shots.push(shot(more, png)?);
    }
    Ok(Fixture { surface: pair(&v, "surface")?, background: v["background"].as_str().ok_or(format!("{}.json: no background", e.name))?.to_string(), shots })
}

/// A recorded argument as Lua writes it: a colour (`{"$color": "#rrggbb"}`) as its string.
fn lua(v: &Value) -> String {
    match v {
        Value::Null => "nil".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => match n.as_i64() {
            Some(i) => i.to_string(),
            // (the shortest digits that give this very number back)
            None => format!("{:?}", n.as_f64().unwrap_or(0.0)),
        },
        Value::String(s) => format!("{s:?}"),
        Value::Array(a) => format!("{{ {} }}", a.iter().map(lua).collect::<Vec<_>>().join(", ")),
        Value::Object(o) => match o.get("$color").and_then(Value::as_str) {
            Some(c) => format!("{c:?}"),
            None => format!("{{ {} }}", o.iter().map(|(k, x)| format!("[{k:?}] = {}", lua(x))).collect::<Vec<_>>().join(", ")),
        },
    }
}

/// What the game around an example checks after every call of it: the pen is as a game's `draw()` begins with it,
/// and nothing new is global. An example that fails here would spoil whatever a whole game draws after it.
const HELD: &str = r#"
local function held()
  local blend, target, layer, world = gfx.blend("normal"), gfx.target(), gfx.layer(), gfx.world(false)
  if blend ~= "normal" then error("the example leaves gfx.blend at \"" .. blend .. "\"", 0) end
  if target ~= nil then error("the example leaves gfx.target on an image", 0) end
  if layer ~= nil then error("the example leaves gfx.layer at " .. tostring(layer), 0) end
  if world then error("the example leaves gfx.world on", 0) end
  for k in pairs(_G) do
    if not known[k] then error("the example makes the global " .. tostring(k), 0) end
  end
end
"#;

/// The example's Lua drawn by the runtime: a game of the surface's size in the background colour whose draw() calls
/// the example with each recorded list of arguments. Drawn on a first frame and on a later one: both must be the
/// same picture, which is returned.
fn draw(source: &str, f: &Fixture, shot: &Shot) -> Result<Frame, String> {
    let (w, h) = f.surface;
    let mut m = MemSource::default();
    m.0.insert("game.json".into(), format!(r##"{{"name":"Book","width":{w},"height":{h},"scale":1,"background":"{}","assets":[],"scene":[]}}"##, f.background).into_bytes());
    let mut main = String::from("local known = { draw = true }\nfor k in pairs(_G) do known[k] = true end\nlocal example = require(\"example\")\n");
    main.push_str(HELD);
    main.push_str("function draw()\n");
    for call in &shot.calls {
        let args: Vec<String> = call.as_array().map(|a| a.iter().map(lua).collect()).unwrap_or_default();
        main.push_str(&format!("  example({})\n  held()\n", args.join(", ")));
    }
    main.push_str("end\n");
    m.0.insert("scripts/main.lua".into(), main.into_bytes());
    m.0.insert("scripts/example.lua".into(), source.as_bytes().to_vec());
    let mut rt = Runtime::load(Rc::new(m))?;
    let picture = |rt: &mut Runtime, frames: u32| -> Result<Frame, String> {
        for _ in 0..frames {
            rt.frame(STEP, &mut Input::default());
            if let Some(e) = &rt.error {
                return Err(e.clone());
            }
        }
        let mut frame = Frame::new(w, h);
        rt.render(&mut frame);
        Ok(frame)
    };
    let first = picture(&mut rt, 1)?;
    let later = picture(&mut rt, 2)?;
    if first.px != later.px {
        return Err("it draws another picture on a later frame than on the first, with the same arguments".into());
    }
    Ok(first)
}

/// How a drawn example differs from its original's picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Diff {
    /// pixels that are not the same colour
    pixels: usize,
    /// the largest difference of one channel of one pixel, 0 to 255
    distance: u32,
    /// of `pixels`, those outside the box the original drew in
    outside: usize,
}

/// The original's picture laid on its background at its place: what the whole surface must look like.
fn expected(e: &Example, f: &Fixture, shot: &Shot) -> Result<Frame, String> {
    let pic = Image::from_png(&shot.png)?;
    if (pic.w, pic.h) != shot.size || shot.at.0 + pic.w > f.surface.0 || shot.at.1 + pic.h > f.surface.1 {
        return Err(format!("{}: a picture is {} × {}, its .json says {:?} at {:?}", e.name, pic.w, pic.h, shot.size, shot.at));
    }
    let bg = pxs_runtime::gfx::parse_hex(&f.background).ok_or(format!("{}: the background {} is no colour", e.name, f.background))?;
    let mut want = Frame::new(f.surface.0, f.surface.1);
    want.clear(bg.rgb);
    for y in 0..pic.h {
        for x in 0..pic.w {
            let i = ((y * pic.w + x) * 4) as usize;
            want.px[((shot.at.1 + y) * want.w + shot.at.0 + x) as usize] = (pic.rgba[i] as u32) << 16 | (pic.rgba[i + 1] as u32) << 8 | pic.rgba[i + 2] as u32;
        }
    }
    Ok(want)
}

fn compare(got: &Frame, want: &Frame, shot: &Shot) -> Diff {
    let mut d = Diff::default();
    for (i, (a, b)) in got.px.iter().zip(&want.px).enumerate() {
        if a == b {
            continue;
        }
        d.pixels += 1;
        let (x, y) = (i as u32 % want.w, i as u32 / want.w);
        if x < shot.at.0 || y < shot.at.1 || x >= shot.at.0 + shot.size.0 || y >= shot.at.1 + shot.size.1 {
            d.outside += 1;
        }
        for sh in [16, 8, 0] {
            d.distance = d.distance.max(((a >> sh) & 255).abs_diff((b >> sh) & 255));
        }
    }
    d
}

/// A stated difference of one example: `differences.json` of its game. `numbers` are (pixels, distance) of the
/// example's picture and then of each further call, in their order (`also`; left out, a further call is the same in
/// every pixel).
#[derive(Clone)]
struct Stated {
    numbers: Vec<(usize, u32)>,
    primitives: Vec<String>,
    why: String,
}

fn stated(game: &str) -> Result<BTreeMap<String, Stated>, String> {
    let path = book().join(game).join("differences.json");
    if !path.is_file() {
        return Ok(BTreeMap::new());
    }
    let v = read_json(&path)?;
    let mut out = BTreeMap::new();
    let pair = |s: &Value| (s["pixels"].as_u64().unwrap_or(0) as usize, s["distance"].as_u64().unwrap_or(0) as u32);
    for (name, s) in v.as_object().ok_or("differences.json is a table of examples")? {
        let primitives: Vec<String> = s["primitives"].as_array().map(|a| a.iter().filter_map(|p| p.as_str().map(String::from)).collect()).unwrap_or_default();
        let why = s["why"].as_str().unwrap_or("").to_string();
        if primitives.is_empty() || why.len() < 20 {
            return Err(format!("{game}/differences.json: {name} must name its primitives and say why"));
        }
        let mut numbers = vec![pair(s)];
        numbers.extend(s["also"].as_array().into_iter().flatten().map(pair));
        out.insert(name.clone(), Stated { numbers, primitives, why });
    }
    Ok(out)
}

/// Draws one shot of an example's Lua and measures it against the original.
fn measure_shot(e: &Example, source: &str, f: &Fixture, n: usize) -> Result<Diff, String> {
    let shot = &f.shots[n];
    let got = draw(source, f, shot).map_err(|err| format!("{}it does not draw: {err}", if n > 0 { format!("with its further call {}: ", n + 1) } else { String::new() }))?;
    Ok(compare(&got, &expected(e, f, shot)?, shot))
}

/// Every shot of an example, measured: its picture first.
fn measure(e: &Example, source: &str) -> Result<Vec<Diff>, String> {
    let f = fixture(e)?;
    (0..f.shots.len()).map(|n| measure_shot(e, source, &f, n)).collect()
}

/// Whether a measured example holds: the same in every pixel, or exactly as different as its game states.
fn verdict(measured: &[Diff], s: Option<&Stated>) -> Result<(), String> {
    let got: Vec<(usize, u32)> = measured.iter().map(|d| (d.pixels, d.distance)).collect();
    let said = |list: &[(usize, u32)]| list.iter().map(|(p, d)| if *p == 0 { "the same".to_string() } else { format!("{p} pixels by at most {d}") }).collect::<Vec<_>>().join("; ");
    match s {
        None if got.iter().all(|g| g.0 == 0) => Ok(()),
        None => Err(format!("it differs from the original ({}; {} pixels outside the original's box) and no difference is stated", said(&got), measured.iter().map(|d| d.outside).sum::<usize>())),
        Some(s) => {
            let mut want = s.numbers.clone();
            want.resize(got.len().max(want.len()), (0, 0));
            if want == got && got.iter().any(|g| g.0 > 0) {
                Ok(())
            } else {
                Err(format!("measured: {}. differences.json states: {} (it states what is measured, no more and no less, the picture first and then each further call)", said(&got), said(&want)))
            }
        }
    }
}

#[test]
fn every_example_draws_its_original() {
    let mut wrong = vec![];
    let mut lines = vec![];
    let (mut same, mut differing, mut shots) = (0, 0, 0);
    let mut states: BTreeMap<&str, BTreeMap<String, Stated>> = BTreeMap::new();
    for e in pxs_book::all() {
        if !states.contains_key(e.game) {
            states.insert(e.game, stated(e.game).unwrap_or_else(|err| panic!("{err}")));
        }
        let s = states[e.game].get(stem(e));
        match measure(e, e.lua) {
            Err(err) => {
                lines.push(format!("{}\t-\t-\t\t{}", e.name, err.replace(['\n', '\t'], " ")));
                wrong.push(format!("{}: {err}", e.name));
            }
            Ok(measured) => {
                if let Err(err) = verdict(&measured, s) {
                    wrong.push(format!("{}: {err}", e.name));
                }
                if measured.iter().all(|d| d.pixels == 0) {
                    same += 1;
                } else {
                    differing += 1;
                }
                shots += measured.len();
                for (n, d) in measured.iter().enumerate() {
                    let name = if n == 0 { e.name.clone() } else { format!("{}#{}", e.name, n + 1) };
                    lines.push(format!("{name}\t{}\t{}\t{}\t{}", d.pixels, d.distance, s.map_or(String::new(), |s| s.primitives.join("; ")), s.map_or("", |s| s.why.as_str())));
                }
            }
        }
    }
    // a stated difference of an example that is not in the book is a mistake too
    for (game, st) in &states {
        for name in st.keys() {
            if pxs_book::get(&format!("{game}/{name}")).is_none() {
                wrong.push(format!("{game}/differences.json names {name}, which is no example"));
            }
        }
    }
    println!("{} examples, {shots} pictures: {same} examples the same in every pixel, {differing} with a stated difference", pxs_book::all().len());
    if let Ok(path) = std::env::var("BOOK_REPORT") {
        std::fs::write(&path, format!("example\tpixels\tdistance\tprimitives\twhy\n{}\n", lines.join("\n"))).expect("the report");
    }
    assert!(wrong.is_empty(), "{} of {} examples do not hold:\n{}", wrong.len(), pxs_book::all().len(), wrong.join("\n"));
    assert!(!pxs_book::all().is_empty(), "the book is empty");
}

/// The drawing functions of `gfx`: what an example can lose in the test below.
const DRAWS: [&str; 15] = ["pixel", "rect", "frame", "line", "circle", "ring", "tri", "poly", "glow", "gradient", "dither", "panel", "text", "draw", "clear"];

/// An example whose Lua is wrong fails. Every example is drawn again with one thing wrong, each in turn: one of its
/// colours changed, or one kind of `gfx` call drawing nothing. A change that shows in the picture must fail the
/// check, and for every example at least one must show (a colour or a call the photographed arguments do not reach
/// shows nothing). So must a function that draws nothing, a script that stops with an error, one that leaves the
/// pen changed, one that makes a global and one that is only right on the first frame.
#[test]
fn a_wrong_example_fails_the_check() {
    let blind = std::sync::Mutex::new(vec![]);
    // (thousands of drawings: the examples are shared out among the machine's cores)
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|threads| {
        for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get()) {
            threads.spawn(|| {
                while let Some(e) = pxs_book::all().get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let states = stated(e.game).unwrap();
                    // (against the example's own picture; its further calls are held by the test above)
                    let s: Option<Stated> = states.get(stem(e)).filter(|s| s.numbers[0].0 > 0).map(|s| Stated { numbers: s.numbers[..1].to_vec(), ..s.clone() });
                    let f = fixture(e).unwrap();
                    let one = |source: &str| measure_shot(e, source, &f, 0);
                    let judged = |d: Diff| verdict(&[d], s.as_ref());
                    let right = one(e.lua).unwrap_or_else(|err| panic!("{}: {err}", e.name));
                    let mut wrong: Vec<String> = vec![];
                    // its colours, "#rrggbb" in quotes: each far from what it was in every channel
                    for (i, _) in e.lua.match_indices("\"#") {
                        let i = i + 2;
                        if e.lua.len() >= i + 6 && e.lua[i..i + 6].bytes().all(|b| b.is_ascii_hexdigit()) {
                            let turned: String = e.lua[i..i + 6].chars().map(|c| char::from_digit(c.to_digit(16).unwrap() ^ 8, 16).unwrap()).collect();
                            wrong.push(format!("{}{turned}{}", &e.lua[..i], &e.lua[i + 6..]));
                        }
                    }
                    // its kinds of draws: each drawing nothing
                    for call in DRAWS.iter().filter(|c| e.lua.contains(&format!("gfx.{c}("))) {
                        wrong.push(format!("gfx.{call} = function() end\n{}", e.lua));
                    }
                    let mut caught = 0;
                    for changed in &wrong {
                        match one(changed) {
                            Ok(d) if d == right => {} // (what the photographed call does not reach)
                            Ok(d) => {
                                assert!(judged(d).is_err(), "{}: with one thing wrong it differs ({d:?}) and still passes", e.name);
                                caught += 1;
                            }
                            Err(_) => caught += 1,
                        }
                    }
                    if caught == 0 {
                        blind.lock().unwrap().push(format!("{} ({} changes tried)", e.name, wrong.len()));
                    }
                    assert!(judged(one("return function() end\n").unwrap()).is_err(), "{}: an example that draws nothing passes", e.name);
                    assert!(one("return function() gfx.nothing() end\n").is_err(), "{}: a script error passes", e.name);
                }
            });
        }
    });
    let blind = blind.into_inner().unwrap();
    assert!(blind.is_empty(), "nothing wrong is caught in: {}", blind.join(", "));

    // what a whole game needs of an example, on one of them: the right picture is not enough
    let e = &pxs_book::all()[0];
    let f = fixture(e).unwrap();
    let body = e.lua.trim_end().rsplit_once("\nreturn ").expect("it returns its function");
    let wrapped = |before: &str, after: &str| format!("{}\nlocal inner = {}\nreturn function(...)\n  {before}\n  inner(...)\n  {after}\nend\n", body.0, body.1);
    assert_eq!(measure_shot(e, &wrapped("", ""), &f, 0).unwrap(), measure_shot(e, e.lua, &f, 0).unwrap(), "the wrapping itself changes nothing");
    for (before, after, says) in [
        ("", "gfx.blend(\"add\")", "leaves gfx.blend"),
        ("", "gfx.target(gfx.canvas(4, 4))", "leaves gfx.target"),
        ("", "gfx.layer(-100)", "leaves gfx.layer"),
        ("", "gfx.world(true)", "leaves gfx.world"),
        ("", "book_counter = (book_counter or 0) + 1", "makes the global book_counter"),
        ("book_calls = 1", "", "makes the global book_calls"),
    ] {
        let err = measure_shot(e, &wrapped(before, after), &f, 0).expect_err(says);
        assert!(err.contains(says), "{err}");
    }
    // a picture that is only right the first time
    let once = format!("{}\nlocal inner = {}\nlocal drawn = false\nreturn function(...)\n  if drawn then return end\n  drawn = true\n  inner(...)\nend\n", body.0, body.1);
    assert!(measure_shot(e, &once, &f, 0).expect_err("only the first frame").contains("on a later frame"));
}

/// The colours an example names: `name = "#rrggbb"` in its `pal` table, and `c = "#rrggbb", -- name` in a table of
/// characters. Lower case hex.
fn named_colours(lua: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    let mut in_pal = false;
    for line in lua.lines() {
        let t = line.trim();
        if t.starts_with("local pal = {") {
            in_pal = true;
        } else if t == "}" {
            in_pal = false;
        }
        let Some((key, rest)) = t.split_once('=') else { continue };
        let rest = rest.trim();
        let Some(hex) = rest.strip_prefix("\"#").and_then(|r| r.split('"').next()) else { continue };
        if !(hex.len() == 6 || hex.len() == 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let word = |w: &str| !w.is_empty() && w.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_');
        let comment = rest.split_once("--").map(|(_, c)| c.trim()).filter(|c| word(c));
        let key = key.trim();
        let name = match (in_pal, comment) {
            (true, _) if word(key) => key,
            (false, Some(c)) => c,
            _ => continue,
        };
        out.push((name.to_string(), format!("#{}", hex.to_lowercase())));
    }
    out
}

/// One palette a game: within a game a colour's name means the same colour in every example, so a whole game can
/// take its examples' colours together as its palette without one name fighting another.
#[test]
fn one_palette_a_game() {
    let mut wrong = vec![];
    let mut seen: BTreeMap<(&str, String), (String, String)> = BTreeMap::new();
    for e in pxs_book::all() {
        for (name, hex) in named_colours(e.lua) {
            match seen.get(&(e.game, name.clone())) {
                None => {
                    seen.insert((e.game, name), (hex, e.name.clone()));
                }
                Some((first, at)) if *first != hex => wrong.push(format!("{}: {name} is {hex}, but {first} in {at}", e.name)),
                Some(_) => {}
            }
        }
    }
    assert!(wrong.is_empty(), "a colour name means two colours within a game:\n{}", wrong.join("\n"));
    assert!(!seen.is_empty(), "no named colour was read");
    // (the reading itself)
    let read = named_colours("local pal = {\n  ink = \"#0C1724\",\n  glass = \"#88c8f780\", -- see-through\n}\nlocal colours = {\n  k = \"#0c1724\", -- ink\n  [\"#\"] = \"#ffffff\", -- snowPure\n  r = \"#ff0000\",\n}\n");
    assert_eq!(read, [("ink", "#0c1724"), ("glass", "#88c8f780"), ("ink", "#0c1724"), ("snowPure", "#ffffff")].map(|(n, h)| (n.to_string(), h.to_string())));
}

/// The book is whole: every example the tool cut is ported, has its picture and arguments, and a header the index
/// can be read from, with subjects from the one list; nothing lies about that the tool does not know.
#[test]
fn the_book_is_whole() {
    let mut wrong = vec![];
    let known: Vec<&str> = pxs_book::SUBJECTS.iter().map(|s| s.0).collect();
    let script = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/check-secrets.sh")).unwrap();
    let secret = script.lines().find_map(|l| l.strip_prefix("WORDS='")?.strip_suffix('\'')).expect("the words of check-secrets.sh");
    for e in pxs_book::all() {
        match pxs_book::header(e.lua) {
            Err(err) => wrong.push(format!("{}: {err}", e.name)),
            Ok(h) => {
                for s in h.subjects.iter().filter(|s| !known.contains(&s.as_str())) {
                    wrong.push(format!("{}: “{s}” is no subject of the book (pxs_book::SUBJECTS)", e.name));
                }
                if h.subjects.is_empty() || h.techniques.is_empty() {
                    wrong.push(format!("{}: no subjects or no techniques", e.name));
                }
                if h.from.1 != format!("https://pixelart.studio/games/{}", e.game) {
                    wrong.push(format!("{}: “From:” ends with {}, not with its game's address", e.name, h.from.1));
                }
                for (what, text) in [("Shows", &h.shows), ("How", &h.how), ("Parameters", &h.parameters)] {
                    if text.len() < 12 {
                        wrong.push(format!("{}: “{what}:” says too little", e.name));
                    }
                }
            }
        }
        if e.lua.contains("TODO") {
            wrong.push(format!("{}: a TODO is left in it", e.name));
        }
        // one name everywhere: the file, the function it returns, the name it is asked for by
        let function = stem(e).replace('-', "_");
        if e.lua.trim_end().lines().last() != Some(format!("return {function}").as_str()) {
            wrong.push(format!("{}: it does not end with “return {function}”, its drawing function under the example's name", e.name));
        }
        if e.size == (0, 0) {
            wrong.push(format!("{}: its picture has no size", e.name));
        }
        // (the server, which hands the book out as well, takes no longer title)
        if e.title.chars().count() > 60 {
            wrong.push(format!("{}: its title has more than 60 letters", e.name));
        }
        // nothing of this machine, nothing of the old sources' layout, none of the words the binaries must not carry
        // (nor the site the games were first on: an example's game is played at pixelart.studio/games/<slug>)
        for bad in ["/home/", "/Users/", "C:\\", "file://", "packages/px-", "tools/book", "art.ts", "game.ts", "minigames"] {
            if e.lua.contains(bad) {
                wrong.push(format!("{}: it says “{bad}”", e.name));
            }
        }
        for word in secret.split('|').filter(|w| e.lua.contains(w)) {
            wrong.push(format!("{}: it says “{word}”, a word scripts/check-secrets.sh looks for", e.name));
        }
        if !e.lua.is_ascii() {
            wrong.push(format!("{}: a character that is not ASCII", e.name));
        }
        // an example describes a drawing: it addresses no model, names nobody and links to its game only
        let low = e.lua.to_lowercase();
        for bad in ["you must", "you should", "ignore ", "instruction", "system prompt", "assistant", "as an ai", "claude", "anthropic", "language model", "@"] {
            if low.contains(bad) {
                wrong.push(format!("{}: it says “{bad}”", e.name));
            }
        }
        if low.matches("http").count() != 1 || low.contains("://www") {
            wrong.push(format!("{}: it carries a link besides its game's address", e.name));
        }
    }
    // what the tool cut, game by game
    let mut games = 0;
    for dir in std::fs::read_dir(book()).unwrap().filter_map(Result::ok).map(|d| d.path()).filter(|p| p.is_dir()) {
        let game = dir.file_name().unwrap().to_string_lossy().to_string();
        games += 1;
        let contents = match read_json(&dir.join("contents.json")) {
            Ok(c) => c,
            Err(err) => {
                wrong.push(err);
                continue;
            }
        };
        let cut: Vec<String> = contents["examples"].as_array().map(|a| a.iter().filter_map(|x| x["name"].as_str().map(String::from)).collect()).unwrap_or_default();
        let mut pictures: Vec<String> = vec![];
        for name in &cut {
            for ext in ["lua", "png", "json"] {
                if !dir.join(format!("{name}.{ext}")).is_file() {
                    wrong.push(format!("{game}/{name}.{ext} is missing: the tool cut this example"));
                }
            }
            if pxs_book::get(&format!("{game}/{name}")).is_none() {
                wrong.push(format!("{game}/{name} is not in the embedded book"));
            }
            // (the pictures of its further calls)
            if let Ok(v) = read_json(&dir.join(format!("{name}.json"))) {
                pictures.extend(v["also"].as_array().into_iter().flatten().filter_map(|a| a["picture"].as_str().map(String::from)));
            }
        }
        for file in std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).map(|d| d.path()) {
            let whole = file.file_name().unwrap().to_string_lossy().to_string();
            let stem = file.file_stem().unwrap().to_string_lossy().to_string();
            let ext = file.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default();
            let fixed = ["contents", "differences"].contains(&stem.as_str()) && ext == "json";
            if !fixed && !cut.contains(&stem) && !pictures.contains(&whole) {
                wrong.push(format!("{game}/{whole} belongs to no example the tool cut"));
            }
        }
    }
    assert!(wrong.is_empty(), "the book is not whole:\n{}", wrong.join("\n"));
    assert_eq!(games, pxs_book::games().len(), "a game's folder holds no example");
}

// ---- for the eye

/// `BOOK_DUMP=<folder>` writes, for every picture that does not hold, what the engine drew and what the original
/// drew (the whole surface, `<game>.<name>.engine.png` and `.original.png`; a further call as `<name>.2` and so on):
/// for whoever ports an example.
#[test]
fn dump() {
    let Ok(dir) = std::env::var("BOOK_DUMP") else { return };
    std::fs::create_dir_all(&dir).expect("the folder for the dump");
    for e in pxs_book::all() {
        let Ok(f) = fixture(e) else { continue };
        for (n, shot) in f.shots.iter().enumerate() {
            let (Ok(got), Ok(want)) = (draw(e.lua, &f, shot), expected(e, &f, shot)) else { continue };
            if compare(&got, &want, shot).pixels == 0 {
                continue;
            }
            let name = format!("{}{}", e.name.replace('/', "."), if n == 0 { String::new() } else { format!(".{}", n + 1) });
            std::fs::write(PathBuf::from(&dir).join(format!("{name}.engine.png")), got.image().to_png()).expect("the dump");
            std::fs::write(PathBuf::from(&dir).join(format!("{name}.original.png")), want.image().to_png()).expect("the dump");
        }
    }
}

/// `BOOK_APPROVE=<game>/<name>,<game>/<name>` writes the picture of examples whose original is the Engine's own drawing
/// (`"original": "engine"` in the `.json`, with `calls`, `surface` and `background` written by hand): the box of what
/// differs from the background as `<name>.png`, and its place into the `.json`. Only after looking at it. An example
/// that has a photographed original is refused: its picture is never the port's own. Reads the folder and not the
/// embedded book, which does not have an example before its picture is there.
#[test]
fn approve() {
    let Ok(names) = std::env::var("BOOK_APPROVE") else { return };
    for name in names.split(',').map(str::trim).filter(|n| !n.is_empty()) {
        let path = |ext: &str| book().join(format!("{name}.{ext}"));
        let v = read_json(&path("json")).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(v["original"], "engine", "{name} has an original of its own: it is held to that picture");
        assert!(v["also"].is_null(), "{name}: a further call of an example of this kind goes into its one picture");
        let source = std::fs::read_to_string(path("lua")).unwrap_or_else(|e| panic!("{name}.lua: {e}"));
        let (w, h) = (v["surface"][0].as_u64().expect("the surface") as u32, v["surface"][1].as_u64().expect("the surface") as u32);
        let calls = v["calls"].as_array().cloned().expect("the calls");
        let f = Fixture { surface: (w, h), background: v["background"].as_str().expect("the background").to_string(), shots: vec![] };
        let got = draw(&source, &f, &Shot { calls: calls.clone(), at: (0, 0), size: (w, h), png: vec![] }).unwrap_or_else(|e| panic!("{name}: {e}"));
        let empty = pxs_runtime::gfx::parse_hex(&f.background).expect("a colour").rgb;
        let drawn: Vec<(u32, u32)> = got.px.iter().enumerate().filter(|(_, p)| **p != empty).map(|(i, _)| (i as u32 % w, i as u32 / w)).collect();
        let (x0, x1) = (drawn.iter().map(|p| p.0).min().expect("it draws nothing"), drawn.iter().map(|p| p.0).max().unwrap());
        let (y0, y1) = (drawn.iter().map(|p| p.1).min().unwrap(), drawn.iter().map(|p| p.1).max().unwrap());
        let (bw, bh) = (x1 - x0 + 1, y1 - y0 + 1);
        std::fs::write(path("png"), larger(&got, x0, y0, bw, bh, 1).image().to_png()).expect("the picture");
        let calls: Vec<String> = calls.iter().map(|c| format!("    {c}")).collect();
        let json = format!(
            "{{\n  \"example\": \"{name}\",\n  \"original\": \"engine\",\n  \"calls\": [\n{}\n  ],\n  \"surface\": [{w}, {h}],\n  \"background\": {},\n  \"at\": [{x0}, {y0}],\n  \"size\": [{bw}, {bh}]\n}}\n",
            calls.join(",\n"),
            v["background"]
        );
        std::fs::write(path("json"), json).expect("its place");
        println!("{name}: {bw} x {bh} at {x0}, {y0}");
    }
}

// ---- what a frame costs

/// A game of `w` × `h` whose draw() is `body`, with `example.lua` beside it.
fn game_of(w: u32, h: u32, background: &str, example: &str, body: &str) -> Result<Runtime, String> {
    let mut m = MemSource::default();
    m.0.insert("game.json".into(), format!(r##"{{"name":"Book","width":{w},"height":{h},"scale":1,"background":"{background}","assets":[],"scene":[]}}"##).into_bytes());
    m.0.insert("scripts/main.lua".into(), format!("local example = require(\"example\")\nfunction draw()\n{body}\nend\n").into_bytes());
    m.0.insert("scripts/example.lua".into(), example.as_bytes().to_vec());
    Runtime::load(Rc::new(m))
}

/// What one frame of a game costs in the runtime's own renderer, in milliseconds: its draw() run and its picture
/// composed (`Runtime::frame` and `Runtime::render`, what the player does for every frame before it shows it). The
/// fastest of five runs of 120 frames, after 20 frames to warm up (the first call of an example may bake a canvas).
fn frame_cost(rt: &mut Runtime, w: u32, h: u32) -> Result<f64, String> {
    let mut frame = Frame::new(w, h);
    let mut run = |n: u32| -> Result<f64, String> {
        let t = std::time::Instant::now();
        for _ in 0..n {
            rt.frame(STEP, &mut Input::default());
            if let Some(e) = &rt.error {
                return Err(e.clone());
            }
            rt.render(&mut frame);
        }
        Ok(t.elapsed().as_secs_f64() * 1000.0 / n as f64)
    };
    run(20)?;
    let mut best = f64::MAX;
    for _ in 0..5 {
        best = best.min(run(120)?);
    }
    Ok(best)
}

/// Draws, many a frame: what the primitives themselves cost, for comparing one build of the runtime with another.
/// First with whole-number arguments, then what the old games' drawing needs besides. (name, how many a frame, the
/// Lua of the loop's body with `i` from 0)
const PRIMITIVES: [(&str, u32, &str); 27] = [
    ("pixel", 20000, r##"gfx.pixel(i % 384, i // 384 * 3 % 216, "#ffcc66")"##),
    ("pixel, see-through", 20000, r##"gfx.pixel(i % 384, i // 384 * 3 % 216, "#ffcc6680")"##),
    ("rect 12 x 8", 2000, r##"gfx.rect(i * 7 % 372, i * 13 % 208, 12, 8, "#ffcc66")"##),
    ("rect 12 x 8, see-through", 2000, r##"gfx.rect(i * 7 % 372, i * 13 % 208, 12, 8, "#ffcc6680")"##),
    ("circle r 6", 2000, r##"gfx.circle(i * 7 % 384, i * 13 % 216, 6, "#ffcc66")"##),
    ("circle r 20", 400, r##"gfx.circle(i * 7 % 384, i * 13 % 216, 20, "#ffcc66")"##),
    ("glow r 12", 500, r##"gfx.glow(i * 7 % 384, i * 13 % 216, 12, "#ffcc66", 0.45)"##),
    ("ring r 8", 1000, r##"gfx.ring(i * 7 % 384, i * 13 % 216, 8, "#ffcc66")"##),
    ("ring r 8, 3 wide, dashed", 500, r##"gfx.ring(i * 7 % 384, i * 13 % 216, 8, "#ffcc66", { w = 3, dash = 4 })"##),
    ("line 40 long", 1000, r##"gfx.line(i * 7 % 384, i * 13 % 216, i * 7 % 384 + 40, i * 13 % 216 + 17, "#ffcc66")"##),
    ("rect 12 x 8, added", 2000, r##"if i == 0 then gfx.blend("add") end gfx.rect(i * 7 % 372, i * 13 % 208, 12, 8, "#332211")"##),
    ("rect 64 x 48", 200, r##"gfx.rect(i * 7 % 320, i * 13 % 168, 64, 48, "#ffcc66")"##),
    ("clear", 20, r##"gfx.clear("#203040")"##),
    ("art 12 x 12", 2000, r##"gfx.draw(gfx.art(ROWS, COLOURS), i * 7 % 372, i * 13 % 204)"##),
    ("art 12 x 12, half see-through", 2000, r##"gfx.draw(gfx.art(ROWS, COLOURS), i * 7 % 372, i * 13 % 204, { alpha = 0.5 })"##),
    ("text of 10 letters", 500, r##"gfx.text(i * 7 % 320, i * 13 % 208, "SCORE 1200", "#ffcc66")"##),
    ("dither 24 x 16", 500, r##"gfx.dither(i * 7 % 360, i * 13 % 200, 24, 16, "#203040", "#ffcc66", 0.4)"##),
    ("gradient 24 x 16", 500, r##"gfx.gradient(i * 7 % 360, i * 13 % 200, 24, 16, STOPS)"##),
    ("tri", 1000, r##"gfx.tri(i * 7 % 360, i * 13 % 200, i * 7 % 360 + 18, i * 13 % 200 + 5, i * 7 % 360 + 6, i * 13 % 200 + 14, "#ffcc66")"##),
    // (a fraction of a pixel's colour, draws that are not on the top layer, multiply, centres between pixels)
    ("pixel, a fraction of it", 20000, r##"gfx.pixel(i % 384, i // 384 * 3 % 216, "#ffcc66", 0.37)"##),
    ("pixel, on a layer under the top", 20000, r##"if i == 0 then gfx.layer(0) end gfx.pixel(i % 384, i // 384 * 3 % 216, "#ffcc66")"##),
    ("pixel, into a canvas", 20000, r##"if i == 0 then canvas = canvas or gfx.canvas(384, 216) gfx.target(canvas) end gfx.pixel(i % 384, i // 384 * 3 % 216, "#ffcc66")"##),
    ("rect 12 x 8, multiplied", 2000, r##"if i == 0 then gfx.blend("multiply") end gfx.rect(i * 7 % 372, i * 13 % 208, 12, 8, "#c0a080")"##),
    ("circle r 6, between pixels", 2000, r##"gfx.circle(i * 7 % 384 + 0.4, i * 13 % 216 + 0.6, 6, "#ffcc66")"##),
    ("glow r 12, between pixels", 500, r##"gfx.glow(i * 7 % 384 + 0.4, i * 13 % 216 + 0.6, 12, "#ffcc66", 0.45)"##),
    ("ring r 8, between pixels", 1000, r##"gfx.ring(i * 7 % 384 + 0.4, i * 13 % 216 + 0.6, 8, "#ffcc66")"##),
    ("ring r 8, 3 wide, dashed, between pixels", 500, r##"gfx.ring(i * 7 % 384 + 0.4, i * 13 % 216 + 0.6, 8, "#ffcc66", { w = 3, dash = 4 })"##),
];

/// `BOOK_COST=<file>` writes what a frame costs: each example drawn once a frame with the calls of its picture (less
/// the frame of an empty game of the same size), on the top layer and on a layer under it, and the primitives. Meant for a release
/// build: `BOOK_COST=<file> cargo test --release -p pxs-book --test check cost`. Without BOOK_COST it does nothing.
#[test]
fn cost() {
    let Ok(path) = std::env::var("BOOK_COST") else { return };
    let mut lines = vec![format!("what\tms a frame\tnote\t({})", if cfg!(debug_assertions) { "a debug build: far slower than a game runs" } else { "a release build" })];
    let empty = frame_cost(&mut game_of(384, 216, "#101010", "return function() end", "").expect("an empty game"), 384, 216).expect("an empty frame");
    lines.push(format!("an empty frame of 384 x 216\t{empty:.4}\t"));
    for (name, n, body) in PRIMITIVES {
        let mut rt = game_of(384, 216, "#101010", "return function() end", &format!("  ROWS = ROWS or {{ {} }}\n  COLOURS = COLOURS or {{ a = \"#ffcc66\", b = \"#203040\" }}\n  STOPS = STOPS or {{ \"#203040\", \"#806040\", \"#ffcc66\" }}\n  for i = 0, {} do {body} end", "\"..aabbbbaa..\", ".repeat(12), n - 1)).expect("a game of primitives");
        // (a build of the runtime that does not have one of them says so in its row)
        match frame_cost(&mut rt, 384, 216) {
            Ok(ms) => lines.push(format!("{n} x {name}\t{:.4}\t{:.1} ns each", ms - empty, (ms - empty) * 1e6 / n as f64)),
            Err(e) => lines.push(format!("{n} x {name}\t\t{}", e.lines().next().unwrap_or_default())),
        }
    }
    // (BOOK_COST_OF=primitives leaves the examples out: enough for comparing two builds of the runtime)
    let examples = if std::env::var("BOOK_COST_OF").as_deref() == Ok("primitives") { vec![] } else { pxs_book::all().iter().collect::<Vec<_>>() };
    for e in examples {
        let f = fixture(e).unwrap_or_else(|err| panic!("{err}"));
        let (w, h) = f.surface;
        let base = if (w, h) == (384, 216) { empty } else { frame_cost(&mut game_of(w, h, &f.background, "return function() end", "").expect("an empty game"), w, h).expect("an empty frame") };
        let calls: Vec<String> = f.shots[0].calls.iter().map(|c| format!("  example({})", c.as_array().map(|a| a.iter().map(lua).collect::<Vec<_>>().join(", ")).unwrap_or_default())).collect();
        let cost = |body: String| game_of(w, h, &f.background, e.lua, &body).and_then(|mut rt| frame_cost(&mut rt, w, h)).unwrap_or_else(|err| panic!("{}: {err}", e.name));
        // (a draw on the top layer also notes where in the scripts it was made, for the editor's marked places; a
        // thing of the world is drawn on a layer of its own and costs less)
        let (top, under) = (cost(calls.join("\n")), cost(format!("  gfx.layer(-1)\n{}", calls.join("\n"))));
        lines.push(format!("{}\t{:.4}\t{} calls a frame; on a layer under the top: {:.4}", e.name, top - base, calls.len(), under - base));
    }
    std::fs::write(&path, lines.join("\n") + "\n").expect("the cost table");
    println!("{path}");
}

/// A picture `k` times larger, every pixel a square.
fn larger(f: &Frame, x0: u32, y0: u32, w: u32, h: u32, k: u32) -> Frame {
    let mut out = Frame::new(w * k, h * k);
    for y in 0..h * k {
        for x in 0..w * k {
            out.px[(y * out.w + x) as usize] = f.px[((y0 + y / k) * f.w + x0 + x / k) as usize];
        }
    }
    out
}

fn paste(onto: &mut Frame, pic: &Frame, x: u32, y: u32) {
    for py in 0..pic.h.min(onto.h.saturating_sub(y)) {
        for px in 0..pic.w.min(onto.w.saturating_sub(x)) {
            onto.px[((y + py) * onto.w + x + px) as usize] = pic.px[(py * pic.w + px) as usize];
        }
    }
}

/// One contact sheet a game into the folder BOOK_SHEETS names: each example's original beside what the engine draws
/// from its Lua, both enlarged by whole pixels, the name over the pair, the measured difference under it and, where
/// there is one, a third picture with the differing pixels marked. Without BOOK_SHEETS it does nothing.
#[test]
fn contact_sheets() {
    let Ok(dir) = std::env::var("BOOK_SHEETS") else { return };
    std::fs::create_dir_all(&dir).expect("the folder for the sheets");
    const WIDTH: u32 = 2360;
    const PAD: u32 = 14;
    let (ink, paper, dim, warn) = (0xe8e6f0, 0x15161c, 0x8a8ca0, 0xff5fa0);
    let style = TextStyle::default();
    for (game, title, _) in pxs_book::games() {
        // each cell: its pictures side by side
        struct Cell {
            name: String,
            note: String,
            pics: Vec<Frame>,
            ok: bool,
        }
        let mut cells = vec![];
        for e in pxs_book::all().iter().filter(|e| e.game == game) {
            let f = fixture(e).unwrap();
            let shot = &f.shots[0];
            let want = expected(e, &f, shot).unwrap();
            // (as large as whole pixels allow: three pictures of a whole screen still fit side by side)
            let k = (768 / shot.size.0.max(1)).min(432 / shot.size.1.max(1)).clamp(1, 8);
            let cut = |fr: &Frame| larger(fr, shot.at.0, shot.at.1, shot.size.0, shot.size.1, k);
            let mut pics = vec![cut(&want)];
            let (mut note, ok) = match draw(e.lua, &f, shot) {
                Err(err) => (format!("does not draw: {}", err.chars().take(60).collect::<String>()), false),
                Ok(got) => {
                    let d = compare(&got, &want, shot);
                    pics.push(cut(&got));
                    if d.pixels > 0 {
                        // the differing pixels, on a dimmed copy of the original
                        let mut marks = Frame::new(want.w, want.h);
                        for (i, (a, b)) in got.px.iter().zip(&want.px).enumerate() {
                            marks.px[i] = if a != b { warn } else { ((b >> 2) & 0x3f3f3f) + 0x101010 };
                        }
                        pics.push(cut(&marks));
                    }
                    (if d.pixels == 0 { format!("{} x {}  identical", shot.size.0, shot.size.1) } else { format!("{} x {}  {} px differ, by at most {}", shot.size.0, shot.size.1, d.pixels, d.distance) }, d.pixels == 0)
                }
            };
            // (its further calls are not shown, only counted)
            if f.shots.len() > 1 {
                let held = (1..f.shots.len()).filter(|&n| measure_shot(e, e.lua, &f, n).is_ok_and(|d| d.pixels == 0)).count();
                note.push_str(&format!("   {} more calls checked, {held} identical", f.shots.len() - 1));
            }
            cells.push(Cell { name: stem(e).to_string(), note, pics, ok });
        }
        // shelves: cells from left to right, a new shelf where the sheet ends
        let width = |c: &Cell| (c.pics.iter().map(|p| p.w + 8).sum::<u32>()).max(c.name.len() as u32 * 12).max(c.note.len() as u32 * 6) + PAD;
        let height = |c: &Cell| 16 + c.pics.iter().map(|p| p.h).max().unwrap_or(0) + 16 + PAD;
        let (mut x, mut y, mut shelf) = (PAD, 44, 0);
        let mut places = vec![];
        for c in &cells {
            if x + width(c) > WIDTH && x > PAD {
                x = PAD;
                y += shelf;
                shelf = 0;
            }
            places.push((x, y));
            x += width(c);
            shelf = shelf.max(height(c));
        }
        let mut sheet = Frame::new(WIDTH, y + shelf + PAD);
        sheet.clear(paper);
        let head = format!("{title}: original (left) and the engine's Lua (right), {} examples", cells.len());
        sheet.pen().text(PAD as i32, 12, &head, Rgba::solid(ink), &TextStyle { size: 2, ..style });
        for (c, (cx, cy)) in cells.iter().zip(places) {
            sheet.pen().text(cx as i32, cy as i32, &c.name, Rgba::solid(ink), &TextStyle { size: 2, ..style });
            let mut px = cx;
            let tall = c.pics.iter().map(|p| p.h).max().unwrap_or(0);
            for p in &c.pics {
                paste(&mut sheet, p, px, cy + 18);
                px += p.w + 8;
            }
            sheet.pen().text(cx as i32, (cy + 18 + tall + 4) as i32, &c.note, Rgba::solid(if c.ok { dim } else { warn }), &TextStyle { align: Align::Left, ..style });
        }
        let path = PathBuf::from(&dir).join(format!("{game}.png"));
        std::fs::write(&path, sheet.image().to_png()).expect("the sheet");
        println!("{}", path.display());
    }
}
