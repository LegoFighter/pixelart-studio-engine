//! The slides of a game: what maker and agent agreed on, shown as three presentations, Art Direction, Core Mechanic and
//! Story, and never a form to fill in. The format is written down in docs/decks.md: files, limits, how a slide is
//! shown. Here is everything that turns the files into slides (`Facts`, `Slide`), a slide into a picture at every
//! moment, and its words into boxes (`Player`). Nothing here knows a window: the desktop Engine shows it with egui, a
//! web page through pxs-web.
//!
//! - facts.rs: what the files hold, and their limits. All of it is read as a stranger's file.
//! - scenes.rs, look.rs, pixels.rs: the Engine's own slides, painted from the game's picture. No Lua runs for them.
//! - living.rs: a slide the agent drew in Lua, run by the game's runtime within narrower limits.
//! - talk.rs: a dialogue that plays itself.
//! - plot.rs: whether the story can be played to its end, every way through it.

pub mod facts;
pub mod keys;
pub mod living;
pub mod look;
pub mod pixels;
pub mod player;
pub mod plot;
pub mod scenes;
pub mod talk;
#[cfg(test)]
mod tests;

pub use player::{Player, Spot};

use facts::{Card, Files, Is, Mechanic, Reference, Story};
use pixels::Rgb;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const DECK: &str = "design/deck.json";
pub const FITS: &str = "design/fits.json";

/// The three pages as the files call them.
pub const PAGES: [&str; 3] = ["art", "mechanic", "story"];

/// How many slides an agent may add or change, how many drawings there may be, and how large one is at most.
pub const SLIDES: usize = 40;
pub const DRAWINGS: usize = 24;
pub const DRAWING: usize = 48 * 1024;

/// Where the words of a slide stand.
pub const PLACES: [&str; 5] = ["top", "bottom", "left", "right", "middle"];

/// Every word the Engine itself puts on a slide, for whoever shows slides in another language ({1}: a number).
pub const WORDS: [&str; 44] = [
    "One colour",
    "{1} colours",
    "Two",
    "Three",
    "Four",
    "Five",
    "Six",
    "Seven",
    "Eight",
    "Nine",
    "Ten",
    "Eleven",
    "Twelve",
    "From the side",
    "From above",
    "At an angle from above",
    "Isometric",
    "Dusk",
    "Night",
    "Daylight",
    "What never appears here",
    "It should come close to these",
    "The goal",
    "Over and over",
    "How it is played",
    "What stands in the way",
    "Only in this game",
    "Won",
    "Lost",
    "Arrow keys",
    "Left",
    "Right",
    "Up",
    "Down",
    "Space",
    "Left mouse button",
    "Right mouse button",
    "Ctrl",
    "How your game looks",
    "Mood, colours and light. You talk about it with your AI, and it appears here.",
    "What you do in your game",
    "The goal, the loop, the keys. You talk about it with your AI, and it appears here.",
    "Who lives in your game",
    "People, quests, dialogues, if your game wants any. You talk about it with your AI, and it appears here.",
];

/// The Engine's English words in the language of the page.
pub type Tr<'a> = &'a dyn Fn(&str) -> String;

pub static DECK_IS: Is = Is::Thing(
    &[
        ("order", Is::List(80, &Is::Id)),
        (
            "slides",
            Is::List(
                SLIDES,
                &Is::Thing(
                    &[
                        ("id", Is::Id),
                        ("page", Is::One(&PAGES)),
                        ("title", Is::Text(facts::SHORT)),
                        ("words", Is::Text(facts::SENTENCE)),
                        ("at", Is::One(&PLACES)),
                        ("hide", Is::Yes),
                    ],
                    false,
                ),
            ),
        ),
    ],
    false,
);

/// How many words of the maker's are kept.
const SAID: usize = 400;

static FITS_IS: Is = Is::Thing(&[("slides", Is::List(SAID, &Is::Thing(&[("id", Is::Id), ("fits", Is::Yes), ("of", Is::Text(20)), ("at", Is::Count)], false)))], false);

/// What the agent makes of the deck.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Deck {
    /// the ids of the slides in the order they come, the Engine's among them; the rest follows as it does by itself
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub slides: Vec<Own>,
}

