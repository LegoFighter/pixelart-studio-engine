-- Bell
-- Shows: a small brass bell to collect, 9 x 9, with a pale shine on its left shoulder and a darker rim.
-- How: ASCII art with an ink outline drawn into the rows: a dome in bright gold, three pixels of pale gold as the
--   shine, a band of darker gold above the mouth, the clapper as two pixels below. The game lets it bob by a
--   pixel.
-- Subjects: pickup, metal
-- Techniques: ascii art, built-in outline, metal shine
-- Parameters: bell(x, y, opts): the top left corner; opts go to gfx.draw (tint, alpha, scale).
-- From: Cablecar Otter, https://pixelart.studio/games/cablecar-otter

local pal = {
  ink = "#0c1724",
  goldMid = "#de8c1d",
  goldBright = "#ffd447",
  goldPale = "#fff6bd",
}

local colours = {
  k = pal.ink,
  y = pal.goldBright,
  g = pal.goldPale,
  o = pal.goldMid,
}

local rows = {
  "...kkk...",
  "..kygyk..",
  ".kygggyk.",
  ".kygygyk.",
  "kyyyyyyyk",
  "kyyoooyyk",
  "kkoooookk",
  "...kyk...",
  "....k....",
}

local function bell(x, y, opts)
  gfx.draw(gfx.art(rows, colours), x, y, opts)
end

return bell
