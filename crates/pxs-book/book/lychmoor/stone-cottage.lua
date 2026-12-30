-- Crooked cottage of stone and timber, isometric
-- Shows: an old house in isometric view: a high roof of brown shingles whose ridge sags, a gable of plaster between dark
--   beams on the left, a wall of rough stones with a lit window and a door on the right, a chimney, firewood under the
--   eaves, grass at its foot. By lamp light or by night: the same house in another list of colours.
-- How: the look Night and lantern light of Lychmoor. Two to one: a step along a wall is two pixels across and one down.
--   Every side of the house is a flat sheet with its own coordinates, u along it and v up it, and a small function that
--   says which tone lies at u, v; place() bends the sheet into the picture. That is all: the sag of the ridge is a sine
--   added in place(), and the shingles follow it by themselves. Shingles lie in rows of uneven height, each one lighter
--   or darker than its neighbours by a throw of the dice, with a dark joint below and beside it, some gone, moss near
--   the eaves. The wall on the right looks to the light and is warmer, the gable is a plum shade colder: two sides, two
--   temperatures. Plaster is two tones with a hard border and gets darker beside the beams. No outline: a light line
--   runs along the ridge and the edges that look up. For another place change the sheets (bricks, planks, thatch).
-- Subjects: building, stone, wood, light
-- Techniques: isometric, sheet mapping, seeded shingles, warm and cold side, rim light, two palettes, lit window
-- Parameters: stone_cottage(x, y, hour, seed): the front corner of the house, where both walls meet the ground (it reaches
--   70 to the left, 92 to the right and 180 up); hour "lamp" (default) or "night"; the seed sets shingles and stones.
-- From: Lychmoor, https://pixelart.studio/games/lychmoor

-- from dark to light
local pal = {
  lamp = {
    roof = { "#131316", "#231b24", "#39292c", "#543a33", "#6a4a40", "#7e5a4d", "#8d7572" },
    beam_left = { "#1c1216", "#361e19", "#442c2b", "#664032", "#805a40" },
    beam_right = { "#2a1815", "#512d1a", "#734b36", "#8b583c", "#ae784b" },
    plaster = { "#2d2a3a", "#403642", "#604436", "#71554e" },
    stone_left = { "#13131e", "#231b24", "#3f353f", "#604848", "#6f5b60" },
    stone_right = { "#19171f", "#312324", "#52362d", "#764e38", "#996f49", "#c1a27e" },
    ridge = { "#aeb7cf", "#c9ae91", "#e2cba6" },
    grass = { "#26302a", "#4f5e3f", "#81935e" },
  },
  night = {
    roof = { "#07090f", "#0c1019", "#141b28", "#1c2636", "#243149", "#2d3c55", "#3a4c66" },
    beam_left = { "#07080c", "#0a0a0e", "#13131a", "#1e1d25", "#2b2a33" },
    beam_right = { "#0a0a0e", "#13131a", "#1e1d25", "#2b2a33", "#3e3d47" },
    plaster = { "#0f1420", "#161d2b", "#1d2636", "#26314a" },
    stone_left = { "#07090f", "#0a0d14", "#131926", "#1d2636", "#2a3649" },
    stone_right = { "#0a0d14", "#131926", "#1b2433", "#2a3649", "#3c4c62", "#566a80" },
    ridge = { "#566a80", "#718293", "#a9b9c4" },
    grass = { "#0d1618", "#213433", "#344b45" },
  },
}
local glass = { "#d8741c", "#f7b243", "#ffe94a", "#fff3a0" }

local LONG, DEEP, HIGH, RISE = 84, 56, 44, 62 -- the wall on the right, the gable's width, the walls' height, the roof's
local OVER = 7 -- how far the roof stands out
local floor, abs, sin, max, min, hash = math.floor, math.abs, math.sin, math.max, math.min, gfx.hash

local function noise(x, y, size, seed)
  local i, j = floor(x / size), floor(y / size)
  local u, v = x / size - i, y / size - j
  local top = hash(i, j, seed) * (1 - u) + hash(i + 1, j, seed) * u
  return top * (1 - v) + (hash(i, j + 1, seed) * (1 - u) + hash(i + 1, j + 1, seed) * u) * v
end