/// One of the agent's slides, or what it changes on one of the Engine's.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Own {
    pub id: String,
    /// the page a new slide belongs to; the Engine's slides know theirs
    #[serde(skip_serializing_if = "String::is_empty")]
    pub page: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub words: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub at: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hide: bool,
}

/// What the maker said to the slides.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Fits {
    pub slides: Vec<Word>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Word {
    pub id: String,
    /// "Fits", else "Not yet"
    pub fits: bool,
    /// the slide it was said to (`Slide::stamp`): one that changed since waits for a new word
    pub of: String,
    /// when, in seconds since 1970
    pub at: u64,
}

/// What the maker said to a slide, as it counts now.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Maker {
    #[default]
    Nothing,
    Fits,
    NotYet,
    /// something was said, and the slide is another now
    Before,
}

impl Maker {
    /// As the agent's tool and the web page read it.
    pub fn said(self) -> &'static str {
        ["", "fits", "not yet", "changed since"][self as usize]
    }
}

impl Fits {
    pub fn read(files: &Files) -> Fits {
        facts::read(files.get(FITS), &FITS_IS).0
    }

    pub fn of(&self, s: &Slide) -> Maker {
        match self.slides.iter().find(|w| w.id == s.id) {
            None => Maker::Nothing,
            Some(w) if w.of != s.stamp => Maker::Before,
            Some(w) if w.fits => Maker::Fits,
            Some(_) => Maker::NotYet,
        }
    }

    /// The maker's word on a slide, `at` seconds after 1970; none takes it back.
    pub fn say(&mut self, s: &Slide, fits: Option<bool>, at: u64) {
        self.slides.retain(|w| w.id != s.id);
        if let Some(fits) = fits {
            self.slides.push(Word { id: s.id.clone(), fits, of: s.stamp.clone(), at });
        }
        self.least();
    }

    /// No more than there may be: the oldest go.
    fn least(&mut self) {
        while self.slides.len() > SAID {
            let oldest = (0..self.slides.len()).min_by_key(|i| self.slides[*i].at).unwrap_or(0);
            self.slides.remove(oldest);
        }
    }

    /// The words of two people together: of each slide the last one.
    pub fn with(mut self, other: Fits) -> Fits {
        for w in other.slides {
            match self.slides.iter_mut().find(|m| m.id == w.id) {
                Some(m) if m.at < w.at => *m = w,
                Some(_) => {}
                None => self.slides.push(w),
            }
        }
        self.least();
        self
    }

    pub fn write(&self) -> Vec<u8> {
        facts::write(self)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Page {
    Art,
    Mechanic,
    Story,
}

impl Page {
    pub const ALL: [Page; 3] = [Page::Art, Page::Mechanic, Page::Story];

    /// As the files and the agent's tool call it.
    pub fn id(self) -> &'static str {
        PAGES[self as usize]
    }

    /// As its tab says it.
    pub fn name(self) -> &'static str {
        ["Art Direction", "Core Mechanic", "Story"][self as usize]
    }
}

/// What a slide shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Show {
    /// the game's own picture
    Mood,
    Palette,
    View(Along),
    Light,
    Outline,
    Never,
    References(Vec<Reference>),
    Goal,
    Loop(Vec<String>),
    Controls(Vec<Line>),
    Against,
    Twist,
    End(String, String),
    Cast(Vec<Person>),
    Quests(Vec<Stop>),
    /// the dialogue it begins with
    Talk(String),
    /// a slide of the agent's without a drawing
    Words,
    /// nothing is written on this page yet
    Empty,
}

/// Which way one goes along the picture of a game that is seen so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Along {
    Across,
    Down,
    Slant,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    pub id: String,
    pub name: String,
    /// what they want, else who they are
    pub wants: String,
    /// the asset that shows them
    pub shown: String,
}

/// A quest on the path: what it is called, what is to do.
#[derive(Clone, Debug, PartialEq)]
pub struct Stop {
    pub id: String,
    pub title: String,
    pub task: String,
}

