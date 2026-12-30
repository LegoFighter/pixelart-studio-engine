-- Great old tree in blossom
-- Shows: a tree of 170 pixels whose crown lies in separate clouds of blossom, white where the sun falls, plum underneath,
--   with gaps the sky looks through; a thick trunk that forks and stands on roots, moss on its left side, petals
--   in the grass; the same tree in summer green and in autumn.
-- How: the look Storybook of Talewake. A crown is never one round: here it is six clouds, each a heap of 9 to 16 balls. For
--   every pixel the ball that stands out furthest is looked for, and its slope there says how much light it gets
--   (from the upper left); so every ball gets a lit top and a dark foot, and dark seams come of themselves
--   where two meet. The whole cloud gets darker downwards too, that keeps it together. Then the leaves: the
--   light is moved up or down for little flat tufts of 2 to 4 pixels, all pixels of a tuft alike, and only then cut to
--   one of six tones: hard clusters, no single dots. Few warm peach tufts where it is brightest. The trunk is
--   made of limbs: a curve with a width, bark as streaks along it, light from the left, moss where rain stays. All of it
--   has one dark outline, one pixel. Another tree: other places for the clouds, other tones; a bush is one cloud.
-- Subjects: tree, plant, wood
-- Techniques: clumps of balls, light by slope, leaf tufts, hard tones, curved limbs, dark outline, seeded
-- Parameters: blossom_tree(x, y, kind, seed): the middle of its foot on the ground (it reaches 95 to each side and 165 up);
--   kind "blossom" (default), "summer" or "autumn"; the seed sets every ball and tuft.
-- From: Talewake, https://pixelart.studio/games/talewake

-- six tones from dark to light, then the warm dabs
local crowns = {
  blossom = { "#2e1f3d", "#533763", "#85578c", "#bb86ab", "#e5bccb", "#fffaf0", "#f4cba0" },
  summer = { "#1d2b2c", "#2c4a3e", "#467252", "#73a263", "#a9cc7c", "#dceba0", "#fccb67" },
  autumn = { "#2a1f26", "#5a1f27", "#9c3427", "#d9622b", "#f39a3c", "#fccb67", "#fff0b8" },
}
local pal = {
  ink = "#2b2430",
  woodDeep = "#2a1f26",
  woodDark = "#4a3436",
  woodShade = "#714f43",
  woodMid = "#9c7455",
  woodLight = "#c8a272",
  mossDark = "#2c4a3e",
  mossShade = "#467252",
  mossMid = "#73a263",
  mossLight = "#a9cc7c",
}
local bark = { pal.woodDeep, pal.woodDark, pal.woodShade, pal.woodMid, pal.woodLight }
local floor, sqrt, max, min, sin, cos, hash = math.floor, math.sqrt, math.max, math.min, math.sin, math.cos, gfx.hash

-- where the clouds lie, from the back to the front: middle, half width, half height, and how much light reaches them
local CLOUDS = {
  { 92, 34, 56, 24, -0.36 },
  { 134, 46, 34, 20, -0.22 },
  { 74, 52, 48, 24, 0.06 },
  { 40, 84, 38, 20, 0.03 },
  { 150, 78, 32, 18, 0 },
  { 104, 76, 46, 21, 0.05 },
}

