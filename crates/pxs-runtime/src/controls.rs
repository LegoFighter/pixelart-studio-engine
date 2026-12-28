//! The window in which whoever plays gives the keys and the buttons of a gamepad other places. Every game has it, and
//! no game does anything for it: the runtime knows what a game asks for (`input.down("key:q")`), holds the game while the
//! window is open, draws it over the picture and keeps what was chosen with the game's save. F1 opens it (where the game
//! does not use F1 itself), Select and Start together on a gamepad, a page's button, or the game (`input.controls()`).

use crate::font::Font;
use crate::game::GameDef;
use crate::gfx::{Align, Frame, Rgba, TextStyle};
use crate::input::{is_name, key_of_pad, Binds, Hand, Input, PAD};
use crate::runtime::State;
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// What the player chose lies in the save beside what the game keeps (as the volume does: lua_sound.rs).
pub(crate) const KEPT: &str = "_controls";

/// Something the game asks for: what it is called, the key that stands for it before anybody chose another (and which
/// others do), and the button of a gamepad.
struct Row {
    label: String,
    keys: Vec<String>,
    pad: Option<String>,
}

pub(crate) struct Window {
    rows: Vec<Row>,
    /// the line chosen: a row, then "as it was", then "done"
    at: usize,
    /// the next key or button is given to the line chosen
    waits: bool,
    top: usize,
    pads: bool,
    words: &'static Words,
    /// what went up when the window opened: the game hears it once it goes on
    released: HashSet<String>,
    mouse: (f32, f32),
}

struct Words {
    title: &'static str,
    ways: [&'static str; 4],
    action: &'static str,
    back: &'static str,
    start: &'static str,
    key: &'static str,
    button: &'static str,
    space: &'static str,
    press: &'static str,
    reset: &'static str,
    done: &'static str,
}

const fn w(title: &'static str, ways: [&'static str; 4], [action, back, start]: [&'static str; 3], [key, button, space]: [&'static str; 3], [press, reset, done]: [&'static str; 3]) -> Words {
    Words { title, ways, action, back, start, key, button, space, press, reset, done }
}

/// (Every other language reads English here.)
static WORDS: [(&str, Words); 11] = [
    ("en", w("Controls", ["Left", "Right", "Up", "Down"], ["Action", "Back", "Start"], ["Key", "Button", "Space"], ["Press a new one", "As it was", "Done"])),
    ("de", w("Steuerung", ["Links", "Rechts", "Hoch", "Runter"], ["Aktion", "Zurück", "Start"], ["Taste", "Knopf", "Leertaste"], ["Neue drücken", "Wie zuvor", "Fertig"])),
    ("fr", w("Commandes", ["Gauche", "Droite", "Haut", "Bas"], ["Action", "Retour", "Start"], ["Touche", "Bouton", "Espace"], ["Appuyez", "Par défaut", "Terminé"])),
    ("es", w("Controles", ["Izquierda", "Derecha", "Arriba", "Abajo"], ["Acción", "Atrás", "Inicio"], ["Tecla", "Botón", "Espacio"], ["Pulsa una", "Como antes", "Listo"])),
    ("it", w("Comandi", ["Sinistra", "Destra", "Su", "Giù"], ["Azione", "Indietro", "Start"], ["Tasto", "Pulsante", "Spazio"], ["Premine uno", "Come prima", "Fatto"])),
    ("pt", w("Controles", ["Esquerda", "Direita", "Cima", "Baixo"], ["Ação", "Voltar", "Início"], ["Tecla", "Botão", "Espaço"], ["Pressione", "Como antes", "Pronto"])),
    ("nl", w("Besturing", ["Links", "Rechts", "Omhoog", "Omlaag"], ["Actie", "Terug", "Start"], ["Toets", "Knop", "Spatie"], ["Druk op een", "Zoals eerst", "Klaar"])),
    ("pl", w("Sterowanie", ["Lewo", "Prawo", "Góra", "Dół"], ["Akcja", "Wstecz", "Start"], ["Klawisz", "Przycisk", "Spacja"], ["Naciśnij", "Domyślne", "Gotowe"])),
    ("sv", w("Kontroller", ["Vänster", "Höger", "Upp", "Ner"], ["Handling", "Tillbaka", "Start"], ["Tangent", "Knapp", "Mellanslag"], ["Tryck en ny", "Som förut", "Klar"])),
    ("ru", w("Управление", ["Влево", "Вправо", "Вверх", "Вниз"], ["Действие", "Назад", "Старт"], ["Клавиша", "Кнопка", "Пробел"], ["Нажмите новую", "Как было", "Готово"])),
    ("uk", w("Керування", ["Ліворуч", "Праворуч", "Вгору", "Вниз"], ["Дія", "Назад", "Старт"], ["Клавіша", "Кнопка", "Пробіл"], ["Натисніть нову", "Як було", "Готово"])),
];

fn words() -> &'static Words {
    let l = crate::tongue::now();
    WORDS.iter().find(|(c, _)| *c == l).map_or(&WORDS[0].1, |(_, w)| w)
}

