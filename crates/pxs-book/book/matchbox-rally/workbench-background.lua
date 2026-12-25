-- Workbench background
-- Shows: the top of an oak work bench filling the screen, seen from above: long planks with flowing grain,
--   knots and pores, a dark groove and a sunlit bevel between planks, butt joints where two boards meet;
--   round the bench a dark walnut moulding, beyond it a floor of dark squares. A lamp at the top left
--   makes the wood a little lighter there and darker towards the bottom right. It scrolls with the camera.
-- How: the wood is a tile of 256 x 128 pixels that repeats without a seam, drawn once into a canvas and
--   from then on only copied. Every pixel of the tile gets a tone from 0 to 1: the plank's own shade, two
--   sine waves bent by each other for the grain, rings round four knots, a speck of noise for pores. The
--   tone picks one of six oak colours, and between two colours a 2 x 2 dither pattern decides, so there
--   are bands of grain and no new colours. The lamp: the tile is stored as bright as the wood is right
--   under the lamp, and one more canvas the size of the screen holds the lamp's light as greys, white at
--   the top left and darker towards the bottom right; drawn over the wood with gfx.blend("multiply") it
--   takes that much of the light away again. Each frame: the tiles the view shows, the light over them,
--   then floor and moulding as rects.
-- Subjects: backdrop, wood, ground, tile, light
-- Techniques: canvas, seamless tile, sine grain, knots, hash noise, colour ramp, dither, pre-lit texture,
--   light map, multiply, vignette, camera offset, rect
-- Parameters: workbench_background(camx, camy, worldw, worldh, w, h): the top left corner of the view in
--   the world, the size of the bench in pixels (620 x 360 in the game; what lies outside is floor), and the
--   size of the view to fill (left out: the screen, game.width x game.height).
-- From: Matchbox Rally, https://pixelart.studio/games/matchbox-rally

local pal = {
  ink = "#160a07",
  oakDark = "#825132",
  oakDeep = "#693e26",
  oakLight = "#cc965e",
  oakMid = "#9c663f",
  oakSeam = "#4f2d1d",
  oakSun = "#deb076",
  oakWarm = "#b57d4d",
  walnutDark = "#36211c",
  walnutMid = "#4d2e23",
  walnutVoid = "#21110d",
}

local function round(v)
  return math.floor(v + 0.5)
end

-- ---- the oak tile

local TILE_W, TILE_H = 256, 128
local PLANK = 32 -- four planks to a tile
local RIM = 10 -- the moulding round the bench

local ramp = { pal.oakDeep, pal.oakDark, pal.oakMid, pal.oakWarm, pal.oakLight, pal.oakSun }
local bevel = gfx.mix(pal.oakLight, pal.oakSun, 0.35)
local plank_tone = { 0.46, 0.62, 0.38, 0.56 } -- each plank is a board of its own
local plank_joint = { 64, 178, 112, 224 } -- where two boards of a plank meet
local knots = {
  { x = 42, y = 15, rx = 14, ry = 5 },
  { x = 196, y = 49, rx = 16, ry = 5.5 },
  { x = 88, y = 81, rx = 12, ry = 4.5 },
  { x = 150, y = 112, rx = 15, ry = 5 },
}