/// A slide as it stands in the deck now.
#[derive(Clone, Debug, PartialEq)]
pub struct Slide {
    pub id: String,
    pub page: Page,
    /// a small line over the title
    pub label: String,
    pub title: String,
    pub words: String,
    /// one of `PLACES`
    pub at: &'static str,
    pub show: Show,
    /// its picture is the agent's: `design/<id>.lua`
    pub drawn: bool,
    /// it is the agent's, not one the facts make
    pub own: bool,
    /// a number for all a maker sees on it (docs/decks.md): another one, and the slide is another
    pub stamp: String,
}

/// How many people stand on a slide, and how many quests.
pub const CAST: usize = 5;
pub const STOPS: usize = 5;
/// How many dialogues have a slide of their own (the rest is reached by the answers, or read by the agent).
const TALKS: usize = 12;

/// All that the slides of a game are made of.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    pub art: facts::Art,
    pub mechanic: Mechanic,
    /// what game.json says the keys do, for a slide's file that says nothing of them: in the player's language, and in
    /// one that is the same for everybody (a slide's stamp may not hang on who looks)
    named: (Vec<facts::Control>, Vec<facts::Control>),
    pub card: Card,
    pub story: Story,
    pub deck: Deck,
    pub fits: Fits,
    /// the game's colours by name, in the maker's order
    pub palette: Vec<(String, [u8; 3])>,
    /// what the slide calls each of them: nothing where only a script has a name for it
    pub called: Vec<String>,
    /// the same as game.json writes them
    values: BTreeMap<String, String>,
    /// "day", "dusk", "night"
    pub time: String,
    /// the drawings there are, and what is in them
    pub drawings: BTreeMap<String, Vec<u8>>,
    /// what of the deck's own file does not stand here, in words
    pub wrong: Vec<String>,
}

/// The file of a slide's picture.
pub fn drawing(id: &str) -> String {
    format!("design/{id}.lua")
}

/// The slide a file is the picture of.
pub fn drawn(path: &str) -> Option<&str> {
    path.strip_prefix("design/")?.strip_suffix(".lua").filter(|id| facts::id_ok(id))
}

/// Whether a file belongs to the slides.
pub fn ours(path: &str) -> bool {
    path == DECK || path == FITS || drawn(path).is_some()
}

impl Facts {
    pub fn of(files: &Files) -> Facts {
        let def = facts::def(files);
        let art = facts::art(files).0;
        let (deck, wrong): (Deck, _) = facts::read(files.get(DECK), &DECK_IS);
        // (a name that stands for another colour is no colour of its own)
        let own = |d: &pxs_runtime::GameDef| facts::ordered(d, &art.order).into_iter().filter_map(|n| Some((pxs_runtime::gfx::parse_hex(&d.palette[&n])?.rgb, n))).map(|(c, n)| (n, [(c >> 16) as u8, (c >> 8) as u8, c as u8])).collect();
        let palette: Vec<(String, [u8; 3])> = def.as_ref().map(own).unwrap_or_default();
        let called = palette.iter().map(|(n, _)| called(&art, n)).collect();
        Facts {
            mechanic: facts::mechanic(files).0,
            named: def.as_ref().map(|d| (facts::named(d, false), facts::named(d, true))).unwrap_or_default(),
            card: def.as_ref().map(facts::card).unwrap_or_default(),
            story: facts::story(files).0,
            fits: Fits::read(files),
            values: def.as_ref().map(|d| d.palette.clone()).unwrap_or_default(),
            time: def.map(|d| d.light.to_lowercase()).unwrap_or_default(),
            drawings: files.iter().filter_map(|(p, d)| Some((drawn(p)?.to_string(), d.clone()))).filter(|(_, d)| d.len() <= DRAWING).take(DRAWINGS).collect(),
            art,
            deck,
            palette,
            called,
            wrong,
        }
    }

    /// The game's colours without their names.
    fn palette(&self) -> Vec<Rgb> {
        self.palette.iter().map(|(_, c)| *c).collect()
    }