/// The names of the seven buttons in the order they are listed, the keys that stand for each, and the gamepad's button.
const SEVEN: [(&str, &[&str], &str); 7] = [
    ("left", &["left", "a"], "left"),
    ("right", &["right", "d"], "right"),
    ("up", &["up", "w"], "up"),
    ("down", &["down", "s"], "down"),
    ("action", &["space", "z", "enter"], "a"),
    ("back", &["x", "escape", "backspace"], "b"),
    ("start", &["enter"], "start"),
];

/// What a script asks the input for, by the names written in it: a game that has not come to its second level yet has not
/// asked for all of them.
pub(crate) fn asks(code: &str) -> Vec<String> {
    let mut out = vec![];
    for (i, _) in code.match_indices("input.") {
        let rest = &code[i + 6..];
        let Some(call) = ["down", "pressed", "released", "buffered", "stick"].iter().find(|c| rest.starts_with(**c)) else { continue };
        let Some(arg) = rest[call.len()..].trim_start().strip_prefix('(').map(str::trim_start) else { continue };
        if *call == "stick" {
            out.extend(["left", "right", "up", "down"].map(String::from));
        } else if let Some(q) = arg.chars().next().filter(|q| matches!(q, '"' | '\'')) {
            out.extend(arg[1..].split(q).next().filter(|n| is_name(n)).map(String::from));
        }
    }
    out
}

/// A key or a button as the window shows it.
fn shown(hand: &str) -> String {
    match hand {
        "space" => words().space.into(),
        "escape" => "Esc".into(),
        "left" => "←".into(),
        "right" => "→".into(),
        "up" => "↑".into(),
        "down" => "↓".into(),
        "lt" | "rt" => hand.to_uppercase(),
        // (a letter as it stands on the key, a word as it is written: "Q", "F1", "Space")
        k => k.chars().take(1).flat_map(char::to_uppercase).chain(k.chars().skip(1)).collect(),
    }
}

/// The same in the window: the small letters have no arrows.
fn on_key(hand: &str, small: bool) -> String {
    if small && matches!(hand, "left" | "right" | "up" | "down") { hand.to_uppercase() } else { shown(hand) }
}

/// The most letters of what a key does (a game is somebody's file: a line may be a book).
const LABEL: usize = 60;

fn row_of(st: &State, name: &str, w: &Words) -> Option<Row> {
    let said = st.def.controls.get(name).map(|l| l.now().chars().take(LABEL).collect::<String>()).filter(|l| !l.is_empty());
    if let Some(i) = SEVEN.iter().position(|(n, ..)| *n == name) {
        let own = [w.ways[0], w.ways[1], w.ways[2], w.ways[3], w.action, w.back, w.start][i];
        return Some(Row { label: said.unwrap_or(own.into()), keys: SEVEN[i].1.iter().map(|k| k.to_string()).collect(), pad: Some(SEVEN[i].2.into()) });
    }
    if let Some(k) = name.strip_prefix("key:") {
        // (a button that sends this key anyway; the one the maker names for it is the key itself: `Binds::game`)
        let named = st.binds.game.values().any(|m| m == name);
        let pad = PAD.iter().find(|b| !named && key_of_pad(b) == k).map_or_else(|| name.to_string(), |b| b.to_string());
        return Some(Row { label: said.unwrap_or_else(|| format!("{} {}", w.key, shown(k))), keys: vec![k.into()], pad: Some(pad) });
    }
    let (pad, b) = name.split_once(':')?;
    pad.starts_with("pad").then(|| Row { label: said.unwrap_or_else(|| format!("{} {}", w.button, shown(b))), keys: vec![], pad: Some(b.into()) })
}

