-- Iron stove with fire in it, and the light it gives
-- Shows: a round green cellar stove of 96 pixels with a domed top, a copper pipe, a brass tap and a round door behind whose
--   bars it glows; cold it is blue and dull; the more it burns, the more it has its own colours, the embers move,
--   and its light lies on wall and floor beside it as far as it reaches and no further.
-- How: the look A house cut open of Under the Door. Round iron is two shadings, both strewn: across the drum the tone
--   rises to a light stripe a third from the left, falls to black, and at the right edge a dull second light comes
--   back; the dome is shaded like a ball. The tone has a fraction, and the 4 x 4 pattern decides which of two
--   neighbours a pixel gets: this look has dots between its tones where other looks have plain edges. Rings, rim
--   and door are short curved rows, a light one over a dark one. Two lists of tones, "cold" and "warm": what the
--   warmth has reached is warm, from the fire outwards, frayed. The light on the wall is "add" in three
--   strewn steps with an end; it trembles by a pixel, seven times a second. Fire: columns of blocks, white below, red at the tip.
-- Subjects: fire, light, metal, machine, prop
-- Techniques: strewn shading of a drum, ball shading, two palettes, light with an end, embers, seeded flicker
-- Parameters: iron_stove(x, y, heat, time): the middle of its foot on the floor (it reaches 34 to each side and 104 up);
--   heat 0 (cold) to 1 (roaring), default 1; time in seconds. The light lies on what has been drawn before it.
-- From: Under the Door, https://pixelart.studio/games/under-the-door

-- six tones from dark to light
local iron = {
  cold = { "#080a18", "#0f1430", "#182648", "#24406a", "#3c6484", "#6a94ac" },
  warm = { "#0e1218", "#162226", "#213634", "#3b584a", "#738f6b", "#b4b277" },
}
local copper = {
  cold = { "#120e28", "#1e1438", "#332050", "#4a326a", "#674f8a", "#8c7ab0" },
  warm = { "#1e1014", "#34120f", "#632414", "#97401e", "#c8682e", "#ea9c58" },
}
local pal = {
  brassDark = "#6b3a14",
  brassMid = "#d29a34",
  brassLight = "#fff0b4",
  ember = "#a8281c",
  fireRed = "#e0541c",
  fireOrange = "#ff9a30",
  fireYellow = "#ffd860",
  fireWhite = "#ffffd8",
  sootInk = "#05060f",
}
local floor, sin, sqrt, abs, max, min, hash = math.floor, math.sin, math.sqrt, math.abs, math.max, math.min, gfx.hash

local W, H, CX, G = 76, 112, 38, 106 -- the canvas, the middle and the floor in it
local DOOR = 34 -- how high the middle of the door lies
local HALF = 27 -- half the width of the drum

