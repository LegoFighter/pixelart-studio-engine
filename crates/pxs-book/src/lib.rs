//! The Engine's book of examples: drawing code of our own pixel games, ported by hand to the Engine's Lua, one small
//! file an example. It is built into the Engine, so that a maker who does not program needs no repository for it. The
//! examples are a help for whoever writes a game, to look up and build from; how a game is built stays its maker's and
//! their agent's decision. The editor's local MCP hands them out (`examples`, `example`).
//!
//! Every example is `book/<game>/<name>.lua` with the picture of its original beside it (`<name>.png`, taken by
//! `tools/book` from the game's own TypeScript) and the arguments it was taken with (`<name>.json`). The test
//! `tests/check.rs` draws each example with the runtime and holds it to that picture, pixel by pixel. The examples in
//! the manner of our large games (Talewake, Lychmoor and the others) were written for the book: their picture is what
//! the Engine drew from them when they were approved, and "How:" names the look they belong to. The book is
//! embedded here as the runtime embeds its recipes; the runtime and the player do not depend on this crate, so no
//! export carries it.
//!
//! An example's Lua begins with a header the index is read from:
//!
//! ```lua
//! -- Lightning bolt
//! -- Shows: a jagged bolt between two points, glowing violet round a white core, with two forks.
//! -- How: seeded jitter along the normal; an additive glow at every other corner, then three layers of lines.
//! -- Subjects: lightning, light
//! -- Techniques: glow, line, seeded jitter
//! -- Parameters: bolt(x0, y0, x1, y1, seed, opts): the two ends; the same seed gives the same bolt.
//! -- From: Lightning Herder, https://pixelart.studio/games/lightning-herder
//! ```
//!
//! and ends by returning its drawing function.

use std::sync::OnceLock;

