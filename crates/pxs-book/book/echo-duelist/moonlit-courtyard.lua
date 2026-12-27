-- Japanese courtyard with blossoming boughs, seen from above
-- Shows: the quiet garden courtyard of a house in old Japan at night, a whole screen: a floor of large stone slabs
--   seen from above with a carved ring in its middle, a low kerb round it, four stone lanterns that flicker, bamboo
--   down both sides. Behind it a garden wall with a tiled top, a wooden gate with two red paper lanterns, a pagoda, a
--   full moon, and from both upper corners a bough full of pink plum blossoms hangs into the picture.
-- How: floor from above, wall and gate from the front: that mix is what reads as a place one can walk in. Slabs: rows
--   of 28 x 14 rects, every second row shifted by half a slab, dark joints left between them; gfx.hash gives each
--   slab one of three tones, a lighter line on top and a darker one below, mixed brighter near the moonlit middle; a
--   few have moss or a chip; two such slabs wide it is a stone path. Blossom bough: a line of wood that sinks along a
--   sine and thins from 3 pixels to 1, with short twigs; every 8 pixels sits a blossom of 13 pixels, gold in the
--   middle, pale pink round it, strong pink above and dark pink below, and the hash leaves out one pixel in six, so
--   no two are alike. White and pale pink for the three pinks make it a cherry tree; many such blossoms in a round
--   heap make a whole crown from above. Bamboo: columns that sway by a sine of y, lit on the moon's side, a dark knot
--   every few rows, leaves at the knots. All of it stands still and is painted once into a gfx.canvas; only the glows
--   breathe over it. Petals in the wind: see blossom-petal.
-- Subjects: backdrop, ground, stone, plant, tree, building, light, sky
-- Techniques: canvas, hashed tones, staggered slabs, bevel, blossom clusters, sine branch, bamboo, breathing glow,
--   ascii art, japanese garden, top-down floor, paving
-- Parameters: moonlit_courtyard(time): the time in seconds, for the flicker of the lanterns. It fills a screen of 384
--   x 216; one walks between x = 26 and 358, y = 58 and 194.
-- From: Echo Duelist, https://pixelart.studio/games/echo-duelist

local pal = {
  ink = "#0c0917",
  night0 = "#141024",
  night1 = "#20182e",
  indigo0 = "#2c2246",
  stone0 = "#3a305b",
  stone1 = "#54487e",
  stone2 = "#7d72ab",
  stone3 = "#a79fd1",
  bamboo0 = "#102029",
  bamboo1 = "#1a3540",
  bamboo2 = "#29535c",
  bamboo3 = "#427c7f",
  bamboo4 = "#74b7af",
  steel1 = "#9eb0d1",
  steel2 = "#d3e0f7",
  moonWhite = "#f4f8ff",
  echo2 = "#b26eff",
  plum1 = "#b8376c",
  plum2 = "#f06da2",
  plum3 = "#ffc2dd",
  crimson1 = "#db354b",
  gold1 = "#ffbc42",
  gold2 = "#fff3ad",
  wood0 = "#2b1b26",
  wood1 = "#4a2e39",
}

local W, H = 384, 216
local MOON_X, MOON_Y = 294, 29
local MID_X, MID_Y = 192, 126 -- the middle of the ring in the floor
local LANTERNS = { { 34, 60 }, { 350, 60 }, { 34, 190 }, { 350, 190 } }

local lantern_rows = {
  "....kk....",
  "..kksskk..",
  ".kssmmssk.",
  "kddddddddk",
  "..kgyygk..",
  "..kgyygk..",
  ".kssmmssk.",
  "..kddddk..",
  "...kddk...",
  "...kddk...",
  "..kssddk..",
  ".kssddddk.",
  "kddddddddk",
  "kkkkkkkkkk",
}
local lantern_colours = { k = pal.ink, d = pal.stone0, s = pal.stone1, m = pal.stone2, g = pal.gold1, y = pal.gold2 }

local function round(v)
  return math.floor(v + 0.5)
end

local function dot(x, y, c)
  gfx.pixel(round(x), round(y), c)
end

