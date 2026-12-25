-- Heart icon
-- Shows: a heart of 7 x 6 pixels for a row of lives: red with a pale shine when full, dark slate when spent.
-- How: one piece of ASCII art drawn in two colourings; the shine is two pixels of its own character, which
--   the spent heart colours like the rest.
-- Subjects: hud, icon
-- Techniques: ascii art, recolouring
-- Parameters: heart_icon(x, y, filled): the top left corner, and whether this life is still there. A row of
--   lives: heart_icon(6 + i * 9, 5, i < lives) for i = 0, 1, 2.
-- From: Lightning Herder, https://pixelart.studio/games/lightning-herder

local pal = {
  heartRed = "#ff4f79",
  heartShine = "#ffc2d1",
  slateDark = "#12172e",
}

local rows = {
  ".##.##.",
  "#ss####",
  "#######",
  ".#####.",
  "..###..",
  "...#...",
}

local full = { ["#"] = pal.heartRed, s = pal.heartShine }
local spent = { ["#"] = pal.slateDark, s = pal.slateDark }

local function heart_icon(x, y, filled)
  gfx.draw(gfx.art(rows, filled and full or spent), x, y)
end

return heart_icon
