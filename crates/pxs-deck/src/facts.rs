//! What maker and agent agree on before anything is made: how the game looks, what one does in it, who is in it and what
//! happens. The agent writes it through the local MCP's `design`, the maker sees it as slides (lib.rs), and both go
//! through what stands here: one shape, one set of limits.
//!
//! Where it is kept, always among the game's own files, so the cloud save, a save file and the editor's cache carry
//! it like a script:
//!
//! - `design/art.json` (`Art`) and `design/mechanic.json` (`Mechanic`): for the maker and the agent. No export and no
//!   posted game holds them (`pxs_export::game_files` takes only what a game needs to run).
//! - `data/story.json` (`Story`): data of the game, which its Lua reads (`game.data`, `recipes.story`).
//! - what game.json holds already stays there and stands in no second place: the idea card (the server reads it when
//!   a game is posted), the picture's size, the palette with its names, the light the game begins in.
//!
//! These files may come out of a stranger's save file: `clean` takes nothing longer, deeper or other than what is
//! written here, and says in words what it left out.

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

pub const ART: &str = "design/art.json";
pub const MECHANIC: &str = "design/mechanic.json";
pub const STORY: &str = "data/story.json";

/// The files of a game, by their paths.
pub type Files = BTreeMap<String, Vec<u8>>;

// --- what the three hold

pub(crate) fn none(s: &str) -> bool {
    s.trim().is_empty()
}

/// How a game looks: a few sentences, up to five pictures it should be near to.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Art {
    /// the look the maker chose, by its id on pixelart.studio ("talewake"; its AI is shown that look's picture beside the game)
    #[serde(skip_serializing_if = "String::is_empty")]
    pub look: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub mood: String,
    /// "side", "top", "angle", "isometric", or words of the maker's
    #[serde(skip_serializing_if = "String::is_empty")]
    pub view: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub outline: String,
    /// where the light comes from (what time of day it is stands in game.json's `light`)
    #[serde(skip_serializing_if = "String::is_empty")]
    pub light: String,
    /// what must never appear
    #[serde(skip_serializing_if = "String::is_empty")]
    pub never: String,
    /// the order of the palette's names (the palette itself is game.json's, which keeps none)
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<String>,
    /// what a person calls the colours whose names in the palette are for a script ("fog0": "mist")
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<Called>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub references: Vec<Reference>,
}

/// A colour of the palette, and what the maker calls it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Called {
    pub colour: String,
    pub name: String,
}

/// A picture the game should be near to: one of our library, or a piece of the Engine's book of examples.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Reference {
    /// "library" or "example"
    pub from: String,
    pub id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
}

/// What one does in a game, beside its idea card.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Mechanic {
    /// what one does over and over, in three to five steps
    #[serde(rename = "loop", skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub controls: Vec<Control>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub win: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub lose: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Control {
    pub key: String,
    pub does: String,
}

/// The idea card of game.json as it is typed (`pxs_runtime::Idea` reads the same with its ends trimmed).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Card {
    pub goal: String,
    pub action: String,
    pub resistance: String,
    pub twist: String,
    pub like: Vec<String>,
    pub differs: String,
    /// how new the agent finds the game (`pxs_runtime::Unique`): on no slide, and kept when a sentence changes
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unique: Option<Value>,
}

