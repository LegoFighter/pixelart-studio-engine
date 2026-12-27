-- Wooden plank floor with sunlight falling on it
-- Shows: the floor of a room seen from above, a whole screen: long polished planks in four browns, laid staggered,
--   with grain, dark joints and brass nails at their ends; two slanted bands of sun from a window lie on it and dust
--   drifts in them. A brass frame with corner knobs goes round it, red wallpaper strips stand left and right.
-- How: a plank is 72 x 12: a flat tone picked by gfx.hash from four browns, one lighter line along its top and one
--   darker along its bottom, and a joint left dark round it; every row is shifted by another offset, so no two joints
--   meet. Grain is runs of 4 pixels, one in six a little darker, one in eight a little lighter, mixed only 12 to 16
--   per cent: more would be noise. The sunlight is a slanted band of cream added over everything with
--   gfx.blend("add"), only 12 to 14 per cent strong, its last pixels a checkerboard: the planks keep their colours
--   and just get brighter. All of it is painted once into a gfx.canvas; only the dust moves. The same planks in grey
--   make a jetty, a bridge or a veranda; in short squares, a stone path or cobbles.
-- Subjects: ground, wood, tile, light, backdrop, building
-- Techniques: canvas, hashed tones, staggered planks, wood grain, bevel, light shafts, additive blend, dither, dust
--   motes, top-down floor, house interior
-- Parameters: plank_floor(time, room): time in seconds, for the dust; room, a whole number from 0 on: another lay of
--   planks. It fills a screen of 384 x 216; the floor is x = 24 to 359, y = 24 to 191.
-- From: Domino Saboteur, https://pixelart.studio/games/domino-saboteur

local pal = {
  ink = "#160e0a",
  mahogVoid = "#2e221b",
  mahogDeep = "#42271b",
  mahogDark = "#5e3623",
  mahogMid = "#7d4a2d",
  mahogWarm = "#9c5e38",
  mahogLight = "#be7949",
  mahogSun = "#dea062",
  sunBeam = "#fff0ba",
  velvetDeep = "#47131d",
  velvetMid = "#822030",
  brassDark = "#80521a",
  brassMid = "#bd8128",
  brassGold = "#eba834",
  brassBright = "#ffdf66",
  brassSpec = "#fffbe6",
}

local SCREEN_W, SCREEN_H = 384, 216
local X, Y, W, H = 24, 24, 336, 168 -- the floor
local LONG, HIGH = 72, 12 -- a plank with its joint

local function round(v)
  return math.floor(v + 0.5)
end

local function wallpaper(x)
  gfx.rect(x, Y, 24, H, pal.mahogDeep)
  gfx.panel(x + 3, Y + 4, 18, H - 8, pal.velvetDeep, pal.brassDark, pal.brassMid)
  for y = Y + 14, Y + H - 13, 20 do
    gfx.rect(x + 11, y - 2, 3, 5, pal.velvetMid)
    gfx.pixel(x + 12, y, pal.brassGold)
    for _, d in ipairs({ { 0, -3 }, { -2, 0 }, { 2, 0 }, { 0, 3 } }) do
      gfx.pixel(x + 12 + d[1], y + d[2], pal.brassMid)
    end
  end
end

-- one plank: its left joint is at x0 of the floor, number and row tell it apart from the others
local function plank(x0, row, number, room)
  local from, to = math.max(0, x0 + 1), math.min(W - 1, x0 + LONG - 1) -- cut off at the walls
  if from > to then return end
  local w, top = to - from + 1, Y + row * HIGH
  local h = gfx.hash(number, row, 701 + room * 31)
  local tone = h < 0.25 and pal.mahogDark or h < 0.62 and pal.mahogMid or h < 0.88 and pal.mahogWarm or pal.mahogLight

  gfx.rect(X + from, top + 1, w, 1, gfx.mix(tone, pal.mahogLight, 0.24))
  gfx.rect(X + from, top + 2, w, HIGH - 3, tone)
  gfx.rect(X + from, top + HIGH - 1, w, 1, gfx.mix(tone, pal.mahogDeep, 0.28))

  local darker, lighter = gfx.mix(tone, pal.mahogDeep, 0.16), gfx.mix(tone, pal.mahogSun, 0.12)
  for y = top + 2, top + HIGH - 2 do
    for run = from // 4, to // 4 do
      local grain = gfx.hash(run, y, number + 13)
      if grain > 0.82 or grain < 0.12 then
        local a, b = math.max(from, run * 4), math.min(to, run * 4 + 3)
        gfx.rect(X + a, y, b - a + 1, 1, grain > 0.82 and darker or lighter)
      end
    end
  end

  for _, x in ipairs({ x0 + 3, x0 + LONG - 3 }) do -- the nails
    if x >= from and x <= to then
      gfx.pixel(X + x, top + 3, pal.brassDark)
      gfx.pixel(X + x, top + HIGH - 3, pal.brassDark)
    end
  end
