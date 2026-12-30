//! Whether the words of a game can be read, for an AI that looks at a small picture now and then. Two things nobody told
//! it before 2026-12-28: a sentence in letters that no font has is an empty line, and a sentence in gold on an orange sky
//! is hardly there.
//!
//! While the game runs, every `gfx.text` (and what the library pixelcore writes into a picture as large as the screen) is
//! noted before it is drawn: the letters that no font has at once, for that is so whatever stands behind them. Of some
//! pictures of the run, those that are drawn anyway, the rest is looked at: each letter of a sentence is held against the
//! pixels that touch it, its shadow and its outline among them, as they came out in the picture.
//!
//! A wrong word would be worse than none, so a sentence is hard to read only when two letters side by side are nearly the
//! colour of what is round them (as bright, and as an eye tells colours apart), and only when it stood so in one place for
//! a second: what rises, fades in or flies by is left alone, and so is a colour that the game made see-through, a short word
//! or a number, and a sentence that something else lies on. What a game draws with letters of its own is not known here.
//!
//! The run itself is not changed by it: nothing is drawn that would not be, and no chance is taken from the game.

use mlua::{Function, Lua, Table, Value};
use pxs_runtime::font::{self, Font};
use pxs_runtime::gfx::{self, Align, Rgba, TextStyle};
use pxs_runtime::{tongue, Frame, MemSource, Runtime};
use serde_json::{json, Value as Json};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// One picture of so many steps is looked at, and never more of them than fit in this time by the clock.
pub const EVERY: u32 = 12;
pub const LOOKS: Duration = Duration::from_millis(400);
/// A sentence has so many letters at least.
const SENTENCE: usize = 10;
/// It is hard to read when it was so for this many steps without moving further than so many pixels; from the first
/// picture on fewer will do, for a key takes a start card away. It may blink, but not be gone for longer than `GONE`.
const STANDS: u32 = 60;
const BEGINS: u32 = 36;
const GONE: u32 = 48;
const STILL: i32 = 2;
/// How far two letters side by side stand out from the pixels that touch them (`apart`): under `HARD` they are hard to read,
/// and a pixel beyond `PLAIN` counts for no more than that. (Judged by eye: at 0.14 one has to look twice, at 0.20 one
/// reads. Of what stands still in the 126 examples nothing comes below 0.23, and that is a choice greyed out on purpose.)
const HARD: f64 = 0.18;
const PLAIN: f64 = 0.5;
/// How many sentences are named, and how much of one.
const NAMED: usize = 3;
const NAMED_MOST: usize = 80;

/// What stands between the game and `gfx.text`: it notes, and the call goes on as if nothing were there (a call at the end
/// of a function leaves no trace in an error either).
const BETWEEN: &str = r#"
local note, own = ...
local text = gfx.text
function gfx.text(x, y, w, c, o) note(x, y, w, c, o) return text(x, y, w, c, o) end
if own then
  local core = require("pixelcore")
  local pen = getmetatable(core.surface(1, 1))
  local big, tiny = pen.drawText, pen.drawTiny
  function pen.drawText(p, w, x, y, c, o) note(x, y, w, c, o, p.width, p.height, false) return big(p, w, x, y, c, o) end
  function pen.drawTiny(p, w, x, y, c, o) note(x, y, w, c, o, p.width, p.height, true) return tiny(p, w, x, y, c, o) end
end"#;

/// A text as the game drew it, `x` and `y` in the picture. `at` is where it was put, for what stands still in the world.
struct Said {
    text: String,
    x: i32,
    y: i32,
    at: (i32, i32),
    colour: u32,
    style: TextStyle,
    line: Option<String>,
}

/// What a sentence came to over the run.
#[derive(Default)]
struct Track {
    /// it stands hard to read: since which step, until which, in how many pictures, and where
    run: Option<(u32, u32, u32, (i32, i32))>,
    /// the longest of that which was long enough, and what was seen then
    longest: u32,
    seen: Option<Json>,
}

#[derive(Default)]
struct Noted {
    /// this picture is looked at
    on: bool,
    said: Vec<Said>,
    /// the texts whose letters were looked through already
    known: HashSet<(String, u8)>,
    empty: Vec<Empty>,
}

/// A text with letters that its font does not have.
struct Empty {
    text: String,
    letters: String,
    script: &'static str,
    /// another font has them
    other: bool,
    line: Option<String>,
}

/// What was read of a game's words.
pub struct Words {
    noted: Rc<RefCell<Noted>>,
    tracks: HashMap<String, Track>,
    frame: Option<Frame>,
    spent: Duration,
}

