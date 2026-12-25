-- Tin car
-- Shows: a toy rally car of painted tin seen from above, about 17 x 10 pixels, pointing any of 24 ways:
--   four black wheels, chrome bumpers with headlights and tail lights, a tinted windscreen with a glare, two
--   racing stripes, a body in three tones of its livery lit from the top left, an ink outline and a shadow
--   on the table. It can lift off the ground (the shadow moves away and the car grows) and flash white.
-- How: nothing is stored as a picture. For every pixel round the car, its place is turned back by the
--   car's angle into the car's own coordinates (forward, sideways), and a list of tests on those two
--   numbers says which part it is: wheel, bumper, glass, stripe, roof, body. The body's tone comes from the
--   pixel's place on the screen against a lamp at the top left, so the light stays put while the car
--   turns. The angle is snapped to steps of 15 degrees to keep the shape crisp. A pixel that is no part of
--   the car but touches one is ink: an outline without a second picture. About 300 pixels are asked
--   five times each, every frame: fine for a handful of cars; for many, keep a canvas for each heading.
-- Subjects: vehicle, metal
-- Techniques: pixel, rotated shape, local coordinates, snapped angle, top-left light, outline, shadow, alpha,
--   glow, livery colours, camera offset
-- Parameters: tin_car(wx, wy, z, angle, livery, camx, camy, opts): the middle in the world, the height above
--   the table (0 on the ground), the heading in radians, the livery (five colours: deep, mid, bright, hot,
--   stripe; nil is the game's red car), the top left corner of the view in the world (0, 0 without a
--   camera), and opts, all optional:
--   drifting (bright tail lights), boosting and isPlayer (a gold glow behind the car), hitFlash (above 0.3
--   the car is white), wheelSpin (a number that grows as the wheels turn: the tread moves), bandReady.
-- From: Matchbox Rally, https://pixelart.studio/games/matchbox-rally

local pal = {
  bandGold = "#ffbf3d",
  brassSpec = "#fffce6",
  chromeGray = "#b0aba0",
  chromeWhite = "#fffcf5",
  glassDark = "#1c364d",
  glassGlint = "#b8f0ff",
  glassMid = "#397399",
  ink = "#160a07",
  redBright = "#fa4141",
  redDeep = "#6e0f18",
  redHot = "#ff9480",
  redMid = "#c71e29",
  sparkRed = "#ff2e3b",
  tapeMid = "#e8d7ad",
  tireDark = "#141214",
  tireMid = "#2c282e",
  walnutVoid = "#21110d",
}

-- the red car of the game; four tones of another colour and a stripe make another car
local red = {
  deep = pal.redDeep,
  mid = pal.redMid,
  bright = pal.redBright,
  hot = pal.redHot,
  stripe = pal.chromeWhite,
}

local function round(v)
  return math.floor(v + 0.5)
end

-- how much of the shadow's colour is laid over the table: under a car on the ground, and under one in the air
local SHADOW_NEAR, SHADOW_FAR = 0.44, 0.3