local function paint_cloud(c, tones, rng, seed)
  local cx, cy, rx, ry = c[1], c[2], c[3], c[4]
  local balls = {}
  for i = 1, 16 do
    local a = i * 2.4 -- (the golden angle: evenly strewn and never in rows)
    local d = sqrt((i - 0.5) / 16)
    local r = (1.05 - d * 0.45) * ry * rng:range(0.5, 0.72)
    balls[i] = { cx + cos(a) * d * (rx - r * 0.8), cy + sin(a) * d * (ry - r * 0.75), r, (1 - d) * ry * 0.7 }
  end
  for y = cy - ry - 4, cy + ry + 4 do
    for x = cx - rx - 4, cx + rx + 4 do
      local best, light
      -- the tuft this pixel belongs to: flat, two to four wide, rows set off against each other
      local row = y // 2
      local tuft = hash((x + floor(hash(row, seed) * 4)) // 3, row, seed + 1)
      local ragged = (hash(x // 3, y // 3, seed + 2) - 0.5) * 2.4
      for _, b in ipairs(balls) do
        local dx, dy, r = x - b[1], (y - b[2]) * 1.12, b[3] + ragged
        local d2 = dx * dx + dy * dy
        if d2 < r * r then
          local z = sqrt(r * r - d2)
          if not best or z + b[4] > best then
            best = z + b[4]
            light = (-0.5 * dx - 0.78 * dy + 0.42 * z) / r
          end
        end
      end
      if best then
        local low = (y - cy) / ry -- the foot of the cloud lies in its own shade
        local v = 0.5 + light * 0.42 - max(0, low) * 0.3 - low * 0.1 + c[5] + (tuft - 0.5) * 0.3
        local tone = max(1, min(6, floor(v * 6.2) + 1))
        if tone >= 5 and hash((x + y // 2) // 6, y // 5, seed + 3) < 0.17 and tuft > 0.4 then tone = 7 end
        gfx.pixel(x, y, tones[tone])
      end
    end
  end
end

-- a limb: a curve from point to point with a width at each end; moss 0 to 1
local function limb(p, w1, w2, seed, moss)
  local steps = 90
  for i = 0, steps do
    local t = i / steps
    local u = 1 - t
    local x = u * u * p[1] + 2 * u * t * p[3] + t * t * p[5]
    local y = u * u * p[2] + 2 * u * t * p[4] + t * t * p[6]
    local dx, dy = u * (p[3] - p[1]) + t * (p[5] - p[3]), u * (p[4] - p[2]) + t * (p[6] - p[4])
    local long = sqrt(dx * dx + dy * dy)
    local nx, ny = -dy / long, dx / long
    if nx > 0 or nx == 0 and ny > 0 then nx, ny = -nx, -ny end -- (always from the shaded edge to the lit one)
    local w = w1 + (w2 - w1) * t + sin(t * 9 + seed) * 0.9
    for k = -w, w, 0.5 do
      local side = k / w -- -1 in the shade, 1 in the light
      local streak = hash(floor((k + sin(t * 7 + seed) * 1.5) / 1.6), floor(t * 7 + hash(floor(k), seed) * 2), seed)
      local tone = 2.7 + side * 1.5 + (streak - 0.5) * 2.6
      local colour = bark[max(1, min(5, floor(tone)))]
      if side > 0.25 and hash(floor(t * 8), floor(side * 2), seed + 7) < moss then
        colour = side > 0.8 and pal.mossLight or streak > 0.4 and pal.mossMid or pal.mossShade
      end
      gfx.pixel(floor(x + nx * k), floor(y + ny * k), colour)
    end
  end
end

local W, H = 200, 176
local function paint(kind, seed)
  local tones = crowns[kind] or crowns.blossom
  local rng = math.rng(seed)
  local wood, crown = gfx.canvas(W, H), gfx.canvas(W, H)
  local was = gfx.target(wood)
  -- the boughs into the clouds, the fork, the trunk with its roots (each drawn over the last)
  limb({ 96, 112, 78, 96, 46, 94 }, 7, 3, 1, 0.3)
  limb({ 100, 116, 132, 106, 136, 78 }, 7, 4, 2, 0.35)
  limb({ 98, 118, 96, 96, 84, 74 }, 6, 4, 3, 0)
  limb({ 100, 140, 116, 150, 128, 161 }, 6, 2, 4, 0.2)
  limb({ 94, 140, 84, 152, 70, 160 }, 7, 2, 5, 0.3)
  limb({ 100, 142, 106, 154, 114, 167 }, 6, 2, 6, 0.15)
  limb({ 100, 106, 90, 128, 98, 148 }, 10, 12, 7, 0.34)
  limb({ 94, 144, 92, 156, 86, 168 }, 7, 3, 8, 0.4)
  gfx.target(crown)
  for i, c in ipairs(CLOUDS) do
    local cloud = gfx.canvas(W, H)
    gfx.target(cloud)
    paint_cloud(c, tones, rng, seed * 40 + i * 8)
    gfx.target(crown)
    gfx.draw(cloud, 0, 0, { outline = tones[1] }) -- a cloud in front stands off from the one behind it
  end
  local img = gfx.canvas(W, H)
  gfx.target(img)
  for i = 1, 46 do -- what has fallen, more of it near the trunk
    local a, d = hash(i, 5, seed) * 6.28, hash(i, 6, seed) ^ 0.7
    gfx.rect(floor(98 + cos(a) * d * 88), floor(162 + sin(a) * d * 12), 1 + i % 3, 1, tones[3 + i % 4])
  end
  gfx.draw(wood, 0, 0, { outline = pal.ink })
  for i = 1, 26 do -- grass between the roots
    local gx = 66 + floor(hash(i, 1, seed) * 68)
    local high = 3 + floor(hash(i, 2, seed) * 6)
    local gy = 163 + floor(hash(i, 3, seed) * 6)
    gfx.rect(gx, gy - high, 1, high, i % 3 == 0 and pal.mossLight or i % 3 == 1 and pal.mossShade or pal.mossDark)
    gfx.rect(gx + 1, gy - high + 2, 1, high - 2, pal.mossDark)
  end
  gfx.draw(crown, 0, 0)
  gfx.target(was)
  return img
end

local made = {} -- a tree is painted once for its kind and seed
local function blossom_tree(x, y, kind, seed)
  kind, seed = kind or "blossom", seed or 3
  local key = kind .. seed
  made[key] = made[key] or paint(kind, seed)
  gfx.draw(made[key], floor(x) - 98, floor(y) - 164)
end

return blossom_tree
