-- Brass screw head
-- Shows: the head of a brass wood screw sunk into a table top, 7 x 7, seen from above, with its slot.
-- How: ASCII art: a round head in brass from bright at the top left to deep at the bottom right, as if lit by a
--   lamp from the top left; the slot is a short ink diagonal with one dark pixel beside it; an ink rim sets it
--   off the wood.
-- Subjects: prop, metal
-- Techniques: ascii art, top-left light, outline
-- Parameters: screw(x, y, opts): the top left corner; opts go to gfx.draw (tint, alpha, flip).
-- From: Matchbox Rally, https://pixelart.studio/games/matchbox-rally

local colours = {
  k = "#160a07", -- ink
  g = "#f5c445", -- brassGold
  y = "#ffeb82", -- brassBright
  d = "#94611d", -- brassDark
  b = "#5e3b12", -- brassDeep
}

local rows = {
  ".kkkkk.",
  "kgyyggk",
  "kykkggk",
  "kgkdkdk",
  "kggkkdk",
  "kdddbbk",
  ".kkkkk.",
}

local function screw(x, y, opts)
  gfx.draw(gfx.art(rows, colours), x, y, opts)
end

return screw
