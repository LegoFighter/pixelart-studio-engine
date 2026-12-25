-- Spark star
-- Shows: a four-pointed star of light, 9 x 9: a white cross with pale gold between its arms, for an impact, a
--   glint or a pickup's sparkle.
-- How: ASCII art without an outline: a cross of near-white pixels whose arms alternate with pale gold, and four
--   single gold pixels on the diagonals; drawn for a few frames and gone.
-- Subjects: effect, light
-- Techniques: ascii art, cross star, loose pixels
-- Parameters: spark_star(x, y, opts): the top left corner (the middle is at x + 4, y + 4); opts go to gfx.draw
--   (alpha to fade it, scale, tint).
-- From: Matchbox Rally, https://pixelart.studio/games/matchbox-rally

local colours = {
  w = "#fffce6", -- brassSpec
  y = "#ffeb82", -- brassBright
}

local rows = {
  "....w....",
  "....y....",
  "..y.w.y..",
  "...ywy...",
  "wywwwwwyw",
  "...ywy...",
  "..y.w.y..",
  "....y....",
  "....w....",
}

local function spark_star(x, y, opts)
  gfx.draw(gfx.art(rows, colours), x, y, opts)
end

return spark_star
