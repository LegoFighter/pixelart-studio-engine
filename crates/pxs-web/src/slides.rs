//! The slides of a game on a web page (docs/decks.md, "The calls of the web player"): the page hands over the files with
//! `pxs_file`, reads the list of slides (`pxs_deck`), opens one (`pxs_slide`), and from each animation frame asks for its
//! picture (`pxs_slide_run`) and the words that stand in it (`pxs_slide_spots`). It sets the words in its own type.
//! A slide the agent drew runs as the game would, in this module's memory and nowhere else.

use crate::{WEB, text};
use pxs_deck::{Facts, Page, Player};
use pxs_runtime::sheet::Image;
use std::cell::RefCell;
use std::collections::HashMap;

#[derive(Default)]
struct Slides {
    facts: Facts,
    /// the Engine's words in the page's language
    words: HashMap<String, String>,
    open: Option<Player>,
    back: Option<Image>,
}

thread_local! {
    static SLIDES: RefCell<Slides> = RefCell::default();
}

impl Slides {
    fn say(&self, s: &str) -> String {
        self.words.get(s).filter(|w| !w.is_empty()).cloned().unwrap_or_else(|| s.to_string())
    }
}

/// What the page reads next: it waits in the module, its length in `pxs_out_len`.
fn give(v: serde_json::Value) -> *const u8 {
    WEB.with(|w| {
        let w = &mut *w.borrow_mut();
        w.out = v.to_string().into_bytes();
        w.out.as_ptr()
    })
}

/// Takes a file out again.
///
/// # Safety
/// The range is valid memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pxs_forget(path: *const u8, len: usize) {
    let path = unsafe { text(path, len) };
    WEB.with(|w| w.borrow_mut().files.0.remove(&path));
}

/// Reads the files and gives the slides of the three pages. `words`: the Engine's English words → the page's language, as
/// a JSON object, or nothing (length 0).
///
/// # Safety
/// The range is valid memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pxs_deck(words: *const u8, len: usize) -> *const u8 {
    let words = if len > 0 { serde_json::from_str(&unsafe { text(words, len) }).unwrap_or_default() } else { HashMap::new() };
    let list = SLIDES.with(|s| {
        let s = &mut *s.borrow_mut();
        s.facts = WEB.with(|w| Facts::of(&w.borrow().files.0));
        s.words = words;
        let tr = |t: &str| s.say(t);
        let mut out = serde_json::Map::new();
        for p in Page::ALL {
            let slides = s.facts.slides(p, &tr).into_iter().map(|x| {
                serde_json::json!({
                    "id": x.id, "page": p.id(), "label": x.label, "title": x.title, "words": x.words, "at": x.at, "own": x.own, "drawn": x.drawn,
                    "stamp": x.stamp, "maker": s.facts.fits.of(&x).said(), "says": s.facts.says(&x, &tr),
                })
            });
            out.insert(p.id().into(), slides.collect());
        }
        out.insert("wrong".into(), s.facts.wrong.clone().into());
        out
    });
    give(list.into())
}

/// Opens a slide; its picture comes in over the one that was open. 0: it is shown; 1: the agent's drawing stopped, the
/// Engine's picture is shown, the reason is the text to read; 2: there is no slide of that name.
///
/// # Safety
/// The range is valid memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pxs_slide(id: *const u8, len: usize) -> i32 {
    let id = unsafe { text(id, len) };
    let stopped = SLIDES.with(|s| {
        let s = &mut *s.borrow_mut();
        let new = WEB.with(|w| Player::open(&w.borrow().files.0, &s.facts, &id, true, &|t| s.say(t)));
        let Some(mut p) = new else { return Err(()) };
        if let Some(was) = s.open.take() {
            p = p.after(was);
        }
        p.back(s.back.clone());
        let stopped = p.stopped.clone();
        s.open = Some(p);
        Ok(stopped)
    });
    match stopped {
        Err(()) => 2,
        Ok(None) => 0,
        Ok(Some(why)) => {
            give(why.into());
            1
        }
    }
}

/// `elapsed` seconds go by on the open slide. Its picture, `w` × `h` × 4 bytes of RGBA, or null when nothing changed.
#[unsafe(no_mangle)]
pub extern "C" fn pxs_slide_run(elapsed: f32, w: i32, h: i32) -> *const u8 {
    // (another size would be another picture than the page makes room for)
    if !(16..=pxs_deck::player::MOST.0).contains(&w) || !(9..=pxs_deck::player::MOST.1).contains(&h) {
        return std::ptr::null();
    }
    SLIDES.with(|s| {
        let mut s = s.borrow_mut();
        let Some(p) = &mut s.open else { return std::ptr::null() };
        if p.run(elapsed, w, h) { p.picture().0.as_ptr() } else { std::ptr::null() }
    })
}

/// The texts of this moment, as a JSON list.
#[unsafe(no_mangle)]
pub extern "C" fn pxs_slide_spots() -> *const u8 {
    let spots = SLIDES.with(|s| {
        let s = s.borrow();
        s.open.as_ref().map(|p| p.spots(&|t| s.say(t))).unwrap_or_default()
    });
    give(serde_json::json!(spots))
}

/// Why the agent's drawing of the open slide stopped, as a JSON text, or null while it runs.
#[unsafe(no_mangle)]
pub extern "C" fn pxs_slide_stopped() -> *const u8 {
    match SLIDES.with(|s| s.borrow().open.as_ref().and_then(|p| p.stopped.clone())) {
        Some(why) => give(why.into()),
        None => std::ptr::null(),
    }
}

