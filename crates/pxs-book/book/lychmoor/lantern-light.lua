-- Lantern light over a dark churchyard
-- Shows: wet paving, grass and trodden earth at night, seen from a corner above, in blues and greens that are nearly
--   black; where a lantern is, its warm light opens the ground in a soft flattened round, brings out browns and golds
--   that were not to be seen before, and throws long shadows away from the gravestones that stand there.
-- How: the look Night and lantern light of Lychmoor. The light is a layer of its own, and everything is painted twice: one
--   painter, two lists of colours, "night" (cold, close together) and "fire" (what a flame adds: black in the joints, gold
--   on the edges). Each frame the night picture is laid down; then in a canvas the fire picture is multiplied with a
--   grey round (nine steps broken by the 4 x 4 pattern, half as high as wide, because the ground lies flat), shadows are
--   filled into it in black, and the canvas is ADDED to the night. Nothing gets paler, only warmer. What stands
--   up is not lit by the round but as a whole: its night picture, and its fire picture added as strongly as the light is
--   at its foot. The hour of the day is so only a list of colours: for a sunny square take two brighter lists.
--   The ground itself: grass is short flat dashes in four near tones, slabs have one tone each and a few wet patches with
--   a hard border, and their joints are the darkest tone, one pixel wide.
-- Subjects: light, ground, stone, backdrop, tile
-- Techniques: two palettes, light map, multiply then add, cast shadows, isometric paving, dithered falloff, dash clusters
-- Parameters: lantern_light(x, y, w, h, lamp_x, lamp_y, time, stones): the piece of ground to fill; where on the screen the
--   lantern's light has its middle; time in seconds (it flickers); stones: a list of { x, y }, the feet of gravestones.
-- From: Lychmoor, https://pixelart.studio/games/lychmoor

-- every tone from dark to light, as the night shows it, and what a fire adds to it
local pal = {
  night = {
    stone = { "#0a0d14", "#131926", "#1d2636", "#2a3649", "#3c4c62", "#566a80", "#8497a6" },
    earth = { "#0a0b10", "#12141b", "#1b1f29", "#272d3a" },
    moss = { "#070c0e", "#0d1618", "#152324", "#213433", "#344b45" },
  },
  fire = {
    stone = { "#0e0502", "#2e1509", "#5a2e14", "#8a4f23", "#b97a3a", "#dca65c", "#f6d596" },
    earth = { "#150803", "#34190a", "#5c3313", "#875120" },
    moss = { "#080702", "#1e1a06", "#40380d", "#6b5c18", "#9c8a2c" },
  },
}
local GREY = { "#1c1c1c", "#383838", "#555555", "#717171", "#8d8d8d", "#aaaaaa", "#c6c6c6", "#e2e2e2", "#ffffff" }
local BLACK = "#000000"
local REACH = 132 -- how far the lantern's light goes, across the picture
local floor, sqrt, max, min, hash = math.floor, math.sqrt, math.max, math.min, gfx.hash

local function noise(x, y, size, seed)
  local i, j = floor(x / size), floor(y / size)
  local u, v = x / size - i, y / size - j
  u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v)
  local top = hash(i, j, seed) * (1 - u) + hash(i + 1, j, seed) * u
  return top * (1 - v) + (hash(i, j + 1, seed) * (1 - u) + hash(i + 1, j + 1, seed) * u) * v
end

-- the slab of the path at a place: its number, how near its joint is, and how far the path's edge is
local function slab(px, py)
  local along, across = (px + 2 * py) / 2, (2 * py - px) / 2 -- two to one: the directions of the ground
  local row = floor(across / 13)
  local shift = hash(row, 1, 4) * 24
  local n = floor((along + shift) / 25)
  local a, b = (along + shift) % 25, across % 13
  return n, row, min(a, b), across
end

