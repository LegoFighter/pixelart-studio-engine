-- Snowball
-- Shows: a snowball, 7 x 7: white on top, pale and shaded towards the lower right, in an ink outline.
-- How: ASCII art: a circle of five rows with the light in the upper left; two tones of shade step down to the
--   lower right in a diagonal, which makes the flat disc a ball.
-- Subjects: snow, prop
-- Techniques: ascii art, diagonal shading, built-in outline
-- Parameters: snowball(x, y, opts): the top left corner; opts go to gfx.draw (alpha, scale, angle).
-- From: Cablecar Otter, https://pixelart.studio/games/cablecar-otter

local pal = {
  ink = "#0c1724",
  snowPure = "#ffffff",
  snowLight = "#cde7fa",
  snowShade = "#86b5de",
}

local colours = {
  k = pal.ink,
  w = pal.snowPure,
  c = pal.snowLight,
  s = pal.snowShade,
}

local rows = {
  "..kkk..",
  ".kwwwk.",
  "kwwwwwk",
  "kwwccck",
  "kwccssk",
  ".ksssk.",
  "..kkk..",
}

local function snowball(x, y, opts)
  gfx.draw(gfx.art(rows, colours), x, y, opts)
end

return snowball