-- one cane of bamboo from y0 down to y1; lit_right: the moon stands on its right
local function bamboo(x, y0, y1, width, seed, lit_right)
  -- the tones across it, from the shaded edge to the lit one
  local tones = { [0] = pal.bamboo4, pal.bamboo3 } -- counted from the lit edge
  local knots = 14 + seed % 7
  for y = y0, y1 do
    local left = x + round(math.sin(y * 0.032 + seed) * 1.2)
    local knot = (y - y0) % knots == 0
    for dx = 0, width - 1 do
      local from_light = lit_right and width - 1 - dx or dx
      local c = tones[from_light] or (from_light == width - 1 and pal.bamboo0 or pal.bamboo1)
      if knot then c = from_light == 0 and pal.bamboo3 or pal.bamboo0 end
      gfx.pixel(left + dx, y, c)
    end
    -- a leaf at two knots of three
    if knot and y < y1 - 8 and gfx.hash(x, y, seed) > 0.35 then
      local dir = gfx.hash(x + 7, y, seed) > 0.5 and 1 or -1
      local long = 7 + math.floor(gfx.hash(x + 13, y, seed) * 6)
      for i = 1, long do
        local lx, ly = left + (dir > 0 and width - 1 or 0) + dir * i, y + math.floor(i * 0.42)
        gfx.pixel(lx, ly, i < long - 2 and pal.bamboo2 or pal.bamboo3)
        if i < long - 1 then gfx.pixel(lx, ly + 1, pal.bamboo1) end
      end
    end
  end
end

-- a tuft of four long leaves, the upper ones lighter
local function bamboo_tuft(x, y, dir, seed)
  local tones = { [0] = pal.bamboo4, pal.bamboo3, pal.bamboo2, pal.bamboo2 }
  for blade = 0, 3 do
    local long = 8 + math.floor(gfx.hash(x + blade, y, seed) * 8)
    for i = 0, long - 1 do
      local px, py = x + dir * i, y + round(i * (-0.15 + blade * 0.28))
      gfx.pixel(px, py, tones[blade])
      if i > 1 and i < long - 2 then gfx.pixel(px, py + 1, blade < 2 and pal.bamboo2 or pal.bamboo1) end
    end
  end
end

-- a blossom: the light comes from above, so the lower left petals are the dark ones
local PETALS = {
  { -2, 0, pal.plum1 }, { 2, 0, pal.plum2 }, { 0, -2, pal.plum2 }, { 0, 2, pal.plum1 },
  { -1, -1, pal.plum2 }, { 1, -1, pal.plum3 }, { -1, 1, pal.plum1 }, { 1, 1, pal.plum2 },
  { -1, 0, pal.plum3 }, { 1, 0, pal.plum3 }, { 0, -1, pal.plum3 }, { 0, 1, pal.plum2 },
  { 0, 0, pal.gold2 },
}

local function blossom(x, y, seed)
  for _, p in ipairs(PETALS) do
    if gfx.hash(x + p[1], y + p[2], seed) > 0.16 then gfx.pixel(x + p[1], y + p[2], p[3]) end
  end
end

-- a bough that grows in from the left (dir 1) or the right (dir -1) edge of the screen
local function bough(x0, dir, long, seed)
  for i = 0, long - 1 do
    local t = i / long
    local x, y = x0 + dir * i, round(18 + math.sin(t * 2.5) * 5 + t * 14)
    local thick = t < 0.35 and 3 or t < 0.72 and 2 or 1
    gfx.rect(x, y, 1, thick, pal.wood0)
    gfx.pixel(x, y, pal.wood1)
    if i == 24 or i == 50 or i == 74 then
      -- a twig, the middle one upwards
      local up = i == 50 and -1 or 1
      for j = 0, 19 do
        local tx, ty = x + dir * j, y + round(up * j * 0.42)
        gfx.pixel(tx, ty, pal.wood0)
        if j % 6 == 0 and j > 0 then blossom(tx, ty, i * 17 + j) end
      end
    end
    if i > 8 and i % 8 == 0 then
      blossom(x, y - 1, i * 31 + seed)
      if i % 16 == 0 then blossom(x + dir * 3, y + 2, i * 43 + 7) end
    end
  end
end