-- the ground, painted from one list of colours
local function paint_ground(w, h, tones)
  local img = gfx.canvas(w, h)
  local was = gfx.target(img)
  gfx.clear(tones.moss[2])
  -- grass: rows of short dashes, lighter where the noise is high
  for y = 0, h - 1 do
    local x = -floor(hash(y, 1, 9) * 8)
    while x < w do
      local long = 2 + floor(hash(x, y, 10) ^ 2 * 10)
      local v = noise(x, y * 2, 46, 5) * 0.6 + noise(x, y * 2, 9, 16) * 0.35 + hash(x, y, 11) * 0.25
      local tone = v > 0.8 and 4 or v > 0.58 and 3 or v > 0.4 and 2 or 1
      gfx.rect(x, y, long, 1 + floor(hash(x, y, 12) * 2.6), tones.moss[tone])
      x = x + long + floor(hash(x, y, 18) * 5)
    end
  end
  for i = 1, w * h // 420 do -- single wet blades
    gfx.pixel(floor(hash(i, 1, 13) * w), floor(hash(i, 2, 13) * h), tones.moss[5])
  end
  for y = 0, h - 1 do
    for x = 0, w - 1 do
      -- trodden earth in long flat patches
      local e = noise(x, y * 2.2, 58, 6) * 0.8 + noise(x, y * 2, 12, 7) * 0.2
      if e > 0.66 then gfx.pixel(x, y, tones.earth[e < 0.675 and 1 or noise(x, y * 3, 15, 8) > 0.55 and 3 or 2]) end
      -- the path, slab by slab; at its edges some are missing
      local n, row, joint, across = slab(x, y - h * 0.4)
      local own = hash(n, row, 14)
      if across > -5 and across < 60 and own > (across < 8 and 0.4 or across > 47 and 0.5 or 0.04) then
        local tone = 3 + floor(own * 2.4)
        local wet = noise(x, y * 2, 19, 15)
        if wet > 0.62 then tone = tone + 1 elseif wet < 0.27 then tone = tone - 1 end
        if joint < 1 then tone = 1 elseif joint < 2 and wet > 0.5 then tone = min(6, tone + 1) end
        gfx.pixel(x, y, tones.stone[tone])
      end
    end
  end
  gfx.target(was)
  return img
end

-- a gravestone, 22 x 34, with its foot in the grass: a light front, a darker side, a line of light on its shoulder
local function paint_stone(tones, seed)
  local img = gfx.canvas(30, 40)
  local was = gfx.target(img)
  local s, m = tones.stone, tones.moss
  for part = 1, 2 do -- first its thickness, up and to the right behind it, then the front
    for y = 4, 36 do
      local in_ = y < 13 and floor(9 - sqrt(max(0, 81 - (13 - y) ^ 2)) + 0.5) or 0 -- its round head
      local left, right = 4 + in_, 21 - in_
      if part == 1 then
        gfx.rect(left + 4, y - 2, right - left + 1, 1, y < 13 and s[6] or s[3])
        gfx.rect(right + 4, y - 2, 1, 1, s[2])
      else
        gfx.rect(left, y, right - left + 1, 1, s[5])
        gfx.rect(left, y, y < 13 and 2 or 1, 1, s[7])
        gfx.pixel(right, y, s[1])
      end
    end
  end
  for i = 1, 26 do -- weather on it, in clusters
    local x, y = 6 + floor(hash(i, 1, seed) * 13), 7 + floor(hash(i, 2, seed) * 26)
    gfx.rect(x, y, 2 + i % 3, 1 + i % 2, i % 3 == 0 and s[6] or s[4])
  end
  for row = 0, 3 do
    gfx.rect(8 + row % 2, 14 + row * 3, 9 - row, 1, s[2])
    gfx.rect(8 + row % 2, 15 + row * 3, 7 - row, 1, s[6])
  end
  gfx.rect(11, 2, 8, 2, m[4])
  gfx.rect(12, 2, 4, 1, m[5])
  for i = 0, 9 do gfx.rect(1 + i * 3, 34 - floor(hash(i, 3, seed) * 4), 1, 7, m[i % 3 == 0 and 5 or 4]) end
  gfx.target(was)
  return img
end

