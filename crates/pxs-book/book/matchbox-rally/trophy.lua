-- Trophy
-- Shows: a golden trophy cup, 15 x 15, with two handles on a dark plinth, for a victory banner.
-- How: ASCII art: the cup shaded in vertical bands from gold through bright gold and a near-white shine to dark
--   brass on the right, so it looks round and polished; the handles are ink loops with one gold pixel; a stem, a
--   foot and a plinth in a duller brass.
-- Subjects: gem, metal, icon
-- Techniques: ascii art, vertical band shading, outline
-- Parameters: trophy(x, y, opts): the top left corner; opts go to gfx.draw (scale = 2 for a banner, tint, alpha).
-- From: Matchbox Rally, https://pixelart.studio/games/matchbox-rally

local colours = {
  k = "#160a07", -- ink
  g = "#f5c445", -- brassGold
  y = "#ffeb82", -- brassBright
  w = "#fffce6", -- brassSpec
  d = "#94611d", -- brassDark
  m = "#cf932b", -- brassMid
}

local rows = {
  "...kkkkkkkkk...",
  ".kkggyyyywggkk.",
  "kgykgyyywwggkgk",
  "kgkkgyyywwggkdk",
  "kdkkgyyyggddkdk",
  ".kkkgyygggddkk.",
  "...kggggggdk...",
  "....kggdddk....",
  ".....kggdk.....",
  ".....kgddk.....",
  "....kgyggdk....",
  "...kgyyggddk...",
  "..kkkkkkkkkkk..",
  "..kddmmmmmddk..",
  "..kkkkkkkkkkk..",
}

local function trophy(x, y, opts)
  gfx.draw(gfx.art(rows, colours), x, y, opts)
end

return trophy