/// The lines of the window: what the game asks for, and what its maker named in game.json.
///
/// A game that puts the names of its keys together asks for keys no script names. A few of them are its own ("key:" and
/// what each of four players has); dozens are a game that waits for any key or lets somebody write, and no list to read.
fn rows(st: &State, w: &Words) -> Vec<Row> {
    let named = |n: &String| st.written.contains(n) || st.def.controls.contains_key(n) || !n.starts_with("key:");
    let few = st.asked.iter().filter(|n| !named(n)).count() <= 16;
    let names: BTreeSet<&String> = st.asked.iter().filter(|n| few || named(n)).chain(&st.written).chain(st.def.controls.keys()).filter(|n| is_name(n) && !n.starts_with("mouse:") && !n.starts_with("touch:")).collect();
    let seven = SEVEN.iter().filter_map(|(n, ..)| names.iter().find(|a| a.as_str() == *n));
    // (what is a shelf's or an answer's number comes last: it would fill the first page of the window)
    let number = |n: &str| n.strip_prefix("key:").is_some_and(|k| k.len() == 1 && k.as_bytes()[0].is_ascii_digit());
    let rest = [false, true].into_iter().flat_map(|last| names.iter().filter(move |a| a.contains(':') && number(a) == last));
    let mut out: Vec<Row> = vec![];
    for (name, row) in seven.chain(rest).filter_map(|n| Some((n, row_of(st, n, w)?))) {
        // (“action” and “key:space” are the same key: one line for both. Enter is “action” too, and Z: what is only asked for
        // beside it needs no line of its own, but “start” does, and what the maker says something about)
        let own = name.as_str() == "start" || st.def.controls.contains_key(name.as_str());
        let twice = out.iter().any(|r| match row.keys.first() {
            None => r.pad == row.pad,
            Some(k) => if own { r.keys.first() == Some(k) } else { r.keys.contains(k) },
        });
        if !twice {
            out.push(row);
        }
    }
    out
}

/// What the player reads for a name the game asks for: the key that does it now, or the gamepad's button for whoever
/// plays with one ("Space", "A"), or the round one of a touch screen.
pub(crate) fn name_of(st: &State, name: &str) -> String {
    let Some(row) = row_of(st, name, &WORDS[0].1) else { return String::new() };
    let pad = row.pad.as_deref().and_then(|m| st.binds.held_as(true, m));
    let key = row.keys.first().and_then(|m| st.binds.held_as(false, m));
    let button = |m: &String| match m.as_str() {
        "space" => Some("A".to_string()),
        "escape" => Some("B".to_string()),
        _ => None,
    };
    if let Some(b) = Some(&row.keys).filter(|_| st.input.own.touch && !st.input.own.by_pad).and_then(|k| k.iter().find_map(button)) {
        return b;
    }
    (if st.input.own.by_pad { pad.or(key) } else { key.or(pad) }).map(shown).unwrap_or_default()
}

pub(crate) fn restore(st: &mut State) {
    let game = named(&st.def);
    st.binds = st.save.data.get(KEPT).map(Binds::from_json).unwrap_or_default().of(game);
}

/// The gamepad's buttons as game.json gives them out: "x" for "key:j". For one of the seven names the button takes the
/// place of the one it is by itself ("b" for "a": what "action" asks for).
pub(crate) fn named(def: &GameDef) -> BTreeMap<String, String> {
    let means = |name: &str| SEVEN.iter().find(|(n, ..)| *n == name).map_or_else(|| name.to_string(), |(.., b)| b.to_string());
    let all = def.controls.iter().filter(|(n, _)| is_name(n) && (!n.contains(':') || n.starts_with("key:")));
    all.filter_map(|(n, s)| Some((s.pad()?.to_string(), means(n)))).filter(|(b, m)| b != m).collect()
}

/// `save.clear()` forgot everything: the keys are the player's, not the game's progress, and stay.
pub(crate) fn keep(st: &mut State) {
    let new = (!st.binds.none()).then(|| st.binds.to_json());
    if st.save.data.get(KEPT) != new.as_ref() {
        match new {
            Some(v) => st.save.data.insert(KEPT.into(), v),
            None => st.save.data.remove(KEPT),
        };
        st.save.changed = true;
    }
}

impl Window {
    pub(crate) fn open(st: &State, input: &mut Input) -> Window {
        input.release_all();
        let words = words();
        let released = std::mem::take(&mut input.released);
        input.end_frame();
        Window { rows: rows(st, words), at: 0, waits: false, top: 0, pads: false, words, released, mouse: input.mouse }
    }

