-- Glue puddle
-- Shows: a puddle of pale wood glue on a table top: a lobed blob with a darker rim and a white gloss
--   patch at the top left, see-through enough that the wood shades it.
-- How: every pixel of the puddle's box is asked how far it is from the middle, measured in radii (an
--   ellipse), and that distance is divided by a wobble that depends on the angle (three lobes and five,
--   shifted by the puddle's place, so no two puddles are alike). Out to 0.92 it is glue, to 1.05 rim; glue in
--   the upper left between 0.3 and 0.72 is gloss. Each pixel is laid over at half strength or more (the
--   fourth argument of gfx.pixel). A puddle never changes, so a game may draw it once into a gfx.canvas
--   and draw the canvas each frame.
-- Subjects: liquid, ground
-- Techniques: pixel, alpha, distance field, angle wobble, gloss patch, camera offset
-- Parameters: glue_puddle(wx, wy, rx, ry, camx, camy): the middle in the world, the two radii of the ellipse
--   (24 and 15 in the game), and the top left corner of the view in the world (0, 0 without a camera).
-- From: Matchbox Rally, https://pixelart.studio/games/matchbox-rally

local pal = {
  glueBase = "#e8dec3",
  glueShine = "#ffffff",
  tapeDark = "#a68c60",
}

-- how much of each colour is laid over the table
local RIM, SHINE, GLUE = 0.55, 0.72, 0.52

local function glue_puddle(wx, wy, rx, ry, camx, camy)
  local cx, cy = wx - camx, wy - camy
  local x0, x1 = math.floor(cx - rx - 3), math.ceil(cx + rx + 3)
  local y0, y1 = math.floor(cy - ry - 3), math.ceil(cy + ry + 3)

  for y = y0, y1 do
    local dy = (y - cy) / ry
    for x = x0, x1 do
      local dx = (x - cx) / rx
      local angle = math.atan(dy, dx)
      -- the edge moves in and out with the angle: lobes
      local wobble = 1 + math.sin(angle * 3 + wx * 0.1) * 0.14 + math.cos(angle * 5 - wy * 0.1) * 0.08
      local d = math.sqrt(dx * dx + dy * dy) / wobble
      if d > 1.05 then
        -- outside
      elseif d > 0.92 then
        gfx.pixel(x, y, pal.tapeDark, RIM)
      elseif dx < -0.15 and dy < -0.15 and d > 0.3 and d < 0.72 then
        gfx.pixel(x, y, pal.glueShine, SHINE)
      else
        gfx.pixel(x, y, pal.glueBase, GLUE)
      end
    end
  end
end

return glue_puddle
