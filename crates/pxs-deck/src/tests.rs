//! The slides without a window: what the files make of them, that every one of them can be painted whatever a file
//! holds, and that an agent's drawing keeps within its limits.

use super::*;
use crate::living::Living;
use crate::pixels::hex_of;
use pxs_runtime::sheet::Image;
use crate::player::{READS, bright, grounds, lightest};
use serde_json::json;

fn en(s: &str) -> String {
    s.to_string()
}

fn game() -> Files {
    let palette = json!({ "fog": "#1a2230", "mist": "#47607a", "moss": "#4f6b4a", "peat": "#231d1c", "brass": "#d9a441", "ember": "#f07a3c", "bone": "#e9e2cf" });
    let idea = json!({ "goal": "Ring all three bells", "action": "Listen, walk, ring", "resistance": "The fog", "twist": "Each bell wakes something", "differs": "" });
    let files = [
        ("game.json", json!({ "name": "Bells", "width": 160, "height": 90, "entry": "main.lua", "palette": palette, "light": "dusk", "idea": idea })),
        ("design/art.json", json!({ "mood": "Wet and still", "view": "side", "outline": "One dark pixel", "light": "Low", "never": "Sunshine", "references": [{ "from": "library", "id": "l0", "name": "Harbour" }] })),
        ("design/mechanic.json", json!({ "loop": ["Listen", "Walk", "Ring"], "controls": [{ "key": "Arrows", "does": "walk" }, { "key": "Z", "does": "ring" }], "win": "All ring", "lose": "The lamp goes out" })),
        (
            "data/story.json",
            json!({ "characters": [{ "id": "runa", "name": "Runa", "wants": "Peace" }, { "id": "oke", "name": "Oke" }],
                "quests": [{ "id": "boat", "title": "The boat", "after": ["bell"] }, { "id": "bell", "title": "The bell", "task": "Find out why it is silent" }],
                "dialogues": [{ "id": "hut", "title": "At the hut", "who": "oke", "lines": [{ "by": "oke", "text": "Fog again." }, { "by": "runa", "text": "I hear it." }], "answers": [{ "text": "And then?", "to": "more" }, { "text": "Bye." }] },
                    { "id": "more", "title": "More", "who": "oke", "lines": [{ "by": "oke", "text": "Then nothing." }] }] }),
        ),
    ];
    let mut f: Files = files.into_iter().map(|(p, v)| (p.to_string(), v.to_string().into_bytes())).collect();
    f.insert("scripts/main.lua".into(), b"function draw() end".to_vec());
    f
}

fn ids(f: &Files, page: Page) -> Vec<String> {
    Facts::of(f).slides(page, &en).into_iter().map(|s| s.id).collect()
}

fn put(f: &mut Files, path: &str, v: serde_json::Value) {
    f.insert(path.into(), v.to_string().into_bytes());
}