/// Who is in a game, what there is to do and what they say. A field the Engine does not know is the game's own and is
/// kept (`more`).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Story {
    pub characters: Vec<Character>,
    pub quests: Vec<Quest>,
    pub dialogues: Vec<Dialogue>,
    #[serde(flatten)]
    pub more: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Character {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub who: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub wants: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub talks: String,
    /// the asset that shows them, or where their drawing is
    #[serde(skip_serializing_if = "String::is_empty")]
    pub shown: String,
    #[serde(flatten)]
    pub more: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Quest {
    pub id: String,
    pub title: String,
    /// the character who gives it
    #[serde(skip_serializing_if = "String::is_empty")]
    pub giver: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub task: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub reward: String,
    /// the quests that must be done before
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub after: Vec<String>,
    #[serde(flatten)]
    pub more: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Dialogue {
    pub id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// the character who speaks
    #[serde(skip_serializing_if = "String::is_empty")]
    pub who: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<When>,
    pub lines: Vec<Line>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub answers: Vec<Answer>,
    #[serde(flatten)]
    pub more: Map<String, Value>,
}

/// A dialogue's condition: a quest, and what it is then ("new", "open", "done").
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct When {
    pub quest: String,
    pub is: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Line {
    /// another speaker than the dialogue's
    #[serde(skip_serializing_if = "String::is_empty")]
    pub by: String,
    pub text: String,
    #[serde(flatten)]
    pub more: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Answer {
    pub text: String,
    /// the dialogue it leads to (none: the talk ends)
    #[serde(skip_serializing_if = "String::is_empty")]
    pub to: String,
    /// the quest it opens
    #[serde(skip_serializing_if = "String::is_empty")]
    pub opens: String,
    /// the quest it finishes
    #[serde(skip_serializing_if = "String::is_empty")]
    pub finishes: String,
    #[serde(flatten)]
    pub more: Map<String, Value>,
}

// --- the shape and its limits

/// What a value may be.
pub enum Is {
    /// plain text of at most so many characters
    Text(usize),
    /// the name something goes by in the files: small letters, digits and -, a letter first
    Id,
    One(&'static [&'static str]),
    List(usize, &'static Is),
    /// true or false
    Yes,
    /// a whole number, not below nothing
    Count,
    /// how new a game is, whole or not at all (`pxs_runtime::Unique`)
    Unique,
    /// a thing with these fields; `true`: a field that is not among them is the game's own and stays
    Thing(&'static [(&'static str, Is)], bool),
}

pub const SENTENCE: usize = 300;
pub const SHORT: usize = 200;
pub const STEP: usize = 120;
pub const NAME: usize = 60;
pub const TITLE: usize = 80;
pub const REFERENCES: usize = 5;
pub const STEPS: usize = 5;
pub const CONTROLS: usize = 12;
pub const KEY: usize = 30;
pub const CHARACTERS: usize = 40;
pub const QUESTS: usize = 60;
pub const DIALOGUES: usize = 200;
pub const LINES: usize = 40;
pub const ANSWERS: usize = 6;
pub const QUEST_STEPS: usize = 10;
pub const ID: usize = 40;
/// How many colours a palette may have on the page.
pub const COLOURS: usize = 64;
/// What a field of the game's own may hold, as JSON.
const OWN: usize = 4000;
/// The largest file any of this is read from.
pub const MOST: usize = 512 * 1024;

pub const STATES: [&str; 3] = ["new", "open", "done"];

pub static ART_IS: Is = Is::Thing(
    &[
        ("look", Is::Text(NAME)),
        ("mood", Is::Text(SENTENCE)),
        ("view", Is::Text(NAME)),
        ("outline", Is::Text(SHORT)),
        ("light", Is::Text(SHORT)),
        ("never", Is::Text(SENTENCE)),
        ("order", Is::List(COLOURS, &Is::Text(ID))),
        ("names", Is::List(COLOURS, &Is::Thing(&[("colour", Is::Text(ID)), ("name", Is::Text(ID))], false))),
        ("references", Is::List(REFERENCES, &Is::Thing(&[("from", Is::One(&["library", "example"])), ("id", Is::Text(TITLE)), ("name", Is::Text(TITLE))], false))),
    ],
    false,
);

pub static MECHANIC_IS: Is = Is::Thing(
    &[
        ("loop", Is::List(STEPS, &Is::Text(STEP))),
        ("controls", Is::List(CONTROLS, &Is::Thing(&[("key", Is::Text(KEY)), ("does", Is::Text(STEP))], false))),
        ("win", Is::Text(SHORT)),
        ("lose", Is::Text(SHORT)),
    ],
    false,
);

pub static CARD_IS: Is = Is::Thing(
    &[
        ("goal", Is::Text(pxs_runtime::Idea::MOST)),
        ("action", Is::Text(pxs_runtime::Idea::MOST)),
        ("resistance", Is::Text(pxs_runtime::Idea::MOST)),
        ("twist", Is::Text(pxs_runtime::Idea::MOST)),
        ("like", Is::List(pxs_runtime::Idea::LIKE_MOST, &Is::Text(pxs_runtime::Idea::NAME_MOST))),
        ("differs", Is::Text(pxs_runtime::Idea::MOST)),
        ("unique", Is::Unique),
    ],
    false,
);

pub static STORY_IS: Is = Is::Thing(
    &[
        (
            "characters",
            Is::List(
                CHARACTERS,
                &Is::Thing(&[("id", Is::Id), ("name", Is::Text(NAME)), ("who", Is::Text(SENTENCE)), ("wants", Is::Text(SENTENCE)), ("talks", Is::Text(SHORT)), ("shown", Is::Text(TITLE))], true),
            ),
        ),
        (
            "quests",
            Is::List(
                QUESTS,
                &Is::Thing(
                    &[
                        ("id", Is::Id),
                        ("title", Is::Text(TITLE)),
                        ("giver", Is::Id),
                        ("task", Is::Text(SENTENCE)),
                        ("steps", Is::List(QUEST_STEPS, &Is::Text(STEP))),
                        ("reward", Is::Text(STEP)),
                        ("after", Is::List(QUEST_STEPS, &Is::Id)),
                    ],
                    true,
                ),
            ),
        ),
        (
            "dialogues",
            Is::List(
                DIALOGUES,
                &Is::Thing(
                    &[
                        ("id", Is::Id),
                        ("title", Is::Text(TITLE)),
                        ("who", Is::Id),
                        ("when", Is::Thing(&[("quest", Is::Id), ("is", Is::One(&STATES))], false)),
                        ("lines", Is::List(LINES, &Is::Thing(&[("by", Is::Id), ("text", Is::Text(SENTENCE))], true))),
                        ("answers", Is::List(ANSWERS, &Is::Thing(&[("text", Is::Text(STEP)), ("to", Is::Id), ("opens", Is::Id), ("finishes", Is::Id)], true))),
                    ],
                    true,
                ),
            ),
        ),
    ],
    true,
);

/// A character no text here takes: markup's brackets, controls, and the signs that turn the direction of what stands
/// around them.
pub fn odd(c: char) -> bool {
    matches!(c, '<' | '>') || c.is_control() && c != '\n' || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

pub fn id_ok(s: &str) -> bool {
    s.len() <= ID && s.starts_with(|c: char| c.is_ascii_lowercase()) && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// A value held to its shape: what fits stays, the rest goes, and `wrong` says it, naming the place.
pub fn clean(v: Value, is: &Is, at: &str, wrong: &mut Vec<String>) -> Option<Value> {
    let name = if at.is_empty() { "it" } else { at };
    match (is, v) {
        (_, Value::Null) => None,
        (Is::Text(most), Value::String(s)) => {
            let mut t = s;
            if t.contains(odd) {
                wrong.push(format!("{name} is plain text, without markup"));
                t.retain(|c| !odd(c));
            }
            let n = t.chars().count();
            if n > *most {
                wrong.push(format!("{name} is at most {most} characters ({n})"));
                t = t.chars().take(*most).collect();
            }
            Some(t.into())
        }
        (Is::Id, Value::String(s)) if s.is_empty() || id_ok(&s) => Some(s.into()),
        (Is::Id, _) => {
            wrong.push(format!("{name} is an id: small letters, digits and -, a letter first, at most {ID}"));
            None
        }
        (Is::Yes, v @ Value::Bool(_)) => Some(v),
        (Is::Yes, _) => {
            wrong.push(format!("{name} is true or false"));
            None
        }
        (Is::Count, Value::Number(n)) if n.is_u64() => Some(n.into()),
        (Is::Count, _) => {
            wrong.push(format!("{name} is a whole number"));
            None
        }
        (Is::Unique, v) => pxs_runtime::Unique::read(&v).map(|u| serde_json::to_value(u).unwrap_or_default()).map_err(|e| wrong.push(e)).ok(),
        (Is::One(of), Value::String(s)) if of.contains(&s.as_str()) => Some(s.into()),
        (Is::One(of), _) => {
            wrong.push(format!("{name} is one of: {}", of.join(", ")));
            None
        }
        (Is::List(most, of), Value::Array(a)) => {
            if a.len() > *most {
                wrong.push(format!("{name} holds at most {most} ({})", a.len()));
            }
            Some(a.into_iter().take(*most).enumerate().filter_map(|(i, v)| {
                // (a thing with an id is named by it: "characters/runa/who")
                let by = v.get("id").and_then(Value::as_str).filter(|s| id_ok(s)).map_or_else(|| (i + 1).to_string(), String::from);
                clean(v, of, &under(at, &by), wrong)
            }).collect())
        }
        (Is::Thing(fields, open), Value::Object(m)) => {
            let mut out = Map::new();
            for (k, v) in m {
                let to = under(at, &k);
                if let Some((_, is)) = fields.iter().find(|(f, _)| *f == k) {
                    if let Some(v) = clean(v, is, &to, wrong) {
                        out.insert(k, v);
                    }
                } else if !open {
                    wrong.push(format!("{to} is no field here ({})", fields.iter().map(|(f, _)| *f).collect::<Vec<_>>().join(", ")));
                } else if k.chars().count() > ID || v.to_string().len() > OWN {
                    wrong.push(format!("{name}: a field of the game's own holds at most {OWN} bytes"));
                } else {
                    out.insert(k, v);
                }
            }
            Some(Value::Object(out))
        }
        (Is::Text(_), _) => {
            wrong.push(format!("{name} is text"));
            None
        }
        (Is::List(..), _) => {
            wrong.push(format!("{name} is a list"));
            None
        }
        (Is::Thing(..), _) => {
            wrong.push(format!("{name} is an object"));
            None
        }
    }
}

pub fn under(at: &str, name: &str) -> String {
    if at.is_empty() { name.to_string() } else { format!("{at}/{name}") }
}

/// What a file says, held to its shape; and in words what of it is not here. No file is an empty one.
pub fn read<T: DeserializeOwned + Default>(data: Option<&Vec<u8>>, is: &Is) -> (T, Vec<String>) {
    let Some(data) = data else { return (T::default(), vec![]) };
    if data.len() > MOST {
        return (T::default(), vec![format!("the file is larger than {} KB", MOST / 1024)]);
    }
    let v: Value = match serde_json::from_slice(data) {
        Ok(v) => v,
        Err(e) => return (T::default(), vec![format!("the file is no JSON: {e}")]),
    };
    let mut wrong = vec![];
    let v = clean(v, is, "", &mut wrong).unwrap_or_else(|| json!({}));
    (serde_json::from_value(v).unwrap_or_default(), wrong)
}

pub fn art(files: &Files) -> (Art, Vec<String>) {
    read(files.get(ART), &ART_IS)
}

pub fn mechanic(files: &Files) -> (Mechanic, Vec<String>) {
    read(files.get(MECHANIC), &MECHANIC_IS)
}

/// What the keys do, where the slide's file says nothing of them: what game.json says ("controls", the words of the
/// window in which a player assigns them), in the player's language or (`plain`) in one that is the same for everybody.
pub fn named(def: &pxs_runtime::GameDef, plain: bool) -> Vec<Control> {
    let words = |s: &pxs_runtime::Said| if plain { s.plain() } else { s.now() }.to_string();
    def.controls.iter().map(|(k, s)| Control { key: k.clone(), does: words(s) }).filter(|c| !none(&c.does) && !c.key.starts_with("pad")).take(CONTROLS).collect()
}

pub fn story(files: &Files) -> (Story, Vec<String>) {
    let (mut s, wrong): (Story, _) = read(files.get(STORY), &STORY_IS);
    s.name_all();
    (s, wrong)
}

/// The game's own definition; none while somebody has left game.json half written.
pub fn def(files: &Files) -> Option<pxs_runtime::GameDef> {
    files.get("game.json").and_then(|b| serde_json::from_slice(b).ok())
}

/// The idea card as it is typed: what does not hold is cut to what does (the page says that the card does not hold).
pub fn card(def: &pxs_runtime::GameDef) -> Card {
    let mut wrong = vec![];
    def.idea.clone().and_then(|v| clean(v, &CARD_IS, "idea", &mut wrong)).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
}

impl Card {
    pub fn is_empty(&self) -> bool {
        [&self.goal, &self.action, &self.resistance, &self.twist, &self.differs].into_iter().all(|t| none(t)) && self.like.iter().all(|t| none(t))
    }

    /// As game.json holds it: no card at all while nothing is said.
    pub fn json(&self) -> Option<Value> {
        let mut c = self.clone();
        c.like.retain(|t| !none(t));
        (!self.is_empty()).then(|| serde_json::to_value(c).unwrap_or_default())
    }
}

impl Art {
    /// Without what nobody filled in.
    pub fn tidy(mut self) -> Art {
        self.references.retain(|r| !none(&r.id));
        self.names.retain(|c| !none(&c.colour) && !none(&c.name));
        self
    }
}

impl Mechanic {
    pub fn tidy(mut self) -> Mechanic {
        self.steps.retain(|t| !none(t));
        self.controls.retain(|c| !none(&c.key) || !none(&c.does));
        self
    }
}

impl Story {
    pub fn is_empty(&self) -> bool {
        self.characters.is_empty() && self.quests.is_empty() && self.dialogues.is_empty()
    }

    pub fn tidy(mut self) -> Story {
        for q in &mut self.quests {
            q.steps.retain(|t| !none(t));
            q.after.retain(|t| !none(t));
        }
        for d in &mut self.dialogues {
            if d.when.as_ref().is_some_and(|w| none(&w.quest)) {
                d.when = None;
            }
            d.lines.retain(|l| !none(&l.text) || !l.more.is_empty());
            d.answers.retain(|a| !none(&a.text) || !a.to.is_empty() || !a.opens.is_empty() || !a.finishes.is_empty() || !a.more.is_empty());
        }
        self
    }

    /// Gives every thing without an id, or with one that is taken, an id of its own.
    pub fn name_all(&mut self) {
        fn all<T>(list: &mut [T], kind: &str, id: impl Fn(&mut T) -> &mut String, called: impl Fn(&T) -> String) {
            let mut taken: Vec<String> = vec![];
            for t in list {
                if id(t).is_empty() || taken.contains(id(t)) {
                    let name = called(t);
                    *id(t) = free(&slug(&name, kind), |s| taken.iter().any(|x| x == s));
                }
                taken.push(id(t).clone());
            }
        }
        all(&mut self.characters, "character", |c| &mut c.id, |c| c.name.clone());
        all(&mut self.quests, "quest", |q| &mut q.id, |q| q.title.clone());
        all(&mut self.dialogues, "dialogue", |d| &mut d.id, |d| d.title.clone());
    }

    /// Whether an id is still the one a thing had before it was called anything ("character-2").
    pub fn unnamed(id: &str, kind: &str) -> bool {
        id.strip_prefix(kind).is_some_and(|r| r.is_empty() || r.strip_prefix('-').is_some_and(|n| n.parse::<u32>().is_ok()))
    }

    pub fn has(&self, list: List, id: &str) -> bool {
        match list {
            List::Characters => self.characters.iter().any(|c| c.id == id),
            List::Quests => self.quests.iter().any(|q| q.id == id),
            List::Dialogues => self.dialogues.iter().any(|d| d.id == id),
        }
    }

    /// Calls a thing by another id, wherever it is named.
    pub fn rename(&mut self, list: List, old: &str, new: &str) {
        let to = |s: &mut String| {
            if s == old {
                *s = new.to_string();
            }
        };
        match list {
            List::Characters => {
                self.characters.iter_mut().for_each(|c| to(&mut c.id));
                self.quests.iter_mut().for_each(|q| to(&mut q.giver));
                for d in &mut self.dialogues {
                    to(&mut d.who);
                    d.lines.iter_mut().for_each(|l| to(&mut l.by));
                }
            }
            List::Quests => {
                for q in &mut self.quests {
                    to(&mut q.id);
                    q.after.iter_mut().for_each(to);
                }
                for d in &mut self.dialogues {
                    if let Some(w) = &mut d.when {
                        to(&mut w.quest);
                    }
                    for a in &mut d.answers {
                        to(&mut a.opens);
                        to(&mut a.finishes);
                    }
                }
            }
            List::Dialogues => {
                for d in &mut self.dialogues {
                    to(&mut d.id);
                    d.answers.iter_mut().for_each(|a| to(&mut a.to));
                }
            }
        }
    }

    /// Everything that names a thing which is not there (any more), once a place.
    pub fn loose(&self) -> Vec<Loose> {
        let mut out: Vec<Loose> = vec![];
        let mut look = |list: List, id: &str, place: Place, to: List, named: &str| {
            let l = Loose { list, id: id.to_string(), place, gone: named.to_string() };
            if !named.is_empty() && !self.has(to, named) && !out.contains(&l) {
                out.push(l);
            }
        };
        for q in &self.quests {
            look(List::Quests, &q.id, Place::Giver, List::Characters, &q.giver);
            for a in &q.after {
                look(List::Quests, &q.id, Place::After, List::Quests, a);
            }
        }
        for d in &self.dialogues {
            look(List::Dialogues, &d.id, Place::Speaker, List::Characters, &d.who);
            if let Some(w) = &d.when {
                look(List::Dialogues, &d.id, Place::When, List::Quests, &w.quest);
            }
            for l in &d.lines {
                look(List::Dialogues, &d.id, Place::Speaker, List::Characters, &l.by);
            }
            for a in &d.answers {
                look(List::Dialogues, &d.id, Place::Leads, List::Dialogues, &a.to);
                look(List::Dialogues, &d.id, Place::Opens, List::Quests, &a.opens);
                look(List::Dialogues, &d.id, Place::Finishes, List::Quests, &a.finishes);
            }
        }
        out
    }
}

/// The three lists of a story.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum List {
    #[default]
    Characters,
    Quests,
    Dialogues,
}

impl List {
    pub const ALL: [List; 3] = [List::Characters, List::Quests, List::Dialogues];

    pub fn name(self) -> &'static str {
        match self {
            List::Characters => "characters",
            List::Quests => "quests",
            List::Dialogues => "dialogues",
        }
    }

    pub fn kind(self) -> &'static str {
        match self {
            List::Characters => "character",
            List::Quests => "quest",
            List::Dialogues => "dialogue",
        }
    }
}

/// Where a story names a thing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Giver,
    After,
    Speaker,
    When,
    Leads,
    Opens,
    Finishes,
}

