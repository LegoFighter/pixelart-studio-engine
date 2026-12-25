//! The three pages as a maker uses them, against the test's own server and folders (builds.rs): the agent writes and
//! the slides follow, the maker clicks through, says what fits, marks a place, and takes a change back.

use crate::app::{Editor, View};
use crate::builds::tests::{Fake, Harness, app, until, world};
use crate::mcp::{Answer, Ask, Out, answer};
use egui::Key;
use egui_kittest::kittest::{NodeT, Queryable};
use pxs_deck::facts::{ART, MECHANIC, STORY};
use pxs_deck::{DECK, FITS, Maker, Page};
use serde_json::{Value, json};

/// The app with "Moon" open on a page, and what the agent has written there.
fn on(f: &Fake, view: View, parts: &[(&str, Value)]) -> Harness {
    let mut h = app(f);
    h.state_mut().view = view;
    for (part, with) in parts {
        agent(&mut h, part, with.clone(), false).unwrap();
    }
    until(&mut h, "it is saved", |e| e.work.dirty.is_empty() && !e.work.saving);
    h.run_steps(3);
    h
}

fn look() -> Vec<(&'static str, Value)> {
    vec![("art", json!({ "mood": "Damp and quiet.", "view": "side", "never": "Pure black", "palette": ["fog0 #1a2230 deep mist", "moss #4f6b4a", "brass #d9a441"] }))]
}

fn file(e: &Editor, path: &str) -> Value {
    e.work.files.get(path).map(|d| serde_json::from_slice(d).unwrap()).unwrap_or_default()
}

/// What the MCP answers the agent.
fn asked(h: &mut Harness, ask: Ask) -> Result<String, String> {
    match answer(h.state_mut(), ask)? {
        Answer::Said(out) => Ok(out.iter().map(|o| if let Out::Text(t) = o { t.as_str() } else { "" }).collect()),
        _ => panic!("no words"),
    }
}

fn agent(h: &mut Harness, part: &str, with: Value, replace: bool) -> Result<String, String> {
    asked(h, Ask::Design { part: part.into(), with: Some(with), replace })
}

fn game(h: &mut Harness) -> Value {
    serde_json::from_str(&asked(h, Ask::Game).unwrap()).unwrap()
}

fn shown(h: &Harness, words: &str) -> bool {
    h.query_all_by_label_contains(words).next().is_some()
}

fn click(h: &mut Harness, label: &str) {
    h.get_by_label(label).click_accesskit();
    h.run_steps(3);
}

fn press(h: &mut Harness, key: Key) {
    h.key_press(key);
    h.run_steps(3);
}

fn open(h: &Harness, page: Page) -> String {
    h.state().decks.current(page).map(|s| s.id.clone()).unwrap_or_default()
}

fn sent(h: &Harness, c: egui::ViewportCommand) -> bool {
    h.output().viewport_output.values().any(|v| v.commands.contains(&c))
}

// The agent writes: the page opens the slide that changed, with a mark on what is new, and the maker can take the whole
// change back. The agent hears that.
#[test]
fn the_agent_writes_and_the_maker_takes_it_back() {
    let f = world();
    let mut h = on(&f, View::ArtDirection, &look());
    assert_eq!(h.state().decks.slides(Page::Art).iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["mood", "palette", "view", "never"]);
    let before = h.state().work.files.clone();
    let said = agent(&mut h, "art", json!({ "never": "Pure black, sunshine", "palette": ["moss #5f7b4a"] }), false).unwrap();
    assert!(said.starts_with("Written, and shown on the slides: never, palette/moss."), "{said}");
    // (said at once; a save that was on its way says its own word over it a moment later)
    assert_eq!(h.state().status, "");
    h.run_steps(1);
    assert_eq!(open(&h, Page::Art), "palette", "the first slide that changed is open");
    assert!(shown(&h, "Slide 4 of 4") && shown(&h, "sunshine (changed)"), "nothing says which slides are new");
    // (looked at for a second: it is no news any more, and stays none after a restart)
    until(&mut h, "it was looked at", |e| e.decks.slides(Page::Art).len() == 4 && std::fs::read_to_string(crate::app::data_dir().join("decks.json")).is_ok_and(|t| t.contains(&e.decks.slides(Page::Art)[1].stamp)));
    click(&mut h, "Undo");
    let (now, e) = (h.state().work.files.clone(), h.state());
    assert_eq!((&now[ART], file(e, "game.json")["palette"].clone()), (&before[ART], json!({ "fog0": "#1a2230", "moss": "#4f6b4a", "brass": "#d9a441" })));
    assert_eq!(game(&mut h)["maker_looks_at"]["taken_back"], json!(["palette", "never"]));
    until(&mut h, "it is saved", |e| e.work.dirty.is_empty() && !e.work.saving);
    // (a drawing goes away again with it, and a new change has a new word)
    agent(&mut h, "deck", json!({ "slides": [{ "id": "mist", "page": "art", "title": "Mist", "lua": "function draw() gfx.clear('moss') end" }] }), false).unwrap();
    h.run_steps(2);
    assert_eq!((open(&h, Page::Art).as_str(), h.state().work.files.contains_key("design/mist.lua")), ("mist", true));
    assert!(game(&mut h)["maker_looks_at"].get("taken_back").is_none());
    click(&mut h, "Undo");
    assert!(!h.state().work.files.contains_key("design/mist.lua") && open(&h, Page::Art) != "mist");
    until(&mut h, "it is gone in the cloud save", |e| e.work.dirty.is_empty() && e.work.delete.is_empty() && !e.work.saving);
    assert!(!f.w.lock().unwrap().files.contains_key(&("moon".into(), "design/mist.lua".into())));
}

