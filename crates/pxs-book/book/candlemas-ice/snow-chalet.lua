-- Chalet under a thick roof of snow, seen from obliquely above
-- Shows: a mountain house of dark logs on a stone ground floor in the blue hour: a very large snowy roof, one half light and
--   one half in shadow, small windows burning yellow, coloured shutters, a balcony with snow on its rail, a chimney,
--   icicles. As wide, as deep and as high as asked for.
-- How: the look Clear cold evening of Candlemas Ice. The picture is seen from obliquely above, so the roof is two thirds
--   of the house and the wall is short. The roof is only two flat polygons that meet at the ridge, the left one in the
--   light, the right one two tones darker and bluer; a light line along the far edges, a lip of one tone along the
--   front ones, and a few loose flakes near the edges are all its detail: the middle stays empty. The snow's outer
--   edge steps in and out by a pixel. Everything under the roof is small and dark, in violet browns that lean to the
--   sky: logs are rows of dark lines of uneven length, stones are a few lighter rects. Only the windows are warm.
--   For another season give the snow tones a roof's colours (three browns, three slates) and leave the lip away.
-- Subjects: building, snow, light, wood, stone
-- Techniques: flat planes, two-tone roof, oblique view, lit windows, hard-edged tones, uneven edge, icicles
-- Parameters: snow_chalet(x, y, opts): the middle of the foot of its front. opts may hold w (the wall's width, 92), deep
--   (how far the roof runs back, 66), storeys (1 or 2), shutters ("green", "red" or "blue"), dark (true: nobody at
--   home) and seed (where flakes, logs and icicles lie).
-- From: Candlemas Ice, https://pixelart.studio/games/candlemas-ice

local pal = {
  snowDeep = "#3f5196",
  snowShade = "#5a6fb4",
  snowDim = "#7a90cd",
  snowMid = "#9fb1e1",
  snowLight = "#c6d1f1",
  snowBright = "#eef0fb",
  logDark = "#150e24",
  logShade = "#271a34",
  logMid = "#3e2a42",
  logLight = "#5b4050",
  plankMid = "#4c2f42",
  plankLight = "#6e484e",
  stoneDark = "#1c2148",
  stoneShade = "#2f3764",
  stoneMid = "#495383",
  stoneLight = "#6a76a4",
  lampDeep = "#c85a1e",
  lampMid = "#ffb648",
  lampLight = "#ffd97a",
}
local shutter_colours = {
  green = { "#0b2d38", "#114a48", "#1d6d58" },
  red = { "#2c0a26", "#580f2a", "#8f1c2a" },
  blue = { "#0e1440", "#182260", "#24368a" },
}
local floor = math.floor

local function window(x, y, w, h, shut, dark)
  if shut then
    for side = 0, 1 do
      local sx = side == 0 and x - 5 or x + w + 1
      gfx.rect(sx, y - 1, 4, h + 2, shut[2])
      gfx.rect(side == 0 and sx or sx + 3, y - 1, 1, h + 2, side == 0 and shut[3] or shut[1])
    end
  end
  gfx.rect(x - 1, y - 1, w + 2, h + 2, pal.logDark)
  gfx.rect(x, y, w, h, dark and pal.stoneShade or pal.lampLight)
  if not dark then -- somebody's shape, a darker corner: a room and no lamp
    gfx.rect(x + w - 2, y, 2, h, pal.lampMid)
    gfx.pixel(x + w - 1, y + h - 1, pal.lampDeep)
  end
  gfx.rect(x + w // 2, y, 1, h, pal.plankMid)
  gfx.rect(x, y + h // 2 - 1, w, 1, pal.plankMid)
  gfx.rect(x - 2, y + h + 1, w + 4, 1, pal.snowMid)
end

-- logs: a dark wall with a line every four rows, broken into pieces, and a lighter stretch here and there
local function logs(x, y, w, h, seed)
  gfx.rect(x, y, w, h, pal.logShade)
  for row = 0, h // 4 do
    local ly = y + row * 4
    local at = -floor(gfx.hash(row, 1, seed) * 12)
    while at < w do
      local long = 8 + floor(gfx.hash(row, at, seed) * 22)
      local from, to = math.max(0, at), math.min(w, at + long)
      if to > from and ly < y + h then
        gfx.rect(x + from, ly, to - from, 1, gfx.hash(at, row, seed + 1) < 0.45 and pal.logLight or pal.logMid)
        if ly + 1 < y + h then gfx.rect(x + from, ly + 1, math.max(1, to - from - 2), 1, pal.logMid) end
      end
      at = at + long + 1
    end
    if ly + 3 < y + h then gfx.rect(x, ly + 3, w, 1, pal.logDark) end
  end
end

local function stones(x, y, w, h, seed)
  gfx.rect(x, y, w, h, pal.stoneMid)
  gfx.rect(x, y + h - 6, w, 6, pal.stoneDark)
  for row = 0, 1 do
    local at = x + 1 - row * 3
    while at < x + w - 3 do
      local wide = 5 + floor(gfx.hash(at, row, seed) * 6)
      local from, to = math.max(x + 1, at), math.min(x + w - 1, at + wide)
      gfx.rect(from, y + h - 6 + row * 3, to - from, 2, gfx.hash(row, at, seed) < 0.3 and pal.stoneMid or pal.stoneShade)
      at = at + wide + 1
    end
  end
  for i = 1, w // 14 do -- worn places in the plaster
    local px = x + 2 + floor(gfx.hash(i, 3, seed) * (w - 12))
    gfx.rect(px, y + 2 + floor(gfx.hash(i, 4, seed) * (h - 12)), 4 + i % 4, 2, i % 2 == 0 and pal.stoneLight or pal.stoneShade)
  end
end

-- one half of the roof: from the ridge (rx) to the eaves (ex), its near edge falling from ry to ey, `deep` rows back
local function roof_half(rx, ry, ex, ey, deep, plane, edge, lip, seed)
  local side = ex < rx and -1 or 1
  local n = math.abs(ex - rx)
  for i = 0, n do
    local x = rx + side * i
    local y = floor(ry + (ey - ry) * i / n + 0.5)
    local top = y - deep
    gfx.rect(x, top, 1, deep, plane)
    gfx.rect(x, top, 1, 1, edge)
    gfx.rect(x, y, 1, 3, lip)
    gfx.rect(x, y + 3, 1, 2, pal.logDark)
  end
  -- the outer edge goes in and out, a few rows at a time
  local y = ey - deep + 2
  while y < ey - 2 do
    local high = 3 + floor(gfx.hash(y, 5, seed) * 9)
    if gfx.hash(y, 6, seed) < 0.55 then gfx.rect(ex + side, y, 1, math.min(high, ey - 2 - y), side < 0 and plane or pal.snowMid) end
    y = y + high
  end
end

local function snow_chalet(x, y, opts)
  opts = opts or {}
  local w, deep, storeys = opts.w or 92, opts.deep or 66, opts.storeys or 2
  local seed, dark = opts.seed or 3, opts.dark
  local shut = shutter_colours[opts.shutters or "green"]
  local half = w // 2
  local left = x - half
  local rise = floor(w * 0.34) -- how much the roof falls from ridge to eaves
  local stone_h, wood_h = storeys == 2 and 20 or 3, 22
  local eaves = y - stone_h - wood_h -- where the front wall ends and the gable begins

  -- the wall: stone below, logs above, a gable of logs under the roof
  stones(left + 1, y - stone_h, w - 2, stone_h, seed)
  logs(left, eaves, w, wood_h, seed)
  for i = 0, rise - 3 do
    local wide = half * (rise - i) // rise
    gfx.rect(x - wide, eaves - i, wide * 2, 1, i % 4 == 3 and pal.logDark or i % 4 == 0 and pal.logMid or pal.logShade)
  end
  gfx.rect(left, eaves, 1, wood_h, pal.logLight)
  gfx.rect(left + w - 1, eaves, 1, wood_h, pal.logDark)

  -- windows; a balcony where there is a floor below it, else the door stands between the logs
  local rooms = storeys == 1 and 2 or w >= 84 and 3 or 2
  for i = 0, rooms - 1 do
    window(floor(left + w * (i + (storeys == 1 and (i == 0 and 0.35 or 0.65) or 0.5)) / rooms) - 5, eaves + 4, 9, 9, shut, dark)
  end
  if w >= 70 then window(x - 4, eaves - rise + 14, 7, 7, nil, dark) end
  if storeys == 2 then
    local rail = eaves + wood_h - 8
    gfx.rect(left + 2, rail, w - 4, 9, pal.plankMid)
    for i = left + 3, left + w - 4, 3 do
      gfx.rect(i, rail, 2, 8, gfx.hash(i, 7, seed) < 0.6 and pal.plankLight or pal.plankMid)
      gfx.rect(i + 2, rail, 1, 9, pal.logMid)
    end
    gfx.rect(left + 1, rail - 3, w - 2, 1, pal.snowLight)
    gfx.rect(left + 1, rail - 2, w - 2, 2, pal.snowMid)
    gfx.rect(left + 2, rail + 9, w - 4, 2, pal.logDark)
    window(left + 12, y - 13, 9, 7, shut, dark)
    window(left + w - 22, y - 13, 9, 7, shut, dark)
  end
  gfx.rect(x - 9, y - 17, 18, 17, pal.logDark)
  for i = 0, 4 do gfx.rect(x - 7 + i * 3, y - 15, 2, 15, i % 2 == 0 and pal.plankMid or pal.logMid) end
  gfx.rect(x + 5, y - 9, 1, 2, pal.lampMid)
  gfx.rect(x - 11, y, 22, 1, pal.snowLight)
  gfx.rect(x - 11, y + 1, 22, 2, pal.stoneLight)
  gfx.rect(x - 11, y + 3, 22, 1, pal.stoneDark)

  -- the roof lies over it, eaves 12 pixels wider on both sides
  local ry, ey = eaves - rise - 2, eaves + 1
  roof_half(x, ry, x + half + 12, ey, deep, pal.snowDim, pal.snowMid, pal.snowShade, seed)
  roof_half(x, ry, x - half - 12, ey, deep, pal.snowLight, pal.snowBright, pal.snowMid, seed + 1)
  gfx.rect(x, ry - deep + 1, 1, deep, pal.snowMid)
  -- where the wind has turned the snow over: short upright strokes, only on the shaded half, near its lower edge
  for i = 1, 8 do
    local u, up = 0.3 + 0.65 * gfx.hash(i, 11, seed), gfx.hash(i, 12, seed)
    local fx, fy = floor(x + (half + 10) * u), floor(ry + (ey - ry) * u - 4 - deep * 0.45 * up * up)
    local high = 2 + floor(gfx.hash(i, 15, seed) * 7)
    gfx.rect(fx, fy - high, 2, high, pal.snowMid)
    if high > 4 then gfx.rect(fx + 2, fy - high + 3, 1 + i % 2, high - 3, pal.snowMid) end
    if i % 3 == 0 then gfx.rect(fx - 4, fy - high - 3, 5, 1, pal.snowMid) end
  end
  -- icicles
  for i = 1, w // 9 do
    local u = gfx.hash(i, 13, seed) * 2 - 1
    local ix, long = floor(x + u * (half + 8)), 2 + floor(gfx.hash(i, 14, seed) * 4)
    local iy = floor(ry + (ey - ry) * math.abs(u) * (half + 8) / (half + 12)) + 4
    gfx.rect(ix, iy, 1, long, pal.snowMid)
    gfx.pixel(ix, iy, pal.snowBright)
  end

  -- the chimney: its shadow, its stones, its own cap of snow
  local cx, cy = x + floor(half * 0.5), ry - floor(deep * 0.44)
  gfx.poly({ cx - 6, cy - 12, cx, cy - 8, cx, cy + 4, cx - 6, cy - 2 }, pal.snowShade)
  gfx.rect(cx, cy - 11, 12, 16, pal.snowDeep)
  gfx.rect(cx + 1, cy - 2, 10, 8, pal.stoneShade)
  gfx.rect(cx + 7, cy - 2, 4, 10, pal.stoneDark)
  gfx.rect(cx + 2, cy + 1, 4, 1, pal.stoneMid)
  gfx.rect(cx + 1, cy - 10, 10, 8, pal.snowLight)
  gfx.rect(cx + 1, cy - 10, 10, 1, pal.snowBright)
end

return snow_chalet
