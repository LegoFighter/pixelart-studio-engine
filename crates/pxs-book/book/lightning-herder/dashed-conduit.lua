-- Dashed conduit
-- Shows: a dashed line between two points whose dashes march along it: a preview of a link, a telegraph.
-- How: one pixel for every step of one pixel along the line, left out where (distance + phase) falls into a
--   gap; a phase that grows with time makes the dashes run. The colour may be see-through ("#rrggbbaa").
-- Subjects: effect, track, hud
-- Techniques: pixel, dashes, phase animation, alpha
-- Parameters: dashed_conduit(x0, y0, x1, y1, color, phase, dash, gap): the two ends, the colour, the phase in
--   pixels (add to it every frame to move the dashes), the length of a dash and of a gap (default 4 and 4).
-- From: Lightning Herder, https://pixelart.studio/games/lightning-herder

local function round(v)
  return math.floor(v + 0.5)
end

local function dashed_conduit(x0, y0, x1, y1, color, phase, dash, gap)
  dash, gap = dash or 4, gap or 4
  local dx, dy = x1 - x0, y1 - y0
  local dist = math.sqrt(dx * dx + dy * dy)
  if dist < 2 then return end
  local step = 1 / dist
  local period = dash + gap
  for d = 0, dist do
    if (d + phase) % period < dash then
      local t = d * step
      gfx.pixel(round(x0 + dx * t), round(y0 + dy * t), color)
    end
  end
end

return dashed_conduit
