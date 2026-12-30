-- Dusty sky under a bridge, with slanting light
-- Shows: a warm hazy sky for behind a game: heaps of cloud in five tones of paper that get lighter downwards, thin still
--   streaks between them, far away two towers of lattice that nearly vanish in the haze, and over it broad slanting
--   bands of shade where something large above keeps the sun off; clouds, bands and dust move slowly.
-- How: the look Doll's houses of Underspan. Distance is made of colour alone: every layer further back is nearer to the
--   colour of the sky, the towers differ from it by a single step. No gradient and no outline: the sky is six flat bands
--   whose borders are broken into long level steps; a cloud is a flat patch of level bars, light
--   where it rises towards the sun and one shade darker where it falls away, so heaps come of themselves. The bands of shade are laid over with
--   "multiply" in one flat tone, their edges as steep as the sun (two down, one across), of uneven width: that
--   one colour makes the picture dusty and warm. Draw what stands in front after it, and lay the bands once more over
--   that with shade_only. For evening or fog exchange the seven tones of the list.
-- Subjects: sky, cloud, backdrop, light
-- Techniques: tone by distance, level bars, broken bands, multiply shade, slow layers, seeded, loop
-- Parameters: dusty_sky(x, y, w, h, time, scroll, shade_only): the piece to fill (up to 512 wide); time in seconds;
--   scroll = how far the view has moved, in pixels (the clouds go along by a part of it); shade_only true: only the
--   slanting bands, for over the houses.
-- From: Underspan, https://pixelart.studio/games/underspan

local pal = {
  hazeTop = "#c5978a",
  hazeHigh = "#d4a58e",
  hazeMid = "#e0b296",
  hazeWarm = "#e9bf9f",
  hazeLow = "#ecc7ae",
  hazeBright = "#f5dac1",
  hazeWhite = "#fbe9d4",
  cloudShade = "#e2b7a4",
  shadeTake = "#d9ccc4",
}
local bands = { pal.hazeTop, pal.hazeHigh, pal.hazeMid, pal.hazeWarm, pal.hazeLow, pal.hazeBright }
local TILE = 512 -- the clouds repeat after so many pixels
local floor, sin, hash = math.floor, math.sin, gfx.hash

local function noise(x, y, across, seed) -- (repeats across after `across` cells)
  local i, j = floor(x), floor(y)
  local u, v = x - i, y - j
  u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v)
  local i1, i2 = i % across, (i + 1) % across
  local top = hash(i1, j, seed) * (1 - u) + hash(i2, j, seed) * u
  return top * (1 - v) + (hash(i1, j + 1, seed) * (1 - u) + hash(i2, j + 1, seed) * u) * v
end

local function paint_sky(w, h)
  local img = gfx.canvas(w, h)
  local was = gfx.target(img)
  gfx.clear(bands[6])
  for b = 5, 1, -1 do
    local edge = h * (0.1 + b * 0.115)
    for i = 0, w // 16 + 1 do
      -- the border: level steps of uneven length, and here and there a loose streak under it
      local down = floor(edge + noise(i / 3, b, 1000, 3) * 22 - 11)
      gfx.rect(i * 16, 0, 16, down, bands[b])
      if hash(i, b, 4) < 0.4 then gfx.rect(i * 16 - 8, down + 3 + floor(hash(i, b, 5) * 5), 18 + floor(hash(i, b, 6) * 40), 1, bands[b]) end
    end
  end
  -- two towers far away, one step darker than what is behind them
  for k, t in ipairs({ { 0.2, 20, 0.28 }, { 0.83, 30, 0.12 } }) do
    local cx, half, top = floor(w * t[1]), t[2], floor(h * t[3])
    local tone = k == 1 and "#d9ad97" or "#d3a38f"
    for side = -1, 1, 2 do gfx.rect(cx + side * half - 1, top, 3, h - top, tone) end
    for y = top, h, half do
      gfx.rect(cx - half, y, half * 2, 2, tone)
      gfx.line(cx - half, y, cx + half, y + half, tone)
      gfx.line(cx + half, y, cx - half, y + half, tone)
    end
  end
  gfx.target(was)
  return img
end

-- a sheet of clouds: flat pieces of four pixels, two rows high, where the noise is thick enough; it is light where it
-- rises towards the upper left and shaded where it falls away
local function paint_clouds(h, from, amount, tones, seed)
  local img = gfx.canvas(TILE, h)
  local was = gfx.target(img)
  local function thick(x, y)
    return noise(x / 64, y / 17, 8, seed) * 0.62 + noise(x / 32, y / 8, 16, seed + 1) * 0.28 + noise(x / 8, y / 4, 64, seed + 2) * 0.1
  end
  for x = 0, TILE - 1, 4 do
    for y = 0, h - 1, 2 do
      local n = thick(x, y)
      if n + (y / h - from) * amount > 0.5 then
        local rises = n - thick(x - 10, y - 5)
        gfx.rect(x, y, 4, 2, tones[rises > 0.07 and 3 or rises > -0.1 and 2 or 1])
      end
    end
  end
  gfx.target(was)
  return img
end

local ready = {}
local function dusty_sky(x, y, w, h, time, scroll, shade_only)
  x, y, time, scroll = floor(x), floor(y), time or 0, scroll or 0
  local key = w .. "x" .. h
  local r = ready[key]
  if not r then
    r = {
      sky = paint_sky(w, h),
      far = paint_clouds(h, 0.6, 0.6, { pal.cloudShade, pal.hazeLow, pal.hazeBright }, 11),
      near = paint_clouds(h, 0.8, 0.9, { pal.hazeLow, pal.hazeBright, pal.hazeWhite }, 21),
      view = gfx.canvas(w, h),
      shade = gfx.canvas(w, h),
    }
    ready[key] = r
  end
  local was = gfx.target(r.shade)
  gfx.clear("#ffffff") -- (white under "multiply" changes nothing)
  local lean = floor(h * 0.45)
  local at = -lean - 40 + (time * 1.5 - scroll * 0.6) % 210
  for i = 0, (w + lean + 260) // 70 do
    local wide = ({ 34, 7, 22 })[i % 3 + 1]
    local px = floor(at) + (i // 3) * 210 + ({ 0, 58, 112 })[i % 3 + 1] - 210
    gfx.poly({ px, 0, px + wide, 0, px + wide + lean, h, px + lean, h }, pal.shadeTake)
  end
  if not shade_only then
    gfx.target(r.view)
    gfx.draw(r.sky, 0, 0)
    for k, sheet in ipairs({ r.far, r.near }) do
      local px = -(floor(time * k * 1.2 + scroll * k * 0.15) % TILE)
      gfx.draw(sheet, px, 0)
      gfx.draw(sheet, px + TILE, 0)
    end
    for i = 1, 26 do -- dust in the light
      local dx = (hash(i, 1) * w + time * (3 + i % 4)) % w
      local dy = (hash(i, 2) * h + sin(time * 0.7 + i) * 6) % h
      gfx.pixel(floor(dx), floor(dy), pal.hazeWhite)
    end
    gfx.target(was)
    gfx.draw(r.view, x, y)
  end
  gfx.target(was)
  local mode = gfx.blend("multiply")
  gfx.draw(r.shade, x, y)
  gfx.blend(mode)
end

return dusty_sky