impl Words {
    /// Before the first step of a game that was loaded. None: it does not let itself be read.
    pub fn of(rt: &Runtime, scripts: &[String], own_library: bool) -> Option<Words> {
        let noted = Rc::new(RefCell::new(Noted::default()));
        let (lua, state, to) = (rt.lua(), rt.state.clone(), noted.clone());
        let gfx_t: Table = lua.globals().get("gfx").ok()?;
        let (world, target): (Function, Function) = (gfx_t.get("world").ok()?, gfx_t.get("target").ok()?);
        type Given = (Value, Value, Value, Value, Value, Option<i32>, Option<i32>, Option<bool>);
        let note = lua.create_function(move |lua, (x, y, w, c, o, wide, high, tiny): Given| {
            let Ok(text) = w.to_string() else { return Ok(()) };
            let style = if wide.is_some() { style_there(&o, tiny == Some(true)) } else { style_of(&o) };
            {
                let mut n = to.borrow_mut();
                if !n.known.contains(&(text.clone(), style.font as u8)) {
                    if let Some(e) = empty(&text, style.font) {
                        let line = line_of(lua);
                        n.empty.push(Empty { line, ..e });
                    }
                    if n.known.len() < 4096 {
                        n.known.insert((text.clone(), style.font as u8));
                    }
                }
                if !n.on || letters_in(&text) < SENTENCE {
                    return Ok(());
                }
            }
            let (Some(x), Some(y)) = (number(&x), number(&y)) else { return Ok(()) };
            let (w, h) = { let st = state.borrow(); (st.def.width as i32, st.def.height as i32) };
            let mut at = (x.floor() as i32, y.floor() as i32);
            let put = at;
            let colour = if let (Some(wide), Some(high)) = (wide, high) {
                if (wide, high) != (w, h) {
                    return Ok(());
                }
                at = ((x + 0.5).floor() as i32, (y + 0.5).floor() as i32);
                colour_there(&c)
            } else {
                // (into a picture as large as the screen: that is mostly the screen a moment later)
                let into: Value = target.call(())?;
                target.call::<()>(into.clone())?;
                let page = match &into {
                    Value::Nil => false,
                    v => {
                        let size = |k: &str| v.as_userdata().and_then(|u| mlua::ObjectLike::get::<i32>(u, k).ok());
                        if (size("w"), size("h")) != (Some(w), Some(h)) {
                            return Ok(());
                        }
                        true
                    }
                };
                let was: bool = world.call(false)?;
                world.call::<()>(was)?;
                let st = state.borrow();
                if was && !page {
                    if st.camera.zoom != 1.0 {
                        return Ok(());
                    }
                    let (left, top) = st.view();
                    at = (at.0.saturating_sub(left), at.1.saturating_sub(top));
                }
                match &c {
                    Value::Nil | Value::Boolean(false) => Some(Rgba::WHITE),
                    Value::String(s) => s.to_str().ok().and_then(|s| st.palette.get(&s).or_else(|| gfx::parse_hex(&s))),
                    _ => None,
                }
            };
            if let Some(Rgba { rgb, a: 255 }) = colour {
                let line = line_of(lua);
                let mut n = to.borrow_mut();
                if n.said.len() < 400 {
                    n.said.push(Said { text, x: at.0, y: at.1, at: put, colour: rgb, style, line });
                }
            }
            Ok(())
        });
        let core = !own_library && scripts.iter().any(|s| s.contains("pixelcore"));
        lua.load(BETWEEN).set_name("=words").call::<()>((note.ok()?, core)).ok()?;
        Some(Words { noted, tracks: HashMap::new(), frame: None, spent: Duration::ZERO })
    }

    /// Before a step whose picture is drawn: whether that one is looked at.
    pub fn opens(&mut self, step: u32) {
        let mut n = self.noted.borrow_mut();
        n.said.clear();
        n.on = step % EVERY == 0 && self.spent < LOOKS;
    }

    /// After it.
    pub fn looks(&mut self, rt: &Runtime, step: u32) {
        let said = {
            let mut n = self.noted.borrow_mut();
            if !std::mem::take(&mut n.on) {
                return;
            }
            std::mem::take(&mut n.said)
        };
        if rt.error.is_some() {
            return;
        }
        let begun = Instant::now();
        let mut now: HashMap<String, Look> = HashMap::new();
        if !said.is_empty() {
            let (w, h, _) = rt.size();
            let frame = self.frame.get_or_insert_with(|| Frame::new(w, h));
            rt.render(frame);
            for s in &said {
                // (a text may be drawn several times, for an outline: the last one that shows is the one that is read)
                if let Some(l) = judge(frame, s) {
                    now.insert(name_of(&s.text), Look { put: s.at, line: s.line.clone(), text: s.text.clone(), ..l });
                }
            }
        }
        for (name, l) in now {
            let t = self.tracks.entry(name).or_default();
            if !l.hard {
                t.run = None;
                continue;
            }
            let goes_on = t.run.filter(|(_, last, _, at)| step - last <= GONE && (at.0 - l.put.0).abs() <= STILL && (at.1 - l.put.1).abs() <= STILL);
            let (since, _, n, at) = goes_on.unwrap_or((step, step, 0, l.put));
            t.run = Some((since, step, n + 1, at));
            let long = step - since;
            if long >= if since == 0 { BEGINS } else { STANDS } && (n + 1) * EVERY * 2 > long && long > t.longest {
                t.longest = long;
                t.seen = Some(json!({ "text": short(&l.text), "part": l.part, "x": l.x, "y": l.y, "line": l.line, "seconds": seconds(step) }));
            }
        }
        self.spent += begun.elapsed();
    }

