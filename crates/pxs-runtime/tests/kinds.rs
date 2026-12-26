//! Is the Engine good for any kind of game, or only for those it was made with? One small game of each kind, whole enough to
//! be won, and a hand that wins it: with keys, words, a mouse, a wheel, fingers and two gamepads.

use pxs_runtime::{Frame, Input, MemSource, Runtime};
use std::rc::Rc;

struct Game {
    rt: Runtime,
    input: Input,
    log: Vec<String>,
    size: (u32, u32),
}

fn game((width, height): (u32, u32), main: &str, more: &[(&str, &str)]) -> Game {
    let mut m = MemSource::default();
    m.0.insert("game.json".into(), format!(r##"{{"name":"K","width":{width},"height":{height},"palette":{{"ink":"#202040","paper":"#f0e8d0","red":"#d05040","sea":"#3070a0"}}}}"##).into_bytes());
    m.0.insert("scripts/main.lua".into(), main.as_bytes().to_vec());
    for (at, text) in more {
        m.0.insert(at.to_string(), text.as_bytes().to_vec());
    }
    Game { rt: Runtime::load(Rc::new(m)).expect("it loads"), input: Input::default(), log: vec![], size: (width, height) }
}

impl Game {
    /// So many steps, with a picture after each.
    fn go(&mut self, steps: u32) -> &mut Game {
        let mut f = Frame::new(self.size.0, self.size.1);
        for _ in 0..steps {
            self.rt.frame(1.0 / 60.0, &mut self.input);
            assert_eq!(self.rt.error, None);
            self.rt.render(&mut f);
            self.log.extend(self.rt.take_log());
        }
        self
    }
    fn key(&mut self, key: &str, steps: u32) -> &mut Game {
        self.input.key_down(key);
        self.go(steps).input.key_up(key);
        self.go(1)
    }
    /// A press of the mouse here, held for so many steps, let go there.
    fn drag(&mut self, from: (f32, f32), to: (f32, f32), steps: u32) -> &mut Game {
        self.input.mouse = from;
        self.input.button("mouse:left", true);
        self.go(1);
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            self.input.mouse = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
            self.go(1);
        }
        self.input.button("mouse:left", false);
        self.go(1)
    }
    #[track_caller]
    fn said(&self, what: &str) {
        assert!(self.log.iter().any(|l| l == what), "“{what}” is not in {:?}", self.log);
    }
    fn save(&mut self) -> String {
        self.rt.take_save().expect("it saved")
    }
}

/// A word a day: typed with a keyboard, the same for everybody on one day, kept for the statistics.
#[test]
fn a_word_of_the_day() {
    let main = r##"
        local WORDS = { "Höhle", "Größe", "Süden" }
        local day = 0
        for n in game.date:gmatch("%d+") do day = day * 40 + tonumber(n) end
        word, typed, tries = WORDS[math.rng(day):int(#WORDS)], "", 0
        function init() print("the word is " .. word) end
        function update(dt)
          typed = typed .. input.typed()
          if input.pressed("key:backspace") then typed = typed:sub(1, (utf8.offset(typed, -1) or 1) - 1) end
          if input.pressed("key:enter") then
            tries = tries + 1
            if typed == word then
              local s = save.get("days", {})
              s[game.date] = tries
              save.set("days", s)
              print("won in " .. tries)
              game.share("My word of " .. game.date .. ": " .. tries .. " tries")
            end
            typed = ""
          end
        end
        function draw()
          gfx.clear("paper")
          gfx.text(game.width / 2, 40, typed .. "_", "ink", { size = 2, align = "center" })
        end"##;
    let mut g = game((180, 320), main, &[]);
    g.go(1);
    let word = g.log[0].strip_prefix("the word is ").unwrap().to_string();
    g.input.type_text("Haus");
    g.go(1).key("enter", 1);
    g.input.type_text(&word);
    g.input.type_text("xß");
    g.go(1).key("backspace", 1).key("backspace", 1).key("enter", 1);
    g.said("won in 2");
    let kept = g.save();
    assert!(kept.contains(&pxs_day()), "{kept}");
}

fn pxs_day() -> String {
    let mut g = game((16, 16), "function init() print(game.date) end", &[]);
    g.go(1);
    g.log[0].clone()
}

/// A large map: dragged, zoomed to the place under the mouse, built on where one clicks, a crowd on it.
#[test]
fn a_map_to_drag_and_zoom() {
    let main = r##"
        local N, map, want, grab, people = 200, {}, 1, nil, {}
        local ground
        function init()
          for i = 1, N * N do map[i] = gfx.hash(i % N, i // N, 7) < 0.3 and 1 or 0 end
          local rng = math.rng(3)
          for i = 1, 500 do people[i] = { x = rng:int(0, N * 8), y = rng:int(0, N * 8) } end
          camera.x, camera.y = N * 4, N * 4
        end
        function update(dt)
          local mx, my, held = input.mouse()
          local n = input.wheel()
          if n ~= 0 then
            local wx, wy = camera.to_world(mx, my)
            want = math.max(1, math.min(4, want + (n > 0 and 1 or -1)))
            camera.zoom = want
            local x, y = camera.to_world(mx, my)
            camera.x, camera.y = camera.x + wx - x, camera.y + wy - y
          end
          if held and grab then
            camera.x, camera.y = camera.x - (mx - grab.x) / camera.zoom, camera.y - (my - grab.y) / camera.zoom
          end
          grab = held and { x = mx, y = my } or nil
          for _, p in ipairs(people) do p.x = p.x + math.sin(p.y + game.time) * dt * 8 end
          if input.pressed("key:b") then
            local wx, wy = camera.to_world(mx, my)
            map[math.floor(wy / 8) * N + math.floor(wx / 8) + 1] = 2
            print("built at " .. math.floor(wx / 8) .. ", " .. math.floor(wy / 8) .. " with the zoom " .. want)
          end
        end
        function draw()
          gfx.clear("sea")
          gfx.world(true)
          local x0, y0 = camera.to_world(0, 0)
          local x1, y1 = camera.to_world(game.width, game.height)
          for y = math.max(0, y0 // 8), math.min(N - 1, y1 // 8) do
            for x = math.max(0, x0 // 8), math.min(N - 1, x1 // 8) do
              local t = map[(y * N + x + 1) // 1]
              if t > 0 then gfx.rect(x * 8, y * 8, 8, 8, t == 2 and "red" or "paper") end
            end
          end
          for _, p in ipairs(people) do gfx.pixel(p.x, p.y, "ink") end
          gfx.world(false)
          gfx.text(4, 4, "x" .. want, "ink")
        end"##;
    let mut g = game((384, 216), main, &[]);
    g.go(2);
    // the place under the mouse stays under it, however far in one goes: the same tile is built on
    g.input.mouse = (100.0, 60.0);
    g.key("b", 1);
    for by in [1.0, 1.0, 1.0] {
        g.input.turn(by);
        g.go(1);
    }
    g.key("b", 1);
    let at = |l: &str| l.split(" with").next().unwrap().to_string();
    assert_eq!(at(&g.log[0]), at(&g.log[1]), "{:?}", g.log);
    assert!(g.log[1].ends_with("the zoom 4"), "{:?}", g.log);
    // drawn 80 pixels to the left at four times the size: 20 pixels of the world
    let x = g.rt.state.borrow().camera.x;
    g.drag((200.0, 100.0), (120.0, 100.0), 8);
    let now = g.rt.state.borrow().camera.x;
    assert!((now - x - 20.0).abs() < 0.01, "{x} {now}");
    // red in the middle of the tile
    let mut f = Frame::new(384, 216);
    g.rt.render(&mut f);
    assert!(f.px.contains(&0xd05040));
}

/// Two at one screen, each with a gamepad: a ball that bounces, a goal, a rematch.
#[test]
fn two_players_with_a_gamepad_each() {
    let main = r##"
        local P = { { x = 30, y = 60 }, { x = 170, y = 100 } }
        local ball, score = { x = 100, y = 60, dx = 0, dy = 0 }, { 0, 0 }
        function update(dt)
          for n = 1, 2 do
            local x, y = input.stick(n)
            P[n].x, P[n].y = P[n].x + x * 80 * dt, P[n].y + y * 80 * dt
            local dx, dy = ball.x - P[n].x, ball.y - P[n].y
            local far = math.sqrt(dx * dx + dy * dy)
            if far < 14 and far > 0 then
              local hit = input.down("pad" .. n .. ":a") and 260 or 90
              ball.dx, ball.dy = dx / far * hit, dy / far * hit
            end
          end
          ball.x, ball.y = ball.x + ball.dx * dt, ball.y + ball.dy * dt
          if ball.y < 4 or ball.y > 116 then ball.dy = -ball.dy end
          local goal = ball.x < 0 and 2 or ball.x > 200 and 1
          if goal then
            score[goal] = score[goal] + 1
            print("goal for " .. goal .. ", " .. score[1] .. ":" .. score[2])
            ball = { x = 100, y = 60, dx = 0, dy = 0 }
            P = { { x = 30, y = 20 }, { x = 170, y = 100 } }
          end
        end
        function draw()
          gfx.clear("sea")
          for n = 1, 2 do gfx.circle(P[n].x, P[n].y, 8, n == 1 and "red" or "paper") end
          gfx.circle(ball.x, ball.y, 5, "ink")
        end"##;
    let mut g = game((200, 120), main, &[]);
    g.input.pad(1, Some((0.0, 0.0)));
    g.input.pad(2, Some((0.0, 0.0)));
    g.go(1);
    assert!(g.rt.pads_apart());
    // the first one runs to the right and shoots
    g.input.pad(1, Some((1.0, 0.0)));
    g.input.button("pad1:a", true);
    g.go(120);
    g.said("goal for 1, 1:0");
    g.input.pad(1, Some((0.0, 0.0)));
    g.input.button("pad1:a", false);
    // the second one with the cross: up to the height of the ball, and then at it
    g.input.button("pad2:up", true);
    g.go(30).input.button("pad2:up", false);
    g.input.button("pad2:left", true);
    g.input.button("pad2:a", true);
    g.go(120);
    assert!(g.log.iter().any(|l| l.starts_with("goal for 2")), "{:?}", g.log);
}

/// Hit the beat: what the music says is where it is, also when it goes faster.
#[test]
fn a_game_on_the_beat() {
    let main = r##"
        music.define("s", { tempo = 120, beats = 4, steps = 2, instruments = { kick = { wave = "sine", freq = 140, to = 50 } }, patterns = { a = { kick = "x . x . x . x ." } } })
        local hits, last = 0, nil
        function init() music.play("s") end
        function update(dt)
          local at = music.now()
          if not at then return end
          if at.beat ~= last then last = at.beat print("beat") end
          if input.pressed("action") and at.step % 2 == 1 then hits = hits + 1 print("hit " .. hits) end
          if hits == 4 then hits = 5 music.speed(2) print("faster") end
        end
        function draw() gfx.clear("ink") end"##;
    let mut g = game((160, 90), main, &[]);
    g.go(1);
    for _ in 0..400 {
        let beats = g.log.iter().filter(|l| *l == "beat").count();
        g.go(1);
        if g.log.iter().filter(|l| *l == "beat").count() > beats && !g.log.contains(&"faster".to_string()) {
            g.key("space", 1);
        }
    }
    g.said("faster");
    let i = g.log.iter().position(|l| l == "faster").unwrap();
    let after = g.log[i..].iter().filter(|l| *l == "beat").count();
    // (a beat every half second, then every quarter)
    g.log.clear();
    g.go(120);
    assert!((7..=9).contains(&g.log.len()), "{after} {:?}", g.log);
}

/// Cards laid with the mouse or a finger: picked up, held above the finger, dropped where they belong or going back.
#[test]
fn cards_that_are_dragged() {
    let main = r##"
        local cards, drag = {}, nil
        local rng = math.rng(11)
        function init()
          for i = 1, 4 do cards[i] = { n = i, x = 10 + i * 34, y = 250, w = 30, h = 42 } end
        end
        local function on(c, x, y) return x >= c.x and y >= c.y and x < c.x + c.w and y < c.y + c.h end
        function update(dt)
          local x, y, held = input.mouse()
          if input.pressed("mouse:left") then
            for i = #cards, 1, -1 do if on(cards[i], x, y) then drag = cards[i] drag.fx, drag.fy = drag.x, drag.y break end end
          end
          if drag and held then drag.x, drag.y = x - 15, y - 40 end
          if drag and input.released("mouse:left") then
            if y < 160 then print("played " .. drag.n) drag.gone = true else drag.x, drag.y = drag.fx, drag.fy print("back " .. drag.n) end
            drag = nil
            for i = #cards, 1, -1 do if cards[i].gone then table.remove(cards, i) end end
            if #cards == 0 then print("won") end
          end
        end
        function draw()
          gfx.clear("sea")
          gfx.rect(30, 60, 120, 90, "ink")
          for _, c in ipairs(cards) do
            gfx.rect(c.x, c.y, c.w, c.h, "paper")
            gfx.text(c.x + 12, c.y + 16, c.n, "red")
          end
        end"##;
    let mut g = game((180, 320), main, &[]);
    g.go(1).drag((60.0, 270.0), (90.0, 220.0), 5);
    g.said("back 1");
    for i in 1..=4 {
        g.drag((20.0 + i as f32 * 34.0, 270.0), (90.0, 100.0), 6);
    }
    g.said("won");
    // a tap within one step, without a move, is seen
    let mut g = game((180, 320), "function update() if input.pressed('mouse:left') then print('tap') end end", &[]);
    g.input.button("mouse:left", true);
    g.input.button("mouse:left", false);
    g.go(1).said("tap");
}

/// Run and jump: tiles from a text, a press a moment too early still jumps, the camera follows.
#[test]
fn run_and_jump() {
    let main = r##"
        local ROWS = {
          "................................",
          "................................",
          "..........................*.....",
          "................WWWWWW..........",
          ".........WWWW...............WWWW",
          "................................",
          "WWWWWW..........................",
          "WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW" }
        local function solid(x, y)
          local row = ROWS[y // 16 + 1]
          return row ~= nil and row:sub(x // 16 + 1, x // 16 + 1) == "W"
        end
        local me = { x = 20, y = 70, dy = 0, jumps = 0 }
        local s
        function init()
          sprite.art("me", { "..rr..", ".rppr.", "rrrrrr", ".r..r." }, { r = "red", p = "paper" })
          s = sprite.new("me", me.x, me.y)
          camera.glide = true
        end
        function update(dt)
          local go = (input.down("right") and 1 or 0) - (input.down("left") and 1 or 0)
          local nx = me.x + go * 90 * dt
          if not solid(nx + go * 5, me.y - 1) then me.x = nx end
          me.dy = math.min(me.dy + 600 * dt, 300)
          local ny = me.y + me.dy * dt
          local ground = me.dy >= 0 and solid(me.x, ny)
          if ground then ny = ny // 16 * 16 me.dy = 0 end
          me.y = ny
          if ground and input.buffered("action", 0.15) then me.dy = -260 me.jumps = me.jumps + 1 print("jump " .. me.jumps) end
          s.x, s.y = me.x, me.y - 2
          camera.x, camera.y = math.max(96, me.x), 64
          if me.x > 26 * 16 and not me.won then me.won = true print("won") end
        end
        function draw()
          gfx.world(true)
          for y, row in ipairs(ROWS) do
            for x = 1, #row do if row:sub(x, x) == "W" then gfx.rect((x - 1) * 16, (y - 1) * 16, 16, 16, "sea") end end
          end
        end"##;
    let mut g = game((192, 128), main, &[]);
    g.go(60).key("space", 1);
    g.said("jump 1");
    // pressed in the air, a tenth of a second before it lands
    for _ in 0..200 {
        g.go(1);
        if g.log.len() > 1 {
            break;
        }
        g.input.key_down("space");
        g.input.key_up("space");
    }
    g.said("jump 2");
    g.input.key_down("right");
    for _ in 0..12 {
        g.go(30).key("space", 2);
        g.input.key_down("right");
    }
    g.go(120);
    g.said("won");
}

/// Talk, choose, remember: a story from a data file, played with the recipe.
#[test]
fn a_story_with_a_choice() {
    let story = r#"{"characters":[{"id":"runa","name":"Runa"}],
      "quests":[{"id":"bell","name":"Ring the bell","goal":"Ring it"}],
      "dialogues":[{"id":"hello","who":"runa","lines":["Good evening.","Will you ring it?"],
        "answers":[{"say":"Yes","opens":"bell"},{"say":"No"}]}]}"#;
    let main = r##"
        local story = require("recipes.story")
        function init() print("talk " .. tostring(story.talk("hello"))) end
        function update(dt)
          if story.update(dt) then talking = true return end
          if talking then talking = false print("the bell is " .. story.state("bell")) end
        end
        function draw() gfx.clear("sea") story.draw() end"##;
    let mut g = game((384, 216), main, &[("data/story.json", story)]);
    g.go(1).said("talk true");
    for _ in 0..12 {
        g.go(40).key("space", 1);
    }
    assert!(g.log.iter().any(|l| l.starts_with("the bell is ")), "{:?}", g.log);
}

/// Many fingers: one holds the shield, another strikes; and a wide list of numbers from a file.
#[test]
fn fingers_and_a_table_from_a_file() {
    let main = r##"
        local levels = game.data("levels")
        function init() print(#levels.waves .. " waves, the last with " .. levels.waves[#levels.waves].enemies) end
        function update(dt)
          local shield, strike = false, false
          for _, f in ipairs(input.touches()) do
            if f.x < 90 then shield = true else strike = true end
          end
          if shield and strike and not done then done = true print("both at once") end
        end
        function draw() gfx.clear("ink") end"##;
    let waves: Vec<String> = (1..=300).map(|i| format!(r#"{{"enemies":{i},"speed":{}}}"#, i as f32 / 7.0)).collect();
    let data = format!(r#"{{"waves":[{}]}}"#, waves.join(","));
    let mut g = game((180, 320), main, &[("data/levels.json", &data)]);
    g.input.finger(1, Some((20.0, 200.0)));
    g.go(1);
    g.input.finger(2, Some((150.0, 200.0)));
    g.go(1);
    g.said("300 waves, the last with 300");
    g.said("both at once");
}

/// The game is changed while people play it: an old save is read with care, and one that no longer fits does no harm.
#[test]
fn an_old_save_in_a_new_version() {
    let old = r#"function init() save.set("game", { room = "cellar", gold = 12 }) end"#;
    let mut g = game((16, 16), old, &[]);
    g.go(1);
    let kept = g.save();
    let new = r##"
        local ROOMS = { hall = { "door" }, attic = { "chest" } }
        function init()
          local s = save.get("game", {})
          room = ROOMS[s.room] and s.room or "hall"
          print(room .. " with " .. (s.gold or 0) .. " gold and " .. #(s.bag or {}) .. " things")
        end
        function update() assert(ROOMS[room]) end"##;
    let mut g = game((16, 16), new, &[]);
    g.rt.load_save(&kept);
    g.go(2).said("hall with 12 gold and 0 things");
}