-- one side of the house: tone(u, v) names the colour at a place of the sheet (nil: open), place(u, v) where it shows
local function sheet(x, y, wide, high, place, tone)
  for u = 0, wide - 1 do
    for v = 0, high - 1 do
      local colour = tone(u, v)
      if colour then
        local px, py = place(u, v)
        gfx.rect(floor(x + px), floor(y + py), 1, 2, colour)
      end
    end
  end
end
local function right_wall(u, v) return u, -u / 2 - v end
local function left_wall(u, v) return -u, -u / 2 - v end

-- rough stones in uneven courses
local function stones(tones, u, v, seed)
  local row = floor(v / 7)
  local shift = hash(row, 2, seed) * 11
  local n = floor((u + shift) / 11)
  local wide = 11 * (0.25 + 0.5 * hash(n, row, seed)) -- (every other joint stands off the grid)
  local a = (u + shift) % 11
  if v % 7 < 1 or a < 1 and hash(n, row, seed + 5) < 0.8 or abs(a - wide) < 0.6 and hash(n, row, seed + 6) < 0.35 then return tones[2] end
  local own = hash(n, row + (a > wide and 50 or 0), seed + 1)
  if v % 7 > 5.5 and own > 0.3 then return tones[min(#tones, 5)] end -- (its upper edge)
  return tones[own < 0.25 and 3 or own < 0.85 and 4 or 5]
end

local function paint(tones, seed)
  local img = gfx.canvas(170, 206)
  local was = gfx.target(img)
  local x, y = 74, 200 -- the front corner in the canvas

  -- the gable: plaster between beams, up to the roof
  local function top_of(u) return HIGH + RISE * (1 - abs(2 * u / DEEP - 1)) end
  sheet(x, y, DEEP, HIGH + RISE, left_wall, function(u, v)
    if v > top_of(u) then return nil end
    local near = min(abs(u - 3), abs(u - DEEP + 4), abs(v - HIGH), abs(v - 21), v > HIGH and abs(u - DEEP / 2) or 99, v > HIGH and abs((v - HIGH) - (u - 8) * 0.9) or 99)
    if near < 2.6 and v > 10 then
      return tones.beam_left[near > 1.6 and 1 or hash(u // 3, v // 5, seed) < 0.3 and 3 or 4]
    end
    if v <= 11 then return stones(tones.stone_left, u, v, seed + 3) end
    -- (darker beside the beams and under the roof)
    if near < 4.5 or top_of(u) - v < 7 then return tones.plaster[2] end
    local worn = noise(u, v, 9, seed) * 0.7 + noise(u, v, 3, seed + 1) * 0.3
    return tones.plaster[worn > 0.36 and 4 or 2]
  end)
  -- a small shuttered window in it
  sheet(x, y, 16, 16, function(u, v) return left_wall(u + 12, v + 24) end, function(u, v)
    if u < 1 or u > 14 or v < 1 or v > 14 then return tones.beam_left[5] end
    if u % 7 < 1 or v % 7 < 1 then return tones.beam_left[4] end
    return tones.beam_left[1]
  end)

  -- the wall on the right: stones below, a beam, plaster and posts above
  sheet(x, y, LONG, HIGH, right_wall, function(u, v)
    local post = min(abs(u - 2), abs(u - LONG + 3), abs(u - 44))
    if post < 2.5 then return tones.beam_right[post > 1.5 and u > 40 and 2 or hash(u, v // 6, seed) < 0.3 and 4 or 5] end
    if v < 14 then return stones(tones.stone_right, u, v, seed) end
    if v < 17 then return tones.beam_right[v < 15 and 2 or v < 16 and 4 or 5] end
    if v > HIGH - 9 then return tones.plaster[1] end -- the shadow of the eaves
    return tones.plaster[noise(u, v, 8, seed + 2) > 0.45 and 4 or 3]
  end)
  -- its window: panes that burn, uneven, for the glass is old
  sheet(x, y, 26, 17, function(u, v) return right_wall(u + 51, v + 15) end, function(u, v)
    if u < 2 or u > 23 or v < 2 or v > 14 then return tones.beam_right[v < 2 and 5 or 4] end
    if (u - 2) % 7 < 2 or (v - 2) % 7 < 1 then return tones.beam_right[1] end
    return glass[hash((u - 2) // 7, (v - 2) // 7, seed) < 0.3 and 2 or (v - 2) % 7 < 3 and 4 or 3]
  end)
  -- the door
  sheet(x, y, 20, 32, function(u, v) return right_wall(u + 14, v) end, function(u, v)
    if u < 2 or u > 17 or v > 30 then return tones.beam_right[u < 2 and 5 or v > 31 and 2 or 4] end
    return tones.beam_right[(u - 2) % 5 < 1 and 1 or v > 26 and 1 or (v == 8 or v == 22) and 1 or hash(u // 5, 3, seed) < 0.5 and 3 or 2]
  end)
  gfx.rect(x + 28, y - 29, 2, 3, tones.ridge[2]) -- (its ring)
  -- the step before it: a flat stone, its top and its front
  gfx.poly({ x + 12, y - 5, x + 34, y - 16, x + 42, y - 12, x + 20, y - 1 }, tones.stone_left[5])
  for i = 0, 22 do gfx.rect(x + 20 + i, y - 1 - i // 2, 1, 1, tones.ridge[2]) gfx.rect(x + 20 + i, y - i // 2, 1, 3, tones.stone_right[3]) end

  -- the chimney stands behind the ridge, far to the right
  local cx, cy = x + LONG - DEEP / 2 - 22, y - HIGH - RISE - 32
  sheet(cx, cy, 11, 40, left_wall, function(u, v) return stones(tones.stone_left, u, v, seed + 8) end)
  sheet(cx, cy, 13, 40, right_wall, function(u, v) return stones(tones.stone_right, u + 4, v, seed + 9) end)
  for i = 0, 1 do -- its cap: two slabs, wider than the shaft
    local top = cy - 38 - i * 5
    for u = 0, 14 + i do
      gfx.rect(cx - u, top - u // 2, 1, 4, tones.stone_left[4])
      gfx.rect(cx - u, top - u // 2, 1, 1, tones.ridge[1])
      gfx.rect(cx + u + 1, top - u // 2, 1, 4, tones.stone_right[5])
      gfx.rect(cx + u + 1, top - u // 2, 1, 1, tones.ridge[2])
      gfx.pixel(cx - u, top - u // 2 + 4, tones.stone_left[1])
      gfx.pixel(cx + u + 1, top - u // 2 + 4, tones.stone_right[1])
    end
  end
  gfx.poly({ cx - 14, cy - 50, cx + 1, cy - 43, cx + 15, cy - 50, cx + 1, cy - 57 }, tones.stone_left[5])
  gfx.rect(cx - 1, cy - 58, 5, 9, tones.beam_right[3])
  gfx.rect(cx - 1, cy - 58, 1, 9, tones.beam_right[5])
  gfx.rect(cx, cy - 58, 3, 1, tones.beam_right[1])

  -- the roof: u along the ridge, v up the slope from the eaves
  local length, slope = LONG + OVER * 2, 78
  local function on_roof(u, v)
    local t = v / slope
    local back = -OVER + t * (DEEP / 2 + OVER)
    local up = HIGH - 9 + t * (RISE + 11) - sin(u / length * math.pi) * 9 * t + (t - 0.5) ^ 2 * 10
    return u - OVER - back, -(u - OVER) / 2 - back / 2 - up
  end
  for u = 0, length, 0.5 do
    for v = 0, slope - 1, 0.5 do
      local sway = noise(u, 0, 9, seed + 11) * 3
      local row, b = floor((v + sway) / 7), (v + sway) % 7
      local along = u + hash(row, 5, seed) * 9
      local n, a = floor(along / 9), along % 9
      local split = 4 + floor(hash(n, row, seed + 13) * 3) -- some are two narrow ones
      local narrow = hash(n, row, seed + 16) < 0.35
      if narrow and a >= split then a, n = a - split, n + 500 end
      local own = hash(n, row, seed + 12)
      local colour
      if b < 1 then colour = tones.roof[2]
      elseif a < 1 then colour = tones.roof[own < 0.4 and 3 or 2]
      elseif own < 0.03 then colour = tones.beam_right[2]
      else
        local tone = own < 0.2 and 3 or own < 0.58 and 4 or own < 0.72 and 5 or own < 0.95 and 6 or 7
        if b < 2.5 and own > 0.5 then tone = tone + 1 end -- (its lower edge stands off and catches light)
        if hash(floor(u) // 2, floor(v) // 2, seed + 14) < 0.13 then tone = tone - 1 end
        colour = tones.roof[max(3, min(7, tone))]
      end
      if v < 26 and noise(u, v, 7, seed + 15) + hash(floor(u) // 2, floor(v), 4) * 0.25 > 0.98 - (26 - v) * 0.006 then colour = tones.grass[hash(floor(u) // 2, floor(v), 5) < 0.6 and 1 or 2] end
      local px, py = on_roof(u, v)
      gfx.pixel(floor(x + px), floor(y + py), colour)
    end
  end
  -- its edges: thick boards on the gable's side, a thin one on the far side, the ridge in the light
  local function far_board(t) -- down the other side of the gable, where the roof is seen from below
    local back = DEEP / 2 + t * (DEEP / 2 + OVER)
    return -OVER - back, OVER / 2 - back / 2 - (HIGH - 9 + (1 - t) * (RISE + 11)) - (t - 0.5) ^ 2 * 10
  end
  for layer = 1, 2 do -- the dark under the boards first
    for i = 0, 80 do
      local t = i / 80
      local px, py = far_board(t)
      px, py = floor(x + px), floor(y + py)
      if layer == 1 then gfx.rect(px, py + 5, 5, 5, tones.beam_left[1]) else
        gfx.rect(px - 1, py, 5, 5, tones.beam_left[hash(i // 9, 1, seed) < 0.3 and 3 or 4])
        gfx.rect(px - 1, py, 1, 2, tones.beam_left[5])
      end
      px, py = on_roof(0, slope * t)
      px, py = floor(x + px), floor(y + py)
      if layer == 1 then gfx.rect(px - 5, py + 2, 4, 6, tones.beam_left[1]) else
        gfx.rect(px - 3, py, 4, 5, tones.beam_left[hash(i // 11, 2, seed) < 0.3 and 3 or 4])
        gfx.rect(px + 1, py - 1, 2, 5, tones.beam_right[4])
        gfx.rect(px + 2, py - 2, 1, 4, tones.beam_right[5])
        px, py = on_roof(length, slope * t)
        gfx.rect(floor(x + px), floor(y + py), 2, 2, tones.beam_right[i % 13 == 0 and 4 or 5])
      end
    end
  end
  for u = 0, length, 0.5 do
    local px, py = on_roof(u, slope)
    gfx.rect(floor(x + px) - 1, floor(y + py) - 1, 2, 3, tones.ridge[2])
    gfx.pixel(floor(x + px) - 1, floor(y + py) - 1, tones.ridge[hash(u // 9, 1, seed) < 0.4 and 1 or 3])
  end

  -- firewood under the eaves of the gable, end by end
  gfx.poly({ x - 26, y - 13, x - 56, y - 28, x - 56, y - 48, x - 26, y - 33 }, tones.beam_left[1])
  for row = 0, 4 do
    for i = 0, 5 do
      local px, py = left_wall(29 + i * 5 + row % 2 * 2, row * 4)
      px, py = floor(x + px) - 2, floor(y + py) + 1 + floor(hash(i, row, seed) * 2)
      gfx.circle(px, py, 2, tones.beam_right[3])
      gfx.rect(px - 1, py - 1, 3, 2, tones.beam_right[hash(i, row, seed + 1) < 0.4 and 4 or 5])
      gfx.rect(px - 1, py - 2, 2, 1, tones.ridge[2])
    end
  end
  -- grass at the foot of both walls
  for i = 1, 34 do
    local along = hash(i, 1, seed + 20)
    local px, py
    if i % 2 == 0 then px, py = left_wall(along * 24, 0) else px, py = right_wall((along > 0.3 and 40 or 0) + along * 40, 0) end
    local high = 2 + floor(hash(i, 2, seed + 20) * 5)
    gfx.rect(floor(x + px), floor(y + py) + 3 - high, 1, high, tones.grass[1 + i % 3])
  end
  gfx.target(was)
  return img
end

local made = {} -- a house is painted once for its hour and seed
local function stone_cottage(x, y, hour, seed)
  hour, seed = hour or "lamp", seed or 4
  local key = hour .. seed
  made[key] = made[key] or paint(pal[hour] or pal.lamp, seed)
  gfx.draw(made[key], floor(x) - 74, floor(y) - 200)
end

return stone_cottage