    /// The slides the Engine makes of the facts, before the agent's hand.
    fn by_itself(&self, page: Page, tr: Tr) -> Vec<Slide> {
        let mut out: Vec<Slide> = vec![];
        let mut add = |id: &str, label: &str, title: &str, words: &str, at: &'static str, show: Show| {
            if out.iter().any(|s| s.id == id) {
                return;
            }
            let label = if label.is_empty() { String::new() } else { tr(label) };
            out.push(Slide { id: id.into(), page, label, title: title.trim().into(), words: words.trim().into(), at, show, drawn: false, own: false, stamp: String::new() });
        };
        let has = |s: &str| !s.trim().is_empty();
        match page {
            Page::Art => {
                let a = &self.art;
                if has(&a.mood) {
                    add("mood", "", &a.mood, "", "bottom", Show::Mood);
                }
                if !self.palette.is_empty() {
                    add("palette", "", &how_many(self.palette.len(), tr), "", "top", Show::Palette);
                }
                if has(&a.view) {
                    let (view, title) = seen_from(&a.view);
                    add("view", "", &title.map_or_else(|| facts::spoken(&a.view).to_string(), |t| tr(t)), "", "top", Show::View(view));
                }
                if has(&a.light) || matches!(self.time.as_str(), "dusk" | "night") {
                    let time = match self.time.as_str() {
                        "dusk" => tr("Dusk"),
                        "night" => tr("Night"),
                        _ => tr("Daylight"),
                    };
                    if has(&a.light) { add("light", "", &a.light, &time, "top", Show::Light) } else { add("light", "", &time, "", "top", Show::Light) }
                }
                if has(&a.outline) {
                    add("outline", "", &a.outline, "", "left", Show::Outline);
                }
                if has(&a.never) {
                    add("never", "What never appears here", &a.never, "", "top", Show::Never);
                }
                if !a.references.is_empty() {
                    add("references", "", &tr("It should come close to these"), "", "top", Show::References(a.references.clone()));
                }
            }
            Page::Mechanic => {
                let (m, c) = (&self.mechanic, &self.card);
                if has(&c.goal) {
                    add("goal", "The goal", &c.goal, &c.action, "top", Show::Goal);
                } else if has(&c.action) {
                    add("goal", "", &c.action, "", "top", Show::Goal);
                }
                if !m.steps.is_empty() {
                    add("loop", "Over and over", "", "", "top", Show::Loop(m.steps.clone()));
                }
                let keys = if m.controls.is_empty() { &self.named.0 } else { &m.controls };
                if !keys.is_empty() {
                    add("controls", "", &tr("How it is played"), "", "top", Show::Controls(keys.iter().map(|c| Line::of(c, tr)).collect()));
                }
                if has(&c.resistance) {
                    add("resistance", "What stands in the way", &c.resistance, "", "top", Show::Against);
                }
                if has(&c.twist) {
                    add("twist", "Only in this game", &c.twist, &c.differs, "top", Show::Twist);
                } else if has(&c.differs) {
                    add("twist", "Only in this game", &c.differs, "", "top", Show::Twist);
                }
                if has(&m.win) || has(&m.lose) {
                    add("end", "", "", "", "bottom", Show::End(m.win.trim().into(), m.lose.trim().into()));
                }
            }
            Page::Story => {
                let s = &self.story;
                let nth = |id: &str, k: usize| if k == 0 { id.to_string() } else { format!("{id}-{}", k + 1) };
                for (k, some) in s.characters.chunks(CAST).enumerate() {
                    let people = some.iter().map(|c| Person { id: c.id.clone(), name: facts::spoken(&c.name).into(), wants: if has(&c.wants) { c.wants.clone() } else { c.who.clone() }, shown: c.shown.clone() }).collect();
                    add(&nth("cast", k), "", "", "", "bottom", Show::Cast(people));
                }
                for (k, some) in in_order(s).chunks(STOPS).enumerate() {
                    let stops = some.iter().map(|q| Stop { id: q.id.clone(), title: facts::spoken(&q.title).into(), task: q.task.clone() }).collect();
                    add(&nth("quests", k), "", "", "", "top", Show::Quests(stops));
                }
                for d in talk::first(s).into_iter().take(TALKS) {
                    let id = format!("talk-{}", d.id);
                    let id = if facts::id_ok(&id) { id } else { id[..facts::ID].trim_end_matches('-').to_string() };
                    add(&id, "", facts::spoken(&d.title), "", "top", Show::Talk(d.id.clone()));
                }
            }
        }
        out
    }

    /// The slides of a page as the maker sees them: never none.
    pub fn slides(&self, page: Page, tr: Tr) -> Vec<Slide> {
        let mut out = self.by_itself(page, tr);
        for own in &self.deck.slides {
            if let Some(s) = out.iter_mut().find(|s| s.id == own.id) {
                if !own.title.trim().is_empty() {
                    s.title = own.title.trim().into();
                }
                if !own.words.trim().is_empty() {
                    s.words = own.words.trim().into();
                }
                if let Some(at) = PLACES.iter().find(|p| **p == own.at) {
                    s.at = at;
                }
            } else if own.page == page.id() && !reserved(&own.id) {
                let at = PLACES.iter().find(|p| **p == own.at).unwrap_or(&"top");
                out.push(Slide { id: own.id.clone(), page, label: String::new(), title: own.title.trim().into(), words: own.words.trim().into(), at, show: Show::Words, drawn: false, own: true, stamp: String::new() });
            }
        }
        out.retain(|s| !self.deck.slides.iter().any(|o| o.id == s.id && o.hide));
        let place = |s: &Slide| self.deck.order.iter().position(|o| *o == s.id).unwrap_or(usize::MAX);
        // (what the agent put nowhere stays behind the slide it follows by itself)
        let mut sorted: Vec<Slide> = vec![];
        let mut named: Vec<&Slide> = out.iter().filter(|s| place(s) < usize::MAX).collect();
        named.sort_by_key(|s| place(s));
        sorted.extend(named.into_iter().cloned());
        for (i, s) in out.iter().enumerate().filter(|(_, s)| place(s) == usize::MAX) {
            let after = out[..i].iter().rev().find_map(|b| sorted.iter().position(|x| x.id == b.id));
            sorted.insert(after.map_or(if self.deck.order.is_empty() { sorted.len() } else { 0 }, |k| k + 1), s.clone());
        }
        if sorted.is_empty() {
            let (title, words) = match page {
                Page::Art => (tr("How your game looks"), tr("Mood, colours and light. You talk about it with your AI, and it appears here.")),
                Page::Mechanic => (tr("What you do in your game"), tr("The goal, the loop, the keys. You talk about it with your AI, and it appears here.")),
                Page::Story => (tr("Who lives in your game"), tr("People, quests, dialogues, if your game wants any. You talk about it with your AI, and it appears here.")),
            };
            sorted.push(Slide { id: format!("empty-{}", page.id()), page, label: String::new(), title, words, at: "top", show: Show::Empty, drawn: false, own: false, stamp: String::new() });
        }
        for s in &mut sorted {
            s.drawn = s.show != Show::Empty && self.drawings.contains_key(&s.id);
            s.stamp = self.stamp(s);
        }
        sorted
    }

    /// The slide's stamp, as docs/decks.md defines it.
    fn stamp(&self, s: &Slide) -> String {
        let (a, c, m) = (&self.art, &self.card, &self.mechanic);
        let mut say: Vec<&str> = match &s.show {
            Show::Mood => vec![&a.mood],
            Show::Palette => self
                .palette
                .iter()
                .flat_map(|(n, _)| {
                    let called = a.names.iter().find(|c| c.colour == *n).map(|c| c.name.as_str());
                    [Some(n.as_str()), Some(self.values.get(n).map_or("", String::as_str)), called].into_iter().flatten()
                })
                .collect(),
            Show::View(_) => vec![&a.view],
            Show::Light => vec![&a.light, &self.time],
            Show::Outline => vec![&a.outline],
            Show::Never => vec![&a.never],
            Show::References(r) => r.iter().flat_map(|r| [r.from.as_str(), &r.id]).collect(),
            Show::Goal => vec![&c.goal, &c.action],
            Show::Loop(steps) => steps.iter().map(String::as_str).collect(),
            Show::Controls(_) => if m.controls.is_empty() { &self.named.1 } else { &m.controls }.iter().flat_map(|k| [k.key.as_str(), &k.does]).collect(),
            Show::Against => vec![&c.resistance],
            Show::Twist => vec![&c.twist, &c.differs],
            Show::End(..) => vec![&m.win, &m.lose],
            Show::Cast(p) => self.story.characters.iter().filter(|c| p.iter().any(|p| p.id == c.id)).flat_map(|c| [&c.id, &c.name, &c.who, &c.wants, &c.shown]).map(String::as_str).collect(),
            Show::Quests(q) => q.iter().filter_map(|s| self.story.quests.iter().find(|q| q.id == s.id)).flat_map(|q| [&q.id, &q.title, &q.task]).map(String::as_str).collect(),
            Show::Talk(id) => self
                .story
                .dialogues
                .iter()
                .filter(|d| d.id == *id)
                .flat_map(|d| {
                    let lines = d.lines.iter().flat_map(|l| [&l.by, &l.text]);
                    [&d.id, &d.title, &d.who].into_iter().chain(lines).chain(d.answers.iter().flat_map(|a| [&a.text, &a.to, &a.opens, &a.finishes]))
                })
                .map(String::as_str)
                .collect(),
            Show::Words | Show::Empty => vec![],
        };
        match self.deck.slides.iter().find(|o| o.id == s.id) {
            Some(o) => say.extend([o.title.as_str(), &o.words, &o.at]),
            None => say.extend(["", "", ""]),
        }
        let mut n: u64 = 0xcbf2_9ce4_8422_2325;
        let mut add = |b: u8| n = (n ^ b as u64).wrapping_mul(0x100_0000_01b3);
        for t in say {
            t.trim().bytes().chain([0]).for_each(&mut add);
        }
        if s.drawn {
            self.drawings[&s.id].iter().copied().for_each(&mut add);
        }
        format!("{n:016x}")
    }

    /// All the text of a slide in one piece, for somebody who hears it.
    pub fn says(&self, s: &Slide, tr: Tr) -> String {
        let own = [&s.label, &s.title, &s.words].into_iter().filter(|t| !t.is_empty()).cloned();
        own.chain(self.told(s, tr)).collect::<Vec<_>>().join(" ")
    }

    /// What it says beside its own words.
    fn told(&self, s: &Slide, tr: Tr) -> Vec<String> {
        match &s.show {
            Show::Palette => self.called.iter().filter(|n| !n.is_empty()).cloned().collect(),
            Show::References(r) => r.iter().map(|r| facts::spoken(&r.name).to_string()).filter(|n| !n.is_empty()).collect(),
            Show::Loop(steps) => steps.iter().enumerate().map(|(i, t)| format!("{}. {t}", i + 1)).collect(),
            Show::Controls(keys) => keys.iter().map(|k| format!("{}: {}", k.key, k.does)).collect(),
            Show::End(win, lose) => [("Won", win), ("Lost", lose)].into_iter().filter(|(_, t)| !t.is_empty()).map(|(n, t)| format!("{}: {t}", tr(n))).collect(),
            Show::Cast(p) => p.iter().map(|p| both(&p.name, &p.wants)).collect(),
            Show::Quests(q) => q.iter().map(|q| both(&q.title, &q.task)).collect(),
            Show::Talk(id) => self.story.dialogues.iter().filter(|d| d.id == *id).flat_map(|d| d.lines.iter().map(|l| l.text.clone())).collect(),
            _ => vec![],
        }
    }

    /// The slide of that name, wherever it is.
    pub fn slide(&self, id: &str, tr: Tr) -> Option<Slide> {
        Page::ALL.into_iter().flat_map(|p| self.slides(p, tr)).find(|s| s.id == id)
    }
}

