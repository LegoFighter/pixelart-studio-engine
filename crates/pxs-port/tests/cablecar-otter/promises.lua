-- What the rules of Cablecar Otter promise, held against the rules as the game ships them (scripts/rules.lua).
-- Each promise sets a situation up by hand, steps the rules and looks at what they made of it. The test
-- (tests/cablecar_otter.rs) loads this in place of the game's entry script; a promise that does not hold stops it
-- with its name and what was expected.
local rules = require("rules")

local DT = 1 / 60

-- n steps with the same input
local function steps(st, n, inp)
  for _ = 1, n do rules.step(st, DT, inp or {}) end
end

-- the sounds the rules named since the last look, by name
local function drain(st)
  local seen = {}
  for _, e in ipairs(st.sfx) do seen[e.kind] = true end
  st.sfx = {}
  return seen
end

local function expect(ok, what)
  if not ok then error(what, 2) end
end

local promises = {}

promises["the same seed and the same inputs give the same run"] = function()
  local a = rules.new({ seed = 1337, peak = 1 })
  local b = rules.new({ seed = 1337, peak = 1 })
  for i = 0, 119 do
    local inp = {
      right = i < 95,
      jump_pressed = i == 25 or i == 55,
      jump_held = (i >= 25 and i < 40) or (i >= 55 and i < 70),
      throw_pressed = i == 42 or i == 80,
    }
    rules.step(a, DT, inp)
    rules.step(b, DT, inp)
  end
  expect(a.otter.x == b.otter.x and a.otter.y == b.otter.y, "the otter stands where it stood")
  expect(a.score == b.score, "the same score")
  expect(a.avalanche_x == b.avalanche_x, "the avalanche as far")
  expect(a.spans[1].balance == b.spans[1].balance, "the first rope as it hung")
end

promises["snow on one cabin sinks it and lifts its partner"] = function()
  local st = rules.new({ seed = 2026, peak = 1 })
  local span = st.spans[1]
  local a, b = span.a, span.b
  a.snow, b.snow, span.balance, span.balance_vel = 0, 0, 0, 0
  steps(st, 2)
  local ya, yb = a.y, b.y

  rules.snow_on_gondola(st, b, 180)
  steps(st, 24)
  expect(b.snow > 0.8, "the cabin carries the snow")
  expect(span.balance < -0.35, "the rope tips to the loaded side")
  expect(b.y > yb + 10, "the loaded cabin sinks")
  expect(a.y < ya - 10, "its partner is lifted")
  expect(st.shifts == 1, "one shift of the counterweight is counted")
  local heard = drain(st)
  expect(heard.snow_hit and heard.pulley_shift, "the hit and the pulley are heard")

  -- two on the other cabin tip it back
  rules.snow_on_gondola(st, a, -160)
  rules.snow_on_gondola(st, a, -160)
  steps(st, 36)
  expect(span.balance > 0.3, "the rope tips back")
  expect(a.y > ya + 8 and b.y < yb - 8, "and the cabins change places")
end

promises["a jump off a cabin that is being lifted is a catapult"] = function()
  local st = rules.new({ seed = 2026, peak = 1 })
  local span = st.spans[1]
  local a, b = span.a, span.b
  local o = st.otter
  o.mode, o.gondola, o.x, o.y = "roof", a.id, a.x, a.y - 14
  span.balance, a.snow, b.snow = 0.6, 0.2, 0
  steps(st, 2)

  rules.snow_on_gondola(st, b, 210)
  steps(st, 5)
  expect(a.vy < -24, "the cabin under the otter surges up")

  rules.step(st, DT, { right = true, jump_pressed = true, jump_held = true })
  expect(o.mode == "air", "the otter is in the air")
  expect(st.catapults == 1, "one catapult is counted")
  expect(o.vy < -260, "and it flies higher than a jump")
  expect(drain(st).catapult, "the catapult is heard")
end

