-- Gothic hall of a castle, as a ruin in the rain and as it was
-- Shows: a wall as wide as asked for: courses of cut stone, bundled pillars with capital and foot, between them pointed
--   windows with a rose of stone, a cornice with teeth above, a ledge of large blocks to walk on; the same hall in
--   three hours: a black ruin with gaps, ivy, moss and rain; a morning with sun falling in slanting; an ember evening.
-- How: the look Castle in the rain of Heart of the Light. The hall is one function: tone_at(x, y) says which of seven steps
--   a place has, from the deepest joint to the edge that catches light, and knows no colour. An hour is a row of
--   seven colours and a rule that moves the step: in the morning the row runs from deep blue to cream, and where
--   the sun falls through (a slanting stripe with a hard edge) every step goes two up, so shade is blue and light is
--   gold without a second drawing; in the ruin the row is green black and the steps go down in large patches until
--   only edges are left. So all hours fit on each other pixel by pixel, and one may cut a round out of one and lay
--   it on another. Stones: no outline, a joint one step darker below and beside, one lighter row on some of them.
-- Subjects: building, stone, backdrop, weather, light, plant
-- Techniques: tone function, one drawing in three palettes, hard sun stripe, courses of stone, pointed arch, ivy, rain
-- Parameters: castle_hall(x, y, w, h, hour, time, scroll): the piece to fill (the ledge takes the lowest fifth); hour
--   "ruin" (default), "morning" or "ember"; time in seconds (rain, dust); scroll = how far one has walked.
-- From: Heart of the Light, https://pixelart.studio/games/heart-of-the-light

-- seven steps from dark to light
local hours = {
  ruin = { "#05080d", "#0b1319", "#161f22", "#27302e", "#435049", "#64785f", "#8c996e" },
  morning = { "#232f55", "#3f5480", "#6d7c98", "#a8a198", "#dcc58e", "#f7e5a2", "#fffde2" },
  ember = { "#1f0c20", "#3e1428", "#742428", "#b0481f", "#dc7c2a", "#f8b84e", "#ffeba0" },
}
local pal = {
  leafDark = "#232a26",
  leafShade = "#445136",
  leafMid = "#6d8064",
  leafLight = "#a1a76e",
  skyNight = "#14293a",
  skyCloud = "#1f3c4a",
  rainPale = "#7f9aa2",
  rainDim = "#3c5058",
  dust = "#fff3c4",
}
local BAY = 104 -- from pillar to pillar
local floor, abs, sqrt, max, min, sin, hash = math.floor, math.abs, math.sqrt, math.max, math.min, math.sin, gfx.hash

local function noise(x, y, seed)
  local i, j = floor(x), floor(y)
  local u, v = x - i, y - j
  u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v)
  local top = hash(i, j, seed) * (1 - u) + hash(i + 1, j, seed) * u
  return top * (1 - v) + (hash(i, j + 1, seed) * (1 - u) + hash(i + 1, j + 1, seed) * u) * v
end