/// What it is called and what is said of it, where there is either.
fn both(name: &str, says: &str) -> String {
    [name, says].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(": ")
}

/// What a slide calls a colour: as the maker does, else by its name in the palette, where that is a word.
fn called(art: &facts::Art, name: &str) -> String {
    if let Some(c) = art.names.iter().find(|c| c.colour == name) {
        return facts::spoken(&c.name).into();
    }
    // (a name of the palette has no spaces: "deep-water" is two words)
    let words = name.replace(['-', '_'], " ");
    let short = |w: &str| w.len() < 3 || ["hud", "col", "tmp", "dim", "mid", "alt"].contains(&w);
    if facts::for_a_program(&words) || words.contains(|c: char| c.is_ascii_digit()) || words.split(' ').any(short) { String::new() } else { words }
}

/// A line of the controls: the key as a person calls it, its caps where it means keys there are caps for, and what it
/// does.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub key: String,
    pub caps: Vec<keys::Cap>,
    pub does: String,
}

impl Line {
    fn of(c: &facts::Control, tr: Tr) -> Line {
        let mut meant = keys::meant(&c.key);
        if meant.is_empty() {
            meant = keys::meant(&key_said(&c.key, &|w| w.to_string()));
        }
        Line { key: key_said(&c.key, tr), caps: meant.into_iter().map(|k| keys::Cap::of(k, tr)).collect(), does: c.does.clone() }
    }
}