    /// When the run is over: what there is to say, `{"hard": [{"text", "part", "x", "y", "line", "seconds"}], "empty":
    /// [{"text", "letters", "script", "other", "line"}]}`, each of them empty when all is well. `part`: the words of it that
    /// are lost, "" for all of them. `x`, `y`: where the first of them stands in the picture.
    pub fn says(&self) -> Json {
        let mut hard: Vec<(&String, &Track)> = self.tracks.iter().filter(|(_, t)| t.seen.is_some()).collect();
        hard.sort_by(|a, b| b.1.longest.cmp(&a.1.longest).then(a.0.cmp(b.0)));
        json!({ "hard": hard.iter().take(NAMED).map(|(_, t)| &t.seen).collect::<Vec<_>>(), "empty": self.empty() })
    }

    fn empty(&self) -> Vec<Json> {
        let n = self.noted.borrow();
        n.empty.iter().take(NAMED).map(|e| json!({ "text": short(&e.text), "letters": e.letters, "script": e.script, "other": e.other, "line": e.line })).collect()
    }
}

fn seconds(step: u32) -> f64 {
    (step as f64 / 6.0).round() / 10.0
}

/// A text as it is named: on one line, and not endless.
fn short(text: &str) -> String {
    let one = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() <= NAMED_MOST { one } else { one.chars().take(NAMED_MOST - 1).chain(['…']).collect() }
}

/// A text by which it is known again: a number in it may change.
fn name_of(text: &str) -> String {
    text.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect()
}

fn letters_in(text: &str) -> usize {
    text.chars().filter(|c| c.is_alphabetic()).count()
}

fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_integer().map(|i| i as f64)).filter(|n| n.is_finite() && n.abs() < 1e8)
}

/// The place in the game's own scripts that draws right now.
fn line_of(lua: &Lua) -> Option<String> {
    let mut other = None;
    for level in 1..12 {
        let (file, line) = lua.inspect_stack(level, |d| (d.source().source.map(|s| s.to_string()).unwrap_or_default(), d.current_line()))?;
        if let (Some(file), Some(line)) = (file.strip_prefix('@'), line) {
            let at = format!("{file}:{line}");
            if !file.starts_with("scripts/recipes/") {
                return Some(at);
            }
            other.get_or_insert(at);
        }
    }
    other
}

/// How `gfx.text` was told to set it (`text_style` of the runtime).
fn style_of(o: &Value) -> TextStyle {
    let mut s = TextStyle::default();
    let size = |n: f64| (n + 0.5).floor().clamp(1.0, 8.0) as i32;
    if let Some(n) = number(o) {
        s.size = size(n);
    }
    if let Value::Table(t) = o {
        s.size = t.raw_get::<Value>("size").ok().and_then(|v| number(&v)).map_or(1, size);
        s.align = align(&t.raw_get("align").unwrap_or(Value::Nil));
        s.shadow = shadow(t);
        s.font = match t.raw_get::<Option<String>>("font").ok().flatten().as_deref() {
            Some("tiny") => Font::Tiny,
            Some("book") => Font::Book,
            _ => Font::Big,
        };
    }
    s
}

/// The same for the two ways pixelcore has.
fn style_there(o: &Value, tiny: bool) -> TextStyle {
    let mut s = TextStyle { font: if tiny { Font::Tiny } else { Font::Big }, ..TextStyle::default() };
    match o {
        Value::Table(t) if !tiny => {
            s.align = align(&t.raw_get("align").unwrap_or(Value::Nil));
            s.shadow = shadow(t);
            s.size = t.raw_get::<Value>("scale").ok().and_then(|v| number(&v)).map_or(1, |n| (n + 0.5).floor().clamp(1.0, 64.0) as i32);
        }
        o => s.align = align(o),
    }
    s
}

fn align(v: &Value) -> Align {
    match v.as_string().and_then(|s| s.to_str().ok()).as_deref() {
        Some("center" | "centre" | "middle") => Align::Center,
        Some("right") => Align::Right,
        _ => Align::Left,
    }
}

