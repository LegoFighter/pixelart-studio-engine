-- Waterfall with its splash
-- Shows: a jet of bright cyan water falling straight down, its edges dark blue and wobbling, its middle full of
--   white flecks that race down, and at its foot a round splash that swells and shrinks, with a soft glow. A second
--   look has golden edges, for water that is boiling hot.
-- How: the stream is drawn in steps of one pixel along its way, and at each step straight across from edge to
--   edge: the outermost pixel dark, the next one middle blue, everything inside bright. Two things move, both hung
--   on the same phase (time x 42): a sine shifts each step sideways by up to a pixel, so the edges ripple downwards,
--   and where (step - phase + 3 x across) modulo 8 is 0 or 1 the pixel is white, which gives a slanted pattern of
--   flecks that runs with the water. The splash is four circles on one spot: a blue one, a bright one to each side,
--   a white one a little higher; their radius follows a very fast sine. An additive glow over all of it makes it wet
--   and bright.
-- Subjects: water, light, effect
-- Techniques: along and across, scrolling flecks, modulo pattern, sine ripple, layered circles, pulse, glow
-- Parameters: waterfall_splash(x, top, bottom, strength, time, hot): the middle of the jet, the y it starts at and
--   the y of the ground; strength 1 is the full jet, 11 pixels wide, less is thinner, down to 5 pixels (to end a
--   fall, let it sink, then stop drawing it); time in seconds; hot: true for the golden edges. The stream inside
--   takes any two points, so it draws a slanted or a level jet as well.
-- From: Hinge Castle, https://pixelart.studio/games/hinge-castle

local pal = {
  brassBright = "#f0c146",
  brassGleam = "#fff5b8",
  waterDeep = "#146399",
  waterMid = "#29b0e0",
  waterBright = "#7ceaff",
  waterFoam = "#edfdff",
}

local HOT_BODY = gfx.mix(pal.waterBright, pal.brassGleam, 0.35)

local function round(v)
  return math.floor(v + 0.5)
end

-- running water from one point to another
local function stream(x0, y0, x1, y1, thickness, time, hot)
  local dx, dy = x1 - x0, y1 - y0
  local len = math.max(1, math.sqrt(dx * dx + dy * dy))
  local steps = math.ceil(len)
  local nx, ny = -dy / len, dx / len -- the way across the stream
  local half = math.max(2, thickness // 2)
  local edge = hot and pal.brassBright or pal.waterDeep
  local body = hot and HOT_BODY or pal.waterMid
  local phase = time * 42

  for i = 0, steps do
    local t = i / steps
    local px, py = x0 + dx * t, y0 + dy * t
    local ripple = math.sin(i * 0.55 - phase) * 0.7
    for across = -half, half do
      local out = math.abs(across)
      local c = pal.waterBright
      if out >= half then
        c = edge
      elseif out == half - 1 then
        c = body
      elseif (math.floor(i - phase) + across * 3) % 8 < 2 then
        c = pal.waterFoam
      end
      gfx.pixel(round(px + nx * (across + ripple)), round(py + ny * (across + ripple)), c)
    end
  end
end

local function waterfall_splash(x, top, bottom, strength, time, hot)
  stream(x, top, x, bottom, math.max(4, round(10 * strength)), time, hot)

  -- the splash: it beats about four times a second
  local r = round((8 + math.sin(time * 28) * 2) * strength)
  gfx.circle(x, bottom - 2, r, pal.waterMid)
  gfx.circle(x - 4, bottom - 3, math.max(2, r - 3), pal.waterBright)
  gfx.circle(x + 4, bottom - 3, math.max(2, r - 3), pal.waterBright)
  gfx.circle(x, bottom - 4, math.max(2, r - 4), pal.waterFoam)
  gfx.glow(x, bottom - 6, 18 * strength, hot and pal.brassGleam or pal.waterBright, 0.35 * strength)
end

return waterfall_splash