-- a pixel of iron or copper: tone 1 to 6 with a fraction; warmth has come `heat` far from the door
local function put(x, y, tone, metal, heat)
  local d = sqrt((x - CX) ^ 2 + (y - (G - DOOR)) ^ 2) / 78
  local frayed = heat * 1.25 - d + (hash(x // 3, y // 2, 5) - 0.5) * 0.3 + (gfx.bayer(x, y) - 0.5) * 0.16
  local list = frayed > 0 and metal.warm or metal.cold
  gfx.pixel(x, y, list[max(1, min(6, floor(tone + gfx.bayer(x, y))))])
end

-- how light a drum is across: u from -1 (left) to 1
local function round_light(u)
  local light = 4.3 - abs(u + 0.38) * 4.4
  if u > 0.72 then light = light + (u - 0.72) * 6 end -- the light that comes back from the wall
  return max(1, light)
end

local function ring(y, half, heat) -- a band round the drum, sagging in the middle like everything round seen from above
  for x = -half, half do
    local u = x / half
    local down = floor(sqrt(1 - u * u * 0.98) * 3)
    local light = round_light(u)
    put(CX + x, y + down - 1, light + 1.9, iron, heat)
    put(CX + x, y + down, light + 0.9, iron, heat)
    put(CX + x, y + down + 1, 1, iron, heat)
  end
end

local function paint(heat)
  local img = gfx.canvas(W, H)
  local was = gfx.target(img)
  -- the pipe with its collars
  for y = 0, 26 do
    for x = -7, 7 do put(CX + x, y, round_light(x / 7) + 0.6 - (y > 21 and 1 or 0), copper, heat) end
  end
  for _, c in ipairs({ { 2, 10 }, { 18, 10 } }) do
    for x = -c[2], c[2] do
      local down = floor(sqrt(1 - (x / c[2]) ^ 2 * 0.98) * 2)
      put(CX + x, c[1] + down, round_light(x / c[2]) + 1.8, copper, heat)
      put(CX + x, c[1] + down + 1, round_light(x / c[2]) + 0.6, copper, heat)
      put(CX + x, c[1] + down + 2, 1, copper, heat)
    end
  end
  -- three short legs
  for _, lx in ipairs({ -20, 14 }) do
    for x = 0, 6 do for y = G - 7, G - 1 do put(CX + lx + x, y, 3 - x * 0.35, iron, heat) end end
  end
  -- the drum
  for y = G - 66, G - 5 do
    for x = -HALF, HALF do
      local u = x / HALF
      local down = floor(sqrt(1 - u * u) * 3)
      if y + down < G - 3 then
        local worn = (hash((CX + x) // 2, y // 2, 7) - 0.5) * 0.7
        put(CX + x, y + down, round_light(u) + worn - (y - (G - 66) < 5 and 1 or 0), iron, heat)
      end
    end
  end
  -- the dome: a flattened ball, lightest at the upper left
  for y = -24, 5 do
    for x = -HALF, HALF do
      local u, v = x / HALF, (y - 3) / 26
      local lies = u * u + v * v
      if lies < 1 then
        local z = sqrt(1 - lies)
        local light = (-0.42 * u - 0.6 * v + 0.62 * z) * 5.6 - 0.2
        local shine = sqrt((u + 0.24) ^ 2 + (v + 0.52) ^ 2)
        put(CX + x, G - 68 + y, max(1, light + (shine < 0.17 and 0.9 or 0)), iron, heat)
      end
    end
  end
  ring(G - 65, 31, heat)
  ring(G - 22, 29, heat)
  -- rivets under the rim
  for i = -2, 2 do
    local rx = CX + floor(i * 11.5)
    put(rx, G - 57 + floor(sqrt(1 - (i * 11.5 / HALF) ^ 2) * 3), 5, iron, heat)
    put(rx + 1, G - 56 + floor(sqrt(1 - (i * 11.5 / HALF) ^ 2) * 3), 1, iron, heat)
  end
  -- the door: a round rim, a plate, a hinge at the left, a handle at the right
  for y = -17, 17 do
    for x = -17, 17 do
      local d = sqrt(x * x + y * y)
      if d < 17.4 then
        local up = -(x * 0.5 + y * 0.8) / max(1, d) -- 1 at the upper left
        local tone = d > 16 and 1 or d > 13.4 and 3.4 + up * 2 or d > 12.4 and 1 or 2.6 - up * 0.6
        put(CX + x, G - DOOR + y, tone, iron, heat)
      end
    end
  end
  for _, hy in ipairs({ -8, 5 }) do
    for i = 0, 3 do for j = 0, 4 do put(CX - 20 + i, G - DOOR + hy + j, j == 0 and 5 or 2, iron, heat) end end
  end
  gfx.target(was)
  return img
end

-- the fire behind the bars, in a round of 10 pixels
local function fire(x, y, heat, time)
  gfx.circle(x, y, 11, pal.sootInk)
  if heat > 0.05 then
    -- the glowing back wall: red low down, then dark; the hotter, the higher it glows
    for v = -10, 10 do
      local half = floor(sqrt(110 - v * v))
      for i = -half, half - 1 do
        local glow = heat * 1.5 + v / 14 - 0.7 + gfx.bayer(x + i, y + v) * 0.35
        if glow > 0.2 then gfx.pixel(x + i, y + v, glow > 1.05 and pal.fireOrange or glow > 0.6 and pal.fireRed or pal.ember) end
      end
    end
    for i = -10, 10 do
      local half = floor(sqrt(110 - i * i))
      local n = floor(time * 8) + i // 2 * 7
      local high = (hash(n, 1) * 0.5 + hash(n + 3, i // 2, 2) * 0.5) * 19 * heat * (1 - abs(i) / 15)
      for v = 0, half * 2 - 1 do
        local t = v / max(1, high)
        local colour = v < 3 and (heat > 0.5 and pal.fireYellow or pal.ember)
          or t < 0.35 and pal.fireWhite or t < 0.6 and pal.fireYellow or t < 0.82 and pal.fireOrange or t < 1.05 and pal.fireRed
        if colour then gfx.pixel(x + i, y + half - 1 - v, colour) end
      end
      if hash(i, floor(time * 3), 4) < 0.4 then gfx.pixel(x + i, y + half - 2, pal.ember) end
    end
  end
  for i = -8, 8, 4 do -- the bars before it
    local half = floor(sqrt(118 - i * i))
    gfx.rect(x + i, y - half, 1, half * 2, pal.sootInk)
  end
end

-- the round of light, three steps with strewn borders; painted once for its reach
local rounds = {}
local function light_round(reach)
  if rounds[reach] then return rounds[reach] end
  local img = gfx.canvas(reach * 2, reach * 2)
  local was = gfx.target(img)
  gfx.clear("#000000")
  for y = 0, reach * 2 - 1 do
    for x = 0, reach * 2 - 1 do
      local d = sqrt((x + 0.5 - reach) ^ 2 + (y + 0.5 - reach) ^ 2) / reach
      local step = floor((1 - d) * 3.4 + gfx.bayer(x, y) * 0.8)
      if step > 0 then gfx.pixel(x, y, step == 1 and "#1c0c06" or step == 2 and "#38190a" or "#5a2c10") end
    end
  end
  gfx.target(was)
  rounds[reach] = img
  return img
end

local stoves = {}
local function iron_stove(x, y, heat, time)
  x, y, heat, time = floor(x), floor(y), max(0, min(1, heat or 1)), time or 0
  local step = floor(heat * 12 + 0.5) -- (twelve pictures from cold to hot are enough)
  if not stoves[step] then stoves[step] = paint(step / 12) end
  if heat > 0.05 then
    local reach = floor(28 + heat * 44) + (hash(floor(time * 7), 6) > 0.6 and 1 or 0)
    local img = light_round(reach)
    local mode = gfx.blend("add")
    gfx.draw(img, x - reach, y - DOOR - reach, { alpha = 0.85 + 0.15 * hash(floor(time * 7), 9) })
    gfx.blend(mode)
  end
  gfx.draw(stoves[step], x - CX, y - G, { outline = pal.sootInk })
  fire(x, y - DOOR, heat, time)
  -- the tap at the side, and what the fire throws on the rim of the door
  gfx.rect(x + 28, y - 48, 6, 2, heat > 0.5 and pal.brassMid or copper.cold[5])
  gfx.rect(x + 32, y - 52, 3, 5, heat > 0.5 and pal.brassMid or copper.cold[4])
  gfx.rect(x + 32, y - 52, 1, 3, heat > 0.5 and pal.brassLight or copper.cold[6])
  gfx.rect(x + 15, y - DOOR - 1, 5, 3, heat > 0.5 and pal.brassDark or copper.cold[3])
  gfx.rect(x + 15, y - DOOR - 1, 4, 1, heat > 0.5 and pal.brassLight or copper.cold[5])
end

return iron_stove
