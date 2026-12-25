-- Icicle
-- Shows: a hanging icicle, 10 x 15, that tapers to a point: white on its left edge, then pale and mid cyan, deep
--   blue on the right, in an ink outline.
-- How: ASCII art: the same four tones run down the whole length as stripes, lightest left, so the taper alone
--   gives the shape and the stripes read as glassy ice. A flat ink line on top is where it hangs from.
-- Subjects: ice, prop
-- Techniques: ascii art, vertical stripes, taper, built-in outline
-- Parameters: icicle(x, y, opts): the top left corner, where it hangs from; opts go to gfx.draw (alpha, tint,
--   flipy).
-- From: Cablecar Otter, https://pixelart.studio/games/cablecar-otter

local pal = {
  ink = "#0c1724",
  snowPure = "#ffffff",
  iceBright = "#8cf5ff",
  iceCyan = "#35d4f2",
  iceDeep = "#177ea8",
}

local colours = {
  k = pal.ink,
  w = pal.snowPure,
  i = pal.iceBright,
  a = pal.iceCyan,
  d = pal.iceDeep,
}

local rows = {
  "kkkkkkkkkk",
  "kwwiiiaadk",
  "kwiiiiaadk",
  ".kwiiaadk.",
  ".kwiiaadk.",
  "..kwiaadk.",
  "..kwiadk..",
  "..kwiadk..",
  "...kiadk..",
  "...kiadk..",
  "...kiadk..",
  "....kadk..",
  "....kadk..",
  "....kdk...",
  ".....kk...",
  "..........",
}

local function icicle(x, y, opts)
  gfx.draw(gfx.art(rows, colours), x, y, opts)
end

return icicle
