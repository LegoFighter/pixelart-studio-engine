//! The window in which whoever plays assigns the keys and the buttons of a gamepad: every game has it, the game stands
//! still behind it, and what was chosen counts from then on and is kept with the save.

use pxs_runtime::runtime::STEP;
use pxs_runtime::{Frame, Input, MemSource, Runtime};
use std::collections::BTreeMap;
use std::rc::Rc;

const GAME: &str = r##"
x, jumps, steps, let_go = 0, 0, 0, 0
function update()
  steps = steps + 1
  x = x + input.stick()
  if input.pressed("action") then jumps = jumps + 1 end
  if input.released("action") then let_go = let_go + 1 end
  if input.pressed("key:i") then bag = not bag end
  if steps > 100000 then input.down("back") end
end
function draw() gfx.clear("#204060") gfx.text(10, 60, "JUMP: " .. input.name("action"), "#ffffff") end
"##;

struct Play {
    rt: Runtime,
    input: Input,
}

fn play(lua: &str, more: &str, size: (u32, u32)) -> Play {
    let def = format!(r#"{{"name": "Keys", "width": {}, "height": {}{more}}}"#, size.0, size.1);
    let files = BTreeMap::from([("game.json".to_string(), def.into_bytes()), ("scripts/main.lua".to_string(), lua.as_bytes().to_vec())]);
    let rt = Runtime::load(Rc::new(MemSource(files))).unwrap();
    let mut p = Play { rt, input: Input::default() };
    p.go();
    p
}

impl Play {
    fn go(&mut self) -> &mut Self {
        self.rt.frame(STEP, &mut self.input);
        assert_eq!(self.rt.error, None);
        self
    }
    fn tap(&mut self, key: &str) -> &mut Self {
        self.input.key_down(key);
        self.go();
        self.input.key_up(key);
        self.go()
    }
    fn button(&mut self, b: &str) -> &mut Self {
        self.input.pad_button(1, b, true);
        self.go();
        self.input.pad_button(1, b, false);
        self.go()
    }
    fn number(&self, name: &str) -> f64 {
        self.rt.lua().globals().get(name).unwrap()
    }
    fn says(&self, code: &str) -> String {
        self.rt.lua().load(code).eval().unwrap()
    }
    fn picture(&self) -> Frame {
        let (w, h, _) = self.rt.size();
        let mut f = Frame::new(w, h);
        self.rt.render(&mut f);
        // (PICS=<folder>: to look at)
        if let Ok(d) = std::env::var("PICS") {
            let name = format!("{w}x{h}-{:08x}", f.px.iter().fold(0u32, |a, p| a.rotate_left(5) ^ p));
            std::fs::write(format!("{d}/{name}.png"), f.image().to_png()).unwrap();
        }
        f
    }
}

#[test]
fn a_key_of_the_players_choice_jumps_and_is_kept() {
    let mut p = play(GAME, "", (384, 216));
    p.tap("space");
    assert_eq!((p.number("jumps"), p.says("return input.name('action')")), (1.0, "Space".into()));
    // the window: the game stands still, and the keys are the window's
    let (steps, before) = (p.number("steps"), p.picture());
    p.tap("f1");
    assert!(p.rt.controls_open());
    assert_ne!(before.px, p.picture().px);
    // (left, right, up, down, action: four down)
    p.tap("down").tap("down").tap("down").tap("down").tap("enter");
    p.picture();
    p.tap("j");
    p.picture();
    assert_eq!(p.number("steps"), steps, "the game stands still");
    p.tap("escape");
    assert!(!p.rt.controls_open());
    assert_eq!(p.number("jumps"), 1.0);
    p.tap("j");
    assert_eq!((p.number("jumps"), p.says("return input.name('action')")), (2.0, "J".into()));
    // (the round button of a touch screen is no key of the keyboard: A stays the action)
    p.input.touch(true);
    p.go();
    assert_eq!((p.says("return input.name('action')"), p.says("return input.name('back')")), ("A".into(), "B".into()));
    p.input.touch(false);
    p.tap("space");
    assert_eq!(p.number("jumps"), 2.0, "Space does what J did");
    p.tap("z");
    assert_eq!(p.number("jumps"), 3.0, "Z still jumps");

    // it lies in the save, and another start of the game has it from its first step on
    let save = p.rt.take_save().expect("a save");
    let mut again = play(GAME, "", (384, 216));
    again.rt.load_save(&save);
    again.go();
    again.tap("j");
    assert_eq!(again.number("jumps"), 1.0);
    // a game that forgets its progress does not forget the player's keys
    again.rt.lua().load("save.clear()").exec().unwrap();
    let _ = again.rt.take_save();
    again.tap("j");
    assert_eq!(again.number("jumps"), 2.0);
    // "as it was", the last line but one
    again.tap("f1").tap("up").tap("up").tap("enter").tap("escape").tap("space");
    assert_eq!(again.number("jumps"), 3.0);
    assert_eq!(again.rt.take_save().as_deref(), Some("{}"));
}

#[test]
fn two_keys_change_places_and_none_is_left_without_one() {
    let mut p = play(GAME, "", (384, 216));
    // the bag's key for jumping: then the old jump key opens the bag
    p.tap("f1").tap("down").tap("down").tap("down").tap("down").tap("enter").tap("i").tap("f1");
    p.tap("i");
    assert_eq!((p.number("jumps"), p.says("return tostring(bag)")), (1.0, "nil".into()));
    p.tap("space");
    assert_eq!((p.number("jumps"), p.says("return tostring(bag)")), (1.0, "true".into()));
}

#[test]
fn a_gamepad_opens_it_and_gets_its_own_buttons() {
    let mut p = play(GAME, r#", "controls": {"action": "Jump", "key:i": "Open the bag"}"#, (384, 216));
    p.button("a");
    assert_eq!((p.number("jumps"), p.says("return input.name('action')")), (1.0, "A".into()));
    p.input.pad_button(1, "select", true);
    p.input.pad_button(1, "start", true);
    p.go();
    assert!(p.rt.controls_open());
    p.input.pad_button(1, "select", false);
    p.input.pad_button(1, "start", false);
    // the stick goes through the lines as the cross does
    p.input.pad(1, Some((0.0, 1.0)));
    p.go().input.pad(1, Some((0.0, 0.0)));
    p.go().button("down").button("down").button("down").button("a");
    p.button("y");
    p.picture();
    // the bag has no button of its own: the shoulder gets it (left, right, up, down, action, back, the bag)
    p.button("down").button("down").button("a").button("r").button("b");
    assert!(!p.rt.controls_open());
    p.button("a");
    assert_eq!(p.number("jumps"), 1.0);
    p.button("y");
    assert_eq!((p.number("jumps"), p.says("return input.name('key:i')")), (2.0, "R".into()));
    p.button("r");
    assert_eq!(p.says("return tostring(bag)"), "true");
    // the keyboard is as it was
    p.tap("space");
    assert_eq!(p.number("jumps"), 3.0);
}

/// A game names the button of a gamepad that is one of its keys from the start; the player gives it another as any.
#[test]
fn a_game_gives_a_key_a_button_of_its_own() {
    let lua = "strikes, jumps, steps = 0, 0, 0\nfunction update() if input.pressed('key:j') then strikes = strikes + 1 end if input.pressed('action') then jumps = jumps + 1 end if input.pressed('key:e') then steps = steps + 1 end end";
    let def = r#", "controls": {"action": {"en": "Jump", "pad": "b"}, "back": {"pad": "a"}, "key:j": {"en": "Strike", "de": "Schlagen", "pad": "x"}, "key:e": {"en": "Step", "pad": "square"}}"#;
    let mut p = play(lua, def, (384, 216));
    p.button("x");
    assert_eq!((p.number("strikes"), p.number("jumps")), (1.0, 0.0), "X strikes, and is no Z any more");
    assert_eq!(p.says("return input.name('key:j') .. input.name('action') .. input.name('back') .. ' ' .. input.name('key:e')"), "XBA RT");
    p.button("b").button("a").button("rt");
    assert_eq!((p.number("jumps"), p.number("steps")), (1.0, 1.0));
    // left, right, up and down are not asked for: action, back, step, strike
    p.tap("f1").button("down").button("down").button("down").button("a").button("y").tap("f1");
    p.button("y").button("x");
    assert_eq!((p.number("strikes"), p.says("return input.name('key:j')")), (2.0, "Y".into()));
    let save = p.rt.take_save().expect("a save");
    let mut again = play(lua, def, (384, 216));
    again.rt.load_save(&save);
    again.go();
    again.button("y").button("b");
    assert_eq!((again.number("strikes"), again.number("jumps")), (1.0, 1.0));
    // as it was: as the game says it
    again.tap("f1").tap("up").tap("up").tap("enter").tap("escape").button("x");
    assert_eq!(again.number("strikes"), 2.0);
    assert_eq!(again.rt.take_save().as_deref(), Some("{}"));
}

/// The third value of `input.stick()` is a thumb on the glass: games show a thumb's buttons for it. A gamepad leans as far,
/// and is none.
#[test]
fn a_gamepads_stick_is_no_thumb() {
    let mut p = play("function update() end", "", (384, 216));
    p.input.pad(1, Some((0.6, 0.0)));
    p.go();
    assert_eq!(p.says("local x, y, thumb = input.stick() return tostring(x > 0.3 and x < 1) .. tostring(thumb)"), "truefalse");
    p.input.stick(0.5, 0.0);
    p.go();
    assert_eq!(p.says("return tostring(select(3, input.stick()))"), "true");
}

#[test]
fn the_mouse_and_a_finger_choose_too() {
    let mut p = play(GAME, "", (384, 216));
    p.rt.open_controls();
    p.go();
    let click = |p: &mut Play, y: f32| {
        p.input.mouse = (150.0, y);
        p.input.button("mouse:left", true);
        p.go().input.button("mouse:left", false);
        p.go();
    };
    // (the box of nine lines of 12 under a title of 16 stands in the middle: 44 from the top; the fifth is the jump)
    click(&mut p, 44.0 + 16.0 + 12.0 * 4.5);
    p.tap("k");
    // left, right, up, down, action, back, the bag, as it was, done
    click(&mut p, 44.0 + 16.0 + 12.0 * 8.5);
    assert!(!p.rt.controls_open());
    p.tap("k");
    assert_eq!(p.number("jumps"), 1.0);
}

#[test]
fn it_fits_a_small_picture_and_leaves_a_game_its_own_f1() {
    let mut p = play(GAME, "", (64, 64));
    p.tap("f1");
    for _ in 0..9 {
        p.picture();
        p.tap("down");
    }
    let mut own = play("function update() if input.pressed('key:f1') then helped = true end if input.pressed('key:m') then input.controls() end end", "", (128, 72));
    own.tap("f1");
    assert!(!own.rt.controls_open());
    assert_eq!(own.says("return tostring(helped)"), "true");
    own.tap("m");
    assert!(own.rt.controls_open(), "from the game's own menu");
    own.picture();
}

/// What was held when the window opened goes up for the game, and nothing of what was done in the window is told to it.
#[test]
fn nothing_hangs_and_nothing_slips_through() {
    let mut p = play(GAME, "", (384, 216));
    p.input.key_down("space");
    p.go();
    p.rt.open_controls();
    p.go();
    p.input.key_up("space");
    p.tap("down").tap("escape");
    p.go();
    assert_eq!((p.number("jumps"), p.number("let_go")), (1.0, 1.0));
}

#[test]
fn a_save_with_nonsense_in_it_changes_no_key() {
    for bad in [r#"{"_controls": 7}"#, r#"{"_controls": {"keys": {"j": "space", "k": "space"}}}"#, r#"{"_controls": {"keys": {"nokey": "space"}, "pad": {"a": "key:nokey"}}}"#] {
        let mut p = play(GAME, "", (384, 216));
        p.rt.load_save(bad);
        p.go();
        p.tap("space").tap("j");
        assert_eq!(p.number("jumps"), 1.0, "{bad}");
    }
}

/// "Press any key": one name for whatever is pressed; and a game that asks for every key by a name it puts together
/// has the same window as one that does not.
#[test]
fn any_key_is_one_name_and_dozens_of_keys_are_no_list() {
    let mut p = play("any, late = 0, 0\nfunction update() if input.pressed('any') then any = any + 1 end if input.buffered('any') then late = late + 1 end end", "", (320, 180));
    p.tap("m").tap("f5").button("y");
    assert_eq!((p.number("any"), p.number("late")), (3.0, 3.0));
    assert_eq!(p.rt.take_log(), Vec::<String>::new());

    let all = "function update()\n input.pressed('action')\n for c in ('abcdefghijklmnopqrstuvwxyz0123456789'):gmatch('.') do input.pressed('key:' .. c) end\nend";
    let window = |lua: &str| {
        let mut p = play(lua, "", (320, 180));
        p.tap("f1");
        assert!(p.rt.controls_open());
        p.picture().px
    };
    let one = window("function update() input.pressed('action') end");
    assert!(window(all) == one, "dozens of keys stand in the window");
    let few = all.replace("abcdefghijklmnopqrstuvwxyz0123456789", "ijkl");
    assert!(window(&few) != one, "four keys of the game's own are missing in the window");
}

#[test]
fn start_and_what_the_maker_named_have_a_line_of_their_own() {
    let text = |p: &mut Play| {
        p.rt.open_controls();
        p.go();
        let f = p.picture();
        p.tap("escape");
        f.px
    };
    // “start” is Enter, which is “action” too: it has its line all the same, and so has Z once it does something else
    for (lua, more, less) in [
        ("function update() input.down('action') input.pressed('start') end", "", "function update() input.down('action') end"),
        ("function update() input.down('action') end", r#", "controls": {"key:z": "Shoot"}"#, "function update() input.down('action') input.down('key:z') end"),
    ] {
        assert!(text(&mut play(lua, more, (384, 216))) != text(&mut play(less, "", (384, 216))));
    }
    // (only asked for beside it, Z is the same line)
    assert!(text(&mut play("function update() input.down('action') input.down('key:z') end", "", (384, 216))) == text(&mut play("function update() input.down('action') end", "", (384, 216))));
}

#[test]
fn a_line_as_long_as_a_book_costs_nothing() {
    let more = format!(r#", "controls": {{"action": "{}"}}"#, "Jump ".repeat(20_000));
    let mut p = play("function update() input.down('action') end", &more, (384, 216));
    p.rt.open_controls();
    p.go();
    let t = std::time::Instant::now();
    p.picture();
    assert!(t.elapsed().as_secs_f32() < 1.0, "{:?}", t.elapsed());
}

#[test]
fn the_glass_is_where_it_is_whatever_the_keys_are() {
    let mut p = play("n = 0 function update() if input.pressed('action') then n = n + 1 end l = input.down('left') end", "", (384, 216));
    p.input.touch(true);
    // J is the action now, and Space what J was
    p.rt.open_controls();
    p.go().tap("enter").tap("j").tap("escape");
    assert!(!p.rt.controls_open());
    p.input.button("touch:a", true);
    p.input.button("touch:left", true);
    p.go();
    assert_eq!((p.says("tostring(n)"), p.says("tostring(l)"), p.says("input.name('action')")), ("1".into(), "true".into(), "A".into()));
    p.input.button("touch:a", false);
    p.input.button("touch:left", false);
    p.go();
    assert_eq!(p.says("tostring(l)"), "false");
    // in the window A chooses and B goes back; neither becomes a key
    p.rt.open_controls();
    p.go();
    for b in ["touch:a", "touch:b", "touch:b"] {
        assert!(p.rt.controls_open());
        p.input.button(b, true);
        p.go().input.button(b, false);
        p.go();
    }
    assert!(!p.rt.controls_open());
    assert_eq!(p.says("input.name('action')"), "A");
}

#[test]
fn a_gamepad_opens_it_where_f1_is_the_games() {
    let mut p = play("function update() input.pressed('key:f1') end", "", (384, 216));
    p.tap("f1");
    assert!(!p.rt.controls_open());
    p.input.pad_button(1, "select", true);
    p.input.pad_button(1, "start", true);
    p.go();
    assert!(p.rt.controls_open());
}

#[test]
fn what_is_no_name_is_not_kept_and_sets_no_gamepad_apart() {
    let mut p = play("n, hit = 0, 0 function update() for i = 1, 50 do n = n + 1 input.down(string.rep('x', 1000) .. n) end input.down('paddle') input.down('pad:a') if input.pressed('action') then hit = hit + 1 end end", "", (384, 216));
    for _ in 0..20 {
        p.go();
    }
    p.input.pad(2, Some((0.0, 0.0)));
    p.input.pad_button(2, "a", true);
    p.go();
    assert_eq!(p.says("tostring(hit)"), "1");
    let log = p.rt.take_log();
    assert!(!log.is_empty() && log.iter().all(|l| l.len() < 400), "{log:?}");
}

#[test]
fn the_players_keys_are_not_the_games_to_pay_for() {
    let lua = "n = 0 function init() save.set('big', string.rep('x', 65536 - 60)) end function update() input.down('action') n = n + 1 save.set('n', n) end";
    let mut p = play(lua, "", (384, 216));
    p.rt.open_controls();
    p.go().tap("enter").tap("j").tap("escape");
    for _ in 0..200 {
        p.go();
    }
    assert_eq!(p.rt.error, None);
}

#[test]
fn what_an_older_game_kept_under_a_new_name_stops_nothing() {
    let lua = "function init() camera.zoom = 'near' camera.zoom = 0 camera.zoom = { 1 } end function update() x, y = input.stick(0) a, b = input.stick('left') input.down('action') end";
    let mut p = play(lua, "", (384, 216));
    p.go();
    assert_eq!(p.says("tostring(camera.zoom) .. ' ' .. x .. ' ' .. b"), "1.0 0.0 0.0");
    let log = p.rt.take_log().join("\n");
    assert!(log.contains("camera.zoom") && log.contains("input.stick"), "{log}");
}