/// A place of a story that names a thing which is not there.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Loose {
    pub list: List,
    pub id: String,
    pub place: Place,
    pub gone: String,
}

/// A name as an id: small letters, digits and - ("Tante Ilse" is `tante-ilse`); `kind` where nothing is left of it.
pub fn slug(name: &str, kind: &str) -> String {
    let mut out = String::new();
    for c in name.chars().flat_map(char::to_lowercase) {
        let s: &str = match c {
            'ä' | 'æ' => "ae",
            'ö' | 'ø' | 'œ' => "oe",
            'ü' => "ue",
            'ß' => "ss",
            'à' | 'á' | 'â' | 'ã' | 'å' => "a",
            'è' | 'é' | 'ê' | 'ë' => "e",
            'ì' | 'í' | 'î' | 'ï' => "i",
            'ò' | 'ó' | 'ô' | 'õ' => "o",
            'ù' | 'ú' | 'û' => "u",
            'ñ' => "n",
            'ç' => "c",
            c if c.is_ascii_alphanumeric() => {
                out.push(c);
                continue;
            }
            _ if out.is_empty() || out.ends_with('-') => "",
            _ => "-",
        };
        out.push_str(s);
    }
    out.truncate(ID - 4); // (room for a number behind it)
    let out = out.trim_matches('-');
    match out.chars().next() {
        None => kind.to_string(),
        Some(c) if c.is_ascii_digit() => {
            let mut s = format!("{kind}-{out}");
            s.truncate(ID - 4);
            s
        }
        _ => out.to_string(),
    }
}