// Taken back while its save is still on the way: it goes out of the cloud save all the same.
#[test]
fn what_is_taken_back_at_once_is_gone_in_the_cloud_too() {
    let f = world();
    let mut h = on(&f, View::ArtDirection, &look());
    agent(&mut h, "deck", json!({ "slides": [{ "id": "mist", "page": "art", "title": "Mist", "lua": "function draw() end" }] }), false).unwrap();
    assert!(h.state().work.saving);
    h.state_mut().take_back();
    until(&mut h, "it is saved", |e| e.work.dirty.is_empty() && e.work.delete.is_empty() && !e.work.saving);
    assert!(!f.w.lock().unwrap().files.contains_key(&("moon".into(), "design/mist.lua".into())));
}

// Keys, wheel, a press on the slide and the marks at the foot go through the slides; F fills the screen, Esc leaves it.
#[test]
fn one_goes_through_the_slides() {
    let f = world();
    let mut h = on(&f, View::ArtDirection, &look());
    press(&mut h, Key::Home);
    assert_eq!(open(&h, Page::Art), "mood");
    for (key, id) in [(Key::ArrowRight, "palette"), (Key::ArrowDown, "view"), (Key::End, "never"), (Key::ArrowRight, "never"), (Key::ArrowLeft, "view"), (Key::Home, "mood"), (Key::ArrowUp, "mood")] {
        press(&mut h, key);
        assert_eq!(open(&h, Page::Art), id, "{key:?}");
    }
    let slide = h.get_by_label_contains("Slide 1 of 4. ").rect().center();
    h.hover_at(slide);
    h.run_steps(2);
    let wheel = |h: &mut Harness, y: f32| {
        h.event(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: egui::vec2(0.0, y), phase: egui::TouchPhase::Move, modifiers: Default::default(), source: egui::MouseWheelSource::Wheel });
        h.run_steps(2);
    };
    wheel(&mut h, -1.0);
    assert_eq!(open(&h, Page::Art), "palette");
    wheel(&mut h, 1.0);
    assert_eq!(open(&h, Page::Art), "mood");
    h.get_by_label_contains("Slide 1 of 4. ").click();
    h.run_steps(3);
    assert_eq!(open(&h, Page::Art), "palette", "a press on the slide goes on");
    h.get_by_label_contains("Slide 3 of 4: ").click_accesskit();
    h.run_steps(3);
    assert_eq!(open(&h, Page::Art), "view");
    press(&mut h, Key::F);
    assert!(h.state().decks.full && h.query_by_label("Core Mechanic").is_none(), "there is more than the slide on the screen");
    press(&mut h, Key::ArrowRight);
    assert_eq!(open(&h, Page::Art), "never");
    press(&mut h, Key::Escape);
    assert!(!h.state().decks.full && h.query_by_label("Core Mechanic").is_some());
    // (nobody fills in anything here)
    let fields = h.root().children_recursive().filter(|n| n.accesskit_node().raw_bounds().is_some_and(|b| b.x0 > 230.0) && matches!(n.accesskit_node().role(), egui::accesskit::Role::TextInput | egui::accesskit::Role::MultilineTextInput)).count();
    assert_eq!(fields, 0);
}

