-- Checkered flag icon
-- Shows: a checkered flag icon for a HUD, 9 x 7: a cream cloth with a black check pattern on a dark pole, for a
--   lap or checkpoint counter.
-- How: ASCII art: the pole is one ink column down the left side, the cloth five rows of cream with dark squares
--   set in a broken check, closed by ink on the right.
-- Subjects: hud, icon, cloth
-- Techniques: ascii art, check pattern
-- Parameters: hud_flag(x, y, opts): the top left corner; opts go to gfx.draw (tint, alpha, flip).
-- From: Matchbox Rally, https://pixelart.studio/games/matchbox-rally

local colours = {
  k = "#160a07", -- ink
  t = "#faf0d4", -- tapeBright
  e = "#1e1716", -- checkBlack
}

local rows = {
  "ktttttttt",
  "kteeteeek",
  "keeteetek",
  "kteeteeek",
  "ktttttttk",
  "k........",
  "k........",
}

local function hud_flag(x, y, opts)
  gfx.draw(gfx.art(rows, colours), x, y, opts)
end

return hud_flag