-- the round of light, painted once
local function paint_round()
  local img = gfx.canvas(REACH * 2, REACH)
  local was = gfx.target(img)
  gfx.clear(BLACK)
  for y = 0, REACH - 1 do
    for x = 0, REACH * 2 - 1 do
      local dx, dy = x + 0.5 - REACH, (y + 0.5 - REACH / 2) * 2
      local d = sqrt(dx * dx + dy * dy) / REACH
      local bright = d < 1 and min(1, (1 - d) ^ 1.25 * 1.45) or 0
      local step = min(9, floor(bright * 9 + gfx.bayer(x, y)))
      if step > 0 then gfx.pixel(x, y, GREY[step]) end
    end
  end
  gfx.target(was)
  return img
end

-- the shadow of something round at x, y, away from the light at lx, ly
local function shadow(lx, ly, x, y, wide)
  local dx, dy = x - lx, (y - ly) * 2
  local d = max(1, sqrt(dx * dx + dy * dy))
  if d > REACH then return end
  local nx, ny = -dy / d * wide, dx / d * wide / 2
  local far = REACH * 1.3 / d
  gfx.poly({ x + nx, y + ny, x - nx, y - ny, lx + dx * far - nx * 2, ly + dy * far / 2 - ny * 2, lx + dx * far + nx * 2, ly + dy * far / 2 + ny * 2 }, BLACK)
end

-- the lantern, set down on the ground: what burns shines by itself, whatever the hour
local function lantern(x, y)
  local iron = pal.night.stone
  gfx.ring(x, y - 13, 3, iron[4])
  gfx.rect(x - 3, y - 11, 7, 2, iron[5])
  gfx.rect(x - 4, y - 9, 9, 9, iron[1])
  gfx.rect(x - 3, y - 8, 7, 7, "#f7b243")
  gfx.rect(x - 2, y - 7, 5, 5, "#ffe9a8")
  gfx.rect(x, y - 8, 1, 7, "#d8741c")
  gfx.rect(x - 4, y, 9, 1, iron[4])
end

local grounds, graves, round = {}, nil, nil
local function lantern_light(x, y, w, h, lamp_x, lamp_y, time, stones)
  x, y, lamp_x, lamp_y, stones = floor(x), floor(y), floor(lamp_x), floor(lamp_y), stones or {}
  local size = w .. "x" .. h
  if not grounds[size] then
    grounds[size] = { night = paint_ground(w, h, pal.night), fire = paint_ground(w, h, pal.fire), light = gfx.canvas(w, h) }
  end
  graves = graves or { night = paint_stone(pal.night, 3), fire = paint_stone(pal.fire, 3) }
  round = round or paint_round()
  local g = grounds[size]
  local lx, ly = lamp_x - x, lamp_y - y

  -- the light's own picture: the round, shadows cut into it, then what fire shows of the ground
  local was = gfx.target(g.light)
  gfx.clear(BLACK)
  gfx.draw(round, lx - REACH, ly - REACH // 2)
  for _, s in ipairs(stones) do shadow(lx, ly, s[1] - x, s[2] - y - 2, 9) end
  local mode = gfx.blend("multiply")
  gfx.draw(g.fire, 0, 0)
  gfx.blend(mode)
  gfx.target(was)

  local flicker = 0.92 + 0.08 * hash(floor((time or 0) * 9), 17)
  gfx.draw(g.night, x, y)
  gfx.blend("add")
  gfx.draw(g.light, x, y, { alpha = flicker })
  gfx.blend(mode)
  for _, s in ipairs(stones) do
    local dx, dy = s[1] - lamp_x, (s[2] - lamp_y) * 2
    local bright = max(0, 1 - sqrt(dx * dx + dy * dy) / REACH)
    gfx.draw(graves.night, s[1] - 14, s[2] - 36)
    gfx.blend("add")
    gfx.draw(graves.fire, s[1] - 14, s[2] - 36, { alpha = min(1, bright * 1.3) * flicker })
    gfx.blend(mode)
  end
  lantern(lamp_x, lamp_y)
end

return lantern_light
