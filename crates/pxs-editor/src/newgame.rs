//! A new game: three cards, drawn at random, that make one game together: where, what one does, and the catch. The deck
//! is the web page's (data/cards.json). Who knows already what they
//! want begins with an idea of their own; neither way asks for a word to be typed.
//!
//! A game made here lives in a save file on this computer (savefile.rs): it needs no account and no network. What was
//! drawn stands in the game itself (`design/cards.json`, which no export and no post takes along), and the maker's AI
//! finds it with `game` of the local MCP, in the same words pixelart.studio says it in (`begun_with`).

use crate::app::{Editor, View};
use crate::head::{column, SIDE, WIDE};
use crate::i18n::tr;
use crate::leaving::Way;
use crate::sky::{self, colour, Mood, MOODS};
use crate::theme;
use egui::{Align, FontId, Layout, Rect, Response, Role, Sense, Ui, UiBuilder, WidgetInfo, pos2, vec2};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::Instant;

/// Where a game keeps what it was begun with.
pub const FILE: &str = "design/cards.json";

#[derive(Deserialize)]
struct Card {
    id: String,
    say: String,
    #[serde(default)]
    mechanic: String,
    #[serde(default)]
    how: String,
}

#[derive(Deserialize)]
struct Deck {
    place: Vec<Card>,
    deed: Vec<Card>,
    catch: Vec<Card>,
}

static DECK: LazyLock<Deck> = LazyLock::new(|| serde_json::from_str(include_str!("../data/cards.json")).expect("the cards"));

impl Deck {
    fn of(&self, kind: usize) -> &[Card] {
        [&self.place, &self.deed, &self.catch][kind]
    }
}

/// What a game was begun with: the ids of its three cards, or an idea of the maker's own.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Drawn {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub place: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub deed: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub catch: String,
    /// the maker has an idea of their own, and tells it to their AI
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub own: bool,
    /// the name it was made with: as long as it is called that, nobody has given it one of its own
    pub title: String,
}

/// The three cards that lie on the page.
#[derive(Default)]
pub struct Hand {
    /// none: nothing was drawn yet
    lie: Option<[usize; 3]>,
    /// the card that lay there before, and since when the new one comes
    was: [Option<(usize, Instant)>; 3],
}

/// How long a card takes to come.
const COMES: f32 = 0.24;

/// A number out of nowhere, below `n`.
fn any(n: usize) -> usize {
    let k = pxs_api::cache::new_key();
    u32::from_le_bytes([k[0], k[1], k[2], k[3]]) as usize % n.max(1)
}

impl Hand {
    fn draw(&mut self, kind: usize) {
        let lie = self.lie.get_or_insert([0; 3]);
        let n = DECK.of(kind).len();
        let old = lie[kind];
        lie[kind] = (old + 1 + any(n - 1)) % n;
        self.was[kind] = Some((old, Instant::now()));
    }

    fn all(&mut self) -> [usize; 3] {
        *self.lie.get_or_insert_with(|| [any(DECK.place.len()), any(DECK.deed.len()), any(DECK.catch.len())])
    }

    fn drawn(&mut self) -> Drawn {
        let [p, d, c] = self.all();
        Drawn { place: DECK.place[p].id.clone(), deed: DECK.deed[d].id.clone(), catch: DECK.catch[c].id.clone(), own: false, title: tr(&DECK.place[p].say) }
    }
}

impl Editor {
    /// "New game" was pressed: three new cards.
    pub fn begin_new(&mut self) {
        self.hand = Hand::default();
        self.view = View::New;
    }

