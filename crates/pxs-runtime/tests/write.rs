//! The recipe for a name or a word (`recipes.write`): typed on a computer, tapped where fingers play, and the game's own
//! keys do nothing meanwhile.

use pxs_runtime::{Frame, Input, MemSource, Runtime};
use std::rc::Rc;

/// The field with these options at the first press of the action button, and what comes of it in the log.
fn game(w: u32, h: u32, opts: &str) -> Runtime {
    let main = format!(
        r#"
        local write = require("recipes.write")
        function update(dt)
          if write.update(dt) then return end
          if input.pressed("action") then write.open({opts}, function(text) print("done " .. text) end) end
          if input.pressed("left") then print("the game's own key") end
        end
        function draw() gfx.clear(); write.draw() end"#
    );
    let mut m = MemSource::default();
    m.0.insert("game.json".into(), format!(r#"{{"name":"w","width":{w},"height":{h}}}"#).into_bytes());
    m.0.insert("scripts/main.lua".into(), main.into_bytes());
    let mut rt = Runtime::load(Rc::new(m)).expect("loads");
    step(&mut rt, &mut Input::default());
    rt
}

fn step(rt: &mut Runtime, i: &mut Input) {
    rt.step(1.0 / 60.0, i);
    assert_eq!(rt.error, None);
    i.end_frame();
}

/// A key as a keyboard sends it: what it types comes with it.
fn key(rt: &mut Runtime, name: &str, types: &str) {
    let mut i = Input::default();
    i.type_text(types);
    i.key_down(name);
    step(rt, &mut i);
    i.key_up(name);
    step(rt, &mut i);
}

fn types(rt: &mut Runtime, text: &str) {
    for c in text.chars() {
        key(rt, &c.to_lowercase().to_string(), &c.to_string());
    }
}

fn tap(rt: &mut Runtime, (x, y): (f32, f32)) {
    let mut i = Input { mouse: (x, y), ..Input::default() };
    i.finger(1, Some((x, y)));
    i.button("mouse:left", true);
    step(rt, &mut i);
    i.finger(1, None);
    i.button("mouse:left", false);
    step(rt, &mut i);
}

fn picture(rt: &mut Runtime, w: u32, h: u32) -> Frame {
    let mut f = Frame::new(w, h);
    rt.render(&mut f);
    f
}

/// The keys to tap in the picture, by the light line under their top: x, y and width, row by row. (The field is the first.)
fn keys(rt: &mut Runtime, w: u32, h: u32) -> Vec<(u32, u32, u32)> {
    let f = picture(rt, w, h);
    let mut out = vec![];
    for y in 0..h {
        let mut x = 0;
        while x < w {
            let n = (x..w).take_while(|x| f.px[(y * w + x) as usize] == 0x6d68ba).count() as u32;
            if n > 6 {
                out.push((x - 1, y - 1, n + 2));
            }
            x += n.max(1);
        }
    }
    out
}

#[test]
fn a_name_is_typed() {
    let mut rt = game(200, 120, r#"{ title = "Your name?", text = "Ma", most = 8 }"#);
    key(&mut rt, "z", "z"); // opens it; the z is not in it
    types(&mut rt, "ax Ä-漢あ");
    key(&mut rt, "backspace", "");
    key(&mut rt, "enter", "");
    assert_eq!(rt.take_log(), ["done Maax Ä"], "a is no step to the left and x no way back; what no font has is not taken");
    // no more than there is room for, no space at the beginning, none at the end, and never two
    key(&mut rt, "space", " ");
    for _ in 0..2 {
        key(&mut rt, "backspace", "");
    }
    types(&mut rt, "  a  b cdefgh");
    key(&mut rt, "enter", "");
    assert_eq!(rt.take_log(), ["done a b cdef"]);
    // nothing is no name, and the game goes on when it is there
    key(&mut rt, "z", "z");
    for _ in 0..3 {
        key(&mut rt, "backspace", "");
    }
    key(&mut rt, "enter", "");
    assert!(rt.take_log().is_empty());
    types(&mut rt, "o ");
    key(&mut rt, "enter", "");
    key(&mut rt, "left", "");
    assert_eq!(rt.take_log(), ["done o", "the game's own key"]);
}

/// Backspace held deletes on and on, after a moment.
#[test]
fn backspace_goes_on() {
    let mut rt = game(200, 120, r#"{ text = "abcdefghij" }"#);
    key(&mut rt, "z", "z");
    let mut i = Input::default();
    i.key_down("backspace");
    for _ in 0..20 {
        step(&mut rt, &mut i);
    }
    i.key_up("backspace");
    key(&mut rt, "enter", "");
    assert_eq!(rt.take_log(), ["done abcdefghi"]);
    key(&mut rt, "z", "z");
    i.key_down("backspace");
    for _ in 0..42 {
        step(&mut rt, &mut i);
    }
    i.key_up("backspace");
    key(&mut rt, "enter", "");
    assert_eq!(rt.take_log(), ["done abcdef"]);
}

/// A word of given letters, all of it capitals: what is not among them is not taken.
#[test]
fn a_riddle_takes_its_letters() {
    let mut rt = game(200, 120, r#"{ signs = "ABCÄ1", capitals = true, most = 5 }"#);
    key(&mut rt, "z", "z");
    types(&mut rt, "xa ä1zBcb");
    key(&mut rt, "enter", "");
    assert_eq!(rt.take_log(), ["done AÄ1BC"]);
}

/// Where somebody taps, letters stand under the field, large enough for a thumb and inside the picture; the first letter
/// is a capital, the next ones are small; a key that is typed puts them away.
#[test]
fn a_name_is_tapped() {
    for (w, h) in [(180, 320), (384, 216)] {
        let mut rt = game(w, h, "{ title = 'Your name?' }");
        key(&mut rt, "z", "z");
        assert_eq!(keys(&mut rt, w, h).len(), 1, "the field alone");
        tap(&mut rt, (3.0, 3.0));
        let all = keys(&mut rt, w, h);
        // the field, A to Z, - and ', delete, space and done
        assert_eq!(all.len(), 1 + 28 + 3, "{w} × {h}");
        let size = all[1].2;
        assert!(size >= 24, "{size}");
        for (i, &(x, y, wide)) in all.iter().enumerate().skip(1) {
            assert!(x + wide <= w && y + size <= h && y > all[0].1 + 40, "{w} × {h}: key {i} at {x}, {y}");
            assert!(all.iter().skip(1).all(|o| o == &(x, y, wide) || o.0 >= x + wide || o.0 + o.2 <= x || o.1 >= y + size || o.1 + size <= y), "{i}");
        }
        let at = |i: usize| ((all[i].0 + all[i].2 / 2) as f32, (all[i].1 + size / 2) as f32);
        for i in [1, 14, 14, 27, 1, 29, 30, 2, 31] {
            tap(&mut rt, at(i)); // A n n - A, delete, space, B, done
        }
        assert_eq!(rt.take_log(), ["done Ann- B"], "{w} × {h}");
        // open again: the letters stand there at once, until something is typed
        key(&mut rt, "enter", "");
        assert_eq!(keys(&mut rt, w, h).len(), 32);
        types(&mut rt, "o");
        assert_eq!(keys(&mut rt, w, h).len(), 1);
    }
}

/// A thumb of each hand: the second one comes down before the first has left.
#[test]
fn two_thumbs_write() {
    let mut rt = game(180, 320, "{}");
    tap(&mut rt, (3.0, 3.0));
    key(&mut rt, "enter", "");
    let all = keys(&mut rt, 180, 320);
    let at = |i: usize| Some(((all[i].0 + 9) as f32, (all[i].1 + 9) as f32));
    let mut i = Input::default();
    i.finger(1, at(1));
    step(&mut rt, &mut i);
    i.finger(2, at(2));
    step(&mut rt, &mut i);
    i.finger(1, None);
    step(&mut rt, &mut i);
    i.finger(1, at(3));
    step(&mut rt, &mut i);
    key(&mut rt, "enter", "");
    assert_eq!(rt.take_log(), ["done Abc"]);
}

/// A pad or a gamepad sends the directions and the action button without a letter: a mark goes over the keys.
#[test]
fn a_pad_writes() {
    let mut rt = game(384, 216, "{}");
    key(&mut rt, "space", "");
    for k in ["right", "right", "space", "down", "space", "x", "left", "space", "enter"] {
        key(&mut rt, k, "");
    }
    assert_eq!(rt.take_log(), ["done Bn"], "B, o (taken away again), n");
}
