-- Granite cairn
-- Shows: a low granite boulder, 18 x 12, lit from above, with a patch of moss on the left and heather on the
--   right.
-- How: ASCII art: a dark rim, slate in three tones with the lightest cap on top, a dark foot line; two small
--   patches of another material break the stone.
-- Subjects: stone, prop, plant
-- Techniques: ascii art, top light, outline
-- Parameters: granite_cairn(x, y, opts): the top left corner; opts go to gfx.draw (tint, alpha; outline = false
--   takes the outline off).
-- From: Lightning Herder, https://pixelart.studio/games/lightning-herder

local colours = {
  x = "#12172e", -- slateDark
  S = "#3f4e7d", -- slateLight
  R = "#5c6ea3", -- slateRim
  X = "#252f54", -- slateMid
  M = "#285866", -- mossMid
  J = "#7d3d91", -- heatherMid
  E = "#3d7a85", -- mossLight
  B = "#b85ed1", -- heatherBright
}

local rows = {
  "......xxxxxx......",
  "....xxSSRRSSxx....",
  "...xSSRRRRRRSSx...",
  "..xXXSSRRRRSSXXx..",
  ".xXXXSSSRRSSSXXXx.",
  ".xXXXXSSSSSSXXXXx.",
  "xXMMXXXXXXXXXXJXXx",
  "xXEMMXXXXXXXXJBJXx",
  "xXXMXXXXXXXXXJJXXx",
  "xXXXXXXXXXXXXXXXXx",
  "xXxxxxxxxxxxxxxxXx",
  ".xxxxxxxxxxxxxxxx.",
}

-- the game draws it with a 1 px outline in this colour
local outline = "#090b18" -- ink

local function granite_cairn(x, y, opts)
  local look = { outline = outline } -- opts.outline = false leaves it off
  for k, v in pairs(opts or {}) do look[k] = v end
  gfx.draw(gfx.art(rows, colours), x, y, look)
end

return granite_cairn