    /// The page.
    pub fn new_view(&mut self, ui: &mut Ui, all: Rect) {
        let rest = self.low(ui, all);
        let (x, w) = column(rest, WIDE);
        let small = rest.height() < 600.0;
        let head = theme::poster(ui.painter(), &tr("Three cards, one game."), if small { 38.0 } else { 56.0 }, w, 2, theme::INK.now());
        let (gap, foot) = (if small { 14.0 } else { 24.0 }, 54.0);
        let top = rest.min.y + if small { 4.0 } else { 14.0 };
        let under = crate::head::foot(ui, rest, (rest.max.y - top - head.size().y - 2.0 * gap - foot - SIDE - 430.0) * 0.8);
        ui.painter().galley(pos2(x, top), head.clone(), theme::INK.now());
        let cards = Rect::from_min_max(pos2(x, top + head.size().y + gap), pos2(x + w, (rest.max.y - foot - gap - SIDE * 0.75 - under).min(top + head.size().y + gap + 460.0)));
        let lie = self.hand.all();
        const BETWEEN: f32 = 12.0;
        let wide = ((w - 2.0 * BETWEEN) / 3.0).floor();
        let mut again = None;
        for (kind, name) in ["Where", "What you do", "The catch"].into_iter().enumerate() {
            let rect = Rect::from_min_size(pos2(cards.min.x + kind as f32 * (wide + BETWEEN), cards.min.y), vec2(wide, cards.height()));
            let was = self.hand.was[kind].map(|(c, since)| (c, since.elapsed().as_secs_f32() / COMES)).filter(|(_, t)| *t < 1.0 && !self.show.paused);
            if card(ui, rect, kind, name, lie[kind], was).clicked() {
                again = Some(kind);
            }
        }
        if let Some(kind) = again {
            self.hand.draw(kind);
        }
        let row = Rect::from_min_size(pos2(x, cards.max.y + gap), vec2(w, foot));
        let mut go = None;
        ui.scope_builder(UiBuilder::new().id_salt("new foot").max_rect(row).layout(Layout::left_to_right(Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = 28.0;
            if theme::press(ui, "Make this").clicked() {
                go = Some(self.hand.drawn());
            }
            if theme::link(ui, "I have my own idea").clicked() {
                go = Some(Drawn { own: true, title: tr("My game"), ..Default::default() });
            }
        });
        if let Some(drawn) = go {
            self.go(Way::New(drawn));
        }
    }

    /// Makes the game: its file is written, and it is open.
    pub fn make_game(&mut self, drawn: Drawn) {
        let mut def = crate::starter::game(&drawn.title);
        let dir = crate::savefile::files_dir();
        let stem = crate::savefile::file_stem(&drawn.title);
        let free = |n: usize| dir.join(format!("{}.{}", if n < 2 { stem.clone() } else { format!("{stem} {n}") }, pxs_pxge::EXTENSION));
        let (n, path): (usize, PathBuf) = (1..).map(|n| (n, free(n))).find(|(_, p)| !p.exists()).expect("there is no end of numbers");
        if n > 1 {
            def.name = format!("{} {n}", drawn.title);
        }
        let drawn = Drawn { title: def.name.clone(), ..drawn };
        let files = BTreeMap::from([
            ("game.json".to_string(), serde_json::to_vec_pretty(&def).unwrap()),
            ("scripts/main.lua".to_string(), crate::starter::MAIN.as_bytes().to_vec()),
            (FILE.to_string(), serde_json::to_vec_pretty(&drawn).unwrap()),
        ]);
        let now = crate::savefile::now();
        let header = pxs_pxge::Header { engine: pxs_api::VERSION.into(), name: def.name.clone(), created: now, saved: now, ..Default::default() };
        let written = pxs_pxge::write(&pxs_pxge::Game { header, picture: vec![], clip: vec![], files }).and_then(|bytes| {
            std::fs::create_dir_all(&dir).map_err(|e| pxs_pxge::Error::Io(e.to_string()))?;
            pxs_pxge::write_file(&path, &bytes)?;
            Ok(pxs_pxge::seal(&bytes).unwrap_or_default())
        });
        match written {
            Ok(seal) => {
                self.sealed(&path, seal);
                self.open_file_now(path, true);
                self.played();
                // (an AI that was here before is told at once; for the first one the way to it comes before that)
                self.view = if self.knows_an_ai() { View::Play } else { View::Connect };
            }
            Err(e) => {
                self.console.push(format!("{}: {e}", crate::savefile::shown(&path)));
                self.error = Some(tr("The game could not be written to {1}.").replace("{1}", &crate::savefile::place(&dir)));
            }
        }
    }
}

/// The sky of a card: one of two for each of the three, so that no two beside each other have the same.
fn mood(kind: usize, card: usize) -> &'static Mood {
    &MOODS[kind + 3 * (sky::of(&DECK.of(kind)[card].id) % 2)]
}