local function tin_car(wx, wy, z, angle, livery, camx, camy, opts)
  livery, opts = livery or red, opts or {}
  local sx, sy = wx - camx, wy - camy

  -- 24 headings, 15 degrees apart
  local step = math.pi / 12
  local heading = round(angle / step) * step
  local cos, sin = math.cos(heading), math.sin(heading)

  -- in the air the car is drawn larger and higher
  local lift = 1 + math.min(0.32, z * 0.014)
  local half_len = 8.4 * lift
  local half_wid = 5.1 * lift
  local cx, cy = sx, sy - z * 0.85

  -- 1. the shadow: the car's rectangle on the table, further away the higher the car is
  local shx, shy = sx + 2 + z * 0.45, sy + 2.5 + z * 0.55
  local reach = math.ceil(half_len + 3)
  local shadow = z > 1 and SHADOW_FAR or SHADOW_NEAR
  for dy = -reach, reach do
    for dx = -reach, reach do
      local lx = dx * cos + dy * sin
      local ly = -dx * sin + dy * cos
      if math.abs(lx) <= half_len * 0.96 and math.abs(ly) <= half_wid * 1.04 then
        gfx.pixel(round(shx + dx), round(shy + dy), pal.walnutVoid, shadow)
      end
    end
  end

  -- the player's car glows behind while it boosts
  if opts.isPlayer and opts.boosting then
    gfx.glow(cx - cos * 7, cy - sin * 7, 9, pal.bandGold, 0.45) -- (a glow's centre may lie between pixels)
  end

  -- 2. which part of the car a pixel of the screen shows: its colour, or nil for none
  local spin = math.floor(opts.wheelSpin or 0) & 1
  local function part(x, y)
    local dx, dy = x - cx, y - cy
    local lx = (dx * cos + dy * sin) / lift -- forward along the car
    local ly = (-dx * sin + dy * cos) / lift -- to its right
    local side = math.abs(ly)

    -- four wheels that stick out at the corners
    local front = lx >= 2.2 and lx <= 6.2 and side >= 4.2 and side <= 5.9
    local rear = lx >= -6.3 and lx <= -2.1 and side >= 4.2 and side <= 6.1
    if front or rear then
      return (math.floor(lx + spin) & 1) == 0 and pal.tireDark or pal.tireMid
    end

    -- the body's outline: narrower at the nose and at the tail
    local nose = lx > 5.2 and (lx - 5.2) * 0.45 or 0
    local tail = lx < -6.2 and (-6.2 - lx) * 0.35 or 0
    local width = 4.65 - nose - tail
    if lx < -7.8 or lx > 8.1 or side > width then return nil end

    if (opts.hitFlash or 0) > 0.3 then return pal.brassSpec end

    -- the front bumper with two headlights
    if lx > 6.8 then
      return (side > 1.7 and side < 3.4) and pal.brassSpec or pal.chromeGray
    end
    -- the rear bumper with two tail lights
    if lx < -6.7 then
      if side > 1.8 and side < 3.5 then return opts.drifting and pal.sparkRed or pal.redMid end
      return pal.chromeGray
    end

    -- the windscreen with a glare, and the rear window
    if lx > 0.6 and lx < 3.4 and side < 3.1 then
      if lx > 1.8 and ly < -0.2 then return pal.glassGlint end
      return lx > 1.6 and pal.glassMid or pal.glassDark
    end
    if lx < -3.3 and lx > -5.2 and side < 2.8 then return pal.glassDark end

    -- two stripes from nose to tail, duller on the rear deck
    if side >= 0.45 and side <= 1.45 and lx > -6.4 and lx < 6.7 then
      return lx < -3.2 and pal.tapeMid or livery.stripe
    end

    -- the painted tin: lit from the top left of the screen, whichever way the car points
    local lamp = (-dx * 0.7 - dy * 0.7) / math.max(1, half_len)
    if lx >= -3.3 and lx <= 0.7 and side <= 3.1 then -- the roof
      return lamp > 0.12 and livery.hot or livery.bright
    end
    if side > width - 1.1 then -- the skirts
      return lamp > 0 and livery.mid or livery.deep
    end
    if lamp > 0.25 then return livery.hot end
    if lamp > -0.15 then return livery.bright end
    return livery.mid
  end

  -- 3. the outline first (no part itself, but beside one), then the car over it
  local reach2 = math.ceil(half_len + 4)
  local x0, x1 = round(cx - reach2), round(cx + reach2)
  local y0, y1 = round(cy - reach2), round(cy + reach2)
  for y = y0, y1 do
    for x = x0, x1 do
      if not part(x, y) and (part(x - 1, y) or part(x + 1, y) or part(x, y - 1) or part(x, y + 1)) then
        gfx.pixel(x, y, pal.ink)
      end
    end
  end
  for y = y0, y1 do
    for x = x0, x1 do
      local c = part(x, y)
      if c then gfx.pixel(x, y, c) end
    end
  end

  -- a gold pixel at the hitch while the player's rubber band is ready
  if opts.isPlayer and opts.bandReady and not opts.boosting then
    gfx.pixel(round(cx - cos * (half_len + 1)), round(cy - sin * (half_len + 1)), pal.bandGold)
  end
end

return tin_car
