//! The game as it is exported: `game.json`, sheets, scripts and sounds, read from a folder or from memory.

use crate::unique::Unique;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

/// The most pixels a game's screen has on each side (the size of the games here is 384 × 216 and 480 × 270; a picture
/// at the limit takes 64 MB), and the most times larger a window opens.
pub const SCREEN_MOST: u32 = 4096;
pub const SCALE_MOST: u32 = 32;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct GameDef {
    pub name: String,
    #[serde(default = "version")]
    pub version: String,
    #[serde(default = "width")]
    pub width: u32,
    #[serde(default = "height")]
    pub height: u32,
    #[serde(default = "scale")]
    pub scale: u32,
    #[serde(default = "entry")]
    pub entry: String,
    #[serde(default = "background")]
    pub background: String,
    /// the light the game begins in, "day", "dusk" or "night" (`game.light`): its models' lamps, engines and windows
    /// glow at dusk and at night
    #[serde(default = "light")]
    pub light: String,
    #[serde(default)]
    pub assets: Vec<AssetDef>,
    #[serde(default)]
    pub scene: Vec<Placed>,
    #[serde(default)]
    pub sounds: BTreeMap<String, String>,
    /// the game's named colours, used by name wherever a colour goes (our own pixel games name 24 to 32):
    /// `"sky0": "#070717"`; a value may be
    /// another name of the palette
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub palette: BTreeMap<String, String>,
    /// what a key or a button does, by the name the game asks for it: `"action": "Jump"`. The window in which the player
    /// assigns them says it so (controls.rs). What is no such words is left out: a game does not stop for it (`misread`)
    #[serde(default, deserialize_with = "controls", skip_serializing_if = "BTreeMap::is_empty")]
    pub controls: BTreeMap<String, Said>,
    /// what the game is called by where it is posted, and how its cover is taken (written by whoever writes the game);
    /// the runtime only keeps it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<serde_json::Value>,
    /// what the game is, in its maker's words (`Idea`), beside `card`: pixelart.studio reads it when the game is posted,
    /// since a posted game says what in its rules is its own; the runtime only keeps it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idea: Option<serde_json::Value>,
    /// what a touch screen shows beside the picture: "tap" nothing, "stick" a round stick, "thumbs" a stick for a game
    /// that draws its own buttons; without it a pad and two buttons (the web players read it)
    #[serde(default, deserialize_with = "touch", skip_serializing_if = "Option::is_none")]
    pub touch: Option<String>,
    /// what else stands in the file: a part of a newer Engine, or a slip of the pen. It is kept as it is, and `unread`
    /// names it
    #[serde(flatten)]
    pub rest: BTreeMap<String, serde_json::Value>,
}

/// A game's idea card (`idea` of game.json): what a player wants to reach (`goal`), the thing they keep doing
/// (`action`), what makes that hard (`resistance`), the rule that only this game has (`twist`), known games it
/// resembles (`like`, may be empty) and where its rules depart from theirs (`differs`). Plain English, written by
/// whoever writes the game.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Idea {
    pub goal: String,
    pub action: String,
    pub resistance: String,
    pub twist: String,
    pub like: Vec<String>,
    pub differs: String,
    /// how new the AI that wrote the game finds it (unique.rs); none while it has not said so
    pub unique: Option<Unique>,
}

impl Idea {
    /// The length of each of the card's texts at most, in characters; how many games `like` may name, and how long a
    /// name may be.
    pub const MOST: usize = 200;
    pub const LIKE_MOST: usize = 5;
    pub const NAME_MOST: usize = 60;

    /// Reads a card as game.json holds it, by the rules pixelart.studio checks an upload with: an object of plain
    /// texts without markup, each of `MOST` characters at most, `like` a list of `LIKE_MOST` names at most. What does
    /// not hold is said in words that name the part.
    pub fn read(v: &serde_json::Value) -> Result<Idea, String> {
        let o = v.as_object().ok_or("\"idea\" is an object: goal, action, resistance, twist, like, differs")?;
        let plain = |s: &str, most: usize| s.chars().count() <= most && !s.contains(['<', '>']);
        let text = |name: &str| match o.get(name) {
            None | Some(serde_json::Value::Null) => Ok(String::new()),
            Some(serde_json::Value::String(s)) if plain(s, Idea::MOST) => Ok(s.trim().to_string()),
            Some(_) => Err(format!("idea.{name} is plain text of at most {} characters, without markup", Idea::MOST)),
        };
        let like = match o.get("like") {
            None | Some(serde_json::Value::Null) => vec![],
            Some(serde_json::Value::Array(a)) if a.len() <= Idea::LIKE_MOST && a.iter().all(|n| n.as_str().is_some_and(|n| plain(n, Idea::NAME_MOST))) => {
                a.iter().filter_map(|n| n.as_str()).map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect()
            }
            Some(_) => return Err(format!("idea.like is a list of at most {} names of games, each plain text of at most {} characters", Idea::LIKE_MOST, Idea::NAME_MOST)),
        };
        let unique = o.get("unique").filter(|v| !v.is_null()).map(Unique::read).transpose()?;
        Ok(Idea { goal: text("goal")?, action: text("action")?, resistance: text("resistance")?, twist: text("twist")?, like, differs: text("differs")?, unique })
    }