local function sky()
  gfx.gradient(0, 0, W, 56, { pal.ink, pal.night0, pal.night1, pal.indigo0 })
  for i = 0, 35 do
    local x, y = math.floor(gfx.hash(i, 1, 91) * W), 16 + math.floor(gfx.hash(i, 2, 91) * 26)
    if math.sqrt((x - MOON_X) ^ 2 + (y - MOON_Y) ^ 2) >= 24 then
      gfx.pixel(x, y, gfx.hash(i, 3, 91) > 0.62 and pal.stone3 or pal.stone1)
    end
  end
  -- the moon: two halos, a disc with a shaded rim, three grey seas
  gfx.glow(MOON_X, MOON_Y, 52, pal.stone2, 0.3)
  gfx.glow(MOON_X, MOON_Y, 26, pal.steel2, 0.36)
  gfx.circle(MOON_X, MOON_Y, 12, pal.moonWhite)
  gfx.circle(MOON_X - 2, MOON_Y - 1, 10, pal.steel2)
  gfx.circle(MOON_X - 1, MOON_Y - 1, 10, pal.moonWhite)
  gfx.circle(MOON_X - 4, MOON_Y - 2, 3, pal.steel1)
  gfx.circle(MOON_X + 3, MOON_Y + 2, 2.5, pal.steel1)
  gfx.circle(MOON_X - 1, MOON_Y + 4, 2, pal.steel1)
  gfx.ring(MOON_X, MOON_Y, 12, pal.moonWhite)
end

-- what stands behind the wall: a grove that leaves the gate and the moon free, and a pagoda of two roofs
local function horizon()
  for i = 0, 21 do
    local x = 14 + i * 17 + math.floor(gfx.hash(i, 5, 19) * 8)
    if (x <= 156 or x >= 228) and math.abs(x - MOON_X) >= 18 then
      bamboo(x, 15, 46, i % 3 == 0 and 3 or 2, i * 13 + 3, x < MOON_X)
    end
  end
  gfx.rect(52, 27, 46, 17, pal.night0)
  for tier = 0, 1 do
    local y, w = 22 + tier * 9, 34 + tier * 18
    local x = 75 - w // 2
    gfx.rect(x, y, w, 3, pal.indigo0)
    gfx.rect(x - 3, y + 1, 4, 2, pal.stone1) -- the eaves stick out
    gfx.rect(x + w - 1, y + 1, 4, 2, pal.stone1)
    gfx.rect(x + 2, y, w - 4, 1, pal.stone2)
  end
  gfx.rect(74, 16, 2, 6, pal.stone2)
end

local function wall_and_gate()
  gfx.rect(0, 43, W, 12, pal.night1)
  gfx.rect(0, 40, W, 3, pal.stone0)
  gfx.rect(0, 40, W, 1, pal.stone2)
  for x = 2, W - 1, 8 do -- the tiles on its top
    gfx.pixel(x, 41, pal.stone1)
    gfx.pixel(x + 1, 41, pal.stone2)
    gfx.pixel(x + 4, 42, pal.ink)
  end
  for x = 26, 358, 44 do -- its posts
    gfx.rect(x, 43, 4, 12, pal.wood0)
    gfx.rect(x + 1, 43, 1, 12, pal.wood1)
  end
  gfx.rect(164, 34, 56, 21, pal.ink)
  gfx.rect(162, 31, 60, 4, pal.wood1)
  gfx.rect(160, 30, 64, 2, pal.stone2)
  gfx.rect(166, 35, 5, 20, pal.wood1)
  gfx.rect(213, 35, 5, 20, pal.wood1)
  gfx.rect(171, 35, 42, 20, pal.night0)
  gfx.gradient(172, 36, 40, 18, { pal.night1, pal.indigo0, pal.stone0 })
  for _, x in ipairs({ 178, 203 }) do -- two red paper lanterns in it
    gfx.rect(x, 36, 3, 5, pal.crimson1)
    gfx.pixel(x + 1, 38, pal.gold2)
  end
end

