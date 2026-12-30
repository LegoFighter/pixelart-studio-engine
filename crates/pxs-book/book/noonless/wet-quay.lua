-- Wet quay at night, with neon and lamps
-- Shows: large steel plates of a quay seen from a corner above, rain on them, nearly black where no lamp stands; under each
--   lamp a pool of its colour that brings out rust, grain and joints, and in the puddles the lamp once more, upside
--   down and broken into dashes; along one side the raised rim with a bollard, beyond it nothing but dark.
-- How: the look Wet city from above of Noonless. The floor is painted twice, from two rows of six colours: "shade" (what is
--   left without a lamp, a green black) and "lit" (warm grey and rust). The lamps are round soft lights on black, drawn
--   half as high as wide, because the floor lies flat; multiplied by the lit floor and added to the dark one they
--   show the floor, not a fog in front of it: a red sign gives red plates with black joints. Puddles are a third
--   picture, a white mask of flat patches: the mirrored lamp (dashes under one another, wider and wider apart) is
--   multiplied with it, so the mirror ends hard where the puddle ends. The plates run two to one, their joints are dotted lines;
--   the grain is clusters along the same slant. Rain: few strokes, and a dash where a drop meets the floor.
-- Subjects: ground, light, weather, water, tile, backdrop
-- Techniques: two palettes, multiply then add, puddle mask, mirrored lamps, isometric plates, dotted joints, seeded
-- Parameters: wet_quay(x, y, w, h, time, lamps, rim): the piece to fill; time in seconds; lamps: a list of { x, y, reach,
--   colour, height }, the lamp's foot on the floor, how far it lights, "#rrggbb", and how high it hangs (its mirror
--   lies as far below the foot); rim: how far down at the left border the quay ends (nil: floor everywhere).
-- From: Noonless, https://pixelart.studio/games/noonless

local floor_of = {
  shade = { "#060b0a", "#091110", "#0d1817", "#11211f", "#192f2a", "#244039" },
  lit = { "#17120e", "#38261c", "#5a4030", "#7d5c44", "#a88464", "#d8b890" },
}
local pal = {
  rain = "#5f8f86",
  rainFaint = "#2c4a46",
  deckVoid = "#040606",
}
local PLATE = 32 -- half the width of a plate; it is as high as this
local floor, sin, hash = math.floor, math.sin, gfx.hash

local function noise(x, y, seed)
  local i, j = floor(x), floor(y)
  local u, v = x - i, y - j
  u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v)
  local top = hash(i, j, seed) * (1 - u) + hash(i + 1, j, seed) * u
  return top * (1 - v) + (hash(i, j + 1, seed) * (1 - u) + hash(i + 1, j + 1, seed) * u) * v
end
-- where a puddle stands: flat patches along the slant of the plates
local function wet(x, y) return noise((x + y) / 46, (y * 2 - x) / 30, 7) * 0.75 + noise(x / 9, y / 4, 8) * 0.25 > 0.54 end