    /// What a card lacks to be whole, by part: the four every game needs, and `differs` where `like` names a game.
    pub fn missing(&self) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = [("goal", &self.goal), ("action", &self.action), ("resistance", &self.resistance), ("twist", &self.twist)].into_iter().filter(|(_, t)| t.is_empty()).map(|(n, _)| n).collect();
        if !self.like.is_empty() && self.differs.is_empty() {
            out.push("differs");
        }
        out
    }

    /// The parts of a whole card, for a game that has none.
    pub const PARTS: [&'static str; 4] = ["goal", "action", "resistance", "twist"];
}

/// The way to a game's cover (`card.shot` of game.json): keys held from one step to another, and the step it is taken at.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct Shot {
    pub at: u32,
    #[serde(default)]
    pub keys: Vec<ShotKey>,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
pub struct ShotKey {
    pub key: String,
    pub from: u32,
    pub to: u32,
}

/// Words of the maker's that a player reads: once, or for each language ({ "en": "Jump", "de": "Springen" }). Beside
/// the languages a key's may name the gamepad's button that is it from the start ("pad": "x").
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Said {
    Once(String),
    Each(BTreeMap<String, String>),
}

impl Said {
    /// In the language of whoever plays, else in English, else in the first there is.
    pub fn now(&self) -> &str {
        match self {
            Said::Once(s) => s,
            Said::Each(m) => m.get(&crate::tongue::now()).or_else(|| m.get("en")).or_else(|| Said::first(m)).map_or("", String::as_str),
        }
        .trim()
    }

    /// The same for everybody, whatever language they play in: in English, else in the first there is.
    pub fn plain(&self) -> &str {
        match self {
            Said::Once(s) => s,
            Said::Each(m) => m.get("en").or_else(|| Said::first(m)).map_or("", String::as_str),
        }
        .trim()
    }

    fn first(m: &BTreeMap<String, String>) -> Option<&String> {
        m.iter().find(|(l, _)| *l != "pad").map(|(_, w)| w)
    }

    /// The gamepad's button that is this key from the start, where the maker names one there is.
    pub fn pad(&self) -> Option<&str> {
        let Said::Each(m) = self else { return None };
        m.get("pad").map(String::as_str).filter(|b| crate::input::PAD.contains(b))
    }
}

/// `controls` as far as it holds: the names whose words are a text, or a text for each language.
fn controls<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeMap<String, Said>, D::Error> {
    let serde_json::Value::Object(all) = serde_json::Value::deserialize(d)? else { return Ok(BTreeMap::new()) };
    Ok(all.into_iter().filter_map(|(k, v)| serde_json::from_value(v).ok().map(|s| (k, s))).collect())
}

fn touch<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Ok(serde_json::Value::deserialize(d)?.as_str().map(str::to_string))
}

/// What the game's log says about `controls` and `touch` of a game.json that are of another shape; none when they hold.
pub fn misread(raw: &[u8]) -> Option<String> {
    let all: serde_json::Value = serde_json::from_slice(raw).ok()?;
    let no = |v: &serde_json::Value| serde_json::from_value::<Said>(v.clone()).is_err();
    match all.get("controls") {
        None => {}
        Some(serde_json::Value::Object(o)) => {
            if let Some((name, b)) = o.iter().find_map(|(n, v)| Some((n, v.get("pad")?)).filter(|(_, b)| !b.as_str().is_some_and(|b| crate::input::PAD.contains(&b)))) {
                return Some(format!("game.json: controls: \"{name}\": there is no button {b} on a gamepad: \"pad\" is one of {}", crate::input::PAD.join(", ")));
            }
            if let Some((name, _)) = o.iter().find(|(_, v)| no(v)) {
                return Some(format!("game.json: controls: \"{name}\" is not read: it is what the key does, \"Jump\", or that in each language, {{ \"en\": \"Jump\", \"de\": \"Springen\" }}"));
            }
        }
        Some(_) => return Some("game.json: \"controls\" is not read: it is an object, { \"action\": \"Jump\", \"key:e\": \"Open\" }".into()),
    }
    all.get("touch").filter(|t| !["tap", "stick", "thumbs"].map(Some).contains(&t.as_str())).map(|_| "game.json: \"touch\" is not read: it is \"tap\", \"stick\" or \"thumbs\", or left out for a pad and two buttons".into())
}