/// Whether there is one; its colour is seen in the picture.
fn shadow(t: &Table) -> Option<Rgba> {
    let v = t.raw_get::<Value>("shadow").ok()?;
    (!matches!(v, Value::Nil | Value::Boolean(false))).then_some(Rgba::BLACK)
}

/// A colour of pixelcore: {red, green, blue, alpha}.
fn colour_there(c: &Value) -> Option<Rgba> {
    let t = c.as_table()?;
    let part = |i: i32| t.raw_get::<Value>(i).ok().and_then(|v| number(&v)).map(|n| n.round_ties_even().clamp(0.0, 255.0) as u32);
    Some(Rgba { rgb: part(1)? << 16 | part(2)? << 8 | part(3)?, a: part(4).unwrap_or(255) as u8 })
}

// ---- the other languages of a game

/// Which languages the scripts and the data of a game have words of that no font can show, by the code `game.language` has
/// for them. Whether the game draws them is another question (`elsewhere`).
fn strange(game: &MemSource) -> Vec<&'static str> {
    let mut found = vec![];
    let mut take = |text: &str| {
        for font in [Font::Book, Font::Big] {
            let Some(e) = empty(text, font).filter(|e| !e.other && e.letters.chars().filter(|c| c.is_alphabetic()).count() > 1) else { return };
            if font == Font::Big && let Some((_, code)) = CODES.iter().find(|(script, _)| *script == e.script) {
                if !found.contains(code) {
                    found.push(*code);
                }
            }
        }
    };
    for (name, data) in &game.0 {
        let text = String::from_utf8_lossy(data);
        if text.is_ascii() || !name.starts_with("scripts/") && !name.starts_with("data/") {
            continue;
        }
        // (a line is enough to tell a language; one that is a note to whoever reads the script is none of the game's words)
        text.lines().filter(|l| !l.is_ascii()).filter_map(|l| l.split("--").next()).for_each(&mut take);
    }
    found
}

const CODES: [(&str, &str); 12] = [("Bengali", "bn"), ("Tamil", "ta"), ("Georgian", "ka"), ("Japanese", "ja"), ("Korean", "ko"), ("Chinese", "zh"), ("Arabic", "ar"), ("Hindi", "hi"), ("Cyrillic", "ru"), ("Ukrainian", "uk"), ("Greek", "el"), ("Hebrew", "he")];

/// A trial start plays in English. A game that asks for `game.language` and has words that no font can show is begun once
/// more for somebody who speaks that, for a moment: what it draws then as nothing, nobody can read. `until`: no longer.
pub fn elsewhere(game: &Rc<MemSource>, scripts: &[String], until: Instant) -> Vec<Json> {
    if !scripts.iter().any(|s| s.contains("game.language")) {
        return vec![];
    }
    let (own, mut out) = (tongue::now(), vec![]);
    for code in strange(game).into_iter().take(NAMED) {
        if Instant::now() > until {
            break;
        }
        tongue::set(code);
        let Ok(mut rt) = Runtime::load_seeded(game.clone(), Some(1)) else { break };
        let Some(words) = Words::of(&rt, scripts, game.0.contains_key("scripts/pixelcore.lua")) else { break };
        let mut input = pxs_runtime::Input::default();
        for step in 0..60 {
            if step % 6 == 0 { rt.frame(pxs_runtime::runtime::STEP, &mut input) } else { rt.ahead(&mut input); 1 };
            if rt.error.is_some() || Instant::now() > until || !words.noted.borrow().empty.is_empty() {
                break;
            }
        }
        out.extend(words.empty().into_iter().take(1).map(|mut e| { e["language"] = code.into(); e }));
    }
    tongue::set(&own);
    out
}

// ---- hard to read

/// A text as it stands in a picture.
#[derive(Default)]
struct Look {
    hard: bool,
    /// the words of it that are lost, "" where that is all of it, and where the first one begins
    part: String,
    x: i32,
    y: i32,
    put: (i32, i32),
    text: String,
    line: Option<String>,
}

/// A letter in a picture: its pixels, and which word it is of.
struct Letter {
    dots: Vec<(i32, i32)>,
    word: usize,
}

