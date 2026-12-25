-- Tesla tower
-- Shows: a brass Tesla battery tower, 18 x 26: a domed coil head, copper bands, a dark glass core in a brass
--   frame, a stone plinth.
-- How: ASCII art, mirrored left to right by hand: brass in four tones with the shine in the middle of each ring,
--   copper bands as breaks, a glass core left dark to be filled by code (a charge bar, a glow), slate stone with
--   a pale rim. Drawn with a dark 1 px outline.
-- Subjects: machine, metal, building
-- Techniques: ascii art, symmetry, outline, metal shading
-- Parameters: tesla_tower(x, y, opts): the top left corner; opts go to gfx.draw (tint, alpha; outline = false
--   takes the outline off). The glass core is the 6 x 8 pixels from (x + 6, y + 10).
-- From: Lightning Herder, https://pixelart.studio/games/lightning-herder

local colours = {
  g = "#704914", -- brassDark
  A = "#fff0a6", -- brassShine
  a = "#f5c249", -- brassBright
  G = "#c28425", -- brassMid
  c = "#5e2d16", -- copperDark
  C = "#b55d2e", -- copperMid
  p = "#e88b48", -- copperBright
  P = "#ffc980", -- copperShine
  N = "#192647", -- glassDark
  x = "#12172e", -- slateDark
  X = "#252f54", -- slateMid
  S = "#3f4e7d", -- slateLight
  R = "#5c6ea3", -- slateRim
}

local rows = {
  ".......gAAg.......",
  ".....ggAAAagg.....",
  "....gGaAAAAaGg....",
  ".....ggaaaaGg.....",
  ".......gGGg.......",
  ".....gGaAAaGg.....",
  "....cCCpPPpCCc....",
  ".....ggGGGGgg.....",
  "....cCCpPPpCCc....",
  ".....gGaAAaGg.....",
  "....gGNNNNNNGg....",
  "....gGNNNNNNGg....",
  "....gGNNNNNNGg....",
  "....gGNNNNNNGg....",
  "....gGNNNNNNGg....",
  "....gGNNNNNNGg....",
  "....gGNNNNNNGg....",
  "....gGNNNNNNGg....",
  "...ggGaAAAAaGgg...",
  "..cCCpPPPPPpCCCc..",
  "..gGgaaaaaaaagGg..",
  ".xXXgGGGGGGGGgXXx.",
  ".xXSRRRRRRRRRRSXx.",
  "xXSSXXXXXXXXXXSSXx",
  "xXXXXXXXXXXXXXXXXx",
  ".xxxxxxxxxxxxxxxx.",
}

-- the game draws it with a 1 px outline in this colour
local outline = "#090b18" -- ink

local function tesla_tower(x, y, opts)
  local look = { outline = outline } -- opts.outline = false leaves it off
  for k, v in pairs(opts or {}) do look[k] = v end
  gfx.draw(gfx.art(rows, colours), x, y, look)
end

return tesla_tower
