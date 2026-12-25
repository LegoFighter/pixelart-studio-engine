-- Chalk track guide
-- Shows: a faint dashed chalk line round a closed course of waypoints, cream with a blue edge, drawn on the
--   table top so a player sees where the track runs.
-- How: from each waypoint to the next (and from the last back to the first) one dot every three pixels, three
--   dots on and three off; every dot is two see-through pixels side by side, cream at a third and chalk blue
--   at a quarter of their strength (the fourth argument of gfx.pixel), so the wood shows through and the line
--   stays in the background.
-- Subjects: track, ground, effect
-- Techniques: pixel, alpha, dashes, waypoints, camera offset
-- Parameters: chalk_track_guide(points, camx, camy): points is a list of { x = , y = } in the world, at least
--   two; camx, camy is the top left corner of the view in the world (0, 0 without a camera).
-- From: Matchbox Rally, https://pixelart.studio/games/matchbox-rally

local pal = {
  chalkBlue = "#4d91b5",
  tapeBright = "#faf0d4",
}

local function round(v)
  return math.floor(v + 0.5)
end

-- how much of each colour is laid over the wood
local CHALK, EDGE = 0.32, 0.24

local function chalk_track_guide(points, camx, camy)
  if #points < 2 then return end
  for i = 1, #points do
    local a, b = points[i], points[i % #points + 1]
    local dx, dy = b.x - a.x, b.y - a.y
    local steps = math.max(4, math.sqrt(dx * dx + dy * dy) // 3)
    for t = 0, steps - 1 do
      if (t // 3) % 2 == 0 then -- three dots on, three off
        local f = t / steps
        local x, y = a.x + dx * f - camx, a.y + dy * f - camy
        gfx.pixel(round(x), round(y), pal.tapeBright, CHALK)
        gfx.pixel(round(x + 1), round(y), pal.chalkBlue, EDGE)
      end
    end
  end
end

return chalk_track_guide
