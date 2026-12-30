-- Small person, clean from near
-- Shows: people of a harbour town, 28 pixels high with a large head: short hair, curls or long hair, a straw hat, trousers
--   or a skirt, any colours; standing, walking, waving, carrying a crate; looking to the lower left or the lower right.
-- How: the look Harbour at noon of Mango Tide. Set on the pixel grid (recipes.grid), so nothing falls apart when one looks
--   closely. Every part is a small drawing of letters; it is filled with two or three steps of its own row of colours, the
--   light from the upper left, never with dots. An arm that hangs before the coat has a dark row of pixels round it. Then
--   single pixels are taken in, one dark line goes round everything, and the face is set by hand on top: eyes two wide
--   and three high with a white pixel, a cheek, a mouth when somebody is glad. The other side is the same drawing turned
--   over before the light falls on it. Every picture is made once and kept.
--   Other people: change the letters of the hair, the colours, what is worn; keep the skull and the eyes where they are.
-- Subjects: character, cloth
-- Techniques: pixel grid, drawing of letters, colour steps, dark outline, face by hand, poses, walk cycle
-- Parameters: harbour_folk(x, y, pose, time, look): the ground between the feet; pose "stand" (default), "walk", "wave" or
--   "carry"; time in seconds; look = { skin, hair, top, legs, shoes = "#rrggbb", cut = "short" | "curls" | "long",
--   hat = "#rrggbb" (a straw hat with a band of that colour), skirt = true, right = true: looks to the right }.
-- From: Mango Tide, https://pixelart.studio/games/mango-tide

local grid = require("recipes.grid")
local INK, WHITE, CHEEK, MOUTH = "#1c1440", "#ffffff", "#f27f6e", "#a8324e"
local STRAW, CRATE, FRUIT = "#ffc93c", "#c8794a", "#ff8a3c"
local W, H, FOOT = 26, 34, 32 -- the picture; the middle lies between the columns 12 and 13

local SKULL = {
  "....SSSSSS....",
  "..SSSSSSSSSS..",
  ".SSSSSSSSSSSS.",
  ".SSSSSSSSSSSS.",
  "SSSSSSSSSSSSSS",
  "SSSSSSSSSSSSSS",
  "SSSSSSSSSSSSSS",
  "SSSSSSSSSSSSSS",
  "SSSSSSSSSSSSSS",
  ".SSSSSSSSSSSS.",
  "..SSSSSSSSSS..",
  "....SSSSSS....",
}
local HAIR = { -- how far it begins to the left of the skull and above it, and the hair
  short = { 0, 1, {
    "....HHHHHH....",
    "..HHHHHHHHHH..",
    ".HHHHHHHHHHHH.",
    "HHHHHHHHHHHHHH",
    "HHHHHHHHHHHHHH",
    "HHHHHHHHHHHHHH",
    "HH.HHH..HHHHHH",
    "H...H....HHHHH",
    "..........HHHH",
    "...........HHH",
    "............HH",
  } },
  curls = { 1, 3, {
    "....HHH.HHH....",
    "..HHHHHHHHHHH..",
    ".HHHHHHHHHHHHH.",
    "HHHHHHHHHHHHHHH",
    "HHHHHHHHHHHHHHH",
    "HHHHHHHHHHHHHHH",
    "HHHHHHHHHHHHHHH",
    "HHHHH.HHHHHHHHH",
    "HH.H...HH.HHHHH",
    "HH........HHHHH",
    "HH.........HHHH",
    ".H.........HHH.",
    "............H..",
  } },
  long = { 0, 1, {
    "....HHHHHH....",
    "..HHHHHHHHHH..",
    ".HHHHHHHHHHHH.",
    "HHHHHHHHHHHHHH",
    "HHHHHHHHHHHHHH",
    "HHHHHHHHHHHHHHH",
    "HHH.HHH.HHHHHHH",
    "HH...H...HHHHHH",
    "H.........HHHHH",
    "H.........HHHHH",
    "HH........HHHHH",
    "HH........HHHHH",
    ".H........HHHHH",
    "..........HHHH.",
    "..........HHH..",
  } },
}
local HAT = {
  ".......HHHHHH.......",
  "......HHHHHHHH......",
  ".....HHHHHHHHHH.....",
  ".....bbbbbbbbbb.....",
  "..HHHbbbbbbbbbbHHH..",
  "HHHHHHHHHHHHHHHHHHHH",
  "HHHHHHHHHHHHHHHHHHHH",
  "..HHHHHHHHHHHHHHHH..",
}
local COAT = { ".TTTTTT.", "TTTTTTTT", "TTTTTTTT", "TTTTTTTT", "TTTTTTTT", "TTTTTTTT", "TTTTTTTT" }
local SKIRT = { "..LLLLLLLL..", ".LLLLLLLLLL.", ".LLLLLLLLLL.", "LLLLLLLLLLLL" }
local BOX = {
  "..aab.aabb..",
  ".aaabbaabbb.",
  "hhhhhhhhhhhh",
  "hHHHHHHHHHHh",
  "hllllllllllh",
  "hHHHHHHHHHHh",
  "hhhhhhhhhhhh",
}
-- both arms, the one in front and the one behind: { x, y below the shoulder, sleeve A and hand S }
local ARMS = {
  stand = { { 6, 0, { ".AA", "AAA", "AAA", "AAA", "SSS", "SS." } }, { 17, 0, { "AA.", "AAA", "AAA", "AAA", "SSS", ".SS" } } },
  wave = { { 1, -6, { "SS.......", "SSS......", ".AAA.....", ".AAAA....", "..AAAA...", "...AAAAA.", "....AAAAA" } }, { 17, 0, { "AA.", "AAA", "AAA", "AAA", "SSS", ".SS" } } },
  carry = { { 5, 0, { "..AA", ".AAA", "AAA.", "AAA.", ".SSS" } }, { 17, 0, { "AA..", "AAA.", ".AAA", ".AAA", "SSS." } } },
}
-- the walk, four pictures: how high the front foot and the back foot are, how the arms swing, how high the body is
local WALK = { { 2, 0, 1, 1 }, { 0, 0, 0, 0 }, { 0, 2, -1, 1 }, { 0, 0, 0, 0 } }