    /// What the hands did since the last step. true: the window is closed.
    pub(crate) fn step(&mut self, st: &mut State, input: &mut Input) -> bool {
        self.pads |= input.pads.iter().any(|p| p.is_some());
        let hands = std::mem::take(&mut input.own.hands);
        let place = self.place(st.def.width as i32, st.def.height as i32, &st.binds);
        let on = place.line(input.mouse.1, self.top, self.lines());
        if input.mouse != self.mouse && !self.waits {
            self.mouse = input.mouse;
            self.at = on.unwrap_or(self.at);
        }
        let mut done = false;
        if input.pressed.contains("mouse:left") {
            match on {
                Some(i) if !self.waits => {
                    self.at = i;
                    done = self.choose(st);
                }
                _ => self.waits = false,
            }
        }
        for h in hands {
            match h {
                Hand::Key(k) if matches!(k.as_str(), "escape" | "f1") => done |= !std::mem::take(&mut self.waits),
                Hand::Key(k) if self.waits => self.give(st, false, &k),
                Hand::Pad(b) if self.waits => self.give(st, true, b),
                Hand::Key(k) if matches!(k.as_str(), "enter" | "space") => done |= self.choose(st),
                Hand::Pad("a") => done |= self.choose(st),
                Hand::Pad("b" | "start") => done = true,
                // (what lies on the glass is no key to assign: it chooses, and goes back)
                Hand::Glass("space") => done |= !std::mem::take(&mut self.waits) && self.choose(st),
                Hand::Glass("escape") => done |= !std::mem::take(&mut self.waits),
                Hand::Glass(b) => {
                    self.waits = false;
                    self.go(b)
                }
                Hand::Stick(_) if self.waits => {}
                Hand::Key(k) => self.go(&k),
                Hand::Pad(b) | Hand::Stick(b) => self.go(b),
            }
        }
        input.end_frame();
        if done {
            input.release_all();
            input.end_frame();
            input.released = std::mem::take(&mut self.released);
        }
        done
    }

    fn lines(&self) -> usize {
        self.rows.len() + 2
    }

    fn go(&mut self, way: &str) {
        let n = self.lines();
        match way {
            "up" | "w" => self.at = (self.at + n - 1) % n,
            "down" | "s" => self.at = (self.at + 1) % n,
            _ => {}
        }
    }

    fn choose(&mut self, st: &mut State) -> bool {
        if self.at < self.rows.len() {
            self.waits = true;
        } else if self.at == self.rows.len() {
            st.binds = Binds::default().of(named(&st.def));
            keep(st);
        }
        self.at == self.rows.len() + 1
    }

    fn give(&mut self, st: &mut State, pad: bool, hand: &str) {
        let row = &self.rows[self.at];
        let meaning = if pad { row.pad.as_ref() } else { row.keys.first() };
        if let Some(m) = meaning.filter(|_| pad || is_name(&format!("key:{hand}"))) {
            // (a key that does it already stays: nothing is swapped for it)
            if pad || !row.keys.iter().any(|m| m == st.binds.means(false, hand)) {
                st.binds.give(pad, hand, m);
                keep(st);
            }
            self.waits = false;
        }
    }

    /// The keys that do a line's thing now, as they stand in the window.
    fn keys(&self, row: &Row, binds: &Binds, small: bool) -> String {
        let keys: Vec<String> = row.keys.iter().filter_map(|m| binds.held_as(false, m)).map(|k| on_key(k, small)).take(if small { 1 } else { 2 }).collect();
        keys.join(" ")
    }

    fn pad(&self, row: &Row, binds: &Binds, small: bool) -> String {
        row.pad.as_deref().and_then(|m| binds.held_as(true, m)).map_or("-".into(), |b| on_key(b, small))
    }

    fn place(&self, w: i32, h: i32, binds: &Binds) -> Place {
        let k = (w / 240).min(h / 130).max(1);
        let font = if w / k >= 150 { Font::Book } else { Font::Tiny };
        let line = (font.line() + 1) * k;
        let head = line + 4 * k;
        let seen = ((h - head - 4 * k) / line).max(1) as usize;
        // (a box in the middle, as large as its lines need; on a small screen all of it)
        let (small, gap) = (font == Font::Tiny, 2 * font.advance('M') * k);
        let long = |s: &dyn Fn(&Row) -> String| self.rows.iter().map(|r| crate::gfx::measure(&s(r), font, k).0).max().unwrap_or(0);
        let pads = if self.pads { long(&|r| self.pad(r, binds, small)) + gap } else { 0 };
        let wide = if small { w } else { (if self.pads { 220 } else { 170 } * k).max(long(&|r| r.label.clone()) + gap + long(&|r| self.keys(r, binds, small)) + pads + 10 * k) };
        let high = head + self.lines().min(seen) as i32 * line + 4 * k;
        let (left, top) = ((w - wide).max(0) / 2, (h - high).max(0) / 2);
        Place { k, font, line, head, seen, pads, at: (left, top, wide.min(w), high.min(h)) }
    }

