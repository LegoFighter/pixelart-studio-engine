-- River of molten metal
-- Shows: a river of liquid bronze across the whole screen, white and yellow at the surface and dark red in the
--   depth. Streaks of light and crust drift along it at different speeds, white crests run over the surface,
--   bubbles rise and burst, and the air above it glows.
-- How: five flat bands from yellow to red are the heat: hottest on top. Over them, every two pixels across, a few
--   sines of (place + time) decide what floats there: above a limit a light streak, below another a dark one,
--   nothing between. A streak rides up and down on a slower sine, and each depth has its own speed (the deeper,
--   the slower), which gives the river its body. Bubbles are nine fixed places, each with a clock of its own. The
--   same with blues is a sea, with greens a swamp; with dark crust on the surface it is lava.
-- Subjects: fire, liquid, ground, light
-- Techniques: colour bands, sine threshold, streaks, parallax, looping bubbles, two-pixel columns
-- Parameters: molten_river(river_y, camx, time, flow): the row of its surface (it fills all below), the
--   camera's x in the world, the time in seconds, and how much faster it runs (0 calm, 60 a torrent).
-- From: Foundry Skater, https://pixelart.studio/games/foundry-skater

local pal = {
  slag0 = "#7a1b0b",
  slag1 = "#b52f0c",
  slag2 = "#e85c10",
  bronze0 = "#ff8c1a",
  gold0 = "#ffbe2e",
  gold1 = "#ffe76b",
  whiteHot = "#fffce0",
}

local SCREEN_W, SCREEN_H = 384, 216 -- the screen this is laid out for

local function round(v)
  return math.floor(v + 0.5)
end

local function molten_river(river_y, camx, time, flow)
  local y, W = river_y, SCREEN_W
  local h = SCREEN_H - y
  if h <= 0 then return end

  -- the air above it, lit twice
  gfx.rect(0, y - 8, W, 8, pal.bronze0 .. "2e")
  gfx.rect(0, y - 3, W, 3, pal.gold0 .. "40")

  -- the heat, from the surface down
  gfx.rect(0, y, W, 3, pal.gold1)
  gfx.rect(0, y + 3, W, 5, pal.gold0)
  gfx.rect(0, y + 8, W, 9, pal.bronze0)
  gfx.rect(0, y + 17, W, 11, pal.slag2)
  gfx.rect(0, y + 28, W, math.max(0, h - 28), pal.slag1)

  -- how far each depth has drifted
  local top = camx + time * (26 + flow * 0.45)
  local middle = camx * 0.92 + time * (18 + flow * 0.25)
  local deep = camx * 0.84 + time * 11

  for sx = 0, W - 1, 2 do
    -- white crests and orange dents on the surface
    local a = sx + top
    local crest = math.sin(a * 0.095) * 0.7 + math.cos(a * 0.041 + time * 2.6) * 0.55
    if crest > 0.58 then
      gfx.rect(sx, y, 2, 1, pal.whiteHot)
      gfx.rect(sx, y + 1, 2, 1, pal.gold1)
    elseif crest < -0.55 then
      gfx.rect(sx, y + 1, 2, 2, pal.bronze0)
    end

    -- eddies just under it: light ones, and darker ones a little deeper
    local b = sx + middle
    local lift = round(math.sin(b * 0.06 + time * 1.6) * 2.2)
    local eddy = math.sin(b * 0.072 + math.cos(b * 0.028 - time * 1.4))
    if eddy > 0.42 then
      gfx.rect(sx, y + 6 + lift, 2, 2, pal.gold1)
      if eddy > 0.78 then gfx.pixel(sx, y + 6 + lift, pal.whiteHot) end
    elseif eddy < -0.48 then
      gfx.rect(sx, y + 11 + lift, 2, 2, pal.slag2)
    end

    -- slow streaks in the depth: light ones over dark crust
    local c = sx + deep
    local sink = round(math.cos(c * 0.055 - time * 1.2) * 2)
    local streak = math.sin(c * 0.058 - time * 1.3)
    if streak > 0.36 then
      gfx.rect(sx, y + 18 + sink, 2, 2, pal.bronze0)
      if streak > 0.72 then gfx.pixel(sx + 1, y + 18 + sink, pal.gold0) end
    elseif streak < -0.35 then
      gfx.rect(sx, y + 26 + sink, 2, 3, pal.slag0)
    end
    if (sx + math.floor(deep)) % 16 < 4 then
      gfx.rect(sx, y + 33 - sink % 2, 2, 2, pal.slag0)
    end
  end

  -- bubbles: each rises, swells and is gone, then waits for its next turn
  for i = 0, 8 do
    local bx = round((i * 53 + math.floor(gfx.hash(i, 3, 9) * 29) - camx) % W)
    local age = (time * 1.3 + i * 0.47) % 1
    if age < 0.45 then
      local r = age < 0.25 and 2 or 3
      local up = age > 0.2 and 1 or 0
      gfx.rect(bx - r + 1, y - up, r * 2 - 1, 2, pal.whiteHot)
      gfx.pixel(bx, y - up - 1, pal.gold1)
    end
  end
end

return molten_river