end

local function planks(room)
  gfx.rect(X, Y, W, H, pal.mahogDeep) -- the joints
  for row = 0, H // HIGH - 1 do
    local shift = row % 2 * 36 + (row * 17 + room * 11) % 24
    for number = 0, (W + shift) // LONG do plank(number * LONG - shift, row, number, room) end
  end
  -- a faint brass dot every 24 pixels: a grid for things that stand on it
  for y = Y + 24, Y + H - 1, 24 do
    for x = X + 24, X + W - 1, 24 do
      gfx.pixel(x, y, pal.brassMid, 0.38)
      gfx.pixel(x - 1, y, pal.mahogDeep, 0.28)
      gfx.pixel(x, y - 1, pal.mahogDeep, 0.28)
    end
  end
end

local function brass_frame()
  gfx.frame(X - 2, Y - 2, W + 4, H + 4, pal.ink)
  gfx.frame(X - 1, Y - 1, W + 2, H + 2, pal.brassGold)
  for _, x in ipairs({ X - 1, X + W }) do
    for _, y in ipairs({ Y - 1, Y + H }) do
      gfx.rect(x - 2, y - 2, 5, 5, pal.brassDark)
      gfx.rect(x - 1, y - 1, 3, 3, pal.brassBright)
      gfx.pixel(x, y, pal.brassSpec)
    end
  end
end

-- a band of sun: it moves right by 0.42 of a pixel a row; at its edges it is weaker and only every second pixel
local function sunbeam(left, width, strength)
  for dy = 0, H - 1 do
    local x0 = math.max(X, X + left + math.floor(dy * 0.42))
    local x1 = math.min(X + W, x0 + width) - 1
    for x = x0, x1 do
      local part = math.min(1, (math.min(x - x0, x1 - x) + 1) / 6)
      if part > 0.7 or (x + Y + dy) % 2 == 0 then gfx.pixel(x, Y + dy, pal.sunBeam, strength * part) end
    end
  end
end

local floor_image, painted_for -- the floor on a canvas, and the room it was painted for

local function still_floor(room)
  floor_image = floor_image or gfx.canvas(SCREEN_W, SCREEN_H)
  if painted_for ~= room then
    painted_for = room
    local was = gfx.target(floor_image)
    gfx.clear(pal.mahogVoid)
    wallpaper(0)
    wallpaper(SCREEN_W - 24)
    planks(room)
    brass_frame()
    local pen = gfx.blend("add")
    sunbeam(22, 64, 0.14)
    sunbeam(170, 78, 0.12)
    gfx.blend(pen)
    gfx.target(was)
  end
  return floor_image
end

local function plank_floor(time, room)
  gfx.draw(still_floor(room), 0, 0)
  local pen = gfx.blend("add")
  for i = 0, 15 do
    local x = gfx.hash(i, 19, 991) * 270 + math.sin(time * 0.7 + i * 1.9) * 10 + time * 3.5
    local y = gfx.hash(i, 47, 317) * (H - 24) + math.cos(time * 0.55 + i * 2.3) * 6
    local shine = 0.25 + 0.35 * (0.5 + 0.5 * math.sin(time * 2.1 + i * 1.7))
    gfx.pixel(round(X + 36 + math.fmod(x, W - 72)), round(Y + 12 + math.fmod(y, H - 24)), pal.sunBeam, shine)
  end
  gfx.blend(pen)
end

return plank_floor
