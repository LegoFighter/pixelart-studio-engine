-- Air trapped under water
-- Shows: a dome of air caught under an arched wooden beam, deep under water: pale see-through air with a bright
--   rim on top, below it the water's surface seen from beneath, a white line that wobbles, small bubbles rising into
--   it and a soft halo of light in the water around.
-- How: drawn column by column. The dome's top is half an ellipse, its floor a level line moved by a rounded sine
--   of time and x: that line, one white pixel in each column, is what reads as a water surface. The air between is
--   one cyan laid over at a third of its strength, so whatever is behind shows through. A white pixel just inside
--   the top, only in the middle two thirds, is the glint. The halo is an additive glow under everything. Each bubble
--   is two pixels, one white and one cyan: its height is the remainder of time by 1, so it climbs and starts again,
--   and it sways by a slow sine. The less air is left, the narrower the dome.
-- Subjects: water, light, wood, effect
-- Techniques: columns, ellipse arc, alpha, glow, sine surface, rising bubbles, modulo of time, rim light
-- Parameters: air_pocket(cx, cy, radius, reserve, time, active): the middle of the dome's floor; the radius in
--   pixels (27 in the game); reserve from 0 to 1, how much air is left; time in seconds; active: true while somebody
--   breathes there, then the halo is white and stronger.
-- From: Ballast Diver, https://pixelart.studio/games/ballast-diver

local pal = {
  abyssVoid = "#040f18",
  cyanWhite = "#ebffff",
  cyanBright = "#6bf6ff",
  woodHi = "#946444",
  woodMid = "#6b432c",
  woodDeep = "#24140e",
  ironHi = "#7d929e",
}

local LABEL = { font = "tiny", align = "center" }

local function round(v)
  return math.floor(v + 0.5)
end

local function air_pocket(cx, cy, radius, reserve, time, active)
  cx, cy = round(cx), round(cy)
  local r = math.max(10, round(radius * (0.68 + 0.32 * reserve))) -- half the dome's width

  gfx.glow(cx, cy + 2, r + 10, active and pal.cyanWhite or pal.cyanBright, active and 0.55 or 0.32)

  -- the beam overhead: an arch five pixels thick, lit from above, with an iron nail every 9 pixels
  local half = radius + 4
  for dx = -half, half do
    local t = dx / half
    local x, y = round(cx + dx), cy - round(math.sqrt(1 - t * t) * 11) - 4
    gfx.rect(x, y - 3, 1, 5, pal.woodDeep)
    gfx.rect(x, y - 2, 1, 3, math.abs(dx) % 9 == 0 and pal.ironHi or pal.woodMid)
    gfx.pixel(x, y - 2, pal.woodHi)
  end

  -- the air, one column after the other
  for dx = -r, r do
    local t = dx / r
    local x = cx + dx
    local top = cy - round(math.sqrt(math.max(0, 1 - t * t)) * (r * 0.52))
    local floor = cy + 3 + round(math.sin(time * 5.2 + dx * 0.28) * 1.4)
    for y = top, floor - 1 do
      gfx.pixel(x, y, pal.cyanBright, 0.32)
    end
    gfx.pixel(x, floor, pal.cyanWhite)
    if math.abs(dx) < r * 0.65 then gfx.pixel(x, top + 1, pal.cyanWhite) end
  end

  -- four bubbles on their way up (math.fmod: the remainder towards zero, also for a time below zero)
  for i = 0, 3 do
    local climb = math.fmod(time * 1.1 + i * 0.27, 1)
    local x = cx + round(math.sin(i * 2.4 + time * 2) * (r * 0.55))
    local y = cy + 18 - round(climb * 16)
    gfx.pixel(x, y, pal.cyanWhite)
    gfx.pixel(x + 1, y, pal.cyanBright)
  end

  -- what it is, for the player: white letters on their own dark shadow
  gfx.text(cx, cy - 4, "O2", pal.abyssVoid, LABEL)
  gfx.text(cx, cy - 5, "O2", pal.cyanWhite, LABEL)
end

return air_pocket