promises["a cabin's hook swings the otter, and the rope carries it"] = function()
  local st = rules.new({ seed = 2026, peak = 1 })
  local span = st.spans[1]
  local a, b = span.a, span.b
  local o = st.otter

  -- in the air just under a cabin: the jump key catches its hook
  o.mode, o.coyote = "air", 0
  o.x, o.y, o.vx, o.vy = a.x - 10, a.y + 24, 95, 10
  rules.step(st, DT, { right = true, jump_pressed = true, jump_held = true })
  expect(o.mode == "swing" and o.gondola == a.id, "the otter hangs on the cabin")

  -- pumped forward, then let go: a vault
  steps(st, 12, { right = true })
  rules.step(st, DT, { right = true, jump_pressed = true, jump_held = true })
  expect(o.mode == "air", "let go")
  expect(st.swing_launches == 1, "one vault is counted")
  expect(o.vx > 100 and o.vy < -180, "forward and up")

  -- on the rope itself, away from the cabins: clamped on, it slides the way it is steered
  local x = span.mid_x + 6
  local y = rules.cable_y(span, x)
  o.mode, o.regrab_id, o.regrab_timer = "air", nil, 0
  o.x, o.y = x, y + 8
  a.x, b.x = span.x0 + 22, span.x1 - 22
  rules.step(st, DT, { right = true, jump_pressed = true, jump_held = true })
  expect(o.mode == "cable", "the otter is clamped on the rope")
  local from = o.x
  steps(st, 10, { right = true })
  expect(o.x > from + 14, "and slides along it")
end

promises["a rescued skier holds the avalanche back, and the chalets lead to victory"] = function()
  local st = rules.new({ seed = 2026, peak = 1 })
  local skier = st.skiers[1]
  local o = st.otter
  expect(skier.rescued == false, "the skier waits")

  st.avalanche_x = 120
  o.snowballs, o.x, o.y = 0, skier.x, skier.y - 8
  rules.step(st, DT, {})
  expect(skier.rescued, "the skier is picked up")
  expect(st.rescued_total == 1 and st.carried == 1, "and counted")
  expect(o.snowballs == rules.MAX_SNOWBALLS, "the snowballs are full again")
  expect(st.avalanche_x < 85, "the avalanche is pushed back")
  expect(st.score >= 500, "500 points or more")

  -- at the chalet the peak is cleared, and after a moment the next begins
  steps(st, 4)
  o.x, o.y = st.chalet_x, st.chalet_y - 6
  rules.step(st, DT, {})
  expect(st.status == "peak_clear", "the peak is cleared")
  steps(st, 110)
  expect(st.status == "playing" and st.peak == 2, "the second peak is played")

  -- the chalet of the last peak is the victory
  rules.load_peak(st, rules.MAX_PEAKS, rules.MAX_HEARTS)
  st.otter.x, st.otter.y = st.chalet_x, st.chalet_y - 6
  rules.step(st, DT, {})
  expect(st.status == "victory", "victory")
  expect(drain(st).victory, "and its fanfare")
end

promises["a snowball shatters an icicle"] = function()
  local st = rules.new({ seed = 2026, peak = 2 })
  local ic = st.icicles[1]
  local o = st.otter
  expect(ic ~= nil and ic.shattered == false, "the second peak has an icicle")

  o.mode, o.x, o.y, o.facing = "air", ic.x - 65, ic.y + 18, 1
  o.snowballs, o.throw_cooldown = rules.MAX_SNOWBALLS, 0
  rules.step(st, DT, { throw_pressed = true })
  expect(#st.snowballs == 1, "one snowball flies")

  for _ = 1, 45 do
    if ic.shattered then break end
    o.y, o.vy = ic.y + 40, 0      -- the otter kept out of the way
    rules.step(st, DT, {})
  end
  expect(ic.shattered, "the icicle is shattered")
  expect(st.icicles_shattered == 1, "and counted")
  expect(st.score >= 200, "200 points or more")
end

promises["the avalanche takes the last heart, and a press starts again"] = function()
  local st = rules.new({ seed = 2026, peak = 1 })
  local o = st.otter
  o.hearts, o.invuln = 1, 0
  st.avalanche_x = o.x + 2
  rules.step(st, DT, {})
  expect(st.status == "gameover" and st.otter.hearts == 0, "the game is over")
  expect(drain(st).gameover, "and heard to be")

  steps(st, 40)
  rules.step(st, DT, { continue_pressed = true })
  expect(st.status == "playing" and st.peak == 1, "a new run on the first peak")
  expect(st.score == 0 and st.otter.hearts == rules.MAX_HEARTS, "from nothing, with every heart")
end

-- the order they are told in
local ORDER = {
  "the same seed and the same inputs give the same run",
  "snow on one cabin sinks it and lifts its partner",
  "a jump off a cabin that is being lifted is a catapult",
  "a cabin's hook swings the otter, and the rope carries it",
  "a rescued skier holds the avalanche back, and the chalets lead to victory",
  "a snowball shatters an icicle",
  "the avalanche takes the last heart, and a press starts again",
}

function init()
  for _, name in ipairs(ORDER) do
    local ok, why = pcall(promises[name])
    if not ok then error(name .. ": " .. tostring(why), 0) end
    print("kept: " .. name)
  end
end
