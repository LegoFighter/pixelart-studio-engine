-- River through a green meadow with footbridges
-- Shows: open country in the sun, seen from above, a whole screen: a winding canal like a small river between brick
--   banks, glints running down it, two wooden footbridges across, a little sailing boat; round it a plain green
--   meadow with a few tufts of grass, cut into fields by narrow ditches, and six garden beds of tulips in rows whose
--   blossoms sway. Far away a line of trees with a church and a windmill under a blue sky with clouds.
-- How: the ground lies flat and only the top strip looks to the horizon; that is enough depth for a map seen from
--   above. The river is drawn row by row: its middle is one sine of y, and round it stand the same few pixels in
--   every row: dark and mid brick left, light brick right, water dark at the left bank and light at the right one. So
--   any path, street or stream that winds is one function of y; for a path take sand tones, for a hedge greens. A
--   glint is three white pixels in the rows where a sine that travels down is near its top. A bridge: a dark rect for
--   the shadow, a lighter one in it, a dark line every three pixels for the planks, a cream line at the upper edge
--   where the sun falls. A bed: rows of blossoms, each a pixel of colour beside a dark or light one, on a dark soil
--   rect, shifted by a sine. The meadow is one dithered gradient of three greens and kept plain, for things to stand
--   on; where nothing stands it needs more: tufts in clumps, stones, darker patches, the shadows of trees.
-- Subjects: backdrop, ground, water, plant, sky, wood, vehicle, tree
-- Techniques: dithered gradient, sine path, row by row, travelling glints, canvas, ascii art, top-down map, wind
--   sway, plank bridge, flower bed
-- Parameters: meadow_and_canal(valley, time): valley, a whole number from 0 on: another bend of the river, other
--   flowers, another treeline; time in seconds. It covers y = 20 to 197 of a screen 384 pixels wide.
-- From: Windmill Telegraph, https://pixelart.studio/games/windmill-telegraph

local pal = {
  ink = "#10211b",
  skyTop = "#3694d6",
  skyMid = "#5dbbe8",
  skyLow = "#9be0f0",
  skyHaze = "#e4f2c7",
  sunGold = "#fff2a8",
  cloudLight = "#fffdf2",
  cloudMid = "#dceef2",
  cloudShade = "#9ec4d9",
  horizonDark = "#255d47",
  horizonMid = "#357c59",
  grassDeep = "#1e5e3b",
  grassDark = "#2a7b4a",
  grassMid = "#3da158",
  grassBright = "#5dc468",
  grassSun = "#94e378",
  waterDeep = "#145e7d",
  waterMid = "#1e89ad",
  waterLight = "#44b9d4",
  waterFoam = "#b6f2fa",
  waterGlint = "#f4fffe",
  brickDark = "#693b24",
  brickMid = "#9c5c37",
  brickLight = "#cf8853",
  woodDark = "#3d2013",
  woodMid = "#734022",
  woodLight = "#ad6739",
  woodCream = "#f6d7a4",
  sailCanvas = "#fff1d9",
  tulipRedDark = "#a31838",
  tulipRed = "#eb3458",
  tulipRedHi = "#ff8097",
  tulipGoldDark = "#bd7415",
  tulipGold = "#f7bc28",
  tulipGoldHi = "#fff080",
  tulipVioletDark = "#5e2694",
  tulipViolet = "#9e4ee0",
  tulipVioletHi = "#d99cff",
  tulipWhite = "#f7fae8",
  tulipWhiteShade = "#c7d9b8",
  white = "#ffffff",
}

local W, H = 384, 216
local SKY, HORIZON, BOTTOM = 20, 42, 198 -- the rows where the parts begin and end
local HALF = 9 -- half the river's width

local boat_rows = {
  ".....ww.....",
  "....wWWw....",
  "....wWWw....",
  "....wWkw....",
  ".kdddddddk..",
  "..kWWWWwk...",
  "...kkkkk....",
}
local boat_colours = { k = pal.ink, w = pal.sailCanvas, W = pal.white, d = pal.woodMid }