// "Fits" and "Not yet" are kept with the game at once; the agent reads them, and what fits it changes only when it says
// that the maker asked.
#[test]
fn the_maker_says_what_fits() {
    let f = world();
    let mut h = on(&f, View::ArtDirection, &look());
    press(&mut h, Key::Home);
    click(&mut h, "Fits");
    press(&mut h, Key::End);
    click(&mut h, "Not yet");
    assert!(shown(&h, "Tell your AI what does not fit yet."));
    until(&mut h, "it is in the cloud save", |e| e.work.dirty.is_empty() && !e.work.saving);
    assert!(f.w.lock().unwrap().files.contains_key(&("moon".to_string(), FITS.to_string())));
    let g = game(&mut h);
    assert_eq!((&g["slides"], &g["maker_looks_at"]["slide"], &g["maker_looks_at"]["page"]), (&json!({ "fits": ["mood"], "not_yet": ["never"] }), &json!("never"), &json!("Art Direction")));
    let no = agent(&mut h, "art", json!({ "mood": "Loud.", "never": "Rain" }), false).unwrap_err();
    assert!(no.contains("Nothing was written") && no.contains("(mood)"), "{no}");
    assert_eq!(file(h.state(), ART)["never"], "Pure black");
    agent(&mut h, "art", json!({ "never": "Rain" }), false).unwrap();
    // (by no other way either: `write` leaves the pages' files alone, and a game.json written whole)
    agent(&mut h, "mechanic", json!({ "idea": { "goal": "Ring all bells.", "action": "Listen." } }), false).unwrap();
    h.state_mut().view = View::CoreMechanic;
    h.run_steps(3);
    click(&mut h, "Fits");
    let mut whole = file(h.state(), "game.json");
    whole["idea"] = json!({ "goal": "Collect coins.", "action": "Run." });
    let write = |path: &str, text: String| Ask::Write { path: path.into(), text };
    assert!(asked(&mut h, write("game.json", whole.to_string())).unwrap_err().contains("(goal)"));
    whole.as_object_mut().unwrap().remove("idea");
    assert!(asked(&mut h, write("game.json", whole.to_string())).unwrap().contains("The idea card stays as it stood"));
    assert_eq!(file(h.state(), "game.json")["idea"]["goal"], "Ring all bells.");
    for path in [ART, MECHANIC, STORY, DECK, FITS] {
        assert!(asked(&mut h, write(path, "{}".into())).unwrap_err().contains("write it with design"), "{path}");
    }
    // with their yes it goes, and the slide waits for a new word
    agent(&mut h, "art", json!({ "mood": "Loud." }), true).unwrap();
    h.run_steps(2);
    let mood = h.state().decks.slides(Page::Art)[0].clone();
    assert_eq!(h.state().decks.facts.fits.of(&mood), Maker::Before);
    // (the same word once more takes it back)
    h.state_mut().view = View::ArtDirection;
    press(&mut h, Key::Home);
    click(&mut h, "Fits");
    assert_eq!(h.state().decks.facts.fits.of(&mood), Maker::Fits);
    click(&mut h, "Fits");
    assert_eq!(h.state().decks.facts.fits.of(&mood), Maker::Nothing);
}

// A place marked on a slide is told to the agent with what is there, until the slide is another.
#[test]
fn a_place_on_a_slide_is_marked() {
    let f = world();
    let mut h = on(&f, View::ArtDirection, &look());
    press(&mut h, Key::Home);
    h.state_mut().show.paused = true;
    click(&mut h, "Mark a place");
    let r = h.get_by_label_contains("Slide 1 of 4. ").rect();
    for (x, y) in [(0.5, 0.3), (0.2, 0.9)] {
        h.drag_at(r.lerp_inside(egui::vec2(x, y)));
        h.drop_at(r.lerp_inside(egui::vec2(x, y)));
        h.run_steps(3);
    }
    assert_eq!((h.state().decks.marks.len(), open(&h, Page::Art).as_str()), (2, "mood"), "marking goes to no other slide");
    let marked = game(&mut h)["maker_looks_at"]["marked"].clone();
    assert!(marked[0].as_str().unwrap().starts_with("#1 on mood at 1"), "{marked}");
    assert!(shown(&h, "Tell your AI what you mean by the mark"));
    click(&mut h, "Take mark 1 out");
    assert_eq!(h.state().decks.marks.len(), 1);
    agent(&mut h, "art", json!({ "mood": "Loud." }), false).unwrap();
    h.run_steps(2);
    assert!(h.state().decks.marks.is_empty(), "a mark on a slide that is no more");
}