    pub(crate) fn draw(&mut self, binds: &Binds, frame: &mut Frame) {
        let (w, h) = (frame.w as i32, frame.h as i32);
        let p = self.place(w, h, binds);
        let n = self.lines();
        self.top = self.top.clamp((self.at + 1).saturating_sub(p.seen), self.at).min(n.saturating_sub(p.seen));
        let (px, py, pw, ph) = p.at;
        frame.rect_alpha(0, 0, w, h, 0x07080f, 170);
        let mut pen = frame.pen();
        pen.panel(px, py, pw, ph, Rgba::solid(0x10132a), Rgba::solid(0x3a3f6b), None);
        if self.at >= self.top && self.at < self.top + p.seen {
            pen.rect(px + 2 * p.k, py + p.head + (self.at - self.top) as i32 * p.line, pw - 4 * p.k, p.line, Rgba::solid(0x2b3164));
        }
        let small = p.font == Font::Tiny; // (which has capitals only, and no arrows)
        let mut text = |x: i32, y: i32, s: &str, c: u32, align: Align| {
            let s = if small { s.to_uppercase() } else { s.to_string() };
            pen.text(x, y, &s, Rgba::solid(c), &TextStyle { size: p.k, font: p.font, shadow: None, align });
        };
        let (left, right, title) = (px + 5 * p.k, px + pw - 5 * p.k, py + 4 * p.k);
        text(left, title, self.words.title, 0xffd27a, Align::Left);
        // (the keyboard's column ends at the edge, or before the gamepad's)
        let keys_at = right - p.pads;
        for (place, i) in (self.top..n.min(self.top + p.seen)).enumerate() {
            let y = py + p.head + place as i32 * p.line + p.k;
            let on = i == self.at;
            let c = if on { 0xffffff } else { 0xb4bcd8 };
            let Some(row) = self.rows.get(i) else {
                text(left, y, if i == n - 1 { self.words.done } else { self.words.reset }, if on { c } else { 0x8a93b8 }, Align::Left);
                continue;
            };
            if on && self.waits {
                text(left, y, self.words.press, 0xffd27a, Align::Left);
                continue;
            }
            let (keys, wide) = (self.keys(row, binds, small), p.font.advance('M') * p.k);
            let room = keys_at - left - crate::gfx::measure(&keys, p.font, p.k).0 - wide;
            text(left, y, &fits(&row.label, room, |s| crate::gfx::measure(s, p.font, p.k).0), c, Align::Left);
            text(keys_at, y, &keys, c, Align::Right);
            if self.pads {
                text(right, y, &self.pad(row, binds, small), c, Align::Right);
            }
        }
        // (there is more above or below)
        let more = |up: bool| match (small, up) {
            (true, _) => "...",
            (_, true) => "↑",
            _ => "↓",
        };
        if self.top > 0 {
            text(right, title, more(true), 0x8a93b8, Align::Right);
        } else if self.top + p.seen < n {
            text(right, title, more(false), 0x8a93b8, Align::Right);
        }
    }
}

/// As much of the words as has room, with dots where something is missing.
fn fits(words: &str, room: i32, wide: impl Fn(&str) -> i32) -> String {
    let mut s = words.to_string();
    while wide(&s) > room && !s.is_empty() {
        s = s.trim_end_matches("...").to_string();
        s.pop();
        s = s.trim_end().to_string();
        if s.is_empty() {
            break;
        }
        s.push_str("...");
    }
    s
}

struct Place {
    /// how large each dot of the letters is
    k: i32,
    font: Font,
    line: i32,
    /// how high the title is
    head: i32,
    /// how many lines there is room for
    seen: usize,
    /// how wide the column of the gamepad's buttons is; none: 0
    pads: i32,
    /// the box: left, top, width, height
    at: (i32, i32, i32, i32),
}

impl Place {
    fn line(&self, y: f32, top: usize, lines: usize) -> Option<usize> {
        let i = (y as i32 - self.at.1 - self.head).checked_div_euclid(self.line)?;
        (0..self.seen as i32).contains(&i).then(|| top + i as usize).filter(|i| *i < lines)
    }
}
