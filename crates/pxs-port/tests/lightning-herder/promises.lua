-- What the rules of Lightning Herder promise, held against the rules as the game ships them (scripts/rules.lua and
-- its parts). Each promise sets a situation up by hand, steps the rules and looks at what they made of it. The test
-- (tests/lightning_herder.rs) loads this in place of the game's entry script; a promise that does not hold stops it
-- with its name and what was expected.
local rules = require("rules")
local herder = require("herder")
local circuit = require("circuit")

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

-- the cloud stands still at (x, y)
local function pin(cl, x, y)
  cl.base_x, cl.base_y, cl.rx, cl.ry, cl.x, cl.y = x, y, 0, 0, x, y
end

-- and strikes: `timer` seconds into it
local function strike(cl, timer)
  cl.phase, cl.timer, cl.struck = "surging", timer or 0, false
end

-- a game whose cloud stands right of the middle, with two rods from it to the left tower
local function bridged()
  local st = rules.new({ seed = 2026, storm = 1 })
  pin(st.clouds[1], 196, 126)
  herder.plant_or_recall(st, 186, 126)
  herder.plant_or_recall(st, 124, 126)
  for _, r in ipairs(st.rods) do r.extend, r.grace = 1, 0 end
  return st, st.clouds[1]
end

local promises = {}

promises["the same seed and the same inputs give the same run"] = function()
  local a = rules.new({ seed = 7777, storm = 1 })
  local b = rules.new({ seed = 7777, storm = 1 })
  for i = 0, 119 do
    local inp = {
      left = i < 40, up = i >= 20 and i < 65, right = i >= 55 and i < 100,
      plant_pressed = i == 25 or i == 70, dash_pressed = i == 85,
    }
    rules.step(a, DT, inp)
    rules.step(b, DT, inp)
  end
  expect(a.herder.x == b.herder.x and a.herder.y == b.herder.y, "the herder stands where it stood")
  expect(#a.rods == #b.rods, "as many rods")
  expect(a.clouds[1].x == b.clouds[1].x, "the cloud where it was")
  expect(a.score == b.score, "the same score")
end

promises["a rod comes out of the ground, is pulled out by who stands on it, and the oldest makes room"] = function()
  local st = rules.new({ seed = 2026, storm = 1 })
  expect(st.max_rods == 5, "five rods in the first storm")
  expect(herder.plant_or_recall(st, 120, 110) == "planted", "the first is planted")
  expect(#st.rods == 1 and st.rods[1].extend < 0.5, "and is still short")
  steps(st, 15)
  expect(st.rods[1].extend == 1, "a quarter of a second later it stands")
  expect(herder.plant_or_recall(st, 121, 110) == "recalled", "right on top of it the same key pulls it out")
  expect(#st.rods == 0, "and it is gone")
  for i = 0, st.max_rods + 1 do herder.plant_or_recall(st, 60 + i * 38, 130) end
  expect(#st.rods == st.max_rods, "never more rods than the storm gives")
  expect(st.rods_planted == st.max_rods + 3, "every planted one is counted")
end

promises["lightning runs from the cloud over two rods into a tower"] = function()
  local st, cloud = bridged()
  local tower = st.towers[1]
  st.herder.x, st.herder.y = 192, 180
  strike(cloud)
  local before = st.score
  steps(st, 36)
  expect(cloud.grounded, "the circuit is grounded")
  expect(cloud.hops == 2, "over two rods")
  local reached = false
  for _, id in ipairs(cloud.reached) do reached = reached or id == tower.id end
  expect(reached, "into the left tower")
  expect(tower.charge > 15, "which takes charge")
  expect(st.score > before + 200, "and that is worth points")
  expect(st.combo >= 1, "and a combo")
  expect(st.herder.hearts == rules.MAX_HEARTS, "who stands aside is not hurt")
  expect(drain(st).arc_surge, "the strike is heard")
end

promises["a live line burns who stands in it, and a dash through it is safe and worth points"] = function()
  local st, cloud = bridged()
  local h = st.herder
  strike(cloud)
  circuit.recompute(st)
  h.x, h.y, h.invuln = 155, 126, 0
  steps(st, 1)
  expect(h.hearts == rules.MAX_HEARTS - 1 and h.shock > 0, "the line between the rods burns")
  expect(drain(st).fried, "and is heard")

  steps(st, 10)
  h.invuln, h.shock, h.dash_cooldown, h.x, h.y = 0, 0, 0, 155, 142
  local hearts, score = h.hearts, st.score
  steps(st, 1, { up = true, dash_pressed = true })
  steps(st, 10)
  expect(h.hearts == hearts, "a dash north through the same line costs nothing")
  expect(st.arc_grazes >= 1 and st.score >= score + 150, "and brings the points of a graze")
  expect(drain(st).arc_graze, "with its sound")
end

promises["a rod that leads nowhere melts at the second strike"] = function()
  local st = rules.new({ seed = 2026, storm = 1 })
  local cloud = st.clouds[1]
  pin(cloud, 192, 92)
  herder.plant_or_recall(st, 192, 92)
  st.rods[1].extend = 1
  st.herder.x, st.herder.y = 192, 180
  strike(cloud, cloud.surge_time - 0.04)
  steps(st, 5)
  expect(#st.rods == 1 and st.rods[1].overload == 1, "the first strike heats it")
  expect(drain(st).ungrounded, "and says so")
  strike(cloud, cloud.surge_time - 0.04)
  steps(st, 5)
  expect(#st.rods == 0, "the second melts it")
  expect(drain(st).rod_pop, "with a pop")
end

promises["full towers win a storm and give a heart back, and the fifth storm is the victory"] = function()
  local st = rules.new({ seed = 2026, storm = 1 })
  local function fill()
    for _, t in ipairs(st.towers) do t.charge, t.charged = t.max_charge, true end
  end
  expect(st.storm == 1, "the first storm")
  st.herder.hearts = 2
  fill()
  steps(st, 100)
  expect(st.storm == 2, "the second storm follows")
  expect(st.herder.hearts == 3, "with a heart back")
  expect(#st.towers == 3 and #st.clouds == 2, "and three towers under two clouds")
  rules.load_storm(st, rules.MAX_STORMS)
  fill()
  steps(st, 105)
  expect(st.status == "victory", "the last storm won is the victory")
  expect(drain(st).victory, "and is heard")
end

promises["three hits end the run, and a new one begins from nothing"] = function()
  local st = rules.new({ seed = 2026, storm = 1 })
  local cloud, h = st.clouds[1], st.herder
  pin(cloud, 192, 126)
  for hit = 1, rules.MAX_HEARTS do
    h.x, h.y, h.invuln, h.shock = 192, 126, 0, 0
    strike(cloud)
    steps(st, 1)
    expect(h.hearts == rules.MAX_HEARTS - hit, "each strike costs a heart")
    steps(st, 10)
  end
  expect(st.status == "gameover", "the third ends it")
  steps(st, 40)
  steps(st, 1, { continue_pressed = true })
  expect(st.status == "playing" and st.herder.hearts == rules.MAX_HEARTS, "a press begins again")
  expect(st.score == 0 and st.storm == 1 and #st.rods == 0, "from nothing")
end

function init()
  for name, promise in pairs(promises) do
    local ok, why = pcall(promise)
    if not ok then error(name .. ": " .. tostring(why)) end
    print("kept: " .. name)
  end
end