-- the colour of one pixel of the tile
local function oak(x, y)
  local plank = y // PLANK
  local row = y % PLANK
  local joint = plank_joint[plank + 1]

  -- the lines between boards
  if row == 0 then return pal.oakSeam end -- the groove
  if row == 1 then return bevel end -- its sunlit edge
  if row == PLANK - 1 then return pal.oakDeep end
  if x == joint then return pal.oakSeam end
  if x == (joint + 1) % TILE_W then return pal.oakLight end

  -- the board's tone, a little different on each side of the joint
  local tone = plank_tone[plank + 1] + (x >= joint and 0.05 or -0.04)

  -- grain: a wave along the board, bent by a second one, and a fine one over both
  local wave = math.sin(x * 0.049 + plank * 1.9 + math.sin(y * 0.14) * 1.1)
  local grain = math.sin(y * 0.72 + wave * 2.2 + plank * 2.7)
  local fine = math.sin(y * 1.9 + math.sin(x * 0.098 + plank) * 1.8) * 0.5
  tone = tone + (grain * 0.11 + fine * 0.045)

  -- knots: darker towards the middle, with rings; they wrap round the tile's side
  for _, k in ipairs(knots) do
    local dx, dy = x - k.x, y - k.y
    if dx > TILE_W / 2 then dx = dx - TILE_W end
    if dx < -TILE_W / 2 then dx = dx + TILE_W end
    local ex, ey = dx / k.rx, dy / k.ry
    local d = math.sqrt(ex * ex + ey * ey)
    if d < 1.35 then tone = tone - ((1.35 - d) * 0.16 - math.sin(d * 10) * 0.09) end
  end

  -- pores: a dark speck here, a light one there
  local n = gfx.hash(x, y, 73)
  if n < 0.08 then
    tone = tone - 0.07
  elseif n > 0.93 then
    tone = tone + 0.05
  end

  -- the tone picks a colour of the ramp; between two colours a 2 x 2 pattern decides
  local v = math.max(0, math.min(0.999, tone)) * (#ramp - 1)
  local i = math.floor(v)
  local threshold = ((x & 1) * 2 + ((y & 1) ~ (x & 1)) + 0.5) / 4
  if v - i > threshold then i = i + 1 end
  return ramp[math.min(#ramp - 1, i) + 1]
end

-- ---- the lamp

local LAMP = 1.12 -- how much lighter than its colours the wood is right under the lamp, at the top left

-- a colour as the lamp lights it
local lit_colours = {}
local function lit(c)
  if not lit_colours[c] then
    local function channel(i)
      return math.min(255, round(tonumber(c:sub(i, i + 1), 16) * LAMP))
    end
    lit_colours[c] = string.format("#%02x%02x%02x", channel(2), channel(4), channel(6))
  end
  return lit_colours[c]
end

local tile -- the lit tile on a canvas, made at the first call

local function oak_tile()
  if not tile then
    tile = gfx.canvas(TILE_W, TILE_H)
    local was = gfx.target(tile)
    for y = 0, TILE_H - 1 do
      for x = 0, TILE_W - 1 do
        gfx.pixel(x, y, lit(oak(x, y)))
      end
    end
    gfx.target(was)
  end
  return tile
end

local lamps = {} -- the lamp's light for a screen size, by "w x h"

-- The lamp's light as a picture: it falls from LAMP at the top left to 0.90 at the bottom right, and every
-- pixel is the grey that leaves that much of the lit wood when the picture is multiplied onto it (white: all).
local function lamp_light(w, h)
  local key = w .. " x " .. h
  if not lamps[key] then
    local lamp = gfx.canvas(w, h)
    local was = gfx.target(lamp)
    for y = 0, h - 1 do
      for x = 0, w - 1 do
        local light = 1.07 - y / h * 0.14 + (0.05 - x / w * 0.08)
        local grey = round(light / LAMP * 255)
        gfx.pixel(x, y, string.format("#%02x%02x%02x", grey, grey, grey))
      end
    end
    gfx.target(was)
    lamps[key] = lamp
  end
  return lamps[key]
end

-- ---- the picture

local function workbench_background(camx, camy, worldw, worldh, w, h)
  w, h = w or game.width, h or game.height
  camx, camy = round(camx), round(camy)

  -- 1. the wood: every tile the view touches
  local wood = oak_tile()
  for ty = camy // TILE_H, (camy + h - 1) // TILE_H do
    for tx = camx // TILE_W, (camx + w - 1) // TILE_W do
      gfx.draw(wood, tx * TILE_W - camx, ty * TILE_H - camy)
    end
  end

  -- 2. the lamp's light, multiplied onto it
  local was = gfx.blend("multiply")
  gfx.draw(lamp_light(w, h), 0, 0)
  gfx.blend(was)

  -- 3. the floor beyond the bench: dark squares of 8 pixels, only those that reach outside the bench
  for cy = camy // 8, (camy + h - 1) // 8 do
    for cx = camx // 8, (camx + w - 1) // 8 do
      if cx < 0 or cy < 0 or cx * 8 + 8 > worldw or cy * 8 + 8 > worldh then
        gfx.rect(cx * 8 - camx, cy * 8 - camy, 8, 8, (cx + cy) % 2 == 1 and pal.walnutVoid or pal.ink)
      end
    end
  end

  -- 4. the moulding: lit on the top and left, dark on the bottom and right, a lip inside, ink outside
  local x, y = -camx, -camy
  gfx.rect(x, y + worldh - RIM, worldw, RIM, pal.walnutDark)
  gfx.rect(x + worldw - RIM, y, RIM, worldh, pal.walnutDark)
  gfx.rect(x, y, worldw, RIM, pal.walnutMid)
  gfx.rect(x, y, RIM, worldh, pal.walnutMid)
  gfx.rect(x + RIM - 1, y, 1, worldh, pal.oakDeep)
  gfx.rect(x, y + RIM - 1, worldw, 1, pal.oakDeep)
  gfx.rect(x + worldw - RIM, y, 1, worldh, pal.oakDeep)
  gfx.rect(x, y + worldh - RIM, worldw, 1, pal.oakDeep)
  gfx.frame(x, y, worldw, worldh, pal.ink)
end

return workbench_background
