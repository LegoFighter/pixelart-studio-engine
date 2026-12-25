-- Rubber band slingshot
-- Shows: the aiming picture of a slingshot game: two strands of a rubber band stretched from a car back to
--   a knot, which glows and trembles at full tension; ahead of the car a dotted line showing where the
--   shot goes, a round pip where it hits a wall, the dotted line it bounces along, and an arrowhead at
--   the end.
-- How: a strand is four lines a pixel apart: ink above and below, a dark tone and the band's colour
--   between, so it stays readable on any ground; a see-through dark line three pixels lower is its shadow.
--   The knot is three circles one in another. A dot of the path is two squares of 2 x 2, ink under colour
--   and one pixel off, so every dot has its own shadow; the dots start a little further on every frame
--   (time x 34, modulo the gap), which makes them run along the line. The arrowhead is two short lines at
--   an angle to the line's direction.
-- Subjects: rope, effect, hud
-- Techniques: line, layered lines, circle, rect, glow, dotted path, phase animation, arrowhead, alpha,
--   camera offset
-- Parameters: rubber_band_slingshot(carx, cary, angle, tension, preview, camx, camy, time): the car in the
--   world, the direction of the shot in radians, the tension from 0 to 1 (the colour goes from amber to
--   gold to a flicker, the band gets longer), preview = { startX, startY, hitX, hitY, banked, bankEndX,
--   bankEndY, hitKind } (the path: from start to hit and, if banked, on to bankEnd; hitKind "tape" or
--   "ramp" colours the bounce), the top left corner of the view in the world (0, 0 without a camera), and
--   the time in seconds.
-- From: Matchbox Rally, https://pixelart.studio/games/matchbox-rally

local pal = {
  bandAmber = "#db7d23",
  bandDark = "#8f4614",
  bandGold = "#ffbf3d",
  bandHot = "#fff49e",
  brassBright = "#ffeb82",
  brassSpec = "#fffce6",
  ink = "#160a07",
  mintBright = "#42dba9",
  pencilBright = "#ffdc42",
  tapeBright = "#faf0d4",
  walnutVoid = "#21110d",
}

local function round(v)
  return math.floor(v + 0.5)
end

-- a line between places that may lie between pixels (gfx.circle and gfx.glow take such a centre as it is)
local function line(ax, ay, bx, by, c)
  gfx.line(round(ax), round(ay), round(bx), round(by), c)
end

local shadow = pal.walnutVoid .. "78" -- nearly half see-through

local function rubber_band_slingshot(carx, cary, angle, tension, preview, camx, camy, time)
  local sx, sy = carx - camx, cary - camy
  local cos, sin = math.cos(angle), math.sin(angle)
  local nx, ny = -sin, cos

  -- the knot the band is pulled back to; at full tension it trembles
  local pull = 12 + tension * 34
  local tremble = tension > 0.85 and math.sin(time * 65) * 1.1 or 0
  local tx, ty = sx - cos * pull + nx * tremble, sy - sin * pull + ny * tremble

  -- the two hooks on the car's flanks
  local h1x, h1y = sx + nx * 4.5 - cos * 3, sy + ny * 4.5 - sin * 3
  local h2x, h2y = sx - nx * 4.5 - cos * 3, sy - ny * 4.5 - sin * 3

  local band
  if tension > 0.86 then
    band = math.floor(time * 24) % 2 == 0 and pal.bandHot or pal.bandGold -- a flicker
  else
    band = tension > 0.45 and pal.bandGold or pal.bandAmber
  end

  -- the shadows of both strands on the table
  line(h1x + 1, h1y + 3, tx + 1, ty + 3, shadow)
  line(h2x + 1, h2y + 3, tx + 1, ty + 3, shadow)

  -- a strand: ink, ink, a dark tone, the band's colour
  local function strand(ax, ay, bx, by)
    line(ax, ay - 1, bx, by - 1, pal.ink)
    line(ax, ay + 2, bx, by + 2, pal.ink)
    line(ax, ay + 1, bx, by + 1, pal.bandDark)
    line(ax, ay, bx, by, band)
  end
  strand(h1x, h1y, tx, ty)
  strand(h2x, h2y, tx, ty)

  -- the knot
  gfx.circle(tx, ty, 4.0, pal.ink)
  gfx.circle(tx, ty, 2.9, pal.bandAmber)
  gfx.circle(tx - 0.5, ty - 0.5, 1.8, band)
  gfx.pixel(round(tx - 1), round(ty - 1), pal.brassSpec)
  if tension > 0.72 then gfx.glow(tx, ty, 11, pal.bandGold, 0.42) end

  -- a dotted line whose dots run from a to b
  local function dotted(ax, ay, bx, by, c, gap)
    local dx, dy = bx - ax, by - ay
    local dist = math.sqrt(dx * dx + dy * dy)
    if dist < 2 then return end
    local d = math.fmod(time * 34, gap) -- (the remainder towards zero, as the game takes it)
    while d < dist do
      local f = d / dist
      local x, y = ax + dx * f, ay + dy * f
      gfx.rect(round(x), round(y), 2, 2, pal.ink)
      gfx.rect(round(x - 1), round(y - 1), 2, 2, c)
      d = d + gap
    end
  end

  -- an arrowhead at (x, y) for a line that came from (fromx, fromy)
  local function arrowhead(x, y, fromx, fromy, spread, c)
    local a = math.atan(y - fromy, x - fromx)
    local ax, ay = x - math.cos(a - spread) * 6, y - math.sin(a - spread) * 6
    local bx, by = x - math.cos(a + spread) * 6, y - math.sin(a + spread) * 6
    line(x + 1, y + 1, ax + 1, ay + 1, pal.ink)
    line(x + 1, y + 1, bx + 1, by + 1, pal.ink)
    line(x, y, ax, ay, c)
    line(x, y, bx, by, c)
  end

  -- the path ahead: to the first thing it hits
  local p0x, p0y = preview.startX - camx, preview.startY - camy
  local p1x, p1y = preview.hitX - camx, preview.hitY - camy
  dotted(p0x, p0y, p1x, p1y, tension > 0.8 and pal.bandHot or pal.tapeBright, 7)

  if preview.banked then
    -- a pip where it hits, and the path it bounces along
    local kind = preview.hitKind
    local c = kind == "tape" and pal.mintBright or kind == "ramp" and pal.pencilBright or pal.brassBright
    gfx.circle(p1x, p1y, 3.6, pal.ink)
    gfx.circle(p1x, p1y, 2.4, c)
    gfx.pixel(round(p1x), round(p1y), pal.brassSpec)
    local p2x, p2y = preview.bankEndX - camx, preview.bankEndY - camy
    dotted(p1x, p1y, p2x, p2y, c, 6)
    arrowhead(p2x, p2y, p1x, p1y, 0.55, c)
  else
    arrowhead(p1x, p1y, p0x, p0y, 0.5, tension > 0.8 and pal.bandHot or pal.brassBright)
  end
end

return rubber_band_slingshot