/// One card, a small sky of its own: a press draws another one in its place.
fn card(ui: &mut Ui, rect: Rect, kind: usize, name: &str, lies: usize, was: Option<(usize, f32)>) -> Response {
    let c = &DECK.of(kind)[lies];
    let (name, say, words) = (tr(name), tr(&c.say), tr("Draw again"));
    let r = ui.interact(rect, ui.scope_id().with(("card", kind)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{name}: {say}. {words}")));
    let m = mood(kind, lies);
    let ink = colour(m.ink);
    let low = rect.height() < 300.0;
    let (px, hills, pad) = (if low { 2.0 } else { 3.0 }, 18, if low { 18.0 } else { 24.0 });
    let p = ui.painter().with_clip_rect(rect);
    sky::paint(&p, rect, m, px, hills, lies * 37);
    let small = p.layout_no_wrap(name, FontId::new(14.0, theme::strong()), colour(m.ink_2));
    p.galley(rect.min + vec2(pad, pad), small.clone(), colour(m.ink_2));
    let room = vec2(rect.width() - 2.0 * pad, rect.height() - pad * 2.0 - small.size().y - hills as f32 * px - if low { 40.0 } else { 56.0 });
    let g = crate::wall::fitted(&p, &say, room, if low { 30.0 } else { 40.0 }, ink);
    p.galley(rect.min + vec2(pad, pad + small.size().y + if low { 6.0 } else { 12.0 }), g, ink);
    // (the way to another one stands above the hills)
    let foot = rect.max.y - hills as f32 * px - if low { 18.0 } else { 26.0 };
    let sign = theme::sign_size(theme::AGAIN, 2.0);
    theme::sign(&p, pos2(rect.min.x + pad + sign.x / 2.0, foot), theme::AGAIN, 2.0, ink);
    let g = p.layout_no_wrap(words, FontId::new(14.0, theme::strong()), ink);
    let at = pos2(rect.min.x + pad + sign.x + 8.0, foot - g.size().y / 2.0);
    if r.hovered() || r.has_focus() {
        p.hline(at.x..=at.x + g.size().x, at.y + g.size().y + 1.0, egui::Stroke::new(2.0, ink));
    }
    p.galley(at, g, ink);
    if let Some((old, t)) = was {
        // (the card before it goes in the skies' own grain)
        let old = mood(kind, old);
        let cell = 10.0;
        let (cols, rows) = ((rect.width() / cell).ceil() as usize, (rect.height() / cell).ceil() as usize);
        for y in 0..rows {
            for x in 0..cols {
                if !sky::come(x, y, t) {
                    p.rect_filled(Rect::from_min_size(rect.min + vec2(x as f32, y as f32) * cell, egui::Vec2::splat(cell)), 0.0, old.at(y as f32 / rows as f32));
                }
            }
        }
        ui.ctx().request_repaint();
    }
    if r.has_focus() {
        p.rect_stroke(rect.shrink(4.0), 0.0, egui::Stroke::new(3.0, ink), egui::StrokeKind::Inside);
    }
    r
}

/// Whether the maker of a game begun here has an idea of their own, and drew no cards for it.
pub fn own_idea(files: &BTreeMap<String, Vec<u8>>) -> bool {
    files.get(FILE).and_then(|f| serde_json::from_slice::<Drawn>(f).ok()).is_some_and(|d| d.own)
}

// --- what the maker's AI hears of it (for the AI)

const HOW_TO_TALK: &str = "Your person may never have made a game and does not program: use their language, everyday words and no technical ones, and ask no more than two things in a turn. ";

/// How a game looks is its maker's to choose, and they are asked: the words of the site's MCP (rules.go there).
const ASK_THE_LOOK: &str = "THE LOOK: offer three that fit this game and are far apart, a line each in everyday words: where one sees it from (the side, above, a corner), how fine its pixels are, with the numbers in brackets (few big ones, 240 × 135; small and clear, 384 × 216; finely painted, 640 × 360), its colours and its light, what it feels like. Say which one you would take, and draw nothing before they have chosen; only when they named one, or leave it to you, take it and say so. What they have said already you do not ask again: “seen from above” leaves open how fine it is. Write what they choose with `design` (part art) and draw everything after it that way. THEN DRAW FROM WHAT IS THERE, NOT FROM MEMORY: search `examples` for every kind of thing the scene needs before you draw it, one plain word for each. ";

/// What `game` says of the beginning of a game, as pixelart.studio's own MCP does: the three
/// cards with the mechanics behind them, or that its maker has an idea of their own. As long as nothing is written it
/// also says how to begin. None: the game was not begun here.
pub fn begun_with(files: &BTreeMap<String, Vec<u8>>, name: &str, begun: bool) -> Option<Value> {
    let d: Drawn = serde_json::from_slice(files.get(FILE)?).ok()?;
    let mut out = json!({});
    let find = |kind: usize, id: &str| DECK.of(kind).iter().find(|c| c.id == id);
    if let Some(place) = find(0, &d.place) {
        let mut drawn = vec![json!({ "card": "the place", "says": place.say })];
        for (kind, id, what) in [(1, &d.deed, "what the player does"), (2, &d.catch, "the catch")] {
            if let Some(c) = find(kind, id) {
                drawn.push(json!({ "card": what, "says": c.say, "mechanic": c.mechanic, "how_it_can_be_built": c.how }));
            }
        }
        out["cards"] = json!(drawn);
    }
    if begun {
        out["about"] = json!("What your person began this game with. Keep to it when you change the game, unless they want something else.");
    } else if out.get("cards").is_some() {
        out["how_to_begin"] = json!(format!("THE LOOK FIRST, THEN SOMETHING TO PLAY. Your person drew these three cards to begin a game that nobody has made before; name all three, they may only remember the place. {HOW_TO_TALK}Your first answer: say in one sentence what the three make together, and ask for the look. {ASK_THE_LOOK}Then build it as a small first step they can play: the place, what one does there, and the catch. It is a proposal and everything in it may still change: say so. Play it yourself (`play`) before you say that it is there, and offer to play it through while they watch. Your question then: which game should it become? Give two or three quite different ones, a line each (what one does, what goes wrong, what is new about it), or whatever they see before them. What makes it theirs comes later: somebody in it, a memory, a joke, a rule of their own. The mechanics are only suggestions for how a card can be built. When it is a known game under another name, say so and turn it into something else. Go on from what they say."));
    } else {
        out["how_to_begin"] = json!(format!("THE LOOK FIRST, THEN SOMETHING TO PLAY. Your person has an idea of their own for this game. {HOW_TO_TALK}Ask what it is, if neither it nor their message says so, and write nothing before you know. Once you know, say it back in one sentence and ask for the look. {ASK_THE_LOOK}Then build the one thing at its heart as a small first step they can play: a proposal, everything in it may still change: say so. Play it yourself (`play`) before you say that it is there, and offer to play it through while they watch. What makes it their own you ask after that: what is in it that no other game has. When it is a known game under another name, say so kindly, build nothing of it, and find with them the one rule that makes it something else. Go on from what they say."));
    }
    if !begun {
        out["questions"] = json!([
            { "id": "the_look", "question": "Which look, and how fine are its pixels? (Your first answer, before you draw: three looks that fit this game and are far apart, a line each with the resolution. Not when they have named one.)" },
            { "id": "the_game", "question": "Which of these games is it (your two or three proposals), or what do you see before you?" },
            { "id": "its_own", "question": "Later, once they have seen it: what makes it yours: who is in it, what has to happen, what would nobody else put in?" },
        ]);
    }
    if d.title == name {
        out["name"] = json!(format!("“{name}” is a working title. Once you two have a name for the game, write it as `name` in game.json: the game is called that from then on."));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builds::tests::{until, world};
    use crate::savefile::tests::signed_out;
    use egui_kittest::kittest::Queryable;

    // Every card has its words, and the two that say what one does also how it can be built.
    #[test]
    fn the_deck_is_whole() {
        for kind in 0..3 {
            let cards = DECK.of(kind);
            assert_eq!(cards.len(), 24);
            for c in cards {
                assert!(!c.id.is_empty() && !c.say.is_empty() && (kind == 0 || !c.mechanic.is_empty() && !c.how.is_empty()), "{}", c.id);
                assert_eq!(cards.iter().filter(|o| o.id == c.id).count(), 1, "{}", c.id);
            }
        }
        let mut hand = Hand::default();
        for _ in 0..200 {
            let before = hand.all();
            hand.draw(1);
            let after = hand.all();
            assert!(before[1] != after[1] && before[0] == after[0] && before[2] == after[2], "another card, and only that one");
        }
    }

    // From nothing to a game in three presses, without an account and without a word typed: it lies in its file, is
    // open and empty, and the AI is told what was drawn and how to begin.
    #[test]
    fn three_cards_make_a_game() {
        let f = world();
        let mut h = signed_out(&f, None);
        until(&mut h, "the wall", |e| e.files.read);
        h.run_steps(2);
        h.get_by_label("New game").click();
        h.run_steps(3);
        assert!(h.query_by_label_contains("Where: ").is_some() && h.query_by_label_contains("The catch: ").is_some());
        let before = h.state_mut().hand.all();
        h.get_by_label_contains("What you do: ").click();
        h.run_steps(2);
        assert_ne!(h.state_mut().hand.all()[1], before[1]);
        let drawn = h.state_mut().hand.drawn();
        h.get_by_label("Make this").click();
        h.run_steps(4);
        let e = h.state();
        assert!(e.empty_game() && e.file_only() && !e.waits_for_play() && e.view == View::Connect, "{:?} {:?}", e.view, e.error);
        assert_eq!(e.project.as_ref().unwrap().name, drawn.title);
        let path = e.file.as_ref().unwrap().path.clone();
        let there = pxs_pxge::read_file(&path).unwrap();
        assert_eq!(serde_json::from_slice::<Drawn>(&there.files[FILE]).unwrap(), drawn);
        assert!(e.unsaved().is_empty() && !e.to_save());
        let told = begun_with(&e.work.files, &drawn.title, false).unwrap();
        assert_eq!(told["cards"].as_array().unwrap().len(), 3);
        assert!(told["how_to_begin"].as_str().unwrap().starts_with("THE LOOK FIRST") && told["how_to_begin"].as_str().unwrap().contains("THE LOOK: offer three") && told["name"].is_string() && told["cards"][1]["how_it_can_be_built"].is_string());
        let later = begun_with(&e.work.files, "Another name", true).unwrap();
        assert!(later["about"].is_string() && later.get("how_to_begin").is_none() && later.get("name").is_none());

        // the same place once more: a second game beside the first
        h.state_mut().make_game(drawn.clone());
        h.run_steps(2);
        assert_eq!(h.state().project.as_ref().unwrap().name, format!("{} 2", drawn.title));
        assert_ne!(h.state().file.as_ref().unwrap().path, path);
        // an idea of one's own
        h.state_mut().begin_new();
        h.run_steps(2);
        h.get_by_label("I have my own idea").click();
        h.run_steps(3);
        let e = h.state();
        let told = begun_with(&e.work.files, "My game", false).unwrap();
        assert!(e.project.as_ref().unwrap().name == "My game" && told["how_to_begin"].as_str().unwrap().contains("an idea of their own") && told["how_to_begin"].as_str().unwrap().contains("THE LOOK: offer three") && told.get("cards").is_none());
        // its file is called as the game is once it has a name, and keeps that name when the game gets another
        let first = e.file.as_ref().unwrap().path.clone();
        assert_eq!(first.file_name().unwrap(), "My game.pxge");
        for name in ["Tide Harbour", "Tide Harbour, by night"] {
            let id = h.state().project.as_ref().unwrap().id.clone();
            h.state_mut().rename(id, name.into());
            until(&mut h, "it is written", |e| !e.files.writing && !e.file.as_ref().unwrap().wanted && e.file.as_ref().unwrap().head.name == name);
            let path = h.state().file.as_ref().unwrap().path.clone();
            assert!(path.file_name().unwrap() == "Tide Harbour.pxge" && path.exists() && !first.exists(), "{path:?}");
        }
    }
}
