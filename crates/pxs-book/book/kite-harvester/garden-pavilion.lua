-- Garden pavilion with a tiled roof and red lanterns
-- Shows: a small open wooden house of an East Asian garden or village, 26 x 20, from the front: a red tiled roof in
--   steps with a bright edge and wide eaves that end in points, two posts, a golden lamp and four red paper lanterns
--   under it, a bench, and a green stone base.
-- How: ASCII art, one letter a colour, no outline added: the dark ink stands in the rows. The roof is a pyramid that
--   grows by four pixels a row; it reads as tiles because its slopes carry a light line, the inside is dark red with
--   a few lighter pixels, and below comes one full light row and one full dark one, the eaves and their shadow. The
--   posts are three tones side by side, ink, wood, ink, with a light cap. The space between the posts is left
--   transparent, so the garden shows through; that alone makes it a pavilion and not a house. Fill it with paper
--   white and a grid of brown lines and it is a house in Japan with sliding doors; stretch the middle columns and it
--   is a longer one.
-- Subjects: building, light, wood, prop
-- Techniques: ascii art, stepped roof, palette ramp, transparent opening, silhouette, japanese garden, temple, shrine
-- Parameters: garden_pavilion(x, y, opts): the top left corner; opts is passed on to gfx.draw (flip, scale, alpha).
-- From: Kite Harvester, https://pixelart.studio/games/kite-harvester

local colours = {
  h = "#e67c55", -- roof2
  t = "#b54434", -- roof1
  r = "#782824", -- roof0
  k = "#091114", -- ink
  w = "#3b2319", -- wood0
  c = "#a86f44", -- wood2
  s = "#ff3b65", -- crimson2
  g = "#ffca3a", -- gold2
  y = "#fff6c2", -- gold3
  b = "#6b412a", -- wood1
  d = "#c71d45", -- crimson1
  m = "#1d3b2b", -- wall1
  n = "#2c573c", -- wall2
}

local rows = {
  "............hh..............",
  "..........hhtthh............",
  "........hhtttttthh..........",
  "......hhttrrttrrtthh........",
  "....hhttrrrrrrrrrrtthh......",
  "..kkrttttttttttttttttrkk....",
  "kkrhhtttttttttttttttthhrkk..",
  ".kkrrrrrrrrrrrrrrrrrrrrkk...",
  "...kwwwwwwwwwwwwwwwwwwk.....",
  "....kcck..s.gyg.s..kcck.....",
  "....kbbk.ds.yyy.sd.kbbk.....",
  "....kbbk.ds..g..sd.kbbk.....",
  "....kbbk..d.....d..kbbk.....",
  "....kbbk...........kbbk.....",
  "....kbbk...wwwww...kbbk.....",
  "....kbbk..wcccccw..kbbk.....",
  "...kmmmmmmmmmmmmmmmmmmmk....",
  "..kmnnnnnnnnnnnnnnnnnnnmk...",
  "..kmmmmmmmmmmmmmmmmmmmmmk...",
  "...kkkkkkkkkkkkkkkkkkkkk....",
}

local function garden_pavilion(x, y, opts)
  gfx.draw(gfx.art(rows, colours), x, y, opts)
end

return garden_pavilion
