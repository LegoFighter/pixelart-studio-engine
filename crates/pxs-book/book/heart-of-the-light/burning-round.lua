-- Round of light with a burning rim
-- Shows: a round hole in one picture through which one sees another: in the dark ruin a piece of the sunny day; its rim is
--   alive like a seam of fire, white inside, then gold, then brown, with small tongues in and out; its light falls
--   a little way on the dark stones round it, and sparks come off.
-- How: the look Castle in the rain of Heart of the Light. The round is not a glow: the edge is hard, what is in it is a second
--   picture in full colour, cut out with "erase". The rim is worked out for each pixel near the circle: how far it
--   lies inside or outside of an edge that wanders by a few sines along the angle; the first pixel inside is white or
--   pale by a slow wave (so the white runs round and breaks off), the next the colour, outside a darker one; at
--   uneven distances tongues reach three to six pixels further. Eight such rims are painted once and shown in turn.
--   Four tones make a colour of light, from the burnt edge to white: change these four and it is an evening, a cold
--   blue or an ember. The light on the ruin is "add" in three strewn steps, thin, for the ruin has to stay dark.
-- Subjects: light, effect, fire
-- Techniques: portal, cut out with erase, wandering edge, four-tone rim, tongues, phases painted once, add in steps, sparks
-- Parameters: burning_round(x, y, r, colour, time, inside, inside_x, inside_y): its middle and radius (12 to 110; let it grow
--   by a pixel or two a frame); colour "gold" (default), "ember" or "blue"; time in seconds; inside: a canvas with what
--   is seen in it, and where on the screen that canvas has its corner (nil: a wall in the sun, as a sample).
-- From: Heart of the Light, https://pixelart.studio/games/heart-of-the-light

-- from the burnt edge to the white seam, then what falls on the dark round it
local colours = {
  gold = { "#7a6230", "#eab04a", "#ffeb9c", "#fffff2", "#4a3a18" },
  ember = { "#7e2618", "#ee7a26", "#ffcb58", "#fff6cc", "#4c1e0a" },
  blue = { "#28348c", "#5486ee", "#aadcff", "#ffffff", "#142650" },
}
-- seven steps from shade to sun, for the sample
local day = { "#232f55", "#3f5480", "#6d7c98", "#a8a198", "#dcc58e", "#f7e5a2", "#fffde2" }
local floor, sin, sqrt, max, min, abs, pi, hash = math.floor, math.sin, math.sqrt, math.max, math.min, math.abs, math.pi, gfx.hash
local PHASES, OUT = 8, 14 -- how many rims, and how far tongues and light reach beyond the circle

-- how far the edge lies outside the circle at an angle, and how far a tongue burns there
local function edge(a, turn) return sin(a * 4 + turn + 1.7) * 0.5 + sin(a * 7 - turn + 3.4) * 0.55 + sin(a * 11 + turn + 5.1) * 0.5 + sin(a * 17 - turn * 2) * 0.4 end
local function tongue(a, turn, r, side)
  local cells = max(12, floor(r * 0.9)) -- (one every seven pixels or so)
  local at = a / (2 * pi) * cells
  local n = floor(at)
  local high = hash(n, side, 1) ^ 2 * (0.62 + 0.38 * sin(turn * (1 + n % 2) + hash(n, side, 2) * 6.3))
  return high * max(0, 1 - abs(at - n - 0.5) * 2.4)
end

local function paint_rim(r, tones, phase)
  local size = (r + OUT) * 2
  local rim, glow = gfx.canvas(size, size), phase == 0 and gfx.canvas(size, size)
  local turn = phase / PHASES * 2 * pi
  local was = gfx.target(rim)
  for y = 0, size - 1 do
    local dy = y + 0.5 - r - OUT
    for x = 0, size - 1 do
      local dx = x + 0.5 - r - OUT
      local d = sqrt(dx * dx + dy * dy)
      if d > r - 9 and d < r + OUT then
        local a = math.atan(dy, dx) + pi
        local e = r + edge(a, turn) * min(1, r / 40) - d -- above 0: inside
        local tone
        if e > 0 then
          local shine = 0.5 + 0.3 * sin(a * 3 + turn + 1) + 0.24 * sin(a * 7 - turn * 2)
          local lick = tongue(a, turn, r, 1)
          if e < 0.9 + shine then tone = shine > 0.45 and 4 or 3
          elseif e < 1 + shine + lick * 5 then tone = 3
          elseif e < 1 + shine + lick * 8 then tone = 2 end
        else
          local lick = tongue(a, turn, r, 2)
          if e > -1 - lick * 3 then tone = 2 elseif e > -2 - lick * 6 then tone = 1 end
        end
        if not tone and abs(d - r) < 1.5 then tone = e > 0 and 3 or 2 end -- (no gap between the rim and the hole)
        if tone then gfx.pixel(x, y, tones[tone]) end
        if glow and e < 0 then
          local step = floor((1 + e / OUT) * 3 + gfx.bayer(x, y) * 0.9)
          if step > 0 then
            gfx.target(glow)
            gfx.pixel(x, y, gfx.mix("#000000", tones[5], min(1, step / 3)))
            gfx.target(rim)
          end
        end
      end
    end
  end
  gfx.target(was)
  return rim, glow