/// The answer `n` of the dialogue on the slide is pressed.
#[unsafe(no_mangle)]
pub extern "C" fn pxs_slide_press(n: usize) {
    SLIDES.with(|s| {
        if let Some(p) = &mut s.borrow_mut().open {
            p.press(n);
        }
    });
}

/// The slide as it is `seconds` after it opened: for a still picture (a minute at most).
#[unsafe(no_mangle)]
pub extern "C" fn pxs_slide_seek(seconds: f32) {
    SLIDES.with(|s| {
        if let Some(p) = &mut s.borrow_mut().open {
            p.seek(seconds.clamp(0.0, 60.0));
        }
    });
}

/// The game's own picture, which every slide shows that has no drawing of its own, `w` × `h` × 4 bytes of RGBA; 0 × 0:
/// none. (Another one while a slide is open is the next picture of a clip that plays.)
///
/// # Safety
/// The range is valid memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pxs_slide_back(rgba: *const u8, w: u32, h: u32) {
    let side = 1..=pxs_runtime::game::SCREEN_MOST;
    let img = (side.contains(&w) && side.contains(&h)).then(|| Image { w, h, rgba: unsafe { std::slice::from_raw_parts(rgba, (w * h * 4) as usize) }.to_vec() });
    SLIDES.with(|s| {
        let s = &mut *s.borrow_mut();
        s.back = img;
        if let Some(p) = &mut s.open {
            p.back(s.back.clone());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, data: &str) {
        unsafe { crate::pxs_file(path.as_ptr(), path.len(), data.as_ptr(), data.len()) };
    }

    fn read(p: *const u8) -> serde_json::Value {
        assert!(!p.is_null());
        serde_json::from_slice(unsafe { std::slice::from_raw_parts(p, crate::pxs_out_len()) }).unwrap()
    }

    // What a page does, from the files to an answer in a dialogue.
    #[test]
    fn a_page_shows_a_games_slides() {
        file("game.json", r##"{"name":"T","entry":"main.lua","palette":{"a":"#102030","b":"#ffcc55"},"idea":{"goal":"Ring","action":"","resistance":"","twist":"","like":[],"differs":""}}"##);
        file("design/art.json", r#"{"mood":"Still"}"#);
        file("data/story.json", r#"{"dialogues":[{"id":"hut","title":"Hut","who":"x","lines":[{"by":"x","text":"Yes?"}],"answers":[{"text":"No."}]}]}"#);
        file("design/deck.json", r#"{"slides":[{"id":"mine","page":"mechanic","title":"Mine"}]}"#);
        file("design/mine.lua", "function draw() if game.time > 0.5 then error('late') end gfx.rect(0, 0, 320, 180, 'b') end");
        let words = r#"{"Two":"Zwei","{1} colours":"{1} Farben"}"#;
        let list = read(unsafe { pxs_deck(words.as_ptr(), words.len()) });
        let ids = |p: &str| list[p].as_array().unwrap().iter().map(|s| s["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!((ids("art"), ids("mechanic"), ids("story")), (vec!["mood".into(), "palette".into()], vec!["goal".into(), "mine".into()], vec!["talk-hut".to_string()]));
        assert_eq!(list["art"][1]["title"], "Zwei Farben");
        assert!(list["mechanic"][1]["own"] == true && list["mechanic"][1]["drawn"] == true && list["art"][0]["stamp"].as_str().unwrap().len() == 16);
        let open = |id: &str| unsafe { pxs_slide(id.as_ptr(), id.len()) };
        assert_eq!((open("nothing"), open("mine")), (2, 0));
        let p = pxs_slide_run(0.02, 320, 180);
        assert_eq!(unsafe { std::slice::from_raw_parts(p.add(320 * 170 * 4), 3) }, [0xff, 0xcc, 0x55]);
        assert!(pxs_slide_run(0.0, 320, 180).is_null() && pxs_slide_run(0.1, 9000, 180).is_null() && pxs_slide_stopped().is_null());
        for _ in 0..8 {
            assert!(!pxs_slide_run(0.1, 320, 180).is_null());
        }
        assert!(read(pxs_slide_stopped()).as_str().unwrap().contains("late"));
        assert_eq!(open("talk-hut"), 0);
        pxs_slide_seek(3.0);
        pxs_slide_run(0.01, 400, 225);
        let spots = read(pxs_slide_spots());
        let answer = spots.as_array().unwrap().iter().find(|s| s["role"] == "answer").unwrap();
        assert_eq!((&answer["text"], &answer["n"]), (&serde_json::json!("No."), &serde_json::json!(0)));
        pxs_slide_press(0);
        let picture = [200u8, 10, 10, 255].repeat(16 * 9);
        unsafe { pxs_slide_back(picture.as_ptr(), 16, 9) };
        assert_eq!(open("mood"), 0);
        pxs_slide_seek(1.0);
        let p = pxs_slide_run(0.01, 320, 180);
        assert_eq!(unsafe { std::slice::from_raw_parts(p.add(320 * 10 * 4), 3) }, [200, 10, 10], "the game's own picture");
        unsafe { pxs_forget("design/art.json".as_ptr(), 15) };
        let list = read(unsafe { pxs_deck(std::ptr::null(), 0) });
        assert_eq!(list["art"][0]["title"], "Two colours");
    }
}