local function mirrored(x, rows)
  local wide, out = 0, {}
  for _, r in ipairs(rows) do wide = math.max(wide, #r) end
  for i, r in ipairs(rows) do out[i] = (r .. (" "):rep(wide - #r)):reverse() end
  return W - x - wide, out
end

local function paint(look, pose, step)
  local c = grid.canvas(W, H)
  local skin, hair = grid.ramp(look.skin or "#eda57a"), grid.ramp(look.hair or "#5a3a4a")
  local top, legs, shoes = grid.ramp(look.top or "#ff6f61"), grid.ramp(look.legs or "#4f5fc4"), grid.ramp(look.shoes or "#fff4e0")
  local function lay(x, y, rows, letters, ramp, how)
    if look.right then x, rows = mirrored(x, rows) end
    local mask = c:drawn(x, y, rows, letters)
    how.line = false
    c:fill(mask, ramp, how)
    return mask
  end
  local cloth = { form = 4, from = 3, to = 4 }
  local walk = pose == "walk" and WALK[step] or { 0, 0, 0, pose == "stand" and step == 2 and 1 or 0 }
  local neck, waist = FOOT - 12 - walk[4], FOOT - 6

  -- legs and shoes: the one behind a step darker
  for i = 2, 1, -1 do
    local x, foot = i == 1 and 9 or 14, FOOT - 2 - walk[i]
    local leg = {}
    for n = 1, foot - waist + walk[4] do leg[n] = i == 1 and "LLLL" or "LLL" end
    lay(x, waist - walk[4], leg, "L", look.skirt and skin or legs, { level = i == 1 and 4 or 3 })
    lay(x - (i == 1 and 2 or 1), foot, { ".BBBB", i == 1 and "BBBBB" or ".BBBB" }, "B", shoes, { level = i == 1 and 4 or 3 })
  end

  -- the coat, the skirt, what is carried, the arms
  local body = lay(9, neck, COAT, "T", top, cloth)
  if look.skirt then body = body + lay(7, waist - walk[4], SKIRT, "L", legs, cloth) end
  local held
  if pose == "carry" then
    local wood, fruit = grid.ramp(CRATE), grid.ramp(FRUIT)
    held = lay(7, neck + 1, BOX, "h", wood, { level = 2 }) + lay(7, neck + 1, BOX, "H", wood, { level = 4 }) + lay(7, neck + 1, BOX, "l", wood, { level = 3 })
    held = held + lay(7, neck + 1, BOX, "a", fruit, { level = 4 }) + lay(7, neck + 1, BOX, "b", fruit, { level = 3 })
  end
  for i, arm in ipairs(ARMS[pose] or ARMS.stand) do
    local y = neck + arm[2] + (i == 1 and walk[3] or -walk[3])
    if pose == "wave" and i == 1 and step == 2 then y = y + 1 end
    local sleeve = lay(arm[1], y, arm[3], "A", top, { level = i == 1 and 4 or 3 })
    local whole = sleeve + lay(arm[1], y, arm[3], "S", skin, { level = 4 })
    c:tint((whole:grow() - whole) * (held and body - held or body), 2) -- a dark row between the arm and the coat
  end

  -- the head: the skull and its shadow on the coat, the hair and its shadow on the brow, the hat
  local x, y = 6, neck - 11
  local face = lay(x, y, SKULL, "S", skin, { form = grid.egg(13, y + 5, 9, 8), from = 3, to = 4, bias = 0.25 })
  c:tint((face:move(0, 1) - face) * body, 2)
  local cut = HAIR[look.cut or "short"]
  local mane = lay(x - cut[1], y - cut[2], cut[3], "H", hair, { form = 5, from = 2, to = 4 })
  c:shade((mane:move(0, 1) - mane) * face, -1)
  if look.hat then
    lay(x - 3, y - 4, HAT, "H", grid.ramp(STRAW), { form = 3, from = 3, to = 5 })
    lay(x - 3, y - 4, HAT, "b", grid.ramp(look.hat), { form = grid.pillar(13, 7), from = 2, to = 4 })
  end
  c:tidy()
  c:outline()

  -- by hand
  local eyes = { ".ee...ee....", ".we...we....", ".ee...ee....", "cc.....cc...", pose == "wave" and "...mm" or nil }
  local at = x + 1
  if look.right then at, eyes = mirrored(at, eyes) end
  c:put(at, y + 5, eyes, { e = INK, w = WHITE, c = CHEEK, m = MOUTH })
  return c
end

local made = {}
local PARTS = { "skin", "hair", "top", "legs", "shoes", "cut", "hat", "skirt", "right" }

local function harbour_folk(x, y, pose, time, look)
  pose, time, look = pose or "stand", time or 0, look or {}
  local step = pose == "walk" and math.floor(time * 8) % 4 + 1 or pose == "wave" and math.floor(time * 5) % 2 + 1 or pose == "stand" and math.floor(time * 1.6) % 2 + 1 or 1
  local key = pose .. step
  for _, part in ipairs(PARTS) do key = key .. "/" .. tostring(look[part]) end
  if not made[key] then
    local rows, colours = paint(look, pose, step):art()
    made[key] = gfx.art(rows, colours)
  end
  gfx.draw(made[key], math.floor(x) - W // 2, math.floor(y) - FOOT)
end

return harbour_folk