/// A key as a person calls it: the games' own names of keys ("mouse:left", "space") are for scripts.
fn key_said(key: &str, tr: Tr) -> String {
    let k = key.trim();
    let low = k.to_lowercase();
    let bare = low.strip_prefix("key:").unwrap_or(&low);
    match bare {
        "arrows" | "arrow keys" => tr("Arrow keys"),
        "left" => tr("Left"),
        "right" => tr("Right"),
        "up" => tr("Up"),
        "down" => tr("Down"),
        "space" => tr("Space"),
        "mouse:left" => tr("Left mouse button"),
        "mouse:right" => tr("Right mouse button"),
        "enter" | "start" => "Enter".into(),
        "escape" | "esc" => "Esc".into(),
        "action" => tr("Space"),
        "back" => "X".into(),
        _ if bare.chars().count() == 1 => bare.to_uppercase(),
        _ => bare.split_once(':').filter(|_| facts::for_a_program(k)).map_or(k.to_string(), |(_, n)| n.to_uppercase()),
    }
}

/// The names of the Engine's own slides: no slide of the agent's is called one of them on another page.
pub fn reserved(id: &str) -> bool {
    const NAMES: [&str; 13] = ["mood", "palette", "view", "light", "outline", "never", "references", "goal", "loop", "controls", "resistance", "twist", "end"];
    NAMES.contains(&id) || ["cast", "quests", "talk", "empty"].iter().any(|n| id.strip_prefix(n).is_some_and(|r| r.is_empty() || r.starts_with('-')))
}