/// Every example as it is embedded: its game (the slug), its name there, its Lua, the picture of its original (PNG).
const LIST: &[(&str, &str, &str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/list.rs"));

/// The words an example may name as its subjects, each with what belongs under it. One list for the whole book, so a
/// search by subject finds every example of it.
pub const SUBJECTS: &[(&str, &str)] = &[
    ("backdrop", "a whole background: sky and land behind the play"),
    ("sky", "skies, sunsets, stars"),
    ("cloud", "clouds, fog, mist"),
    ("weather", "rain, wind, storm, falling snow"),
    ("lightning", "bolts, arcs, electric sparks"),
    ("fire", "flames, embers, heat"),
    ("light", "lamps, glows, beams, halos"),
    ("smoke", "smoke, steam, dust"),
    ("water", "sea, rivers, waves, puddles, drops"),
    ("snow", "snow on the ground, snowballs, avalanches"),
    ("ice", "ice, icicles, frost"),
    ("mountain", "mountains, ridges, cliffs, hills"),
    ("ground", "soil, grass, floors, fields, table tops"),
    ("plant", "grass tufts, flowers, bushes, moss"),
    ("tree", "trees and their parts"),
    ("stone", "rocks, boulders, masonry"),
    ("wood", "planks, grain, wooden things"),
    ("metal", "brass, copper, steel, tin"),
    ("glass", "glass, lenses, bottles"),
    ("paper", "paper, tape, cardboard"),
    ("cloth", "fabric, flags, bands"),
    ("rope", "ropes, cables, wires, rubber bands"),
    ("liquid", "spills, stains, glue, oil, slime"),
    ("gem", "crystals, gems, coins, trophies"),
    ("character", "people: the player, others on two legs"),
    ("creature", "animals and monsters"),
    ("vehicle", "cars, boats, gondolas, anything that carries"),
    ("machine", "engines, towers, devices, mechanisms"),
    ("building", "houses, huts, bridges, pylons"),
    ("prop", "things standing or lying around"),
    ("tool", "things a hand holds: rulers, pens, weapons"),
    ("pickup", "things to collect in the world"),
    ("track", "roads, rails, cables, lines to follow"),
    ("tile", "a patch that repeats: floor tiles, textures"),
    ("effect", "sparks, waves, trails, bursts, telegraphs"),
    ("hud", "what lies over the game: meters, markers, panels"),
    ("icon", "small signs: hearts, flags, badges"),
];

/// One example of the book.
#[derive(Clone, Debug)]
pub struct Example {
    /// `<game>/<name>`, the name it is asked for by
    pub name: String,
    /// the game it is from: its slug, as in its address https://pixelart.studio/games/<slug>
    pub game: &'static str,
    pub title: String,
    /// one line: what it draws
    pub shows: String,
    /// the technique that carries it
    pub how: String,
    pub subjects: Vec<String>,
    pub techniques: Vec<String>,
    pub parameters: String,
    /// the game's title and its address
    pub from: (String, String),
    /// the picture's width and height in game pixels
    pub size: (u32, u32),
    pub lua: &'static str,
    /// the picture of the original, as the check holds the example to it
    pub png: &'static [u8],
}

/// The header of an example's Lua, as the index needs it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Header {
    pub title: String,
    pub shows: String,
    pub how: String,
    pub subjects: Vec<String>,
    pub techniques: Vec<String>,
    pub parameters: String,
    pub from: (String, String),
}

/// Reads the header: the comment lines at the top. The first is the title; `-- Key: text` starts a part, a line
/// indented further goes on with it. An Err names what is missing.
pub fn header(lua: &str) -> Result<Header, String> {
    let mut title = String::new();
    let mut parts: Vec<(String, String)> = vec![];
    for (n, line) in lua.lines().enumerate() {
        let Some(rest) = line.strip_prefix("--") else { break };
        let text = rest.trim();
        if n == 0 {
            title = text.to_string();
            continue;
        }
        let key = text.split_once(':').filter(|(k, _)| !rest.starts_with("  ") && KEYS.contains(k));
        match (key, parts.last_mut()) {
            (Some((k, v)), _) => parts.push((k.to_string(), v.trim().to_string())),
            (None, Some(last)) if !text.is_empty() => {
                last.1.push(' ');
                last.1.push_str(text);
            }
            _ => {}
        }
    }
    let part = |k: &str| parts.iter().find(|p| p.0 == k).map(|p| p.1.clone()).filter(|v| !v.is_empty()).ok_or(format!("the header has no “{k}:”"));
    let words = |k: &str| -> Result<Vec<String>, String> { Ok(part(k)?.split(',').map(|w| w.trim().to_lowercase()).filter(|w| !w.is_empty()).collect()) };
    if title.is_empty() {
        return Err("the first line is not a title".into());
    }
    let (shows, how, subjects, techniques, parameters) = (part("Shows")?, part("How")?, words("Subjects")?, words("Techniques")?, part("Parameters")?);
    let from = part("From")?;
    let from = from.rsplit_once(',').map(|(g, u)| (g.trim().to_string(), u.trim().to_string())).ok_or("“From:” is the game's title, a comma, its address")?;
    Ok(Header { title, shows, how, subjects, techniques, parameters, from })
}

const KEYS: [&str; 6] = ["Shows", "How", "Subjects", "Techniques", "Parameters", "From"];

/// The width and height a PNG says it has.
pub fn png_size(png: &[u8]) -> Option<(u32, u32)> {
    if png.len() < 24 || &png[..8] != b"\x89PNG\r\n\x1a\n" || &png[12..16] != b"IHDR" {
        return None;
    }
    Some((u32::from_be_bytes(png[16..20].try_into().ok()?), u32::from_be_bytes(png[20..24].try_into().ok()?)))
}

/// The whole book, by game and name.
pub fn all() -> &'static [Example] {
    static ALL: OnceLock<Vec<Example>> = OnceLock::new();
    ALL.get_or_init(|| {
        LIST.iter()
            .map(|&(game, name, lua, png)| {
                // (the test holds every header whole; one that is not still gives an example, with what it has)
                let h = header(lua).unwrap_or_else(|_| Header { title: name.to_string(), ..Header::default() });
                Example {
                    name: format!("{game}/{name}"),
                    game,
                    title: h.title,
                    shows: h.shows,
                    how: h.how,
                    subjects: h.subjects,
                    techniques: h.techniques,
                    parameters: h.parameters,
                    from: h.from,
                    size: png_size(png).unwrap_or((0, 0)),
                    lua,
                    png,
                }
            })
            .collect()
    })
}