// An agent's drawing runs in the page once the game may run at all; one that stops leaves the Engine's picture, and
// the agent is told why.
#[test]
fn a_drawing_waits_for_play_and_a_broken_one_is_told() {
    let f = world();
    let mut h = on(&f, View::CoreMechanic, &[("mechanic", json!({ "idea": { "goal": "Ring." }, "win": "All ring." }))]);
    let lua = |l: &str| json!({ "slides": [{ "id": "goal", "lua": l }] });
    agent(&mut h, "deck", lua("function draw() gfx.clear('#203040') end"), false).unwrap();
    h.run_steps(4);
    assert!(h.state().decks.shown_by_lua(), "the drawing does not run");
    agent(&mut h, "deck", lua("function draw() nothing.here() end"), false).unwrap();
    h.run_steps(4);
    assert!(!h.state().decks.shown_by_lua() && shown(&h, "The picture of this slide does not run."));
    assert!(game(&mut h)["maker_looks_at"]["drawing_stopped"].as_str().unwrap().contains("nothing"));
    // a game out of a file: nothing of its Lua runs before Play, the slides' neither
    agent(&mut h, "deck", lua("function draw() gfx.clear('#203040') end"), false).unwrap();
    let path = f.dir.join("Moon.pxge");
    h.state_mut().save_to_file(path.clone());
    until(&mut h, "the file is written", |e| !e.files.writing && e.files.to.is_none() && e.file.is_some());
    let mut game = pxs_pxge::read_file(&path).unwrap();
    game.files.insert("design/goal.lua".into(), b"function draw() gfx.clear('#ff0000') end".to_vec());
    pxs_pxge::write_file(&path, &pxs_pxge::write(&game).unwrap()).unwrap();
    h.state_mut().open_file(path);
    until(&mut h, "the file is open", |e| e.file.as_ref().is_some_and(|f| f.opened) && e.work.loaded && e.missing_sheets() == 0);
    h.state_mut().view = View::CoreMechanic;
    h.run_steps(4);
    assert!(h.state().waits_for_play() && !h.state().decks.shown_by_lua(), "a stranger's Lua ran");
    assert!(shown(&h, "You see it once you have pressed Play."));
    h.state_mut().press_play();
    h.run_steps(4);
    assert!(!h.state().waits_for_play() && h.state().decks.shown_by_lua());
}

// Every slide without a drawing is made of the picture the title page has of the game.
#[test]
fn every_slide_shows_the_game() {
    let f = world();
    let mut h = on(&f, View::CoreMechanic, &[("mechanic", json!({ "idea": { "goal": "Ring." }, "win": "All ring.", "loop": ["Listen", "Ring"] }))]);
    h.state_mut().show.clear();
    h.state_mut().show.stand(crate::clip::Still { w: 320, h: 180, px: vec![0xff0000; 320 * 180] });
    press(&mut h, Key::Home);
    for id in ["goal", "loop", "end"] {
        assert_eq!(open(&h, Page::Mechanic), id);
        h.run_steps(60);
        let red = h.state().decks.pixel_shown(300, 60);
        assert!(red[0] > 200 && red[1] < 40, "{id}: {red:?}");
        press(&mut h, Key::ArrowRight);
    }
}

// The dialogue plays on its slide, line by line, and its answers are there to press.
#[test]
fn a_dialogue_plays_on_its_slide() {
    let f = world();
    let story = json!({
        "characters": [{ "id": "runa", "name": "Runa" }],
        "dialogues": [{ "id": "jetty", "who": "runa", "lines": [{ "text": "The bell is silent." }], "answers": [{ "text": "I will look.", "to": "lamp" }, { "text": "Later." }] }, { "id": "lamp", "who": "runa", "lines": [{ "text": "Take the lamp." }] }],
    });
    let mut h = on(&f, View::Story, &[("story", story)]);
    let at = h.state().decks.slides(Page::Story).iter().position(|s| s.id == "talk-jetty").unwrap() + 1;
    let n = h.state().decks.slides(Page::Story).len();
    h.get_by_label_contains(&format!("Slide {at} of {n}: ")).click_accesskit();
    let before = h.state().work.files.clone();
    for _ in 0..900 {
        if h.query_by_label("I will look.").is_some() {
            break;
        }
        h.step();
    }
    h.get_by_label("I will look.").click_accesskit();
    for _ in 0..30 {
        h.step();
    }
    assert!(h.query_by_label("I will look.").is_none(), "the answer was not taken");
    assert_eq!((h.state().work.files == before, open(&h, Page::Story).as_str()), (true, "talk-jetty"));
}

