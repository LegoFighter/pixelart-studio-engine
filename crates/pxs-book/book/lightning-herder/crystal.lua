-- Crystal
-- Shows: a golden crystal to pick up, 9 x 9: a faceted gem with a white core line and a dark tip.
-- How: ASCII art: a diamond outline in pale gold, a brass body, a white vertical highlight through the middle,
--   the lower facet darker. Drawn with a dark 1 px outline; the game lets it bob by a pixel.
-- Subjects: pickup, gem
-- Techniques: ascii art, outline, facet highlight
-- Parameters: crystal(x, y, opts): the top left corner; opts go to gfx.draw (tint, alpha; outline = false takes
--   the outline off).
-- From: Lightning Herder, https://pixelart.studio/games/lightning-herder

local colours = {
  W = "#ffffff", -- arcWhite
  Y = "#ffe169", -- warnGold
  A = "#fff0a6", -- brassShine
  a = "#f5c249", -- brassBright
  G = "#c28425", -- brassMid
  g = "#704914", -- brassDark
}

local rows = {
  "....W....",
  "...YAY...",
  "..YaAAY..",
  ".YaaWaaY.",
  ".YaAWaaY.",
  ".YaaWaaY.",
  "..YaGaY..",
  "...GgG...",
  "....g....",
}

-- the game draws it with a 1 px outline in this colour
local outline = "#090b18" -- ink

local function crystal(x, y, opts)
  local look = { outline = outline } -- opts.outline = false leaves it off
  for k, v in pairs(opts or {}) do look[k] = v end
  gfx.draw(gfx.art(rows, colours), x, y, look)
end

return crystal
