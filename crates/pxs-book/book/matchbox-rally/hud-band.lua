-- Rubber band icon
-- Shows: a rubber band icon for a HUD, 9 x 7: an amber loop with a gold shine on top and a dark underside,
--   outlined in ink.
-- How: ASCII art: a ring two pixels thick, the upper arc in the light tone and the lower in the dark one, an ink
--   line inside and outside, the middle pixel left see-through so the HUD shows through the loop.
-- Subjects: hud, icon, rope
-- Techniques: ascii art, outline, two-tone ring
-- Parameters: hud_band(x, y, opts): the top left corner; opts go to gfx.draw (tint to grey it out while it
--   reloads, alpha).
-- From: Matchbox Rally, https://pixelart.studio/games/matchbox-rally

local colours = {
  k = "#160a07", -- ink
  a = "#db7d23", -- bandAmber
  f = "#ffbf3d", -- bandGold
  u = "#8f4614", -- bandDark
}

local rows = {
  "..kkkkk..",
  ".kafffak.",
  "kafkkkfak",
  "kauk.kuak",
  "kafkkkfak",
  ".kauuuak.",
  "..kkkkk..",
}

local function hud_band(x, y, opts)
  gfx.draw(gfx.art(rows, colours), x, y, opts)
end

return hud_band