-- cut stone: courses of `high`, stones about `long`, each a little lighter or darker; gone: how many are missing
local function stone(x, y, long, high, base, seed, gone)
  local row = floor(y / high)
  local shift = floor(hash(row, 1, seed) * long)
  local n = floor((x + shift) / long)
  local a, b = (x + shift) % long, y % high
  local own = hash(n, row, seed + 1)
  if own < gone then return 1 end
  if b == high - 1 or a == 0 then return base - 1 end
  if b == 0 and own > 0.45 then return base + 1 end
  return own > 0.8 and base + 1 or own < 0.3 and base - (hash((x + shift) // 4, y // 3, seed) < 0.5 and 1 or 0) or base
end

-- the shafts of a pillar, from its left edge: each is round, light on its left side
local SHAFTS = { 1, 3, 5, 4, 2, 4, 6, 6, 5, 4, 3, 2, 4, 6, 5, 4, 2, 3, 4, 3, 2, 1 }

-- the step of the place x, y; sky: true where one looks out of a window
local function tone_at(x, y, h, gone)
  local ledge = floor(h * 0.8)
  if y >= ledge then
    if y == ledge then return 6 end
    return stone(x, y - ledge, 34, 12, 5, 30, gone * 0.4)
  end
  local u = x % BAY
  local bay = x // BAY
  local top = floor(h * 0.15)
  -- the cornice
  if y < top + 9 then
    local v = y - top
    if v < -7 then return stone(x, y, 17, 8, 3, 40, gone) end
    if v < 0 then return (x % 12 < 5 or v < -5) and 4 or 1 end -- small arches, dark inside
    if v < 2 then return 6 end
    if v < 5 then return 4 end
    return v < 7 and (x % 8 < 4 and 4 or 1) or 1
  end
  -- the pillar with its capital and its foot
  local p = u < 11 and u + 11 or u - BAY + 11
  if p >= -4 and p < 26 then
    local cap, foot = y - (top + 9), ledge - y
    if cap < 11 or foot < 10 then
      local out = cap < 11 and (cap < 4 and 4 or cap < 7 and 2 or 0) or (foot < 5 and 4 or 2)
      if p >= -out and p < 22 + out then
        local edge = (cap == 0 or cap == 4 or foot == 9 or foot == 4)
        return edge and 6 or p < 3 and 4 or p > 16 and 3 or 5
      end
    elseif p >= 0 and p < 22 then
      return SHAFTS[p + 1] - ((y + bay * 5) % 34 == 0 and 1 or 0)
    end
    if p >= 22 then return 1 end -- its shade on the wall
  end
  -- the window: two arcs that meet in a point
  local cx = BAY / 2 + 6
  local half, spring, sill = 25, top + 9 + floor(h * 0.24), ledge - 14
  local dx = abs(u - cx + 0.5)
  local function inside(r) -- within the arch when it is r pixels wider
    local w = half + r
    if y > sill + r then return false end
    if y >= spring then return dx < w end
    local reach = (half * 2) * 0.86 + r
    return sqrt((dx + reach - w) ^ 2 + (spring - y) ^ 2) < reach
  end
  if inside(7) then
    if not inside(4) then return u < cx and 5 or 3 end
    if not inside(3) then return 1 end
    if not inside(0) then return u < cx and 3 or 6 end
    -- stone bars: two slender ones, and a rose in the point
    local ry = y - (spring - 6)
    local rose = sqrt(dx * dx + ry * ry)
    if rose < 11 and rose > 8.6 then return 5 end
    if rose <= 8.6 then return (dx < 1 or abs(ry) < 1 or abs(dx - abs(ry)) < 0.9) and 4 or nil end
    if y > spring + 5 and (abs(dx - 8.5) < 1.2 or y % 26 == 0) then return abs(dx - 8.5) < 1.2 and 5 or 3 end
    return nil
  end
  if y > sill + 7 and y < sill + 11 and dx < 38 then return y == sill + 8 and 6 or 4 end
  return stone(x, y, 15, 8, 3, 50, gone)
end

local function paint(w, h, hour, scroll)
  local tones = hours[hour] or hours.ruin
  local ruin = tones == hours.ruin
  local ledge = floor(h * 0.8)
  local img = gfx.canvas(w, h)
  local was = gfx.target(img)
  for px = 0, w - 1 do
    local x = px + scroll
    for y = 0, h - 1 do
      local t = tone_at(x, y, h, ruin and 0.1 or 0)
      local colour
      -- the stripe of sun: through a window on the near side, so it leans, and it falls on the ledge as well
      local s = (x + y * 0.42) % BAY
      local sun = s > 50 and s < 88 and not (s > 67 and s < 71)
      if not t then
        if ruin then
          local c = noise(x / 40, y / 9, 60)
          colour = c > 0.6 and pal.skyCloud or c > 0.35 and pal.skyNight or tones[2]
        else
          colour = tones[noise(x / 30, y / 12, 61) > 0.5 and 7 or 6]
        end
      else
        if ruin then
          -- whole patches drown in the dark, the ledge least
          local d = noise(x / 44, y / 30, 62) * 0.7 + noise(x / 11, y / 8, 63) * 0.3
          t = t - (d < 0.36 and 3 or d < 0.5 and 2 or d < 0.66 and 1 or 0) + (y >= ledge and 1 or 0)
        elseif sun then t = t + 2
        elseif y >= ledge then t = t - 2
        elseif t > 3 then t = t - 1 end
        colour = tones[max(1, min(7, t))]
      end
      gfx.pixel(px, y, colour)
    end
  end
  -- what grows: moss on every edge that lies level, ivy that hangs from the cornice
  local much = ruin and 1 or 0.18
  for px = -24, w + 24 do -- (from further out than the strip: ivy wanders over its border)
    local x = px + scroll
    for _, y in ipairs({ ledge, floor(h * 0.15), ledge - 6 }) do
      local n = noise(x / 13, y, 64) + hash(x, y, 65) * 0.2
      if n > 1 - much * 0.45 then gfx.rect(px, y, 1, 1 + floor(hash(x, y, 66) * 4), hash(x // 2, y, 67) < 0.4 and pal.leafMid or pal.leafShade) end
    end
    if hash(x, 1, 68) < 0.055 * much then
      local y, ix = floor(h * 0.15), px
      local long = 14 + floor(hash(x, 2, 68) * h * 0.55)
      for i = 0, long, 2 do -- the stem wanders, its leaves sit in small heaps, fewer towards the tip
        ix = ix + floor(hash(x, i, 69) * 3) - 1
        gfx.rect(ix, y + i, 1, 2, pal.leafDark)
        local r = hash(x, i, 70)
        if r > 0.25 + 0.4 * i / long then
          local side = floor(hash(x, i, 71) * 6) - 4
          local wide = 2 + floor(r * 3)
          gfx.rect(ix + side, y + i, wide + 1, 3, pal.leafDark)
          gfx.rect(ix + side, y + i, wide, 2, r > 0.62 and pal.leafMid or pal.leafShade)
          if r > 0.8 then gfx.rect(ix + side, y + i, 2, 1, pal.leafLight) end
        end
      end
    end
  end
  gfx.target(was)
  return img
end

-- the hall is painted in strips that keep their place in it: who walks on needs a new one now and then, not in every frame
local STRIP = 52
local strips, count, views = {}, 0, {}
local function castle_hall(x, y, w, h, hour, time, scroll)
  x, y, hour, time, scroll = floor(x), floor(y), hour or "ruin", time or 0, floor(scroll or 0)
  local size = w .. "x" .. h
  views[size] = views[size] or gfx.canvas(w, h) -- (a canvas of the piece's size keeps the strips within it)
  local was = gfx.target(views[size])
  for n = scroll // STRIP, (scroll + w - 1) // STRIP do
    local key = hour .. ":" .. h .. ":" .. n
    if not strips[key] then
      if count > 60 then strips, count = {}, 0 end
      strips[key], count = paint(STRIP, h, hour, n * STRIP), count + 1
    end
    gfx.draw(strips[key], n * STRIP - scroll, 0)
  end
  gfx.target(was)
  gfx.draw(views[size], x, y)
  if hour == "ruin" then
    for i = 1, w // 9 do -- rain: slanting strokes, the near ones longer and paler
      local near = i % 3 == 0
      local t = (time * (near and 2.6 or 1.9) + hash(i, 1)) % 1
      local rx = floor(hash(i, floor(time * (near and 2.6 or 1.9) + hash(i, 1)), 3) * (w + 30))
      local ry = floor(t * (h + 20)) - 10
      local long = near and 9 or 5
      if rx - long // 3 > 0 and rx < w and ry > 0 and ry + long < h then
        gfx.line(x + rx, y + ry, x + rx - long // 3, y + ry + long, near and pal.rainPale or pal.rainDim)
      end
    end
  else
    for i = 1, w * h // 1600 do -- dust in the sun
      local dx = floor((hash(i, 4) * w + time * (2 + i % 3)) % w)
      local dy = floor((hash(i, 5) * h + sin(time * 0.6 + i) * 5) % h)
      gfx.pixel(x + dx, y + dy, pal.dust)
    end
  end
end

return castle_hall
