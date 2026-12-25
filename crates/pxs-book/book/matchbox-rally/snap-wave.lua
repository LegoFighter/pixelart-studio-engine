-- Snap wave
-- Shows: a short arc of light that flies off behind a rubber band the moment it is let go: eleven bright
--   dots on a third of a circle, with an amber echo, growing and thinning as it dies.
-- How: eleven dots at steps of 0.16 radians round the direction opposite to the shot; the radius grows from
--   6 to 24 pixels as the life runs from 1 to 0; pale yellow while young, gold later; in the first part of
--   its life a second, amber dot sits a pixel behind each, which makes the young wave thicker.
-- Subjects: effect, rope
-- Techniques: pixel, arc of dots, life ratio, camera offset
-- Parameters: snap_wave(wx, wy, angle, life, camx, camy): where it started in the world, the direction of
--   the shot in radians, the life left from 1 (new) to 0 (gone), and the top left corner of the view in the
--   world (0, 0 without a camera).
-- From: Matchbox Rally, https://pixelart.studio/games/matchbox-rally

local pal = {
  bandAmber = "#db7d23",
  bandGold = "#ffbf3d",
  bandHot = "#fff49e",
}

local function round(v)
  return math.floor(v + 0.5)
end

local function snap_wave(wx, wy, angle, life, camx, camy)
  local cx, cy = wx - camx, wy - camy
  local r = 6 + (1 - life) * 18
  local colour = life > 0.55 and pal.bandHot or pal.bandGold
  for i = -5, 5 do
    local a = angle + math.pi + i * 0.16
    local x, y = cx + math.cos(a) * r, cy + math.sin(a) * r
    gfx.pixel(round(x), round(y), colour)
    if life > 0.4 then
      gfx.pixel(round(x - math.cos(angle)), round(y - math.sin(angle)), pal.bandAmber)
    end
  end
end

return snap_wave