// A page that says nothing yet shows one slide, with nothing to say of it, and makes no file.
#[test]
fn an_empty_page_is_one_slide() {
    let f = world();
    let mut h = app(&f);
    for (view, page, words) in [(View::ArtDirection, Page::Art, "How your game looks"), (View::CoreMechanic, Page::Mechanic, "What you do in your game"), (View::Story, Page::Story, "Who lives in your game")] {
        h.state_mut().view = view;
        h.run_steps(3);
        assert_eq!(h.state().decks.slides(page).len(), 1);
        assert!(shown(&h, words) && h.query_by_label("Fits").is_none(), "{words}");
        // (the way to an AI stands once, and not twice)
        assert_eq!(h.query_all_by_label("Connect your AI").count(), 1, "{words}");
    }
    assert!(!h.state().work.files.keys().any(|p| p.starts_with("design/")), "a file for an empty page");
}

// A word is not lost when the maker goes to another game, or closes the window, in the same moment.
#[test]
fn a_word_is_saved_on_the_way_out() {
    let kept = |f: &Fake| f.w.lock().unwrap().files.contains_key(&("moon".to_string(), FITS.to_string()));
    let f = world();
    let mut h = on(&f, View::ArtDirection, &look());
    let slide = h.state().decks.current(Page::Art).unwrap().clone();
    h.state_mut().say(&slide, true);
    h.state_mut().open_project("sun".into());
    until(&mut h, "the other game is open", |e| e.work.loaded && e.work.project == "sun");
    assert!(!h.state().work.files.contains_key(FITS), "one game's words are in another");
    until(&mut h, "it was saved", |_| kept(&f));
    let f = world();
    let mut h = on(&f, View::ArtDirection, &look());
    let slide = h.state().decks.current(Page::Art).unwrap().clone();
    h.state_mut().say(&slide, true);
    h.input_mut().viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
    h.step();
    assert!(sent(&h, egui::ViewportCommand::CancelClose) || kept(&f), "the window closes over a word");
    for _ in 0..200 {
        h.input_mut().viewports.entry(egui::ViewportId::ROOT).or_default().events.clear();
        h.step();
        if sent(&h, egui::ViewportCommand::Close) {
            assert!(kept(&f), "closed before it was saved");
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the window never closes");
}

// A game from a save file that differs from its project: its first save asks the maker (savefile.rs). A word on a slide
// never brings that question up by itself; it waits, and leaving the game asks for it.
#[test]
fn a_word_asks_nothing_where_a_save_would() {
    let f = world();
    let path = f.dir.join("files").join("Moon.pxge");
    let mut h = on(&f, View::ArtDirection, &look());
    h.state_mut().save_to_file(path.clone());
    until(&mut h, "the file is written", |e| !e.files.writing && e.files.to.is_none() && e.file.is_some());
    let mut game = pxs_pxge::read_file(&path).unwrap();
    game.files.insert("scripts/main.lua".into(), b"-- from the file\n".to_vec());
    pxs_pxge::write_file(&path, &pxs_pxge::write(&game).unwrap()).unwrap();
    h.state_mut().open_file(path);
    until(&mut h, "the file is open with its project", |e| e.file.as_ref().is_some_and(|f| f.over.is_none() && f.opened) && e.work.loaded);
    h.state_mut().view = View::ArtDirection;
    h.run_steps(3);
    click(&mut h, "Fits");
    let e = h.state();
    assert!(!e.files.send && !e.work.saving && e.work.dirty.contains(FITS));
    assert!(!f.w.lock().unwrap().files.contains_key(&("moon".to_string(), FITS.to_string())));
    h.state_mut().go(crate::leaving::Way::Project("sun".into()));
    h.run_steps(3);
    assert!(shown(&h, "Save your changes first?") && h.state().work.project == "moon");
}

// Everything of the three pages survives the editor's own writes of game.json, goes into a save file and comes back
// with it, and the colours stay in their order.
#[test]
fn what_was_agreed_on_goes_into_the_save_file_and_comes_back() {
    let f = world();
    let mut h = on(&f, View::ArtDirection, &[
        ("art", json!({ "mood": "Damp.", "time": "dusk", "palette": ["peat #241d1a", "brass #d9a441"], "references": [{ "from": "example", "id": "cablecar-otter/bell" }] })),
        ("mechanic", json!({ "idea": { "goal": "Ring." }, "controls": [{ "key": "Z", "does": "ring" }] })),
        ("deck", json!({ "order": ["palette", "mood"], "slides": [{ "id": "mist", "page": "art", "lua": "function draw() end" }] })),
    ]);
    h.state_mut().sync_game();
    h.run_steps(3);
    let e = h.state();
    let game = file(e, "game.json");
    assert_eq!((&game["idea"]["goal"], &game["light"], &game["palette"]["brass"]), (&json!("Ring."), &json!("dusk"), &json!("#d9a441")));
    let files: Vec<(String, Vec<u8>)> = e.work.files.iter().map(|(n, d)| (n.clone(), d.clone())).collect();
    assert!(files.iter().any(|(n, _)| n == "design/mist.lua"));
    let path = f.dir.join("files").join("Moon.pxge");
    h.state_mut().save_to_file(path.clone());
    until(&mut h, "the file is written", |e| !e.files.writing && e.files.to.is_none() && e.file.is_some());
    let back = pxs_pxge::read_file(&path).unwrap();
    for (n, d) in files {
        assert_eq!(back.files.get(&n), Some(&d), "{n}");
    }
    assert_eq!(file(h.state(), ART)["order"], json!(["peat", "brass"]));
}

// Pictures of the pages in the app, for looking at them: PXS_PAGES=<folder of a game> PXS_PAGES_OUT=<folder>, and as
// wanted PXS_PAGES_IDS=art/mood,story/cast PXS_PAGES_SIZE=1400x900 PXS_PAGES_AT=4 (seconds) PXS_PAGES_LANG=de
// PXS_PAGES_FULL=1 PXS_PAGES_FILM=30 (every picture of the way there, so many a second).
#[test]
fn pictures_of_pages() {
    let var = |n: &str| std::env::var(format!("PXS_PAGES{n}")).ok();
    let (Some(dir), Some(out)) = (var(""), var("_OUT")) else { return };
    std::fs::create_dir_all(&out).unwrap();
    let f = world();
    {
        let mut w = f.w.lock().unwrap();
        w.projects[0].3.clear();
        w.files.retain(|(p, _), _| p != "moon");
        for (p, d) in crate::slide::tests::folder(dir.as_ref()) {
            w.files.insert(("moon".into(), p), d);
        }
    }
    let mut h = app(&f);
    crate::i18n::set(&var("_LANG").unwrap_or_else(|| "de".into()));
    let (w, hi) = var("_SIZE").and_then(|v| v.split_once('x').map(|(w, h)| (w.parse::<u32>().unwrap(), h.parse::<u32>().unwrap()))).unwrap_or((1400, 900));
    h.set_size(egui::vec2(w as f32, hi as f32));
    h.state_mut().view = View::ArtDirection;
    h.run_steps(3);
    let ids = var("_IDS").map(|l| l.split(',').map(String::from).collect::<Vec<_>>());
    let ids = ids.unwrap_or_else(|| Page::ALL.into_iter().flat_map(|p| h.state().decks.slides(p).iter().map(move |s| format!("{}/{}", p.id(), s.id))).collect());
    let at = var("_AT").map_or(4.0, |v| v.parse::<f32>().unwrap());
    h.state_mut().decks.full = var("_FULL").is_some();
    let film = var("_FILM").map(|v| v.parse::<f64>().unwrap());
    let (mut n, mut time) = (0, h.ctx.input(|i| i.time));
    for id in ids {
        let (page, slide) = id.split_once('/').unwrap();
        let k = Page::ALL.iter().position(|p| p.id() == page).unwrap();
        h.state_mut().view = [View::ArtDirection, View::CoreMechanic, View::Story][k];
        h.state_mut().decks.show(Page::ALL[k], slide);
        for _ in 0..4000 {
            if let Some(fps) = film {
                time += 1.0 / fps;
                h.input_mut().time = Some(time);
            }
            h.step();
            if film.is_some() {
                std::fs::write(format!("{out}/film-{n:05}.png"), crate::raster::seen::picture(&h.ctx, h.output(), w, hi).to_png()).unwrap();
                n += 1;
            }
            let (id, t) = h.state().decks.since();
            if id == slide && t >= at {
                break;
            }
        }
        if film.is_some() {
            continue;
        }
        std::fs::write(format!("{out}/{page}-{slide}.png"), crate::raster::seen::picture(&h.ctx, h.output(), w, hi).to_png()).unwrap();
    }
}