end

-- a wall in the sun, so that there is something to see: courses of stone, slanting light, the ledge below
local sample
local function paint_sample()
  sample = gfx.canvas(256, 256)
  local was = gfx.target(sample)
  for y = 0, 255 do
    for x = 0, 255 do
      local low = y > 172
      local long, high = low and 34 or 15, low and 12 or 8
      local row = y // high
      local shift = floor(hash(row, 1) * long)
      local own = hash((x + shift) // long, row, 2)
      local tone = (low and 4 or 3) + (own > 0.8 and 1 or own < 0.25 and -1 or 0)
      if y % high == high - 1 or (x + shift) % long == 0 then tone = low and 3 or 2 elseif y % high == 0 and own > 0.4 then tone = tone + 1 end
      local s = (x + y * 0.42) % 104
      if s > 30 and s < 76 and not (s > 51 and s < 55) then tone = tone + 2 elseif low then tone = tone - 2 end
      gfx.pixel(x, y, day[max(1, min(7, tone))])
    end
  end
  gfx.target(was)
end

local rims, sheets = {}, {}
local function burning_round(x, y, r, colour, time, inside, inside_x, inside_y)
  x, y, r, time = floor(x), floor(y), max(12, min(110, floor(r))), time or 0
  local tones = colours[colour or "gold"] or colours.gold
  local key = (colour or "gold") .. r
  local set = rims[key]
  if not set then
    set = {}
    rims[key] = set
  end
  local phase = floor(time * 9) % PHASES
  if not set[0] then set[0], set.glow = paint_rim(r, tones, 0) end
  if not set[phase] then set[phase] = paint_rim(r, tones, phase) end
  if not inside then
    if not sample then paint_sample() end
    inside, inside_x, inside_y = sample, x - 128, y - 128
  end

  -- what is seen in it: the other picture, and a sheet with a round hole that takes the rest away
  local size = (r + OUT) * 2
  local s = sheets[r]
  if not s then
    s = { view = gfx.canvas(size, size), hole = gfx.canvas(size, size) }
    sheets[r] = s
    local was = gfx.target(s.hole)
    gfx.clear("#ffffff")
    local mode = gfx.blend("erase")
    for row = 0, size - 1 do
      local dy = row + 0.5 - r - OUT
      if abs(dy) < r then
        local half = floor(sqrt(r * r - dy * dy) + 0.5)
        gfx.rect(r + OUT - half, row, half * 2, 1, "#ffffff")
      end
    end
    gfx.blend(mode)
    gfx.target(was)
  end
  local left, top = x - r - OUT, y - r - OUT
  local was = gfx.target(s.view)
  gfx.clear("#00000000")
  gfx.draw(inside, inside_x - left, inside_y - top)
  local mode = gfx.blend("erase")
  gfx.draw(s.hole, 0, 0)
  gfx.target(was)

  gfx.blend("add")
  gfx.draw(set.glow, left, top)
  gfx.blend(mode)
  gfx.draw(s.view, left, top)
  gfx.draw(set[phase], left, top)
  for i = 1, 8 + r // 5 do -- sparks, blown off upwards
    local age = time * 0.9 + hash(i, 5)
    local n, t = floor(age), age % 1
    local a, far = hash(i, n, 6) * 2 * pi, r + 1 + t * 13
    local sx, sy = x + math.cos(a) * far + sin(t * 6 + i) * 2, y + sin(a) * far - t * t * 12
    if t < 0.8 then gfx.pixel(floor(sx), floor(sy), tones[t < 0.3 and 3 or 2]) end
  end
end

return burning_round