/// What a slide says of a view, where it is one of the four the Engine knows, and which way one goes along the picture.
fn seen_from(view: &str) -> (Along, Option<&'static str>) {
    match view.trim() {
        "side" => (Along::Across, Some("From the side")),
        "top" => (Along::Down, Some("From above")),
        "angle" => (Along::Across, Some("At an angle from above")),
        "isometric" => (Along::Slant, Some("Isometric")),
        own => {
            let own = own.to_lowercase();
            let any = |w: &[&str]| w.iter().any(|w| own.contains(w));
            let along = if own.contains("iso") { Along::Slant } else if any(&["above", "oben", "top", "bird", "vogel"]) { Along::Down } else { Along::Across };
            (along, None)
        }
    }
}

/// How many colours there are: up to twelve in words, as one says it, above that the number.
fn how_many(n: usize, tr: Tr) -> String {
    const NUMBERS: [&str; 11] = ["Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten", "Eleven", "Twelve"];
    if n == 1 {
        return tr("One colour");
    }
    tr("{1} colours").replace("{1}", &n.checked_sub(2).and_then(|i| NUMBERS.get(i)).map_or_else(|| n.to_string(), |w| tr(w)))
}

/// The quests as they open: none before one it waits for, else as they stand.
fn in_order(s: &Story) -> Vec<&facts::Quest> {
    let mut left: Vec<&facts::Quest> = s.quests.iter().collect();
    let mut out: Vec<&facts::Quest> = vec![];
    while !left.is_empty() {
        let ready = left.iter().position(|q| !q.after.iter().any(|a| left.iter().any(|o| o.id == *a && o.id != q.id)));
        // (a ring of quests that wait for each other opens somewhere)
        out.push(left.remove(ready.unwrap_or(0)));
    }
    out
}