/// None: it is not to be seen there as it was drawn (something lies on it, or it leaves the picture).
fn judge(f: &Frame, s: &Said) -> Option<Look> {
    let k = s.style.size.max(1);
    let (w, h) = (f.w as i32, f.h as i32);
    let mut own: HashSet<(i32, i32)> = HashSet::new();
    let (mut letters, mut words): (Vec<Letter>, Vec<&str>) = (vec![], vec![]);
    for (n, line) in s.text.split('\n').enumerate() {
        let wide = font::line_width(s.style.font, line) * k;
        let mut x = match s.style.align {
            Align::Left => s.x,
            Align::Center => s.x - wide / 2,
            Align::Right => s.x - wide,
        };
        let y = s.y + n as i32 * font::step(s.style.font, &s.text) * k;
        // (words that are read from the right are not drawn in the order they are written in: such a line is one)
        let parts: Vec<&str> = if font::turned(line) { vec![line] } else { line.split(' ').collect() };
        for (i, word) in parts.into_iter().enumerate() {
            x = x.saturating_add(if i > 0 { s.style.font.advance(' ') * k } else { 0 });
            words.push(word);
            for c in font::letters_of(s.style.font, word) {
                let mut dots = vec![];
                font::glyph_dots(s.style.font, c, |gx, gy| (0..k * k).for_each(|i| dots.push((x + gx * k + i % k, y + gy * k + i / k))));
                x = x.saturating_add(s.style.font.advance(c) * k);
                if !dots.is_empty() {
                    own.extend(&dots);
                    letters.push(Letter { dots, word: words.len() - 1 });
                }
            }
        }
    }
    let at = |p: (i32, i32)| (p.0 >= 0 && p.1 >= 0 && p.0 < w && p.1 < h).then(|| f.px[(p.1 * w + p.0) as usize] & 0xff_ffff);
    let (ink, shaded) = (lab(s.colour), s.style.shadow.is_some());
    let mut known: HashMap<u32, f64> = HashMap::new();
    // How far each letter stands out; None: it is not seen whole. Its shadow is left out: it helps a little, and one still
    // looks twice at a letter that is gone on one side.
    let mut stands = |l: &Letter| {
        if l.dots.iter().filter(|p| at(**p) == Some(s.colour)).count() * 10 < l.dots.len() * 9 {
            return None;
        }
        let (mut sum, mut all) = (0.0, 0);
        for (x, y) in &l.dots {
            for p in [(x - 1, *y), (x + 1, *y), (*x, y - 1), (*x, y + 1)] {
                if own.contains(&p) || shaded && own.contains(&(p.0 - k, p.1 - k)) {
                    continue;
                }
                if let Some(c) = at(p) {
                    sum += *known.entry(c).or_insert_with(|| apart(ink, lab(c)).min(PLAIN));
                    all += 1;
                }
            }
        }
        Some(if all > 0 { sum / all as f64 } else { PLAIN })
    };
    let far: Vec<Option<f64>> = letters.iter().map(&mut stands).collect();
    if letters.is_empty() || far.iter().flatten().count() * 10 < letters.len() * 6 {
        return None;
    }
    let mut lost: Vec<usize> = vec![];
    for (pair, l) in far.windows(2).zip(letters.windows(2)) {
        if let [Some(a), Some(b)] = pair && (a + b) / 2.0 < HARD {
            lost.extend([l[0].word, l[1].word]);
        }
    }
    lost.dedup();
    let Some(first) = lost.first().and_then(|w| letters.iter().find(|l| l.word == *w)) else { return Some(Look::default()) };
    let all = words.iter().filter(|w| !w.is_empty()).count() == lost.len();
    let part = if all { String::new() } else { short(&lost.iter().map(|w| words[*w]).collect::<Vec<_>>().join(" ")) };
    let corner = |of: fn(&(i32, i32)) -> i32| first.dots.iter().map(of).min().unwrap_or(0);
    Some(Look { hard: true, part, x: corner(|p| p.0), y: corner(|p| p.1), ..Look::default() })
}

/// How far an eye tells two colours apart that touch: lightness counts most.
fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + ((a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)) / 2.0).sqrt()
}

/// A colour in OKLab.
fn lab(c: u32) -> [f64; 3] {
    let part = |i: u32| {
        let v = (c >> i & 255) as f64 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    let (r, g, b) = (part(16), part(8), part(0));
    let l = (0.412_221_47 * r + 0.536_332_54 * g + 0.051_445_99 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_84 * g + 0.629_978_7 * b).cbrt();
    [0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_05 * s, 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_04 * l + 0.782_771_77 * m - 0.808_675_77 * s]
}

// ---- letters no font has

/// The letters of a text that come out as nothing, if there are any.
fn empty(text: &str, f: Font) -> Option<Empty> {
    let nothing = |c: char| c.is_whitespace() || c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}' | '\u{fe00}'..='\u{fe0f}' | '\u{ad}');
    let elsewhere = |c: char| [Font::Big, Font::Tiny, Font::Book].iter().any(|f| font::shows(*f, c));
    let mut letters: Vec<char> = vec![];
    for c in text.chars().filter(|c| !nothing(*c)) {
        // (a bracket or a dot that only this font lacks leaves a gap and takes no word away)
        if !letters.contains(&c) && !font::shows(f, c) && !((c.is_ascii_punctuation() || c == '·') && elsewhere(c)) {
            letters.push(c);
        }
    }
    if letters.is_empty() {
        return None;
    }
    let other = letters.iter().all(|c| elsewhere(*c));
    Some(Empty { text: text.into(), script: script_of(&letters), letters: letters.into_iter().take(12).collect(), other, line: None })
}