local cloud_rows = {
  "........llllll..........",
  "......llLLLLLLll........",
  "....llLLLLLLLLLLll......",
  "..llLLLLLLLLLLLLLLlll...",
  ".lLLLLLLLLLLLLLLLLLLLl..",
  "lLLLLLLLLLLLLLLLLLLLLml.",
  "mLLLLLLLLLLLLLLLLLLLmmms",
  ".mmmmmmmmmmmmmmmmmmmmss.",
  "...ssssssssssssssssss...",
}
local cloud_colours = { L = pal.cloudLight, l = pal.white, m = pal.cloudMid, s = pal.cloudShade }

-- dark, main and light tone of each sort of tulip
local TULIPS = {
  { pal.tulipRedDark, pal.tulipRed, pal.tulipRedHi },
  { pal.tulipGoldDark, pal.tulipGold, pal.tulipGoldHi },
  { pal.tulipVioletDark, pal.tulipViolet, pal.tulipVioletHi },
  { pal.tulipWhiteShade, pal.tulipWhite, pal.white },
}

-- x, y, width, height, sort
local BEDS = {
  { 40, 46, 38, 15, 0 }, { 106, 46, 40, 14, 1 }, { 274, 46, 38, 14, 2 },
  { 38, 174, 42, 16, 1 }, { 104, 176, 40, 15, 0 }, { 276, 175, 42, 16, 3 },
}

local function round(v)
  return math.floor(v + 0.5)
end

-- the middle of the river in row y
local function river(y, valley)
  return 224 + math.sin((y - 40) * 0.035 + valley * 1.1) * 18
end

-- treetops as a row of circles, a few poplars, a church spire, a tiny windmill
local function far_trees(valley)
  local d = pal.horizonDark
  gfx.rect(0, HORIZON - 2, W, 3, pal.horizonMid)
  for x = 4, 379, 9 do
    gfx.circle(x, HORIZON - 1, 2.5 + (math.sin(x * 0.17 + valley * 1.9) + 1) * 1.9, d)
  end
  for _, at in ipairs({ 38, 152, 248, 336 }) do
    local x = (at + valley * 17) % 356 + 14
    gfx.rect(x, HORIZON - 7, 2, 7, d)
    gfx.pixel(x, HORIZON - 8, pal.horizonMid)
    gfx.rect(x + 3, HORIZON - 5, 2, 5, pal.horizonMid)
  end
  local spire = 114 + valley * 29 % 52
  gfx.rect(spire, HORIZON - 8, 3, 8, d)
  gfx.rect(spire + 1, HORIZON - 10, 1, 2, d)
  local mill = 294 - valley * 17 % 38
  gfx.rect(mill - 1, HORIZON - 6, 3, 6, d)
  gfx.line(mill - 3, HORIZON - 9, mill + 3, HORIZON - 3, d)
  gfx.line(mill - 3, HORIZON - 3, mill + 3, HORIZON - 9, d)
end

local function meadow(valley)
  local greens = { pal.grassBright, pal.grassMid, pal.grassMid, pal.grassDark }
  gfx.gradient(0, HORIZON, W, BOTTOM - HORIZON, greens)
  for x = -10, 330, 68 do -- the edges of the fields: a dark line with a sunny one beside it
    gfx.rect(x, HORIZON + 2, 1, 156, pal.grassDeep)
    gfx.rect(x + 1, HORIZON + 2, 1, 156, pal.grassSun)
  end
  for i = 0, 47 do -- tufts
    local x, y = (i * 47 + valley * 31) % 364 + 10, 48 + (i * 29 + valley * 17) % 144
    gfx.pixel(x, y, pal.grassSun)
    gfx.pixel(x + 1, y + 1, pal.grassBright)
  end
end

-- the river between its banks, and the wider water at both edges of the screen
local function water(valley)
  for y = HORIZON, BOTTOM - 1 do
    local x = round(river(y, valley))
    gfx.pixel(x - HALF - 3, y, pal.brickDark)
    gfx.rect(x - HALF - 2, y, 2, 1, pal.brickMid)
    gfx.rect(x - HALF, y, 3, 1, pal.waterDeep)
    gfx.rect(x - HALF + 3, y, HALF * 2 - 6, 1, pal.waterMid)
    gfx.rect(x + HALF - 3, y, 2, 1, pal.waterLight)
    gfx.pixel(x + HALF - 1, y, pal.waterMid)
    gfx.rect(x + HALF, y, 2, 1, pal.brickLight)
    gfx.pixel(x + HALF + 2, y, pal.brickDark)

    gfx.rect(0, y, 13, 1, y % 6 == 0 and pal.waterLight or pal.waterMid)
    gfx.rect(13, y, 3, 1, pal.brickMid)
    gfx.pixel(16, y, pal.brickDark)

    gfx.pixel(364, y, pal.brickDark)
    gfx.rect(365, y, 2, 1, pal.brickLight)
    gfx.rect(367, y, 3, 1, pal.waterDeep)
    gfx.rect(370, y, 14, 1, y % 5 == 0 and pal.waterLight or pal.waterMid)
  end