/// An id nobody has: the wanted one, or it with the first free number.
pub fn free(want: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(want) {
        return want.to_string();
    }
    (2..).map(|n| format!("{want}-{n}")).find(|s| !taken(s)).unwrap_or_default()
}

/// Whether a word is a name for a program and none a person would say: `fog0`, `hudBg`, `tante-ilse`, `design/a.lua`.
/// No slide shows one: the maker does not program.
pub fn for_a_program(s: &str) -> bool {
    let s = s.trim();
    if s.contains(char::is_whitespace) || s.is_empty() {
        return false;
    }
    let small = !s.contains(char::is_uppercase);
    let turns = s.starts_with(char::is_lowercase) && s.contains(char::is_uppercase);
    s.contains(['_', '/', '\\', '#', ':']) || turns || small && (s.contains('-') || s.contains(|c: char| c.is_ascii_digit())) || [".lua", ".json", ".png"].iter().any(|e| s.to_lowercase().ends_with(e))
}

/// A name out of a file as a slide shows it: nothing where it is one for a program.
pub fn spoken(s: &str) -> &str {
    if for_a_program(s) { "" } else { s.trim() }
}

/// Whether a word can name a colour of the palette (a script writes it where a colour goes).
pub fn colour_name_ok(s: &str) -> bool {
    s.len() <= ID && s.starts_with(|c: char| c.is_ascii_alphabetic()) && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// The names of a palette in the order the maker gave them, the ones nobody has put anywhere behind them.
pub fn ordered(def: &pxs_runtime::GameDef, order: &[String]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for n in order.iter().chain(def.palette.keys()) {
        if def.palette.contains_key(n) && !out.contains(n) {
            out.push(n.clone());
        }
    }
    out
}

/// The files with a thing written anew, as text a person can read.
pub fn write<T: Serialize>(value: &T) -> Vec<u8> {
    serde_json::to_vec_pretty(value).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(list: &[(&str, &str)]) -> Files {
        list.iter().map(|(p, t)| (p.to_string(), t.as_bytes().to_vec())).collect()
    }

    /// What a stranger's file may bring is held to the limits: nothing longer, no more of it, no markup, nothing that
    /// turns the text around it; and it is said what was left out.
    #[test]
    fn a_strangers_file_is_held_to_the_limits() {
        let long = "x".repeat(400);
        let art_file = json!({"mood": long, "never": "<b>blood</b>\u{202e}", "view": 7, "upload": "mine.png", "references": vec![json!({"from": "library", "id": "a"}); 9]});
        let story_file = json!({
            "characters": (0..60).map(|i| json!({"id": format!("c{i}"), "name": "N"})).collect::<Vec<_>>(),
            "quests": [{"id": "../x", "title": "A"}, {"title": "A"}, {"title": "A"}],
            "dialogues": "none",
        });
        let f = files(&[(ART, &art_file.to_string()), (STORY, &story_file.to_string()), (MECHANIC, "{ no")]);
        let (a, wrong) = art(&f);
        assert_eq!((a.mood.chars().count(), a.never.as_str(), a.view.as_str(), a.references.len()), (SENTENCE, "bblood/b", "", REFERENCES));
        for w in ["mood is at most 300 characters (400)", "never is plain text, without markup", "view is text", "upload is no field here", "references holds at most 5 (9)"] {
            assert!(wrong.iter().any(|x| x.starts_with(w)), "{w}: {wrong:?}");
        }
        let (s, wrong) = story(&f);
        assert_eq!((s.characters.len(), s.quests.len(), s.dialogues.len()), (CHARACTERS, 3, 0));
        assert_eq!(s.quests.iter().map(|q| q.id.as_str()).collect::<Vec<_>>(), ["a", "a-2", "a-3"], "an id of its own each");
        assert!(wrong.iter().any(|w| w.starts_with("quests/1/id is an id")) && wrong.iter().any(|w| w == "dialogues is a list"), "{wrong:?}");
        let (m, wrong) = mechanic(&f);
        assert!(m == Mechanic::default() && wrong[0].starts_with("the file is no JSON"), "{wrong:?}");
        assert!(read::<Story>(Some(&vec![b' '; MOST + 1]), &STORY_IS).1[0].contains("larger than"));
        // (no file at all is nothing wrong)
        assert_eq!(story(&files(&[])), (Story::default(), vec![]));
    }

    /// A story's own fields, those the page does not know, outlive reading and writing it.
    #[test]
    fn a_games_own_fields_stay() {
        let text = json!({
            "chapter": 2,
            "characters": [{"id": "runa", "name": "Runa", "portrait": "runa-sad"}],
            "quests": [],
            "dialogues": [{"id": "a", "lines": [{"text": "Hello.", "voice": "low"}], "answers": [{"text": "Bye", "sound": "click"}]}],
        });
        let (s, wrong) = story(&files(&[(STORY, &text.to_string())]));
        assert!(wrong.is_empty(), "{wrong:?}");
        assert_eq!(serde_json::from_slice::<Value>(&write(&s.tidy())).unwrap(), text);
    }

    /// What names a thing that is gone is found in every place; an id changed is changed wherever it is named.
    #[test]
    fn what_points_to_nothing_is_said() {
        let text = json!({
            "characters": [{"id": "runa", "name": "Runa"}],
            "quests": [{"id": "bell", "title": "The bell", "giver": "runa", "after": ["well"]}, {"id": "well", "title": "The well"}],
            "dialogues": [
                {"id": "hello", "who": "runa", "when": {"quest": "bell", "is": "done"}, "lines": [{"text": "Hm."}, {"by": "runa", "text": "Well."}],
                 "answers": [{"text": "Go", "to": "bye", "opens": "bell", "finishes": "well"}]},
                {"id": "bye", "who": "runa", "lines": [{"text": "Bye."}]},
            ],
        });
        let (mut s, _) = story(&files(&[(STORY, &text.to_string())]));
        assert_eq!(s.loose(), []);
        s.rename(List::Characters, "runa", "old-runa");
        s.rename(List::Quests, "bell", "third-bell");
        s.rename(List::Dialogues, "bye", "farewell");
        assert_eq!(s.loose(), [], "renamed everywhere");
        assert_eq!((s.quests[0].giver.as_str(), s.dialogues[0].answers[0].opens.as_str(), s.dialogues[0].answers[0].to.as_str()), ("old-runa", "third-bell", "farewell"));
        s.characters.clear();
        s.quests.clear();
        s.dialogues.pop();
        let places: Vec<Place> = s.loose().iter().map(|l| l.place).collect();
        assert_eq!(places, [Place::Speaker, Place::When, Place::Leads, Place::Opens, Place::Finishes], "each once");
        let (mut s, _) = story(&files(&[(STORY, &text.to_string())]));
        s.characters.clear();
        s.quests.pop();
        assert_eq!(s.loose()[..2], [Loose { list: List::Quests, id: "bell".into(), place: Place::Giver, gone: "runa".into() }, Loose { list: List::Quests, id: "bell".into(), place: Place::After, gone: "well".into() }]);
    }

    #[test]
    fn names_become_ids() {
        for (name, id) in [("Tante Ilse", "tante-ilse"), ("Öke", "oeke"), ("  Die 3. Glocke! ", "die-3-glocke"), ("3 Bells", "quest-3-bells"), ("鐘", "quest"), ("", "quest"), (&"a b".repeat(40), "a-ba-ba-ba-ba-ba-ba-ba-ba-ba-ba-ba-b")] {
            assert_eq!(slug(name, "quest"), id);
            assert!(id_ok(id), "{id}");
        }
        assert_eq!(free("runa", |s| s == "runa" || s == "runa-2"), "runa-3");
        assert!(Story::unnamed("quest-12", "quest") && Story::unnamed("quest", "quest") && !Story::unnamed("quest-a", "quest") && !Story::unnamed("runa", "character"));
    }

    /// The idea card as the page writes it is one the server's rules take, and an empty one is no card.
    #[test]
    fn a_card_is_written_as_the_server_reads_it() {
        let c = Card { goal: "Reach the far shore. ".into(), action: "Row.".into(), resistance: "Water.".into(), twist: "Leaks.".into(), like: vec!["A Known Game".into(), " ".into()], ..Default::default() };
        let idea = pxs_runtime::Idea::read(&c.json().unwrap()).unwrap();
        assert_eq!((idea.goal.as_str(), idea.like.len(), idea.missing()), ("Reach the far shore.", 1, vec!["differs"]));
        assert_eq!(Card { goal: "  ".into(), ..Default::default() }.json(), None);
    }
}