/// The language letters are of, where they say it: "" where they do not.
fn script_of(letters: &[char]) -> &'static str {
    let any = |r: &[std::ops::RangeInclusive<char>]| letters.iter().any(|c| r.iter().any(|r| r.contains(c)));
    match () {
        _ if any(&['\u{3040}'..='\u{30ff}', '\u{31f0}'..='\u{31ff}', '\u{ff66}'..='\u{ff9d}']) => "Japanese",
        _ if any(&['\u{ac00}'..='\u{d7af}', '\u{1100}'..='\u{11ff}', '\u{3130}'..='\u{318f}']) => "Korean",
        _ if any(&['\u{3400}'..='\u{9fff}', '\u{f900}'..='\u{faff}', '\u{20000}'..='\u{323af}']) => "Chinese",
        _ if any(&['\u{600}'..='\u{6ff}', '\u{750}'..='\u{77f}', '\u{8a0}'..='\u{8ff}', '\u{fb50}'..='\u{fdff}', '\u{fe70}'..='\u{fefc}']) => "Arabic",
        _ if any(&['\u{900}'..='\u{97f}']) => "Hindi",
        _ if letters.iter().any(|c| "іїєґІЇЄҐ".contains(*c)) => "Ukrainian",
        _ if any(&['\u{400}'..='\u{52f}']) => "Cyrillic",
        _ if any(&['\u{370}'..='\u{3ff}', '\u{1f00}'..='\u{1fff}']) => "Greek",
        _ if any(&['\u{590}'..='\u{5ff}']) => "Hebrew",
        _ if any(&['\u{e00}'..='\u{e7f}']) => "Thai",
        _ if any(&['\u{980}'..='\u{9ff}']) => "Bengali",
        _ if any(&['\u{b80}'..='\u{bff}']) => "Tamil",
        _ if any(&['\u{10a0}'..='\u{10ff}']) => "Georgian",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{attempt, played};
    use std::sync::Mutex;

    /// The language is one for the whole process.
    static ONE: Mutex<()> = Mutex::new(());

    fn game(main: &str) -> MemSource {
        let mut g = MemSource::default();
        g.0.insert("game.json".into(), br#"{"name": "T", "width": 200, "height": 60}"#.to_vec());
        g.0.insert("scripts/main.lua".into(), main.into());
        g
    }

    fn said(main: &str) -> Json {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        tongue::set("en");
        let a = attempt(game(main), "").answer;
        assert_eq!(a["runs"], true, "{a}");
        // (looking at the other languages leaves the one it began with; asked here, before the next test may set its own)
        assert_eq!(tongue::now(), "en");
        a["words"].clone()
    }

    fn fine(main: &str) {
        assert_eq!(said(main), json!({ "hard": [], "empty": [] }), "{main}");
    }

    const SKY: &str = "local t = 0 function update() t = t + 1 end\n";

    #[test]
    fn gold_on_orange_is_hard_to_read() {
        let w = said("function draw() gfx.clear('#f0a040')\n gfx.text(20, 20, 'Bring the fish home', '#ffd34a', {font = 'book'}) end");
        assert_eq!(w["empty"], json!([]), "{w}");
        let h = &w["hard"][0];
        assert_eq!((h["text"].as_str(), h["part"].as_str(), h["line"].as_str()), (Some("Bring the fish home"), Some(""), Some("scripts/main.lua:2")), "{w}");
        assert!((20..23).contains(&h["x"].as_i64().unwrap()) && (20..24).contains(&h["y"].as_i64().unwrap()), "{w}");
        // A shadow does not save it, and a dark one that is a frame of its own does.
        assert_eq!(said("function draw() gfx.clear('#f0a040') gfx.text(20, 20, 'Bring the fish home', '#ffd34a', {shadow = '#301808'}) end")["hard"].as_array().unwrap().len(), 1);
        fine(
            "function draw() gfx.clear('#f0a040')
             for x = -1, 1 do for y = -1, 1 do gfx.text(20 + x, 20 + y, 'Bring the fish home', '#301808') end end
             gfx.text(20, 20, 'Bring the fish home', '#ffd34a') end",
        );
        fine("function draw() gfx.clear('#f0a040') gfx.rect(10, 15, 160, 20, '#301808') gfx.text(20, 20, 'Bring the fish home', '#ffd34a') end");
    }

    // A sentence that runs over the moon is lost there and nowhere else.
    #[test]
    fn only_the_words_that_are_lost_are_named() {
        let w = said("function draw() gfx.clear('#101830') gfx.rect(114, 0, 80, 60, '#f4f8ff') gfx.text(10, 20, 'He is heavy now. Bring him home.', '#e8f0ff', {shadow = '#000'}) end");
        let part = w["hard"][0]["part"].as_str().unwrap();
        assert!(part.ends_with("him home.") && !part.contains("heavy"), "{w}");
        assert!(w["hard"][0]["x"].as_i64().unwrap() > 100, "{w}");
    }

    #[test]
    fn what_passes_or_is_meant_to_be_faint_is_left_alone() {
        // rises
        fine(&format!("{SKY}function draw() gfx.clear('#f0a040') gfx.text(20, 50 - (t // 4) % 50, 'Another five hundred', '#ffd34a') end"));
        // there for a moment
        fine(&format!("{SKY}function draw() gfx.clear('#f0a040') if t % 200 > 160 then gfx.text(20, 20, 'Another five hundred', '#ffd34a') end end"));
        // see-through, as what fades in is
        fine("function draw() gfx.clear('#f0a040') gfx.text(20, 20, 'Another five hundred', '#ffd34a60') end");
        // no sentence
        fine("function draw() gfx.clear('#f0a040') gfx.text(20, 20, 'x 500', '#ffd34a') end");
        // something lies on it
        fine("function draw() gfx.clear('#f0a040') gfx.text(20, 20, 'Another five hundred', '#ffd34a') gfx.rect(0, 0, 200, 60, '#203050') end");
        // greyed out, and still to be read
        fine("function draw() gfx.clear('#111111') gfx.text(20, 20, 'Nothing to buy here', '#555555') end");
    }

    // In the world, behind a camera; in a function of its own; and with the library for pixel games.
    #[test]
    fn it_finds_the_words_where_they_are_drawn() {
        let w = said("function draw() gfx.clear('#f0a040') camera.x, camera.y = 1000, 500 gfx.world(true) gfx.text(1000, 500, 'Bring the fish home', '#ffd34a', {align = 'center'}) end");
        assert_eq!(w["hard"][0]["text"], "Bring the fish home", "{w}");
        assert!((30..60).contains(&w["hard"][0]["x"].as_i64().unwrap()), "{w}");
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let mut g = game(
            "local pc = require('pixelcore')
             local function draw(s)
               s:rect(0, 0, 384, 216, {240, 160, 64, 255})
               s:drawText('BRING THE FISH HOME', 192, 90, {255, 211, 74, 255}, {align = 'center'})
             end
             function init() pc.shell{ slug = 't', title = 'T', onStep = function() end, onDraw = draw, onRestart = function() end } end",
        );
        g.0.insert("game.json".into(), br#"{"name": "T", "width": 384, "height": 216}"#.to_vec());
        let a = attempt(g, "").answer;
        let w = &a["words"];
        assert_eq!((w["hard"][0]["text"].as_str(), w["hard"][0]["line"].as_str()), (Some("BRING THE FISH HOME"), Some("scripts/main.lua:4")), "{a}");
    }

    #[test]
    fn letters_no_font_has_are_named_always() {
        let w = said("function draw() gfx.clear('#203050')\n gfx.text(20, 20, 'აიღე თევზი', '#fff', {font = 'book'}) gfx.text(1, 1, 'Fine') end");
        let e = &w["empty"][0];
        assert_eq!((e["text"].as_str(), e["letters"].as_str(), e["script"].as_str(), e["other"].as_bool(), e["line"].as_str()), (Some("აიღე თევზი"), Some("აიღეთვზ"), Some("Georgian"), Some(false), Some("scripts/main.lua:2")), "{w}");
        assert_eq!(w["empty"].as_array().unwrap().len(), 1, "{w}");
        // For one step only, and one letter among others.
        let w = said(&format!("{SKY}function draw() gfx.clear('#203050') if t == 1 then gfx.text(20, 20, 'Fish 🐟 for you') end end"));
        assert_eq!((w["empty"][0]["letters"].as_str(), w["empty"][0]["script"].as_str()), (Some("🐟"), Some("")), "{w}");
        // What the fonts have, and a mark of which only a gap remains.
        fine("function draw() gfx.clear('#203050') gfx.text(20, 20, 'Неси рыбу домой, їжак') end");
        fine("function draw() gfx.clear('#203050') gfx.text(20, 20, '魚を持って帰る。把鱼带回家') gfx.text(20, 40, '물고기를 집으로') gfx.text(20, 60, 'นำปลากลับบ้าน', '#fff', {font = 'book'}) end");
        fine("function draw() gfx.clear('#203050') gfx.text(180, 20, 'خذ السمكة إلى البيت!', '#fff', {align = 'right'}) gfx.text(20, 40, 'קח את הדג הביתה') gfx.text(20, 60, 'मछली घर ले जाओ', '#fff', {font = 'book'}) gfx.text(20, 76, 'Φέρε το ψάρι') end");
        fine("function draw() gfx.clear('#203050') gfx.text(20, 20, 'Größe, déjà vu, ¿qué?') gfx.text(20, 40, 'A · B [C]', '#fff', {font = 'tiny'}) end");
    }

    // The trial start plays in English; the words of another language are looked at too.
    #[test]
    fn letters_of_another_language_are_found() {
        let main = |say: &str| format!("local words = {{ en = 'Bring the fish home', ka = 'აიღე თევზი' }}\n-- კატა\nfunction draw() gfx.clear('#203050')\n gfx.text(20, 20, {say}) end");
        let w = said(&main("words[game.language] or words.en"));
        let e = &w["empty"][0];
        assert_eq!((e["language"].as_str(), e["script"].as_str(), e["line"].as_str()), (Some("ka"), Some("Georgian"), Some("scripts/main.lua:4")), "{w}");
        // Words that nobody is shown are nobody's trouble.
        fine(&main("words.en"));
        fine("-- აიღე თევზი\nfunction draw() gfx.clear('#203050') gfx.text(20, 20, game.language) end");
    }

    // It stands between the game and `gfx.text`, and no error may show it.
    #[test]
    fn an_error_reads_as_it_did() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        for main in ["function draw()\n gfx.text({}, 1, 'a') end", "function draw()\n gfx.text() end", "local function f() gfx.text(1, nil, 'a') end\nfunction draw() f() end"] {
            let bare = {
                let mut rt = Runtime::load_seeded(Rc::new(game(main)), Some(1)).unwrap();
                rt.frame(pxs_runtime::runtime::STEP, &mut pxs_runtime::Input::default());
                rt.error.clone().unwrap_or_default()
            };
            let a = attempt(game(main), "").answer;
            assert!(!bare.is_empty());
            assert_eq!(a["error"].as_str().unwrap(), bare);
            assert_eq!(a["words"], Json::Null, "{a}");
        }
    }

    #[test]
    fn a_game_that_is_played_says_it_too() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let main = "local on = false function update() if input.pressed('action') then on = true end end
            function draw() gfx.clear('#f0a040') if on then gfx.text(20, 20, 'Bring the fish home', '#ffd34a') end end";
        let a = played(game(main), &json!({ "steps": [{ "keys": ["space"], "steps": 6 }, { "keys": [], "steps": 90 }] }), "").answer;
        assert_eq!(a["words"]["hard"][0]["text"], "Bring the fish home", "{a}");
    }

    // What the makers' reference shows for a game in several languages, copied as an AI copies it.
    #[test]
    fn the_languages_of_the_reference_work() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let md = include_str!("../../../docs/lua.md");
        let part = md.split("\n## Languages").nth(1).unwrap().split("\n## ").next().unwrap();
        let shown: Vec<&str> = part.split("```").skip(1).step_by(2).map(|b| b.split_once('\n').unwrap().1).collect();
        let [words, say, main, dialogues] = shown[..] else { panic!("{shown:?}") };
        let mut g = game(&format!("{main}\nfunction init()\n{dialogues}\nlocal d = require('recipes.story').dialogue('hello') print(say('goal'), say('nothing'), d.lines[1].text) end"));
        g.0.insert("game.json".into(), br##"{"name": "T", "width": 384, "height": 216, "palette": {"ink": "#ffffff"}}"##.to_vec());
        g.0.insert("scripts/words.lua".into(), say.into());
        let german = r#""The bell is silent.": "Die Glocke schweigt.", "goal""#;
        g.0.insert("data/words.json".into(), words.replacen(r#""de": { "goal""#, &format!(r#""de": {{ {german}"#), 1).into());
        g.0.insert("data/story.json".into(), br#"{"characters": [{"id": "runa", "name": "Runa"}], "dialogues": [{"id": "hello", "who": "runa", "lines": [{"text": "The bell is silent."}]}]}"#.to_vec());
        for (language, said) in [("de", "Bring den Fisch heim.\tnothing\tDie Glocke schweigt."), ("fr", "Bring the fish home.\tnothing\tThe bell is silent."), ("en", "Bring the fish home.\tnothing\tThe bell is silent.")] {
            tongue::set(language);
            let a = attempt(g.clone(), "").answer;
            assert!(a["runs"] == true && a["log"][0].as_str().unwrap().contains(said), "{language}: {a}");
            assert_eq!(a["words"], json!({ "hard": [], "empty": [] }), "{a}");
        }
        tongue::set("en");
    }
}
