-- Hazard tape
-- Shows: red and white barrier tape between two points, five pixels wide with a dark edge on both sides,
--   marking an edge one must not cross.
-- How: one step of a pixel along the line; at every step a short stroke across it, five pixels from one side
--   to the other: the outer two in ink, the three between in the stripe's colour, which changes every five
--   steps. Because the strokes follow the line's normal, the tape may lie at any angle.
-- Subjects: track, paper, prop
-- Techniques: pixel, stripes, line normal, outline, camera offset
-- Parameters: hazard_tape(x1, y1, x2, y2, camx, camy): the two ends in the world and the top left corner of
--   the view in the world (0, 0 without a camera).
-- From: Matchbox Rally, https://pixelart.studio/games/matchbox-rally

local pal = {
  chromeWhite = "#fffcf5",
  ink = "#160a07",
  redBright = "#fa4141",
}

local function round(v)
  return math.floor(v + 0.5)
end

local function hazard_tape(x1, y1, x2, y2, camx, camy)
  local ax, ay = x1 - camx, y1 - camy
  local bx, by = x2 - camx, y2 - camy
  local dx, dy = bx - ax, by - ay
  local len = math.sqrt(dx * dx + dy * dy)
  if len < 2 then return end
  local ux, uy = dx / len, dy / len -- along the tape
  local nx, ny = -uy, ux -- across it
  for i = 0, len do
    local stripe = (i // 5) % 2 == 0 and pal.redBright or pal.chromeWhite
    local mx, my = ax + ux * i, ay + uy * i
    for w = -2, 2 do
      gfx.pixel(round(mx + nx * w), round(my + ny * w), math.abs(w) == 2 and pal.ink or stripe)
    end
  end
end

return hazard_tape