impl GameDef {
    /// What the game's log says about parts of game.json this Engine does not know; none when there are none.
    pub fn unread(&self) -> Option<String> {
        let names: Vec<String> = self.rest.keys().map(|k| format!("\"{k}\"")).collect();
        (!names.is_empty()).then(|| format!("game.json: this Engine does not read {} (its parts are in the reference, under game.json; what was renamed, under Changes)", names.join(", ")))
    }

    /// The card's way to the cover, when it has one that ends within half a minute.
    pub fn shot(&self) -> Option<Shot> {
        let s: Shot = serde_json::from_value(self.card.as_ref()?.get("shot")?.clone()).ok()?;
        (1..=1800).contains(&s.at).then_some(s)
    }

    /// The game's idea card: none when game.json has none, else the card, or why it is not one that holds.
    pub fn idea(&self) -> Option<Result<Idea, String>> {
        self.idea.as_ref().filter(|v| !v.is_null()).map(Idea::read)
    }

    /// The card's labels as one line ("Boss shooter · action") and what it says about the game.
    pub fn labels(&self) -> Option<(String, String)> {
        let c = self.card.as_ref()?;
        let genre = c.get("genre")?.get("en")?.as_str()?;
        Some((format!("{genre} · {}", c.get("category")?.as_str()?), c.get("about").and_then(|a| a.as_str()).unwrap_or("").to_string()))
    }
}

fn version() -> String {
    "0.1.0".into()
}
fn width() -> u32 {
    480
}
fn height() -> u32 {
    270
}
fn scale() -> u32 {
    3
}
fn entry() -> String {
    "main.lua".into()
}
fn background() -> String {
    "#0f1119".into()
}
fn light() -> String {
    "day".into()
}

/// An asset of the game: its animations, each a sheet (PNG) and the sheet's data (JSON), and its compiled model when
/// it has one (`models/<asset>.pxm`): the runtime draws it from the model, and the sheets stay for a runtime that
/// cannot read the model (models.rs).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct AssetDef {
    pub name: String,
    #[serde(default)]
    pub anims: Vec<AnimDef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AnimDef {
    pub name: String,
    pub image: String,
    pub meta: String,
}

/// Something standing in the scene when the game starts.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Placed {
    pub asset: String,
    pub x: f32,
    pub y: f32,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub layer: i32,
    #[serde(default)]
    pub anim: Option<String>,
    #[serde(default)]
    pub dir: u32,
    #[serde(default)]
    pub flip: bool,
}

/// Where a game's files come from.
pub trait Source {
    fn read(&self, path: &str) -> Result<Vec<u8>, String>;
}

/// A clean relative path, or none: no "..", no root, no drive.
pub fn clean(path: &str) -> Option<PathBuf> {
    let p = Path::new(path);
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::Normal(s) => out.push(s),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

/// A folder on disk.
pub struct DirSource(pub PathBuf);

impl Source for DirSource {
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        let rel = clean(path).ok_or_else(|| format!("{path}: not a path inside the game"))?;
        std::fs::read(self.0.join(rel)).map_err(|e| format!("{path}: {e}"))
    }
}

/// Files in memory (the editor's live play, tests).
#[derive(Default, Clone)]
pub struct MemSource(pub BTreeMap<String, Vec<u8>>);