end

local land, painted_for -- all that stands still, on a canvas, and the valley it was painted for

local function still_land(valley)
  land = land or gfx.canvas(W, H)
  if painted_for ~= valley then
    painted_for = valley
    local was = gfx.target(land)
    gfx.clear("#00000000")
    far_trees(valley)
    meadow(valley)
    water(valley)
    gfx.target(was)
  end
  return land
end

local function glints(valley, time)
  for y = HORIZON, BOTTOM - 1 do
    local x = round(river(y, valley))
    local shine = math.sin(y * 0.45 - time * 3.8 + x * 0.2)
    if shine > 0.72 then
      local along = math.fmod(y * 7 + math.floor(time * 8), 9)
      gfx.rect(x - 4 + along, y, 3, 1, shine > 0.9 and pal.waterGlint or pal.waterFoam)
    end
    if math.sin(y * 0.42 + time * 3.4) > 0.84 then gfx.rect(2 + y % 7, y, 3, 1, pal.waterFoam) end
    if math.sin(y * 0.38 - time * 3.1) > 0.82 then gfx.rect(373 + y % 6, y, 3, 1, pal.waterFoam) end
  end
end

local function flower_bed(x, y, w, h, tones, time)
  gfx.rect(x - 1, y - 1, w + 2, h + 2, pal.grassDeep)
  gfx.rect(x, y, w, h, pal.grassDark)
  for row = 1, h - 2, 3 do
    local sway = round(math.sin(time * 2.8 + (x + row * 7) * 0.14))
    for col = 1, w - 3, 3 do
      local bx, by = x + col + row % 2, y + row
      gfx.pixel(bx, by + 1, pal.grassMid) -- the leaves stay, the blossom above them moves
      gfx.pixel(bx + 1, by + 1, pal.grassDeep)
      gfx.pixel(bx + sway, by, tones[2])
      gfx.pixel(bx + sway + 1, by, (col + row) % 6 == 0 and tones[3] or tones[1])
      if (col + row) % 3 == 0 then gfx.pixel(bx + sway, by - 1, tones[3]) end
    end
  end
end

local function footbridge(x, y)
  gfx.rect(x - 12, y - 2, 24, 6, pal.woodDark)
  gfx.rect(x - 11, y - 1, 22, 4, pal.woodLight)
  for px = x - 10, x + 10, 3 do gfx.rect(px, y - 1, 1, 4, pal.woodMid) end
  gfx.rect(x - 11, y - 2, 22, 1, pal.woodCream)
end

local function meadow_and_canal(valley, time)
  -- the sky, the sun in it, four clouds that drift at two speeds
  gfx.gradient(0, SKY, W, HORIZON - SKY, { pal.skyTop, pal.skyMid, pal.skyLow, pal.skyHaze })
  local sun = 68 + valley * 47 % 140
  gfx.glow(sun, 27, 26, pal.sunGold, 0.35)
  gfx.circle(sun, 27, 4.5, pal.sunGold)
  gfx.circle(sun, 27, 3, pal.white)
  local cloud = gfx.art(cloud_rows, cloud_colours)
  for i = 0, 3 do
    local x = math.fmod(i * 106 + time * (3.2 + i % 2 * 1.4), 420) - 28
    gfx.draw(cloud, round(x), 22 + i % 2 * 6)
  end

  gfx.draw(still_land(valley), 0, 0)
  for _, b in ipairs(BEDS) do
    flower_bed(b[1], b[2], b[3], b[4], TULIPS[(b[5] + valley) % 4 + 1], time)
  end
  glints(valley, time)
  for _, y in ipairs({ 86, 132 }) do footbridge(round(river(y, valley)), y) end

  local y = 48 + math.fmod(time * 7.5 + valley * 37, 138)
  gfx.draw(gfx.art(boat_rows, boat_colours), round(river(y, valley)) - 6, round(y))
end

return meadow_and_canal