/// The example of a name: `<game>/<name>` as written, in any case, or the name alone where only one game has it.
pub fn get(name: &str) -> Option<&'static Example> {
    let n = name.trim().trim_matches('/').to_lowercase();
    let all = all();
    all.iter().find(|e| e.name == n).or_else(|| {
        let mut alone = all.iter().filter(|e| e.name.rsplit('/').next() == Some(n.as_str()));
        let first = alone.next()?;
        alone.next().is_none().then_some(first)
    })
}

/// A word as the search compares it: lower case, and without the s of a plural ("clouds" finds "cloud").
fn stem(w: &str) -> String {
    let w = w.to_lowercase();
    match w.strip_suffix('s') {
        Some(s) if s.len() >= 3 && !s.ends_with('s') => s.to_string(),
        _ => w,
    }
}

fn stems(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(stem).collect()
}

/// The examples that fit the words, the best first: one that fits more of the words comes before one that fits
/// fewer; among those, a word that is the example's subject counts most, then its technique and its name, then a
/// mention in what it shows or how. A game's slug written whole (`matchbox-rally`) asks for that game's examples
/// only; a word of a game's name counts where no example is about that word itself ("lightning" finds the bolts,
/// not everything of Lightning Herder). Without a word that says anything: nothing.
pub fn search(words: &str) -> Vec<&'static Example> {
    let all = all();
    let (slugs, rest): (Vec<&str>, Vec<&str>) = words.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).partition(|w| all.iter().any(|e| e.game.eq_ignore_ascii_case(w)));
    let asked = stems(&rest.join(" "));
    if asked.is_empty() && slugs.is_empty() {
        return vec![];
    }
    // what each example says, word by word: (its own words with their weight, its game's words)
    let said: Vec<(Vec<(Vec<String>, u32)>, Vec<String>)> = all
        .iter()
        .map(|e| {
            let own = vec![
                (e.subjects.iter().flat_map(|s| stems(s)).collect(), 10),
                (e.techniques.iter().flat_map(|s| stems(s)).collect(), 6),
                (stems(e.name.rsplit('/').next().unwrap_or("")), 6),
                (stems(&e.title), 5),
                (stems(&e.shows).into_iter().chain(stems(&e.how)).collect(), 2),
            ];
            (own, stems(e.game).into_iter().chain(stems(&e.from.0)).collect())
        })
        .collect();
    // (a word some example is about is not looked for in the games' names)
    let about: Vec<bool> = asked.iter().map(|w| said.iter().any(|(own, _)| own.iter().any(|(list, _)| list.contains(w)))).collect();
    let mut found: Vec<(usize, u32, &Example)> = vec![];
    for (e, (own, game)) in all.iter().zip(&said) {
        if !slugs.is_empty() && !slugs.iter().any(|s| e.game.eq_ignore_ascii_case(s)) {
            continue;
        }
        let (mut hit, mut score) = (0, 0);
        for (w, about) in asked.iter().zip(&about) {
            let s = if *about { own.iter().filter(|(list, _)| list.contains(w)).map(|(_, points)| *points).sum::<u32>() } else { 3 * game.contains(w) as u32 };
            if s > 0 {
                hit += 1;
                score += s;
            }
        }
        if hit > 0 || asked.is_empty() {
            found.push((hit, score, e));
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.name.cmp(&b.2.name)));
    found.into_iter().map(|f| f.2).collect()
}

/// The subjects the book has examples of, with how many: in the order of `SUBJECTS`.
pub fn subjects() -> Vec<(&'static str, usize)> {
    SUBJECTS.iter().map(|(word, _)| (*word, all().iter().filter(|e| e.subjects.iter().any(|s| s == word)).count())).filter(|(_, n)| *n > 0).collect()
}