local function slabs()
  gfx.rect(0, 54, W, H - 54, gfx.mix(pal.night0, pal.night1, 0.5)) -- the joints
  for row = 0, 10 do
    for col = -1, 14 do
      local x, y = col * 28 + row % 2 * 14, 54 + row * 14
      local h = gfx.hash(col + 10, row + 10, 42)
      local lift = math.max(0, 1 - math.sqrt((x + 14 - 228) ^ 2 + (y + 7 - 118) ^ 2) / 165) -- the moon's light
      local tone = h > 0.65 and pal.indigo0 or h > 0.25 and gfx.mix(pal.night1, pal.indigo0, 0.5) or pal.night1
      if lift > 0.12 then tone = gfx.mix(tone, pal.stone0, lift * 0.42) end
      gfx.rect(x + 1, y + 1, 26, 12, tone)
      gfx.rect(x + 1, y + 1, 26, 1, gfx.mix(tone, pal.stone1, 0.28 + lift * 0.18))
      gfx.rect(x + 1, y + 12, 26, 1, gfx.mix(tone, pal.night0, 0.4))
      if h > 0.85 then -- moss
        gfx.pixel(x + 7, y + 5, pal.bamboo1)
        gfx.pixel(x + 8, y + 6, pal.bamboo2)
      elseif h < 0.12 then -- a chip
        gfx.pixel(x + 15, y + 6, pal.night0)
        gfx.pixel(x + 16, y + 7, pal.night0)
      end
    end
  end
end

-- the carved ring: a double ellipse with a shadow under its line, a small one with eight rays inside
local function carved_ring()
  for i = 0, 239 do
    local c, s = math.cos(i / 240 * math.pi * 2), math.sin(i / 240 * math.pi * 2)
    dot(MID_X + c * 64, MID_Y + s * 39, pal.stone2)
    dot(MID_X + c * 64, MID_Y + s * 39 + 1, pal.night0)
    dot(MID_X + c * 60, MID_Y + s * 36.4, pal.stone1)
  end
  for i = 0, 119 do
    local a = i / 120 * math.pi * 2
    dot(MID_X + math.cos(a) * 18, MID_Y + math.sin(a) * 11, pal.stone1)
  end
  for k = 0, 7 do
    local c, s = math.cos(k / 8 * math.pi * 2), math.sin(k / 8 * math.pi * 2)
    gfx.line(round(MID_X + c * 18), round(MID_Y + s * 11), round(MID_X + c * 28), round(MID_Y + s * 17), pal.stone1)
  end
end

local function paint()
  sky()
  horizon()
  wall_and_gate()
  slabs()
  carved_ring()
  gfx.frame(22, 54, 340, 144, pal.stone1) -- the kerb
  gfx.frame(21, 53, 342, 146, pal.ink)

  -- the groves at the sides, in front of the floor
  bamboo(2, 0, 215, 4, 11, true)
  bamboo(9, 4, 215, 3, 23, true)
  bamboo(15, 0, 198, 2, 37, true)
  bamboo_tuft(14, 34, 1, 71)
  bamboo_tuft(16, 108, 1, 72)
  bamboo_tuft(15, 166, 1, 73)
  bamboo(376, 0, 215, 4, 41, false)
  bamboo(369, 2, 215, 3, 53, false)
  bamboo(364, 0, 196, 2, 67, false)
  bamboo_tuft(369, 42, -1, 81)
  bamboo_tuft(367, 114, -1, 82)
  bamboo_tuft(368, 172, -1, 83)

  bough(-2, 1, 104, 1)
  bough(W + 1, -1, 88, 2)

  local lantern = gfx.art(lantern_rows, lantern_colours)
  for _, at in ipairs(LANTERNS) do
    gfx.rect(at[1] - 5, at[2] + 4, 10, 3, pal.ink .. "8c") -- its shadow, 0.55 of the ink
    gfx.draw(lantern, at[1] - 5, at[2] - 8)
  end

  -- the step in front
  gfx.rect(0, 200, W, 16, pal.night0)
  gfx.rect(0, 200, W, 1, pal.stone1)
  gfx.rect(0, 201, W, 1, pal.ink)
end

local picture -- all that stands still

local function moonlit_courtyard(time)
  if not picture then
    picture = gfx.canvas(W, H)
    local was = gfx.target(picture)
    paint()
    gfx.target(was)
  end
  gfx.draw(picture, 0, 0)

  -- each lantern flickers in its own time
  for i, at in ipairs(LANTERNS) do
    local k = i - 1
    gfx.glow(at[1], at[2] - 3, 18, pal.gold1, 0.22 + math.sin(time * 5.2 + k * 1.9) * 0.05)
    if math.sin(time * 9 + k * 3.1) > 0.2 then gfx.pixel(at[1], at[2] - 3, pal.gold2) end
  end
  -- and the ring shimmers in the moonlight
  gfx.glow(MID_X, MID_Y, 36, pal.echo2, 0.08 + math.sin(time * 1.7) * 0.03)
end

return moonlit_courtyard
