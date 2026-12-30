-- Clear black ice one looks down into
-- Shows: the frozen lake from obliquely above, as large as asked for: bottle-black ice, far below it dark fields and a
--   lane that move slower than the ice, cracks that go down into it like walls of pale light, columns of frozen air
--   bubbles, old scratches, two sleigh tracks, and drifts of snow with hard edges on top.
-- How: the look Clear cold evening of Candlemas Ice. Depth comes from four layers that never mix. Far down: large flat
--   shapes in three greens that are nearly black, scrolled at half the speed of the ice (parallax is what makes it
--   deep). In the ice: a crack is one crooked line drawn nine times, each a row lower and more see-through, the lit
--   edge last: a wall one looks at from above. Bubbles are flat dashes under one another like coins, the lowest the
--   faintest. On the ice: pale one-pixel lines, half see-through, nearly parallel. Snow lies on top of all: a noise
--   stretched sideways and cut into four hard tones, blue ones, with two dark rows under each lower edge, so it has a
--   height. No gradient anywhere. For water in daylight or green river ice only the first palette changes.
-- Subjects: ice, water, snow, ground, backdrop
-- Techniques: parallax depth, crack walls, value noise, hard-edged tones, seeded lines, transparency, tile
-- Parameters: deep_ice(x, y, w, h, camera_x, camera_y, snow): the top left corner and the size of the piece to fill (at
--   most a screen); the place of the lake that lies in its corner; snow 0 (bare) to 1 (nearly covered), default 0.4.
-- From: Candlemas Ice, https://pixelart.studio/games/candlemas-ice

local pal = {
  deepInk = "#04120f",
  deepDark = "#071d1a",
  deepShade = "#0b2c27",
  deepMid = "#114038",
  deepLight = "#1a594c",
  crackLit = "#d4dafc",
  crackWall = "#8cb4dc",
  veil = "#29306e60",
  scratchPale = "#b2aeec",
  bubblePale = "#eef0ff",
  snowShade = "#5a6fb4",
  snowDim = "#7a90cd",
  snowMid = "#9fb1e1",
  snowLight = "#c6d1f1",
  snowBright = "#eef0fb",
  driftShade = "#0c0a2c",
}
local floor, sin, cos = math.floor, math.sin, math.cos
local TILE = 512 -- everything repeats after so many pixels

