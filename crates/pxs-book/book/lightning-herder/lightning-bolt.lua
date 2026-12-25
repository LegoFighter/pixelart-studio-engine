-- Lightning bolt
-- Shows: a jagged bolt of lightning between two points, glowing violet round a white core, with two short forks.
-- How: the line is cut into 4 to 18 pieces and every corner pushed sideways by a seeded amount that tapers
--   towards both ends; then four layers: an additive glow at every other corner, a violet casing of four lines
--   one pixel off, a lavender middle, a white core. The same seed gives the same bolt, so it holds still
--   between frames until the seed changes.
-- Subjects: lightning, light, effect
-- Techniques: glow, line, layered lines, seeded jitter
-- Parameters: lightning_bolt(x0, y0, x1, y1, seed, opts): the two ends and a whole number as seed. opts, all
--   optional: thick (default true; false draws a thin arc), jitter (pixels a corner may leave the line),
--   outerColor, midColor, coreColor, glowStrength (default 0.36; 0 no glow), branches (default 2 when thick).
-- From: Lightning Herder, https://pixelart.studio/games/lightning-herder

local pal = {
  arcViolet = "#8d4dff",
  arcBright = "#c88aff",
  arcWhite = "#ffffff",
}

local function round(v)
  return math.floor(v + 0.5)
end

-- a line between two points that may lie between pixels
local function line(ax, ay, bx, by, c)
  gfx.line(round(ax), round(ay), round(bx), round(by), c)
end

local function lightning_bolt(x0, y0, x1, y1, seed, opts)
  opts = opts or {}
  local dx, dy = x1 - x0, y1 - y0
  local dist = math.sqrt(dx * dx + dy * dy)
  if dist < 2 then return end

  local segs = math.max(4, math.min(18, dist // 9))
  local nx, ny = -dy / dist, dx / dist -- the normal: the way a corner is pushed
  local jitter = opts.jitter or math.min(9, math.max(3.5, dist * 0.095))
  local outer = opts.outerColor or pal.arcViolet
  local mid = opts.midColor or pal.arcBright
  local core = opts.coreColor or pal.arcWhite
  local glow = opts.glowStrength or 0.36
  local thick = opts.thick ~= false

  -- numbers from -1 to 1 that depend on the seed alone (math.rng(seed) serves as well in a new game)
  local h = (math.floor(seed) & 0xffffffff) ~ 0x45d9f3b
  local function rand()
    h = ((h ~ (h >> 16)) * 0x45d9f3b) & 0xffffffff
    h = ((h ~ (h >> 16)) * 0x45d9f3b) & 0xffffffff
    h = h ~ (h >> 16)
    return h / 4294967296 * 2 - 1
  end

  -- the corners: along the line, pushed sideways most in the middle
  local xs, ys = { x0 }, { y0 }
  for i = 1, segs - 1 do
    local t = i / segs
    local off = rand() * jitter * (0.35 + 0.65 * math.sin(t * math.pi))
    xs[#xs + 1] = x0 + dx * t + nx * off
    ys[#ys + 1] = y0 + dy * t + ny * off
  end
  xs[#xs + 1], ys[#ys + 1] = x1, y1
  local n = #xs

  -- 1. a soft glow at every other corner and at the end
  if glow > 0 then
    for i = 1, n do
      if i % 2 == 1 or i == n then
        gfx.glow(xs[i], ys[i], thick and 7 or 5, outer, glow) -- (a glow's centre may lie between pixels)
      end
    end
  end

  -- 2. the casing: the bolt once more a pixel to each side
  for i = 1, n - 1 do
    local ax, ay, bx, by = xs[i], ys[i], xs[i + 1], ys[i + 1]
    line(ax + 1, ay, bx + 1, by, outer)
    if thick then
      line(ax - 1, ay, bx - 1, by, outer)
      line(ax, ay + 1, bx, by + 1, outer)
      line(ax, ay - 1, bx, by - 1, outer)
    end
  end

  -- 3. the lavender middle, doubled below and above in turn when thick
  for i = 1, n - 1 do
    local ax, ay, bx, by = xs[i], ys[i], xs[i + 1], ys[i + 1]
    line(ax, ay, bx, by, mid)
    if thick then
      local o = i % 2 == 1 and 1 or -1
      line(ax, ay + o, bx, by + o, mid)
    end
  end

  -- 4. the white-hot core
  for i = 1, n - 1 do
    line(xs[i], ys[i], xs[i + 1], ys[i + 1], core)
  end

  -- 5. forks: from a corner off to one side, bent once
  local branches = opts.branches or (thick and 2 or 0)
  for b = 0, branches - 1 do
    if n < 4 then break end
    local i = 2 + math.abs(math.floor(rand() * 100)) % (n - 2)
    local side = b % 2 == 0 and 1 or -1
    local len = 8 + math.abs(rand()) * 11
    local ex = xs[i] + (nx * side * 0.8 + dx / dist * 0.45) * len
    local ey = ys[i] + (ny * side * 0.8 + dy / dist * 0.45) * len
    local mx = (xs[i] + ex) * 0.5 + rand() * 3
    local my = (ys[i] + ey) * 0.5 + rand() * 3
    line(xs[i], ys[i], mx, my, mid)
    line(mx, my, ex, ey, outer)
  end
end

return lightning_bolt