impl Source for MemSource {
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        let rel = clean(path).ok_or_else(|| format!("{path}: not a path inside the game"))?;
        let key = rel.to_string_lossy().replace('\\', "/");
        self.0.get(&key).cloned().ok_or_else(|| format!("{path}: no such file"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A game does not stop because the words for its keys are of another shape: what holds is read, and the log says the rest.
    #[test]
    fn words_of_another_shape_do_not_stop_a_game() {
        for (raw, reads, says) in [
            (r#"{"name":"T","controls":{"action":"Jump","key:e":{"en":"Open"}},"touch":"tap"}"#, 2, ""),
            (r#"{"name":"T","controls":{"action":"Jump","key:e":["Open"]}}"#, 1, "\"key:e\" is not read"),
            (r#"{"name":"T","controls":{"key:j":{"en":"Strike","pad":"x"}}}"#, 1, ""),
            (r#"{"name":"T","controls":{"key:j":{"en":"Strike","pad":"square"}}}"#, 1, "no button \"square\""),
            (r#"{"name":"T","controls":["Jump"]}"#, 0, "it is an object"),
            (r#"{"name":"T","controls":"Jump"}"#, 0, "it is an object"),
            (r#"{"name":"T","touch":true}"#, 0, "\"touch\" is not read"),
        ] {
            let def: GameDef = serde_json::from_str(raw).unwrap();
            assert_eq!(def.controls.len(), reads, "{raw}");
            let said = misread(raw.as_bytes()).unwrap_or_default();
            assert!(if says.is_empty() { said.is_empty() } else { said.contains(says) }, "{raw}: {said}");
        }
    }

    // The idea card is kept through a read and a write of game.json, and read by the rules an upload is checked with.
    #[test]
    fn the_idea_card_is_kept_and_read() {
        let raw = r#"{"name":"T","card":{"category":"action"},"idea":{"goal":"Reach the far shore.","action":"Row, and bail water.","resistance":"The boat fills as it goes.","twist":"Every stroke lets water in.","like":["A Known Game"],"differs":"There is no enemy: the boat is."}}"#;
        let def: GameDef = serde_json::from_str(raw).unwrap();
        let idea = def.idea().unwrap().unwrap();
        assert_eq!((idea.goal.as_str(), idea.like.len(), idea.differs.as_str()), ("Reach the far shore.", 1, "There is no enemy: the boat is."));
        assert!(idea.missing().is_empty());
        let again: serde_json::Value = serde_json::from_str(&serde_json::to_string(&def).unwrap()).unwrap();
        assert_eq!(again["idea"], serde_json::from_str::<serde_json::Value>(raw).unwrap()["idea"], "the card as it was written");
        assert_eq!(again["card"]["category"], "action");
        // (and how new it is, which is no part a card has to have)
        assert_eq!(idea.unique, None);
        let mut scored = def.idea.clone().unwrap();
        scored["unique"] = serde_json::json!({ "score": 25, "parts": { "action": 5, "rules": 5, "twist": 5, "world": 5, "look": 5 } });
        assert_eq!(Idea::read(&scored).unwrap().unique.unwrap().score, 25);
        scored["unique"]["score"] = 90.into();
        assert!(Idea::read(&scored).unwrap_err().contains("the score is their sum"));
        // (a game without one has none, and none is written into it)
        let none: GameDef = serde_json::from_str(r#"{"name":"T"}"#).unwrap();
        assert!(none.idea().is_none() && !serde_json::to_string(&none).unwrap().contains("idea"));
        assert!(serde_json::from_str::<GameDef>(r#"{"name":"T","idea":null}"#).unwrap().idea().is_none());
        // what is missing: the four parts, and how it differs once it names a game it is like
        let read = |v: serde_json::Value| Idea::read(&v);
        assert_eq!(read(serde_json::json!({})).unwrap().missing(), Idea::PARTS);
        assert_eq!(read(serde_json::json!({ "goal": "g", "action": "a", "resistance": " ", "twist": "t", "like": ["X"] })).unwrap().missing(), ["resistance", "differs"]);
        assert!(read(serde_json::json!({ "goal": "g", "action": "a", "resistance": "r", "twist": "t", "like": [], "differs": "" })).unwrap().missing().is_empty());
        // what does not hold, by part
        let long = "x".repeat(Idea::MOST + 1);
        for (bad, part) in [
            (serde_json::json!("a game"), "object"),
            (serde_json::json!({ "goal": long }), "idea.goal"),
            (serde_json::json!({ "twist": "a <b>bold</b> one" }), "idea.twist"),
            (serde_json::json!({ "action": 3 }), "idea.action"),
            (serde_json::json!({ "like": "X" }), "idea.like"),
            (serde_json::json!({ "like": ["1", "2", "3", "4", "5", "6"] }), "idea.like"),
            (serde_json::json!({ "like": [7] }), "idea.like"),
        ] {
            let said = read(bad.clone()).unwrap_err();
            assert!(said.contains(part), "{bad}: {said}");
        }
        assert_eq!(read(serde_json::json!({ "goal": "x".repeat(Idea::MOST) })).unwrap().goal.chars().count(), Idea::MOST);
    }
}
