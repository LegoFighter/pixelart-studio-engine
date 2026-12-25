-- What the rules of Matchbox Rally promise, held against the rules as the game ships them (scripts/rules.lua).
-- Each promise sets a situation up by hand, steps the rules and looks at what they made of it. The test
-- (tests/matchbox_rally.rs) loads this in place of the game's entry script; a promise that does not hold stops it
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

-- the player's car, put somewhere with a speed
local function put(st, x, y, vx, vy)
  local p = st.player
  p.x, p.y, p.vx, p.vy = x, y, vx, vy
  return p
end

local promises = {}

promises["the band is pulled back with the pointer and shoots the car the other way"] = function()
  local st = rules.new({ seed = 2026, bench = 1 })
  rules.step(st, DT, { held = true, pressed = true, x = 160, y = 110 })
  expect(st.aiming, "a press takes hold of the band")

  -- to the left: the car is to fly to the right
  steps(st, 8, { held = true, x = 112, y = 110 })
  expect(st.tension > 0.8, "the band is stretched")
  expect(math.cos(st.aim) > 0.95, "and aims away from the pull")

  rules.step(st, DT, { released = true, x = 112, y = 110 })
  expect(not st.aiming, "let go")
  expect(st.player.vx > 220, "the car shoots to the right")
  expect(#st.waves > 0, "a wave marks the shot")
  expect(drain(st).snap, "the snap is heard")
end

promises["a ruler throws the car back faster, fills the band and counts in the chain"] = function()
  local st = rules.new({ seed = 2026, bench = 1 })
  -- just under the ruler in the middle of the bench, fast, up and to the right
  local p = put(st, 300, 248, 90, -170)
  st.band = 0.2
  steps(st, 12)
  expect(p.vy > 80, "thrown back down")
  expect(st.chain >= 1 and st.banks >= 1, "one bank is counted")
  expect(st.band > 0.5, "the band is filled up")
  expect(st.score > 0, "there are points for it")
  expect(drain(st).bank_ruler, "the ruler is heard")
end

promises["a roll of tape gives way and slings the car back"] = function()
  local st = rules.new({ seed = 2026, bench = 1 })
  local roll = st.rolls[1]
  local p = put(st, roll.x + roll.radius + 14, roll.y, -150, -30)
  st.band = 0.1
  steps(st, 10)
  expect(p.vx > 150, "slung back faster than it came")
  expect(roll.squish > 0, "the roll is still springing")
  expect(st.chain >= 1, "it counts in the chain")
  expect(st.band > 0.55, "the band is filled up")
  expect(drain(st).bank_tape, "the roll is heard")
end

promises["a pencil is a ramp over the glue"] = function()
  local st = rules.new({ seed = 2026, bench = 1 })
  local p = put(st, 358, 78, -210, 0)
  local highest = 0
  for _ = 1, 28 do
    rules.step(st, DT, {})
    highest = math.max(highest, p.z)
  end
  expect(highest > 12, "the car flies")
  expect(st.jumps >= 1, "one jump is counted")
  expect(st.score > 0, "there are points for it")
  expect(drain(st).ramp_launch, "the ramp is heard")
end

promises["the gates give time, four make a lap, the laps clear the bench and lead to the next"] = function()
  local st = rules.new({ seed = 2026, bench = 1 })
  local p = st.player
  -- (the gates are counted from 0, the start and finish)
  local function through(...)
    for _, i in ipairs({ ... }) do
      local g = st.gates[i + 1]
      put(st, (g.x1 + g.x2) * 0.5 - g.dir_x * 14, (g.y1 + g.y2) * 0.5 - g.dir_y * 14, g.dir_x * 220, g.dir_y * 220)
      steps(st, 12)
    end
  end
  local before = st.clock
  through(1)
  expect(p.next_gate == 2, "the next gate is the next one")
  expect(st.clock > before - 0.5, "the gate gave its time")
  through(2, 3, 0)
  expect(p.lap == 2, "the second lap")
  through(1, 2, 3, 0)
  expect(st.status == "stage_clear", "the bench is cleared")

  rules.step(st, DT, { go_on = true })
  expect(st.bench == 2 and st.status == "playing", "and the next one begins")
  expect(#rules.BENCHES == 4, "there are four")
end

promises["the clock runs out, the run is over, and the next one begins clean"] = function()
  local st = rules.new({ seed = 2026, bench = 1 })
  st.clock = 0.08
  steps(st, 10)
  expect(st.status == "gameover", "the run is over")
  expect(st.clock == 0, "the clock stands at nothing")
  expect(drain(st).gameover, "the end is heard")

  rules.step(st, DT, { go_on = true })
  expect(st.status == "playing" and st.score == 0 and st.bench == 1, "a new run, no points, the first bench")
  expect(st.clock == rules.BENCHES[1].start_time, "its whole time on the clock")
end

promises["the same seed and the same inputs give the same run"] = function()
  local function play()
    local st = rules.new({ seed = 4242, bench = 2 })
    for i = 0, 179 do
      rules.step(st, DT, {
        right = i < 70,
        up = i >= 70 and i < 140,
        charge_held = i >= 10 and i < 32,
        charge_pressed = i == 10,
        charge_released = i == 32,
        drift_held = i >= 90 and i < 110,
      })
    end
    local seen = { st.player.x, st.player.y, st.player.z, st.score, st.clock }
    for _, r in ipairs(st.rivals) do
      seen[#seen + 1] = r.x
      seen[#seen + 1] = r.y
    end
    return seen
  end
  local a, b = play(), play()
  expect(#a == #b and #a > 5, "as many cars")
  for i = 1, #a do expect(a[i] == b[i], "number " .. i .. " is the same") end
end

-- the order they are told in
local ORDER = {
  "the band is pulled back with the pointer and shoots the car the other way",
  "a ruler throws the car back faster, fills the band and counts in the chain",
  "a roll of tape gives way and slings the car back",
  "a pencil is a ramp over the glue",
  "the gates give time, four make a lap, the laps clear the bench and lead to the next",
  "the clock runs out, the run is over, and the next one begins clean",
  "the same seed and the same inputs give the same run",
}

function init()
  for _, name in ipairs(ORDER) do
    local ok, why = pcall(promises[name])
    if not ok then error(name .. ": " .. tostring(why), 0) end
    print("kept: " .. name)
  end
end