-- what lies far below: fields side by side, some with furrows, and a lane between them
local below
local function paint_below()
  below = gfx.canvas(TILE, TILE)
  local was = gfx.target(below)
  gfx.clear(pal.deepInk)
  local rng = math.rng(1831)
  for _ = 1, 34 do
    local fx, fy, fw, fh = rng:range(-60, TILE - 40), rng:range(-30, TILE - 30), rng:range(70, 190), rng:range(26, 80)
    local lean = rng:range(-24, 24)
    local tone = rng:chance(0.5) and pal.deepShade or pal.deepDark
    gfx.poly({ fx, fy, fx + fw, fy - lean * 0.4, fx + fw + lean, fy + fh - lean * 0.3, fx + lean, fy + fh }, tone)
    if rng:chance(0.6) then
      for row = 1, fh // 6 do
        local t = row * 6 / fh
        gfx.line(floor(fx + lean * t), floor(fy + row * 6), floor(fx + fw + lean * t), floor(fy + row * 6 - lean * 0.38), pal.deepMid)
      end
    end
  end
  for pass = 1, 2 do
    for i = 0, TILE, 3 do
      local ly = 210 + sin(i / TILE * 2 * math.pi) * 46 + sin(i / TILE * 6 * math.pi) * 9
      local r = (pass == 1 and 13 or 8) * (0.8 + 0.4 * gfx.hash(i // 6, pass))
      gfx.rect(i, floor(ly - r * 0.6), 4, floor(r * 1.2), pass == 1 and pal.deepMid or pal.deepLight)
    end
  end
  gfx.target(was)
end

-- a noise that repeats: smooth between posts `cx` by `cy` pixels apart
local function noise(x, y, cx, cy, seed)
  local nx, ny = TILE // cx, TILE // cy
  local i, j = x // cx, y // cy
  local u, v = (x % cx) / cx, (y % cy) / cy
  u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v)
  local a, b = gfx.hash(i % nx, j % ny, seed), gfx.hash((i + 1) % nx, j % ny, seed)
  local c, d = gfx.hash(i % nx, (j + 1) % ny, seed), gfx.hash((i + 1) % nx, (j + 1) % ny, seed)
  return (a + (b - a) * u) * (1 - v) + (c + (d - c) * u) * v
end

-- the drifts: made once for an amount of snow, half as fine as the screen across, so that every mark is two pixels wide
local drifts = {}
local function paint_drifts(snow)
  local img = gfx.canvas(TILE, TILE)
  local was = gfx.target(img)
  local tones = { pal.snowDim, pal.snowMid, pal.snowLight, pal.snowBright }
  for x = 0, TILE - 1, 2 do
    local under = 9 -- how many rows ago there was snow in this column
    for y = -6, TILE - 1 do
      local n = noise(x, y % TILE, 128, 64, 1) * 0.55 + noise(x, y % TILE, 32, 16, 2) * 0.3 + noise(x, y % TILE, 16, 4, 3) * 0.15
      local lies = n - (0.72 - snow * 0.34)
      if lies > 0 then
        local tone = lies < 0.025 and 1 or lies < 0.07 and 2 or lies < 0.15 and 3 or 4
        if under > 2 then tone = math.min(4, tone + 1) end -- (its far edge catches the light)
        gfx.rect(x, y, 2, 1, tones[tone])
        under = 0
      else
        under = under + 1
        if under <= 2 then gfx.rect(x, y, 2, 1, pal.snowShade) elseif under <= 4 then gfx.rect(x, y, 2, 1, pal.driftShade .. "90") end
      end
    end
  end
  gfx.target(was)
  drifts[snow] = img
  return img
end

local function tiled(img, x, y, w, h, sx, sy, act)
  for j = floor(sy / TILE), floor((sy + h - 1) / TILE) do
    for i = floor(sx / TILE), floor((sx + w - 1) / TILE) do act(img, i * TILE - sx, j * TILE - sy) end
  end
end

-- a crooked line from x, y along a: its points
local function crooked(rng, x, y, a, long, steps, bend)
  local pts = { x, y }
  for i = 1, steps do
    a = a + rng:range(-bend, bend)
    local d = long / steps * rng:range(0.7, 1.3)
    x, y = x + cos(a) * d, y + sin(a) * d * 0.62
    pts[i * 2 + 1], pts[i * 2 + 2] = x, y
  end
  return pts
end
local function along(pts, ox, oy, colour)
  for i = 1, #pts - 3, 2 do gfx.line(floor(pts[i] + ox), floor(pts[i + 1] + oy), floor(pts[i + 2] + ox), floor(pts[i + 3] + oy), colour) end
end
-- a crack: the wall that goes down from it, its lowest row first, and its lit edge
local function crack(pts, ox, oy, deep)
  for d = deep, 1, -1 do along(pts, ox, oy + d, pal.crackWall .. ("%02x"):format(floor(24 + 120 * (1 - d / deep)))) end
  along(pts, ox, oy, pal.crackLit)
end

-- everything in and on the ice of one tile, with its corner at ox, oy
local function in_the_ice(ox, oy)
  local rng = math.rng(77)
  for _ = 1, 40 do -- veils, where the ice is a little milky
    gfx.rect(floor(ox + rng:range(0, TILE)), floor(oy + rng:range(0, TILE)), rng:int(8, 44), rng:int(1, 3), pal.veil)
  end
  for _ = 1, 26 do -- bubbles
    local bx, by = rng:range(20, TILE - 20), rng:range(10, TILE - 50)
    for _ = 1, rng:int(2, 8) do
      local px, py, n, wide = bx + rng:range(-26, 26), by + rng:range(-12, 12), rng:int(2, 6), rng:chance(0.25) and 3 or 1
      for k = n, 1, -1 do gfx.rect(floor(ox + px), floor(oy + py + k * 4), k == 1 and wide or 1, k == 1 and 2 or 1, pal.bubblePale .. ("%02x"):format(200 // k)) end
    end
  end
  for _ = 1, 15 do -- the cracks winter made, some with a branch
    local cx, cy, a = rng:range(0, TILE), rng:range(0, TILE), rng:range(0, 6.28)
    local pts = crooked(rng, cx, cy, a, rng:range(80, 190), 7, 0.45)
    local deep = rng:int(4, 11)
    crack(pts, ox, oy, deep)
    if rng:chance(0.6) then crack(crooked(rng, pts[7], pts[8], a + rng:range(0.7, 1.2), rng:range(24, 60), 4, 0.4), ox, oy, deep // 2 + 1) end
  end
  for _ = 1, 46 do -- scratches
    along(crooked(rng, rng:range(0, TILE), rng:range(0, TILE), rng:range(-0.35, 0.2), rng:range(14, 70), 2, 0.1), ox, oy, pal.scratchPale .. "70")
  end
  for lane = 0, 1 do -- the two runners of a sleigh that has gone by
    local px, py
    for i = 0, TILE, 16 do
      local qy = 330 + lane * 11 + sin(i / TILE * 2 * math.pi + 1) * 60
      if px then gfx.line(floor(ox + px), floor(oy + py), floor(ox + i), floor(oy + qy), pal.crackLit .. "d8") end
      px, py = i, qy
    end
  end
end

local ice
local views = {} -- a canvas for every size asked for
local function deep_ice(x, y, w, h, camera_x, camera_y, snow)
  camera_x, camera_y, snow = floor(camera_x or 0), floor(camera_y or 0), snow or 0.4
  if not below then paint_below() end
  if not ice then
    ice = gfx.canvas(TILE, TILE)
    local was = gfx.target(ice)
    -- (nine times, so that what runs over an edge comes in again at the other)
    for j = -1, 1 do for i = -1, 1 do in_the_ice(i * TILE, j * TILE) end end
    gfx.target(was)
  end
  local size = w .. "x" .. h
  local view = views[size] or gfx.canvas(w, h)
  views[size] = view
  local was = gfx.target(view)
  local function put(img, px, py) gfx.draw(img, px, py) end
  tiled(below, 0, 0, w, h, camera_x // 2, camera_y // 2, put)
  tiled(ice, 0, 0, w, h, camera_x, camera_y, put)
  if snow > 0 then tiled(drifts[snow] or paint_drifts(snow), 0, 0, w, h, camera_x, camera_y, put) end
  gfx.target(was)
  gfx.draw(view, x, y)
end

return deep_ice
