-- Draws the six drawings of Matchbox Rally that the game has a quicker version of (scripts/art/), each at sixty
-- places, angles, sizes and moments, and every one of them twice: in one step with the book's own code
-- (scripts/book/, put there by the test), in the next with the game's. The test (tests/matchbox_rally.rs) loads this
-- in place of the game's entry script and compares the two pictures.
local DRAWINGS = { "wooden_ruler", "checkered_tape", "pencil_ramp", "masking_tape_roll", "glue_puddle", "tin_car" }
local PER = 60

local PAINT = { deep = "#0f4a44", mid = "#1f8f7f", bright = "#3fd0b4", hot = "#b4fff0", stripe = "#fffcf5" }

local quick, book = {}, {}
local at = -1 -- which picture this is: two for each case

-- the arguments of a case: those of the book's version, then those of the game's
local CASES = {}

function CASES.wooden_ruler(r, camx, camy)
  local x, y, a, len = camx + r(-40, 424), camy + r(-40, 256), r(0, 6.3), r(40, 240)
  if r(0, 1) < 0.3 then a = 0 end
  local flash = r(0, 1) < 0.5 and 0 or r(0, 1)
  local args = { x, y, x + math.cos(a) * len, y + math.sin(a) * len, r(4, 7), camx, camy, flash }
  return args, args
end

function CASES.checkered_tape(r, camx, camy)
  local x, y, a, len = camx + r(-20, 404), camy + r(-20, 236), r(0, 6.3), r(40, 110)
  if r(0, 1) < 0.5 then a = r(0, 1) < 0.5 and 0 or math.pi / 2 end
  local finish, next, passed, time = r(0, 1) < 0.4, r(0, 1) < 0.4, r(0, 1) < 0.4, r(0, 90)
  local x2, y2 = x + math.cos(a) * len, y + math.sin(a) * len
  return { x, y, x2, y2, camx, camy, { isFinish = finish, isNext = next, passed = passed, time = time } },
    { x, y, x2, y2, camx, camy, { finish = finish, next = next, passed = passed, time = time } }
end

function CASES.pencil_ramp(r, camx, camy)
  local a = r(0, 6.3)
  local args = { camx + r(-20, 404), camy + r(-20, 236), a, r(36, 54), r(5, 8), -math.sin(a), math.cos(a), camx, camy, r(0, 90), r(0, 1) < 0.5 and 0 or r(0, 1) }
  return args, args
end

function CASES.masking_tape_roll(r, camx, camy)
  local args = { camx + r(-20, 404), camy + r(-20, 236), r(16, 26), camx, camy, r(0, 1) < 0.4 and 0 or r(0, 1), r(0, 90) }
  return args, args
end

function CASES.glue_puddle(r, camx, camy)
  local args = { camx + r(-20, 404), camy + r(-20, 236), r(14, 30), r(10, 22), camx, camy }
  return args, args
end

function CASES.tin_car(r, camx, camy)
  local x, y, z, a = camx + r(-20, 404), camy + r(-20, 236), r(0, 1) < 0.5 and 0 or r(0, 30), r(-7, 7)
  local drifting, boosting, flash, spin, player, ready = r(0, 1) < 0.5, r(0, 1) < 0.5, r(0, 0.6), r(0, 40), r(0, 1) < 0.5, r(0, 1) < 0.5
  return { x, y, z, a, PAINT, camx, camy, { drifting = drifting, boosting = boosting, hitFlash = flash, wheelSpin = spin, isPlayer = player, bandReady = ready } },
    { x, y, z, a, PAINT, camx, camy, { drifting = drifting, boosting = boosting, hit_flash = flash, wheel_spin = spin, is_player = player, band_ready = ready } }
end

function init()
  for _, name in ipairs(DRAWINGS) do quick[name], book[name] = require("art." .. name), require("book." .. name) end
end

function update()
  at = at + 1
end

function draw()
  gfx.clear("oakMid")
  if at < 0 then return end
  local case = at // 2
  local name = DRAWINGS[case // PER + 1]
  if not name then return end
  local rng = math.rng(977 * case + 13)
  local function r(from, to) return from + (to - from) * rng:next() end
  local camx, camy = r(0, 236), r(0, 144)
  if case % 3 == 0 then camx, camy = math.floor(camx), math.floor(camy) end
  local theirs, mine = CASES[name](r, camx, camy)
  if at % 2 == 0 then
    print(name .. " " .. case)
    book[name](table.unpack(theirs))
  else
    quick[name](table.unpack(mine))
  end
end
