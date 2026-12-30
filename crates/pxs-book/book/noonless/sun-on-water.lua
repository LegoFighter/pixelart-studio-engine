-- Shaft of sun on black harbour water, in the rain
-- Shows: water seen from high above, nearly black; where a round shaft of sun falls through the roof over the city, the same
--   water is teal, green and gold with a rim as sharp as a knife; rain in short strokes and small flat rings; the
--   ripples come and go, and the shaft may wander.
-- How: the look Wet city from above of Noonless. The water exists twice, painted by one function from two rows of six colours:
--   "shade", all of it nearly black, and "sun", bottle green up to cream. The sunny one is cut out as a round and laid
--   over the dark one: so the edge stays hard (no glow, no dither) and the pattern runs through it
--   unbroken. The pattern itself: a noise stretched eight times as long as high, tilted a little (each eight
--   pixels right one up), cut hard to four near tones, so it lies in long streaks; on it thin dashes, one pixel high,
--   the lightest tone but one; and in the sun only, few long flakes of cream. Only the dashes and the rain move, the
--   picture under them is painted once. For evening take a row of oranges as the sun.
-- Subjects: water, light, weather, effect, backdrop
-- Techniques: two palettes, hard-edged light, cut out with erase, stretched noise, dashes, rain strokes, seeded
-- Parameters: sun_on_water(x, y, w, h, time, shafts): the piece to fill; time in seconds; shafts: a list of
--   { x, y, radius }, the middle of each on the screen (half as high again as a flattened round: 0.8 of its width).
-- From: Noonless, https://pixelart.studio/games/noonless

local water = {
  shade = { "#030a0a", "#05100f", "#091817", "#0f2422", "#1b3935", "#3f6a62" },
  sun = { "#17393a", "#235049", "#2f6354", "#4d7f63", "#8fbb94", "#fbe3b0" },
}
local pal = {
  rain = "#5f8f86",
  rainFaint = "#2c4a46",
}
local floor, sin, hash = math.floor, math.sin, gfx.hash

local function noise(x, y, seed)
  local i, j = floor(x), floor(y)
  local u, v = x - i, y - j
  u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v)
  local top = hash(i, j, seed) * (1 - u) + hash(i + 1, j, seed) * u
  return top * (1 - v) + (hash(i, j + 1, seed) * (1 - u) + hash(i + 1, j + 1, seed) * u) * v
end

local function paint_water(w, h, tones, sunny)
  local img = gfx.canvas(w, h)
  local was = gfx.target(img)
  for y = 0, h - 1 do
    local x = 0
    while x < w do
      local ty = y + x / 8 -- (the tilt)
      local n = noise(x / 64, ty / 8, 1) * 0.6 + noise(x / 26, ty / 3, 2) * 0.4
      local tone = n > 0.66 and 4 or n > 0.44 and 3 or n > 0.3 and 2 or 1
      gfx.rect(x, y, 2, 1, tones[tone])
      x = x + 2
    end
  end
  if sunny then -- the flakes of cream, each three rows of different length
    for i = 1, w * h // 2600 do
      local fx, fy, long = floor(hash(i, 1, 3) * w), floor(hash(i, 2, 3) * h), 10 + floor(hash(i, 3, 3) * 22)
      if noise(fx / 40, fy / 30, 4) > 0.5 then
        gfx.line(fx + long // 4, fy - 1, fx + long, fy - 1 - long // 10, tones[5])
        gfx.line(fx, fy, fx + long * 3 // 4, fy - long // 12, tones[6])
        gfx.line(fx + long // 3, fy + 1, fx + long, fy + 1 - long // 12, tones[5])
      end
    end
  end
  gfx.target(was)
  return img
end

-- the dashes: each has its place, lives two seconds and comes again somewhere else
local function dashes(w, h, time, tones)
  for i = 1, w * h // 900 do
    local age = time / 2.4 + hash(i, 1, 5)
    local turn, t = floor(age), age % 1
    local x, y = hash(i, 2, turn) * w, hash(i, 3, turn) * h
    local long = (6 + hash(i, 4, turn) * 16) * sin(t * math.pi)
    if long > 3 then
      gfx.line(floor(x - long / 2 + t * 5), floor(y), floor(x + long / 2 + t * 5), floor(y - long / 9), tones[hash(i, 5) < 0.3 and 6 or 5])
    end
  end
end

local ready = {}
local function sun_on_water(x, y, w, h, time, shafts)
  x, y, time = floor(x), floor(y), time or 0
  local size = w .. "x" .. h
  local r = ready[size]
  if not r then
    r = { shade = paint_water(w, h, water.shade, false), sun = paint_water(w, h, water.sun, true), lit = gfx.canvas(w, h), sheet = gfx.canvas(w, h), view = gfx.canvas(w, h) }
    ready[size] = r
  end
  local was = gfx.target(r.lit)
  gfx.draw(r.sun, 0, 0)
  dashes(w, h, time, water.sun)

  -- a white sheet with the shafts cut out of it; what lies under the white is then taken out of the sunny picture
  gfx.target(r.sheet)
  gfx.clear("#ffffff")
  local mode = gfx.blend("erase")
  for _, s in ipairs(shafts or {}) do
    local cx, cy, wide = s[1] - x, s[2] - y, s[3]
    for row = -floor(wide * 0.8), floor(wide * 0.8) do
      local half = floor(wide * math.sqrt(math.max(0, 1 - (row / (wide * 0.8)) ^ 2)) + 0.5)
      gfx.rect(floor(cx - half), floor(cy + row), half * 2, 1, "#ffffff")
    end
  end
  gfx.target(r.lit)
  gfx.draw(r.sheet, 0, 0)
  gfx.blend(mode)

  gfx.target(r.view)
  gfx.draw(r.shade, 0, 0)
  dashes(w, h, time, water.shade)
  gfx.draw(r.lit, 0, 0)
  -- rain: strokes, and where a drop has met the water a ring that opens
  for i = 1, w * h // 1500 do
    local age = time * 2.2 + hash(i, 6)
    local turn, t = floor(age), age % 1
    local dx, dy = floor(hash(i, 7, turn) * w), floor(hash(i, 8, turn) * h)
    if t < 0.35 then
      gfx.rect(dx, dy - floor((0.35 - t) * 90), 1, 6 + i % 4, i % 3 == 0 and pal.rain or pal.rainFaint)
    elseif t < 0.75 then
      local open = 1 + floor((t - 0.35) * 8)
      gfx.rect(dx - open, dy - 1, open * 2, 1, pal.rain)
      gfx.rect(dx - open - 1, dy, 1, 1, pal.rainFaint)
      gfx.rect(dx + open, dy, 1, 1, pal.rainFaint)
      gfx.rect(dx - open, dy + 1, open * 2, 1, pal.rainFaint)
    end
  end
  gfx.target(was)
  gfx.draw(r.view, x, y)
end

return sun_on_water