#[test]
fn the_facts_make_a_deck_by_themselves() {
    let f = game();
    assert_eq!(ids(&f, Page::Art), ["mood", "palette", "view", "light", "outline", "never", "references"]);
    assert_eq!(ids(&f, Page::Mechanic), ["goal", "loop", "controls", "resistance", "twist", "end"]);
    // (one dialogue is only reached by the other's answer)
    assert_eq!(ids(&f, Page::Story), ["cast", "quests", "talk-hut"]);
    let Show::Quests(q) = Facts::of(&f).slide("quests", &en).unwrap().show else { panic!() };
    assert_eq!(q.iter().map(|q| q.id.as_str()).collect::<Vec<_>>(), ["bell", "boat"], "a quest stands behind the one it waits for");
    let nothing = Files::from([("game.json".to_string(), br#"{"name":"New","entry":"main.lua"}"#.to_vec())]);
    for p in Page::ALL {
        assert_eq!(ids(&nothing, p), [format!("empty-{}", p.id())], "a page without facts has one slide");
    }
}

#[test]
fn the_agent_shapes_it() {
    let mut f = game();
    put(
        &mut f,
        DECK,
        json!({ "order": ["loop", "wake", "goal"], "slides": [
            { "id": "wake", "page": "mechanic", "title": "It wakes", "at": "bottom" }, { "id": "twist", "hide": true }, { "id": "goal", "title": "Three bells" },
            { "id": "mood", "page": "story", "title": "Mine" }, { "id": "talk-x", "page": "story", "title": "No" }, { "id": "sheet", "page": "art", "title": "Mine too" }] }),
    );
    f.insert("design/wake.lua".into(), b"function draw() gfx.rect(0, 0, 9, 9, 'brass') end".to_vec());
    assert_eq!(ids(&f, Page::Mechanic), ["loop", "controls", "resistance", "end", "wake", "goal"], "what is not named follows the slide it follows by itself");
    assert_eq!(ids(&f, Page::Story), ["cast", "quests", "talk-hut"], "the names of the Engine's slides stay theirs");
    assert_eq!(ids(&f, Page::Art).last().unwrap(), "sheet");
    let facts = Facts::of(&f);
    let (wake, goal) = (facts.slide("wake", &en).unwrap(), facts.slide("goal", &en).unwrap());
    assert!(wake.own && wake.drawn && wake.at == "bottom");
    assert_eq!((goal.title.as_str(), goal.own, facts.slide("mood", &en).unwrap().title.as_str()), ("Three bells", false, "Mine"));
}

#[test]
fn the_stamp_is_the_one_of_the_document() {
    // (docs/decks.md: made here by hand, as a server would)
    let by_hand = |parts: &[&str], drawing: &[u8]| {
        let mut n: u64 = 0xcbf2_9ce4_8422_2325;
        let bytes = parts.iter().flat_map(|p| p.bytes().chain([0])).chain(drawing.iter().copied());
        for b in bytes {
            n = (n ^ b as u64).wrapping_mul(0x100_0000_01b3);
        }
        format!("{n:016x}")
    };
    let mut f = game();
    let of = |f: &Files, id: &str| Facts::of(f).slide(id, &en).unwrap().stamp;
    assert_eq!(of(&f, "mood"), by_hand(&["Wet and still", "", "", ""], b""));
    assert_eq!(of(&f, "loop"), by_hand(&["Listen", "Walk", "Ring", "", "", ""], b""));
    assert_eq!(of(&f, "light"), by_hand(&["Low", "dusk", "", "", ""], b""));
    assert_eq!(of(&f, "quests"), by_hand(&["bell", "The bell", "Find out why it is silent", "boat", "The boat", "", "", "", ""], b""));
    assert_eq!(of(&f, "mood"), "60405ad15c38c93c", "a fixed one, for whoever writes it in another language");
    let before = (of(&f, "mood"), of(&f, "palette"));
    put(&mut f, DECK, json!({ "slides": [{ "id": "mood", "title": "Cold" }] }));
    f.insert("design/mood.lua".into(), b"x = 1".to_vec());
    assert_eq!(of(&f, "mood"), by_hand(&["Wet and still", "Cold", "", ""], b"x = 1"));
    assert_ne!(of(&f, "mood"), before.0);
    assert_eq!(of(&f, "palette"), before.1, "another slide stays what it is");
}

#[test]
fn what_the_maker_said_counts_until_the_slide_changes() {
    let mut f = game();
    let slide = |f: &Files| Facts::of(f).slide("goal", &en).unwrap();
    let mut fits = Fits::default();
    fits.say(&slide(&f), Some(true), 10);
    f.insert(FITS.into(), fits.write());
    assert_eq!(Fits::read(&f).of(&slide(&f)), Maker::Fits);
    put(&mut f, DECK, json!({ "slides": [{ "id": "goal", "title": "Another" }] }));
    assert_eq!(Fits::read(&f).of(&slide(&f)), Maker::Before);
    // two people: of each slide the last word
    let word = |id: &str, fits: bool, at: u64| Word { id: id.into(), fits, of: "x".into(), at };
    let mine = Fits { slides: vec![word("a", true, 5), word("b", false, 9)] };
    let theirs = Fits { slides: vec![word("a", false, 7), word("b", true, 3), word("c", true, 1)] };
    let both = mine.clone().with(theirs.clone());
    assert_eq!(both.slides, [word("a", false, 7), word("b", false, 9), word("c", true, 1)]);
    let mut other = theirs.with(mine).slides;
    other.sort_by(|a, b| a.id.cmp(&b.id));
    assert_eq!(other, both.slides, "whoever joins them, it is the same");
    let mut many = Fits { slides: (0..400).map(|i| word(&format!("s{i}"), true, 1000 - i as u64)).collect() };
    many.say(&slide(&f), Some(false), 2000);
    assert!(many.slides.len() == 400 && many.slides.iter().all(|w| w.id != "s399"), "the oldest goes");
}

/// The maker does not program: what is a name for a script only is on no slide, and nothing stands there in its place.
#[test]
fn no_slide_shows_a_name_for_a_program() {
    let mut f = game();
    let mut def: serde_json::Value = serde_json::from_slice(&f["game.json"]).unwrap();
    def["palette"] = json!({ "fog0": "#1a2230", "fog1": "#47607a", "hudBg": "#231d1c", "deep-water": "#1b3a5a", "bg": "#101010", "brass": "#d9a441" });
    f.insert("game.json".into(), def.to_string().into_bytes());
    put(&mut f, facts::ART, json!({ "view": "top_down", "names": [{ "colour": "fog1", "name": "Nebel über dem Moor" }, { "colour": "brass", "name": "brass_2" }], "order": ["fog0", "fog1", "deep-water"], "references": [{ "from": "example", "id": "a/tin-car", "name": "a/tin-car" }] }));
    put(&mut f, facts::MECHANIC, json!({ "controls": [{ "key": "mouse:left", "does": "ring" }, { "key": "z", "does": "walk" }, { "key": "Leertaste", "does": "jump" }] }));
    put(&mut f, facts::STORY, json!({ "characters": [{ "id": "runa", "wants": "Silence" }, { "id": "tante-ilse", "name": "tante-ilse" }], "quests": [{ "id": "bell-1", "task": "Ring it" }], "dialogues": [{ "id": "at-jetty", "who": "runa", "lines": [{ "text": "Hello." }, { "by": "nobody-2", "text": "Yes." }] }] }));
    let facts = Facts::of(&f);
    assert_eq!(facts.called, ["", "Nebel über dem Moor", "deep water", "", "", ""]);
    let mut said = vec![];
    for page in Page::ALL {
        for s in facts.slides(page, &en) {
            said.push(facts.says(&s, &en));
            let mut p = Player::show(&f, &facts, s, true);
            for i in 1..150 {
                p.seek(i as f32 * 0.2);
                said.extend(p.spots(&en).into_iter().map(|s| s.text));
            }
        }
    }
    said.sort();
    said.dedup();
    for word in said.iter().flat_map(|t| t.split_whitespace()) {
        assert!(!facts::for_a_program(word.trim_matches(['.', ',', ':', '(', ')'])), "{word} in {said:?}");
    }
    let all = said.join("\n");
    for (gone, there) in [("runa", "Silence"), ("bell-1", "Ring it"), ("mouse:", "Left mouse button"), ("jetty", "Hello."), ("top", "Leertaste")] {
        assert!(!all.contains(gone) && all.contains(there), "{gone}, {there}: {all}");
    }
    for word in ["Runa", "T-Rex", "R2D2", "Tante Ilse", "Nebel", "WASD", "Z"] {
        assert_eq!(facts::spoken(word), word);
    }
}

/// Games of all kinds: with colours that cannot be painted with, from every side, with too much of everything, and new.
fn games() -> Vec<Files> {
    let mut games = vec![game()];
    for (palette, view) in [(json!({}), "top"), (json!({ "a": "#ffffff" }), "angle"), (json!({ "a": "#000000", "b": "#ffffff" }), "isometric"), (json!({ "a": "#888888", "b": "#888888", "c": "#888889" }), "from the moon"), (serde_json::Value::Object((0..64).map(|i| (format!("c{i}"), json!(format!("#{:02x}{:02x}{:02x}", i * 4, 255 - i * 3, i * 97 % 256)))).collect()), "iso")] {
        let mut f = game();
        let mut def: serde_json::Value = serde_json::from_slice(&f["game.json"]).unwrap();
        def["palette"] = palette;
        put(&mut f, "game.json", def);
        put(&mut f, "design/art.json", json!({ "mood": "M", "view": view, "outline": if view == "top" { "None" } else { "Coloured" }, "light": "L", "never": "N", "references": (0..5).map(|i| json!({ "from": "library", "id": format!("l{i}"), "name": "R" })).collect::<Vec<_>>() }));
        put(&mut f, "design/mechanic.json", json!({ "loop": ["1", "2", "3", "4", "5"], "controls": (0..12).map(|i| json!({ "key": i.to_string(), "does": "d" })).collect::<Vec<_>>(), "lose": "L" }));
        put(&mut f, "data/story.json", json!({ "characters": (0..7).map(|i| json!({ "id": format!("p{i}") })).collect::<Vec<_>>(), "quests": (0..8).map(|i| json!({ "id": format!("q{i}"), "after": [format!("q{}", (i + 1) % 8)] })).collect::<Vec<_>>(), "dialogues": [{ "id": "d", "who": "gone", "lines": [{ "by": "nobody", "text": "…" }], "answers": [{ "text": "a", "to": "d" }] }] }));
        games.push(f);
    }
    games.push(Files::from([("game.json".to_string(), br#"{"name":"New","entry":"main.lua"}"#.to_vec())]));
    games.push(Files::new());
    let mut day = game();
    let mut def: serde_json::Value = serde_json::from_slice(&day["game.json"]).unwrap();
    def["palette"] = json!({ "sky": "#aee3f5", "cloud": "#ffffff", "sand": "#f4dfa8", "meadow": "#a5d86e", "coral": "#ff9d86", "sea": "#5cc3d6", "leaf": "#4f9d55", "wood": "#a8703f" });
    put(&mut day, "game.json", def);
    games.push(day);
    games
}

/// Pictures of all kinds: none, a bright one, a dark one with a light in it, one full of dots, a tiny and an upright one, and
/// one of a single colour.
fn pictures() -> Vec<Option<Image>> {
    let img = |w: u32, h: u32, f: &dyn Fn(u32, u32) -> [u8; 3]| Some(Image { w, h, rgba: (0..w * h).flat_map(|i| { let [r, g, b] = f(i % w, i / w); [r, g, b, 255] }).collect() });
    let house = |x: u32, y: u32, sky: [u8; 3], wall: [u8; 3]| if (200..260).contains(&x) && (90..150).contains(&y) { if (x / 6 + y / 5) % 3 == 0 { [20, 20, 30] } else { wall } } else { sky };
    vec![
        None,
        img(384, 216, &|x, y| house(x, y, [240, 246, 255], [255, 210, 120])),
        img(640, 360, &|x, y| house(x, y, [8, 10, 16], [255, 220, 130])),
        img(320, 180, &|x, y| if (x * 7 + y * 13) % 5 < 2 { [255, 255, 255] } else { [(x % 256) as u8, (y % 256) as u8, 200] }),
        img(64, 36, &|x, y| [(x * 4) as u8, (y * 7) as u8, 90]),
        img(180, 320, &|x, y| house(x + 120, y, [90, 160, 90], [230, 60, 50])),
        img(1024, 512, &|_, _| [255; 3]),
    ]
}

/// Every slide of each of those games, with one of the pictures or none.
fn shown(mut f: impl FnMut(&str, Player)) {
    let pictures = pictures();
    for (g, files) in games().iter().enumerate() {
        let facts = Facts::of(files);
        // (each picture with the first game, the others with none and one more)
        let some: Vec<usize> = if g == 0 { (0..pictures.len()).collect() } else { vec![0, 1 + g % (pictures.len() - 1)] };
        for s in Page::ALL.into_iter().flat_map(|p| facts.slides(p, &en)) {
            for k in &some {
                let mut p = Player::show(files, &facts, s.clone(), true);
                p.back(pictures[*k].clone());
                f(&format!("{} in game {g} with picture {k}", s.id), p);
            }
        }
    }
}

/// Every slide, painted at several moments and sizes: none of them stops, and each picture is whole.
#[test]
fn every_slide_can_be_painted() {
    shown(|what, mut p| {
        for (k, (w, h)) in [(320, 180), (480, 270), (377, 211), (321, 181), (16, 9)].into_iter().enumerate() {
            p.seek(k as f32 * 2.9 + 0.4);
            assert!(p.run(0.016, w, h));
            let (px, pw, ph) = p.picture();
            assert_eq!((px.len(), pw, ph), ((w * h * 4) as usize, w, h), "{what}");
            for spot in p.spots(&en) {
                assert!(spot.w > 0 && spot.h > 0 && !spot.text.is_empty(), "{what}: {spot:?}");
                assert!(spot.x >= -2 && spot.x + spot.w <= 322 && spot.y >= 0 && spot.y + spot.h <= 181, "{what} leaves the slide: {spot:?}");
            }
        }
    });
}

/// 4.5 to 1 at least, on every slide, in any palette, over any picture, at any moment.
#[test]
fn every_word_can_be_read() {
    let mut worst = vec![];
    shown(|what, mut p| {
        for t in [0.4, 2.0, 4.6, 7.7, 11.0] {
            p.seek(t);
            p.run(0.016, 320, 180);
            for (at, colour, _) in grounds(&p.spots(&en)) {
                let (px, w, h) = p.picture();
                let k = (bright(hex_of(&colour)) + 0.05) / (lightest(px, (w, h), at) + 0.05);
                if k < READS {
                    worst.push(format!("{k:.2} {what} at {t}: {at:?}"));
                }
            }
        }
    });
    worst.sort();
    assert!(worst.is_empty(), "{} words are hard to read, the worst: {:#?}", worst.len(), &worst[..worst.len().min(12)]);
}

/// A game's picture on the mood slide keeps its edges as far as whole pixels allow.
#[test]
fn a_games_picture_lies_on_the_slide() {
    use crate::look::{Scale, near, whole};
    assert_eq!(whole((320, 180), (320, 180)), (Scale { k: 1, less: 1 }, 0.0));
    assert_eq!(whole((192, 108), (384, 216)), (Scale { k: 2, less: 1 }, 0.0));
    assert_eq!(whole((960, 540), (320, 180)), (Scale { k: 1, less: 3 }, 0.0));
    let (one, off) = whole((320, 180), (343, 193));
    assert!(one == Scale { k: 1, less: 1 } && off < 0.08, "a slide a little wider than the game does not show a quarter of it");
    for size in [(64, 36), (160, 90), (320, 180), (180, 320), (384, 216), (640, 360), (1024, 512)] {
        let k = near(size, (480, 270)).k;
        assert!(size.0 * k >= 480 && size.1 * k >= 270, "a part of a picture fills the slide: {size:?}");
    }
    let f = game();
    let facts = Facts::of(&f);
    let mut p = Player::open(&f, &facts, "mood", true, &en).unwrap();
    // (red with a white column at its left edge)
    let rgba = (0..320 * 180).flat_map(|i| if i % 320 == 0 { [255; 4] } else { [255, 0, 0, 255] }).collect();
    p.back(Some(Image { w: 320, h: 180, rgba }));
    p.run(0.016, 343, 193);
    let at = |x: usize| p.picture().0[(20 * 343 + x) * 4..][..3].to_vec();
    assert_eq!((at(11), at(12)), (vec![255; 3], vec![255, 0, 0]));
    assert!(at(9)[0] < 220 && at(9)[0] > 90 && at(2)[0] < at(9)[0], "beside it the picture goes on and gets dark: {:?} {:?}", at(9), at(2));
}

/// What a slide shows of the game's picture: always the same place of the same one, each slide another, and all of a clip.
#[test]
fn every_slide_has_its_own_part_of_the_picture() {
    let f = game();
    let facts = Facts::of(&f);
    let img = pictures().remove(3).unwrap();
    let open = |id: &str, t: f32, pictures: &[&Image]| {
        let mut p = Player::open(&f, &facts, id, true, &en).unwrap();
        pictures.iter().for_each(|i| p.back(Some((*i).clone())));
        p.seek(t);
        p.run(0.016, 320, 180);
        (p.picture().0.to_vec(), p.cut())
    };
    let ids = ["mood", "palette", "view", "light", "outline", "never", "goal", "loop", "controls", "resistance", "twist", "end"];
    let all: Vec<Vec<u8>> = ids.iter().map(|id| open(id, 4.0, &[&img]).0).collect();
    for (i, a) in all.iter().enumerate() {
        assert_eq!(*a, open(ids[i], 4.0, &[&img]).0, "{} is the same again", ids[i]);
        for (j, b) in all.iter().enumerate().skip(i + 1) {
            let same = a.chunks(4).zip(b.chunks(4)).filter(|(a, b)| a == b).count();
            assert!(same < 320 * 180 * 3 / 4, "{} and {} are one picture", ids[i], ids[j]);
        }
    }
    assert_ne!(open("loop", 1.0, &[&img]).0, open("loop", 5.0, &[&img]).0, "each step has its place");
    // a clip: all of it, and each step another cut
    let mut next = img.clone();
    next.rgba[0] ^= 1;
    let corner = |id: &str, of: &[&Image]| open(id, 4.0, of).0[(170 * 320 + 310) * 4..][..3].to_vec();
    assert_eq!(corner("goal", &[&next, &img]), img.rgba[(170 * 320 + 310) * 4..][..3]);
    assert_eq!([1.0, 5.0, 9.0, 13.0].map(|t| open("loop", t, &[]).1), [Some(0), Some(1), Some(2), Some(0)]);
    assert_eq!((open("goal", 1.0, &[]).1, open("view", 1.0, &[]).1), (Some(0), None));
}

/// A game that names two colours: the slide counts and shows the main ones of its picture too, and only the one that has
/// its turn stays in colour.
#[test]
fn the_palette_is_seen_in_the_picture() {
    let mut f = game();
    let mut def: serde_json::Value = serde_json::from_slice(&f["game.json"]).unwrap();
    def["palette"] = json!({ "ink": "#0a0a10", "sun": "#ffe6a8" });
    put(&mut f, "game.json", def);
    // six fields of colour beside each other
    const FIELDS: [[u8; 3]; 6] = [[10, 10, 16], [200, 40, 40], [40, 160, 60], [40, 80, 200], [255, 230, 168], [230, 120, 210]];
    let rgba = (0..320 * 180).flat_map(|i| { let [r, g, b] = FIELDS[i % 320 * 6 / 320]; [r, g, b, 255] }).collect();
    let facts = Facts::of(&f);
    let mut p = Player::open(&f, &facts, "palette", true, &en).unwrap();
    let title = |p: &Player| p.spots(&en).into_iter().find(|s| s.role == "title").unwrap().text;
    assert_eq!(title(&p), "Two colours");
    p.back(Some(Image { w: 320, h: 180, rgba }));
    let mut turns = vec![];
    for i in 0..6 {
        p.seek(i as f32 * 2.4 + 1.5);
        p.run(0.016, 320, 180);
        let at = |x: usize| &p.picture().0[(100 * 320 + x) * 4..][..3];
        turns.push((0..6).filter(|k| *at(k * 320 / 6 + 20) == FIELDS[*k]).collect::<Vec<_>>());
    }
    assert_eq!(title(&p), "Six colours");
    assert_eq!(turns[..2], [vec![0], vec![4]], "the game's own come first");
    turns.sort();
    assert_eq!(turns, (0..6).map(|k| vec![k]).collect::<Vec<_>>());
}

/// A slide with larger pixels comes in over the one before, which stays as large on the screen as it was.
#[test]
fn the_slide_before_keeps_its_place() {
    let f = game();
    let facts = Facts::of(&f);
    let mut was = Player::open(&f, &facts, "mood", true, &en).unwrap();
    was.back(Some(Image { w: 480, h: 270, rgba: (0..480 * 270).flat_map(|i| if i % 480 < 24 { [255; 4] } else { [255, 0, 0, 255] }).collect() }));
    was.run(0.016, 480, 270);
    let before = was.picture().0.to_vec();
    let mut p = Player::open(&f, &facts, "palette", true, &en).unwrap().after(was);
    p.run(0.001, 320, 180);
    let same = (0..180).flat_map(|y| (0..320).map(move |x| (x, y))).filter(|(x, y)| p.picture().0[(y * 320 + x) * 4..][..3] == before[(y * 270 / 180 * 480 + x * 480 / 320) * 4..][..3]);
    assert!(same.count() > 320 * 180 * 9 / 10);
}

/// The one drawing docs/lua.md shows an agent: it runs, fills a large window, and takes little time.
#[test]
fn the_guides_example_runs() {
    let md = include_str!("../../../docs/lua.md");
    let part = md.split("\n## Slides").nth(1).unwrap().split("\n## ").next().unwrap();
    let lua = part.split("```lua\n").nth(1).unwrap().split("```").next().unwrap();
    let mut f = game();
    let mut def: serde_json::Value = serde_json::from_slice(&f["game.json"]).unwrap();
    def["palette"] = json!({ "night": "#1a2230", "mist": "#47607a", "brass": "#d9a441" });
    put(&mut f, "game.json", def);
    put(&mut f, DECK, json!({ "slides": [{ "id": "ring", "page": "mechanic", "title": "One stroke, and the fog gives way", "at": "top" }] }));
    f.insert("design/ring.lua".into(), lua.as_bytes().to_vec());
    // (the game's own scripts it speaks of)
    for (name, draws) in [("moor", "function M.draw(w, h) gfx.rect(0, 0, w, h, 'night') end"), ("bell", "function M.draw(x, y, swing) gfx.rect(x - 5 + swing, y, 11, 18, 'brass') end")] {
        f.insert(format!("scripts/{name}.lua"), format!("local M = {{}} {draws} return M").into_bytes());
    }
    let said = Living::trial(&f, "ring", 8.0).unwrap();
    // (a build without optimisation may be slow)
    assert!(said.iter().all(|s| s.contains(" ms here")), "{said:?}");
    assert!(Facts::of(&f).slide("ring", &en).unwrap().drawn);
}

#[test]
fn one_slide_dithers_into_the_next() {
    let f = game();
    let facts = Facts::of(&f);
    let open = |id: &str| Player::open(&f, &facts, id, true, &en).unwrap();
    let mut a = open("goal");
    a.run(0.02, 320, 180);
    let was = a.picture().0.to_vec();
    let mut b = open("palette").after(a);
    b.back(pictures().remove(3));
    let same = |b: &Player| b.picture().0.chunks(4).zip(was.chunks(4)).filter(|(x, y)| x == y).count() as f32 / (320.0 * 180.0);
    b.run(0.02, 320, 180);
    assert!(same(&b) > 0.9, "it begins as the old one: {}", same(&b));
    for _ in 0..40 {
        b.run(0.02, 320, 180);
    }
    assert!(b.arrived() == 1.0 && same(&b) < 0.7, "and ends as the new one");
    assert!(!b.run(0.0, 320, 180), "held, there is nothing new");
}

#[test]
fn a_dialogue_is_played_and_answered() {
    let f = game();
    let mut p = Player::open(&f, &Facts::of(&f), "talk-hut", true, &en).unwrap();
    let said = |p: &Player| p.spots(&en).into_iter().filter(|s| s.role == "line").map(|s| s.text).next().unwrap_or_default();
    p.seek(0.8);
    assert_eq!(said(&p), "Fog again.");
    assert!(p.spots(&en).iter().all(|s| s.role != "answer"), "answers come with the last line");
    p.seek(5.0);
    assert_eq!(said(&p), "I hear it.");
    assert_eq!(p.spots(&en).iter().filter(|s| s.role == "answer").map(|s| s.text.as_str()).collect::<Vec<_>>(), ["And then?", "Bye."]);
    p.press(7);
    p.press(0);
    p.seek(5.4);
    assert_eq!(said(&p), "Then nothing.");
}

fn drawn_by(code: &str) -> Files {
    let mut f = game();
    put(&mut f, DECK, json!({ "slides": [{ "id": "mine", "page": "mechanic", "title": "Mine" }] }));
    f.insert("design/mine.lua".into(), code.as_bytes().to_vec());
    f
}

#[test]
fn an_agents_drawing_runs_and_shows() {
    let f = drawn_by("local t = 0 function update(dt) t = t + 1 end function draw() assert(game.width == 320 and game.height == 180) gfx.rect(-80, -45, 480, 270, 'moss') gfx.pixel(t, 90, 'brass') end");
    let facts = Facts::of(&f);
    let mut p = Player::open(&f, &facts, "mine", true, &en).unwrap();
    assert!(p.stopped.is_none(), "{:?}", p.stopped);
    p.run(0.05, 480, 270);
    let (px, w, _) = p.picture();
    let at = |x: i32, y: i32| &px[((y * w + x) * 4) as usize..][..3];
    assert_eq!(at(479, 269), [0x4f, 0x6b, 0x4a], "what lies past the slide's edges is seen in a larger window");
    // before the maker pressed Play none of it runs
    let p = Player::open(&f, &facts, "mine", false, &en).unwrap();
    assert!(p.stopped.is_none() && !p.spots(&en).is_empty());
}

#[test]
fn a_drawing_cannot_hold_up_the_window() {
    let began = std::time::Instant::now();
    for (code, why) in [
        ("function draw() while true do end end", "design/mine.lua"),
        ("while true do end", "design/mine.lua"),
        ("function update() error('no') end", "no"),
        ("function draw( end", "design/mine.lua:1"),
        ("local t = {} function update() for i = 1, 1e9 do t[i] = ('x'):rep(9999) .. i end end", ""),
        ("os.execute('true')", "os"),
        ("io.open('/etc/passwd')", "io"),
    ] {
        let f = drawn_by(code);
        let mut p = Player::open(&f, &Facts::of(&f), "mine", true, &en).unwrap();
        for _ in 0..4 {
            p.run(0.05, 320, 180);
        }
        let e = p.stopped.clone().unwrap_or_else(|| panic!("nothing stopped: {code}"));
        assert!(e.contains(why) && !e.contains("scripts/design"), "{code}: {e}");
        assert_eq!(p.picture().0.len(), 320 * 180 * 4, "and there is a picture all the same");
    }
    assert!(began.elapsed().as_secs() < 60, "{:?}", began.elapsed());
}

#[test]
fn a_drawing_is_tried_before_it_is_written() {
    let part = |code: &str| Living::trial(&drawn_by(code), "mine", 0.2);
    assert_eq!(part("function draw() gfx.rect(-80, -45, 480, 270, 'moss') end"), Ok(vec![]));
    assert!(part("function draw() gfx.rect(0, 0, 320, 180, 'moss') end").unwrap().join(" ").contains("400"), "its edges are seen");
    assert!(part("function draw() gfx.nothing() end").is_err());
}

#[test]
fn a_strangers_file_is_read_with_its_limits() {
    let mut f = game();
    put(&mut f, DECK, json!({ "order": (0..500).map(|i| format!("s{i}")).collect::<Vec<_>>(), "more": 1, "slides": (0..500).map(|i| json!({ "id": format!("s{i}"), "page": "art", "title": "x".repeat(500), "at": "nowhere", "evil": "<script>" })).collect::<Vec<_>>() }));
    f.insert("design/s1.lua".into(), vec![b' '; DRAWING + 1]);
    f.insert("design/../x.lua".into(), b"x".to_vec());
    let facts = Facts::of(&f);
    let s = facts.slides(Page::Art, &en);
    assert_eq!(s.len(), SLIDES + 7);
    assert!(s.iter().all(|s| s.title.chars().count() <= 300 && !s.drawn));
    assert!(!facts.wrong.is_empty());
    put(&mut f, FITS, json!({ "slides": [{ "id": "mood", "fits": "yes", "at": -4 }, 7, null] }));
    assert_eq!(Facts::of(&f).slides(Page::Art, &en).len(), SLIDES + 7);
    f.insert(DECK.into(), b"[[[[[[".to_vec());
    assert_eq!(ids(&f, Page::Art).len(), 7);
}

/// Whoever shows slides in another language finds every word of ours in `WORDS`.
#[test]
fn the_words_are_all_listed() {
    let body = include_str!("lib.rs").split("pub type Tr").nth(1).unwrap().to_string() + include_str!("keys.rs");
    let mut seen = std::cell::RefCell::new(std::collections::BTreeSet::new());
    let note = |s: &str| {
        seen.borrow_mut().insert(s.to_string());
        s.to_string()
    };
    for f in [game(), Files::new()] {
        let facts = Facts::of(&f);
        for s in Page::ALL.into_iter().flat_map(|p| facts.slides(p, &note)) {
            facts.says(&s, &note);
        }
    }
    for part in body.split("tr(\"").skip(1) {
        seen.get_mut().insert(part.split('"').next().unwrap().to_string());
    }
    for s in seen.get_mut().iter() {
        assert!(WORDS.contains(&s.as_str()), "{s:?} is not in WORDS");
    }
    assert!(WORDS.iter().all(|w| body.contains(&format!("{w:?}"))), "and nothing stands there that no slide says");
}

/// A game whose slides say nothing of the keys shows what game.json says each of them does; the maker's word on the
/// slide holds in every language.
#[test]
fn the_keys_named_in_game_json_make_the_slide() {
    let mut f = game();
    let mut def: serde_json::Value = serde_json::from_slice(&f["game.json"]).unwrap();
    def["controls"] = json!({ "action": { "en": "Jump", "de": "Springen" }, "key:q": "Throw", "pad2:a": "Join" });
    f.insert("game.json".into(), def.to_string().into_bytes());
    let mut m: serde_json::Value = serde_json::from_slice(&f[facts::MECHANIC]).unwrap();
    m.as_object_mut().unwrap().remove("controls");
    put(&mut f, facts::MECHANIC, m);
    let facts = Facts::of(&f);
    let s = facts.slides(Page::Mechanic, &en).into_iter().find(|s| s.id == "controls").expect("a slide of the controls");
    let Show::Controls(lines) = &s.show else { panic!("{:?}", s.show) };
    let said: Vec<_> = lines.iter().map(|l| (l.key.as_str(), l.does.as_str(), l.caps.len())).collect();
    assert_eq!(said, [("Space", "Jump", 1), ("Q", "Throw", 1)]);
    assert_eq!(facts.named.1[0].does, "Jump");
}
