-- Spruce with snow on its boughs
-- Shows: a tall spruce in the blue hour, seen a little from above: dark blue-green boughs in tiers that droop at their
--   tips, snow lying on them in uneven patches, more of it on the left and further down, the top bare. Any height.
-- How: the look Clear cold evening of Candlemas Ice. The tree is a stack of tiers painted from the ground up, so each one
--   covers the one below. A tier is a skirt of boughs, first those behind, then those at the sides, then those that come
--   towards us; a bough is a short stroke that droops and gets thinner, drawn three times: a dark one a pixel lower, its
--   own green, a light edge on the upper left. On the skirt lie two or three cushions of snow: flat, a dark blue row
--   under them, a light one on top where they look to the left. Then a few dark needles are set over their lower edge
--   and the next tier covers their upper one, so no cushion is whole: that is what makes the snow lie IN the tree. Blue
--   whites, never white. For summer leave snow at 0 and take warmer greens.
-- Subjects: tree, snow, plant
-- Techniques: tiers, painter's order, tapered strokes, clusters, blue shadows, seeded variation
-- Parameters: snowy_spruce(x, y, h, seed, snow): the foot of the trunk; h its height (40 to 120); the same seed gives the
--   same tree; snow 0 to 1 (default 0.6), how much of it lies there.
-- From: Candlemas Ice, https://pixelart.studio/games/candlemas-ice

local pal = {
  needleInk = "#081230",
  needleDark = "#0f2044",
  needleShade = "#173158",
  needleMid = "#22466c",
  needleLight = "#356080",
  needleTip = "#527f98",
  snowShade = "#5a6fb4",
  snowDim = "#7a90cd",
  snowMid = "#9fb1e1",
  snowLight = "#c6d1f1",
  snowBright = "#eef0fb",
  barkDark = "#1e1a38",
  barkMid = "#4a3e5c",
}
local floor, cos, sin, max, pi = math.floor, math.cos, math.sin, math.max, math.pi

-- a bough from the trunk outwards along a: it leaves level and droops, and gets thinner
local function bough(x, y, a, long, thick, light)
  local dx, dy = cos(a), sin(a) * 0.36 -- (seen from obliquely above: what runs towards us runs down the picture)
  local n = max(2, floor(long))
  local function stroke(from, to, oy, wide, c)
    for i = floor(n * from), floor(n * to) do
      local t = i / n
      local r = max(1, wide * (1 - t * 0.7))
      gfx.rect(floor(x + dx * i - r / 2), floor(y + dy * i + t * t * long * 0.3 + oy), floor(r + 1), max(1, floor(r * 0.7 + 0.5)), c)
    end
  end
  stroke(0, 1, 1, thick, pal.needleInk)
  stroke(0, 1, 0, thick, light < 0.3 and pal.needleDark or light < 0.55 and pal.needleShade or pal.needleMid)
  stroke(0.4, 0.95, 0, 1, light < 0.4 and pal.needleShade or light < 0.7 and pal.needleMid or pal.needleLight)
  if light > 0.72 then stroke(0.65, 1, 0, 1, pal.needleTip) end
end

-- snow on a skirt of radius r: a flat cushion about the angle a, `span` wide and `tall` rows high
local function cushion(x, y, a, r, span, tall, light)
  local steps = max(2, floor(r * span))
  for layer = 1, 3 do -- the dark row under it, its body, its light top
    local from = layer == 3 and 0.18 or 0
    for i = floor(steps * from), floor(steps * (1 - from)) do
      local b = a + (i / steps - 0.5) * span
      local px, py = floor(x + cos(b) * r), floor(y + sin(b) * r * 0.36 + r * 0.2)
      local high = i > steps * 0.2 and i < steps * 0.8 and tall or 2
      if layer == 1 then gfx.rect(px - 1, py, 3, 1, light < 0.5 and pal.needleInk or pal.snowShade)
      elseif layer == 2 then gfx.rect(px - 1, py - high, 3, high, light < 0.42 and pal.snowShade or light < 0.6 and pal.snowDim or pal.snowMid)
      else gfx.rect(px - 1, py - high, 2, high - 1, light < 0.42 and pal.snowDim or light < 0.6 and pal.snowMid or light < 0.78 and pal.snowLight or pal.snowBright) end
    end
  end
end

-- the whole tree on a canvas, the foot of its trunk at x, y in it
local function paint(x, y, h, seed, snow)
  local img = gfx.canvas(x * 2, y + 14)
  local was = gfx.target(img)
  local wide = h * 0.3
  gfx.rect(x - 2, y - 9, 5, 10, pal.barkDark)
  gfx.rect(x - 2, y - 9, 2, 9, pal.barkMid)
  local tiers = max(6, h // 6)
  for k = 0, tiers do
    local t = k / tiers
    local ty = y - 9 - (h - 15) * t -- the height of this tier
    local r = wide * (1 - t) ^ 0.85 + 1.5
    local boughs = max(6, floor(r * 1.1))
    -- from those behind (-90 degrees) round both sides to those in front
    for i = 0, boughs do
      local side = i % 2 == 0 and 1 or -1
      local a = -pi / 2 + side * (i / boughs) * pi + (gfx.hash(i, k, seed) - 0.5) * 0.5
      local long = r * (0.8 + 0.32 * gfx.hash(i, k, seed + 1)) * (k == 0 and sin(a) > 0.5 and 0.7 or 1)
      -- the light comes from the upper left; under a tier it is darker
      local light = 0.5 - cos(a) * 0.34 + (gfx.hash(i, k, seed + 2) - 0.5) * 0.3
      bough(x, ty, a, long, max(1.6, r * 0.2), light)
    end
    -- the snow: more of it below, two thirds of it on the side of the wind
    local most = 4 + r // 5
    for i = 1, most do
      if r > 3 and gfx.hash(i, k, seed + 3) < snow * (1.3 - t * 0.9) then
        local a = pi * (1.06 - 1.1 * (i - 0.5 + (gfx.hash(i, k, seed + 4) - 0.5) * 0.9) / most)
        local light = 0.56 - cos(a) * 0.32 + (gfx.hash(i, k, seed + 5) - 0.5) * 0.16
        local at, span = r * (0.6 + 0.34 * gfx.hash(i, k, seed + 6)), 0.3 + 0.6 * gfx.hash(i, k, seed + 7)
        cushion(x, ty, a, at, span, r > 9 and 4 or 3, light)
        for q = 1, 3 do -- needles that stand over its lower edge
          local b = a + (gfx.hash(q, i + k * 9, seed) - 0.5) * span
          gfx.rect(floor(x + cos(b) * at), floor(ty + sin(b) * at * 0.36 + r * 0.2) - 1, 2, 2, light < 0.55 and pal.needleDark or pal.needleShade)
        end
      end
    end
  end
  -- the leader
  gfx.rect(x, y - h, 1, 9, pal.needleMid)
  gfx.rect(x + 1, y - h + 3, 1, 6, pal.needleDark)
  gfx.rect(x - 1, y - h + 4, 1, 3, pal.needleLight)
  gfx.target(was)
  return img
end

local trees = {} -- a tree is painted once for its height, seed and snow: a forest needs a handful of them, set often
local function snowy_spruce(x, y, h, seed, snow)
  h, seed, snow = floor(h), seed or 1, snow or 0.6
  local key = h .. ":" .. seed .. ":" .. snow
  local half, high = floor(h * 0.45) + 8, h + 4
  trees[key] = trees[key] or paint(half, high, h, seed, snow)
  gfx.draw(trees[key], floor(x) - half, floor(y) - high)
end

return snowy_spruce
