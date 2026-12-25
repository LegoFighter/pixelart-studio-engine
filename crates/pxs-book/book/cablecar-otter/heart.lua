-- Heart
-- Shows: a heart of 7 x 6 pixels for a row of lives on the HUD: red with a lighter corner when full, slate grey
--   when spent, both in an ink outline.
-- How: ASCII art in two frames of the same outline; only the filling changes, so a life that goes does not make
--   the row jump.
-- Subjects: hud, icon
-- Techniques: ascii art, state frames, built-in outline
-- Parameters: heart(x, y, frame, opts): the top left corner; frame is "full" or "empty"; opts go to gfx.draw. A
--   row of lives: heart(6 + i * 9, 5, i < lives and "full" or "empty") for i = 0, 1, 2.
-- From: Cablecar Otter, https://pixelart.studio/games/cablecar-otter

local pal = {
  ink = "#0c1724",
  slateLight = "#40658a",
  redBright = "#f0323c",
  redHot = "#ff786b",
}

local colours = {
  k = pal.ink,
  h = pal.redHot,
  r = pal.redBright,
  s = pal.slateLight,
}

local frames = {
  full = {
    ".kk.kk.",
    "khhkrkk",
    "khrrrrk",
    ".krrrk.",
    "..krk..",
    "...k...",
  },
  empty = {
    ".kk.kk.",
    "ksskssk",
    "ksssssk",
    ".ksssk.",
    "..ksk..",
    "...k...",
  },
}

local function heart(x, y, frame, opts)
  gfx.draw(gfx.art(frames[frame] or frames.full, colours), x, y, opts)
end

return heart