local function paint_floor(w, h, tones, rim)
  local img = gfx.canvas(w, h)
  local was = gfx.target(img)
  for y = 0, h - 1 do
    for x = 0, w - 1, 2 do
      local a, b = x + 2 * y, 2 * y - x -- the two directions of the plates
      local i, j = floor(a / (2 * PLATE)), floor(b / (2 * PLATE))
      local n = noise(a / 34, b / 11, 1) * 0.45 + noise(a / 9, b / 4, 2) * 0.35 + hash(i, j, 3) * 0.3
      local tone = n > 0.74 and 5 or n > 0.58 and 4 or n > 0.4 and 3 or 2
      if wet(x, y) then tone = math.max(1, tone - 2) end
      gfx.rect(x, y, 2, 1, tones[tone])
    end
    for x = y % 2, w - 1, 2 do -- the joints: every other pixel black, a pale one under it
      local a, b = (x + 2 * y) % (2 * PLATE), (2 * y - x) % (2 * PLATE)
      if a < 2 or b < 2 then
        gfx.pixel(x, y, pal.deckVoid)
        if a < 6 and b < 6 or hash(x // 9, y // 5, 4) < 0.3 then gfx.pixel(x, y + 1, tones[5]) end
      end
    end
  end
  -- worn paint and rust: broken strokes along the plates
  for k = 1, w * h // 1500 do
    local sx, sy, long = floor(hash(k, 1, 5) * w), floor(hash(k, 2, 5) * h), 6 + floor(hash(k, 3, 5) * 20)
    for d = 0, long, 2 do
      if hash(k, d, 6) < 0.7 then gfx.rect(sx + d, sy - d // 2, 2, 1 + k % 2, tones[k % 3 == 0 and 6 or 4]) end
    end
  end
  if rim then -- the raised edge: a light top, a dark side towards the water, and a bollard
    for x = 0, w - 1 do
      local ry = rim - x // 2
      gfx.rect(x, 0, 1, math.max(0, ry), pal.deckVoid)
      gfx.rect(x, ry - 4, 1, 4, tones[(x // 22) % 5 == 0 and 5 or 4])
      gfx.rect(x, ry - 5, 1, 1, tones[6])
      gfx.rect(x, ry, 1, 2, tones[1])
      if x % 44 == 0 then gfx.rect(x, ry - 4, 1, 5, tones[1]) end
    end
    local bx = floor(w * 0.18)
    local by = rim - bx // 2 + 3
    gfx.rect(bx - 4, by - 10, 9, 10, tones[2])
    gfx.rect(bx - 4, by - 10, 2, 10, tones[4])
    gfx.rect(bx - 7, by - 14, 15, 5, tones[4])
    gfx.rect(bx - 6, by - 14, 12, 1, tones[6])
    gfx.rect(bx - 7, by - 10, 15, 1, tones[1])
  end
  gfx.target(was)
  return img
end

local ready = {}
local function wet_quay(x, y, w, h, time, lamps, rim)
  x, y, time, lamps = floor(x), floor(y), time or 0, lamps or {}
  local key = w .. "x" .. h .. ":" .. tostring(rim)
  local r = ready[key]
  if not r then
    r = { shade = paint_floor(w, h, floor_of.shade, rim), lit = paint_floor(w, h, floor_of.lit, rim), puddles = gfx.canvas(w, h) }
    r.light, r.mirror, r.view = gfx.canvas(w, h), gfx.canvas(w, h), gfx.canvas(w, h)
    local was = gfx.target(r.puddles)
    gfx.clear("#000000")
    for py = 0, h - 1 do
      for px = 0, w - 1, 2 do
        if wet(px, py) and not (rim and py < rim - px // 2 + 2) then gfx.rect(px, py, 2, 1, "#ffffff") end
      end
    end
    gfx.target(was)
    ready[key] = r
  end

  -- what the lamps lay on the floor
  local was = gfx.target(r.light)
  gfx.clear("#000000")
  local mode = gfx.blend("add")
  for n, l in ipairs(lamps) do
    local cx, cy, reach = l[1] - x, l[2] - y, l[3]
    local flicker = n % 2 == 0 and hash(floor(time * 11), n) < 0.08 and 0.5 or 1 -- (every other one is old)
    for row = -floor(reach / 2), floor(reach / 2) do
      local far = math.abs(row) * 2 / reach
      local half = floor(reach * math.sqrt(math.max(0, 1 - far * far)))
      for step = 1, 7 do -- seven steps from the rim to the middle, their borders strewn
        local part = floor(half * (1 - (step - 1) / 7) - gfx.bayer(step * 3, row) * 6)
        if part > 0 and far < 1 - (step - 1) / 7 then gfx.rect(cx - part, cy + row, part * 2, 1, gfx.mix("#000000", l[4], 0.16 * flicker)) end
      end
    end
  end
  gfx.blend("multiply")
  gfx.draw(r.lit, 0, 0)
  gfx.blend("normal")

  -- the lamps in the puddles
  gfx.target(r.mirror)
  gfx.clear("#000000")
  for n, l in ipairs(lamps) do
    local cx, cy, down = l[1] - x, l[2] - y, l[5] or 30
    for i = 0, 34 do
      local k = i / 34
      local wide = floor((1 - k) * 9 + 3 + sin(i * 1.7 + time * 4 + n) * 2)
      local off = floor(sin(i * 0.6 + time * 2.3 + n) * (1 + k * 4))
      if k < 0.35 or (i + floor(time * 5)) % 3 > 0 then
        gfx.rect(cx - wide // 2 + off, cy + down - 12 + i + i // 4, wide, 1, gfx.mix(l[4], i < 7 and "#fff6d2" or "#000000", i < 7 and 0.55 or k * 0.7))
      end
    end
  end
  gfx.blend("multiply")
  gfx.draw(r.puddles, 0, 0)
  gfx.blend("normal")

  gfx.target(r.view)
  gfx.draw(r.shade, 0, 0)
  gfx.blend("add")
  gfx.draw(r.light, 0, 0)
  gfx.draw(r.mirror, 0, 0)
  gfx.blend(mode)
  for i = 1, w * h // 1300 do -- rain
    local age = time * 2.4 + hash(i, 6)
    local turn, t = floor(age), age % 1
    local dx, dy = floor(hash(i, 7, turn) * w), floor(hash(i, 8, turn) * h)
    if t < 0.4 then gfx.rect(dx, dy - floor((0.4 - t) * 90), 1, 5 + i % 4, i % 3 == 0 and pal.rain or pal.rainFaint)
    elseif t < 0.6 then gfx.rect(dx - 1, dy, 3, 1, pal.rainFaint) end
  end
  gfx.target(was)
  gfx.draw(r.view, x, y)
end

return wet_quay