/// The games the book has examples of: slug, title, how many.
pub fn games() -> Vec<(&'static str, String, usize)> {
    let mut out: Vec<(&'static str, String, usize)> = vec![];
    for e in all() {
        match out.iter_mut().find(|g| g.0 == e.game) {
            Some(g) => g.2 += 1,
            None => out.push((e.game, e.from.0.clone(), 1)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_header_is_read() {
        let lua = "-- Lightning bolt\n-- Shows: a jagged bolt between two points,\n--   glowing violet.\n-- How: seeded jitter: three layers of lines.\n-- Subjects: Lightning, light\n-- Techniques: glow, line, seeded jitter\n-- Parameters: bolt(x0, y0, x1, y1, seed)\n-- From: Lightning Herder, https://pixelart.studio/games/lightning-herder\n\nlocal x = 1 -- Shows: not this\n";
        let h = header(lua).unwrap();
        assert_eq!(h.title, "Lightning bolt");
        assert_eq!(h.shows, "a jagged bolt between two points, glowing violet.");
        assert_eq!(h.how, "seeded jitter: three layers of lines.", "a colon inside a part stays");
        assert_eq!(h.subjects, ["lightning", "light"]);
        assert_eq!(h.techniques, ["glow", "line", "seeded jitter"]);
        assert_eq!(h.from, ("Lightning Herder".to_string(), "https://pixelart.studio/games/lightning-herder".to_string()));
        assert_eq!(header("-- A\n-- Shows: x\n").unwrap_err(), "the header has no “How:”");
        assert!(header("local x = 1\n").is_err());
    }

    #[test]
    fn the_search_finds_by_subject_and_by_game() {
        let names = |words: &str| -> Vec<&str> { search(words).iter().map(|e| e.name.as_str()).collect() };
        // the subject first; the game's name does not pull in everything of Lightning Herder
        let lightning = names("lightning");
        assert!(lightning[0].contains("lightning"), "{lightning:?}");
        assert!(lightning.contains(&"lightning-herder/lightning-bolt") && !lightning.contains(&"lightning-herder/crystal"), "{lightning:?}");
        // a game's slug lists that game, and narrows other words to it
        let game = names("cablecar-otter");
        assert_eq!(game.len(), all().iter().filter(|e| e.game == "cablecar-otter").count());
        assert!(game.iter().all(|n| n.starts_with("cablecar-otter/")), "{game:?}");
        assert!(names("matchbox-rally metal").iter().all(|n| n.starts_with("matchbox-rally/")));
        assert!(!names("matchbox-rally metal").is_empty() && names("matchbox-rally metal").len() < 20);
        // a word of a game's name that no example is about finds the game
        assert_eq!(names("matchbox").len(), all().iter().filter(|e| e.game == "matchbox-rally").count());
        assert!(names("").is_empty() && names("qqqq").is_empty() && names(" , ").is_empty());
        // by name, in any case, and alone where only one game has it
        assert_eq!(get("Lightning-Herder/Herder").map(|e| e.name.as_str()), Some("lightning-herder/herder"));
        assert_eq!(get("tin-car").map(|e| e.name.as_str()), Some("matchbox-rally/tin-car"));
        assert!(get("nothing").is_none());
    }

    #[test]
    fn a_look_finds_its_examples() {
        // the looks by the names the maker reads (an apostrophe of either kind), each with its game
        for (look, game) in [
            ("Storybook", "talewake"),
            ("Night and lantern light", "lychmoor"),
            ("Wet city from above", "noonless"),
            ("Doll\u{2019}s houses", "underspan"),
            ("Doll's houses", "underspan"),
            ("Castle in the rain", "heart-of-the-light"),
            ("A house cut open", "under-the-door"),
            ("Clear cold evening", "candlemas-ice"),
        ] {
            let its = all().iter().filter(|e| e.game == game).count();
            let found: Vec<&str> = search(look).iter().take(its).map(|e| e.game).collect();
            assert!(its >= 2 && found.iter().all(|g| *g == game), "{look}: {found:?}");
        }
    }

    #[test]
    fn words_are_compared_without_their_plural() {
        assert_eq!(stems("Clouds, the Glass-Lamps of a boss"), ["cloud", "the", "glass", "lamp", "of", "a", "boss"]);
        assert_eq!(png_size(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x07\0\0\0\x06"), Some((7, 6)));
        assert_eq!(png_size(b"not a picture"), None);
    }
}
