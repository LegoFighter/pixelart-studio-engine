-- Thundercloud
-- Shows: a thundercloud, 44 x 19: a wide flat storm cloud in three blues with a violet belly and two pale
--   flashes inside.
-- How: ASCII art: an outline of the darkest blue, billows shaded by bands of dark, mid and light that follow the
--   outline, the underside in violet as if lit from below.
-- Subjects: cloud, weather, sky
-- Techniques: ascii art, banded shading, underlight
-- Parameters: thundercloud(x, y, opts): the top left corner; opts go to gfx.draw (tint for a flash, alpha, flip).
-- From: Lightning Herder, https://pixelart.studio/games/lightning-herder

local colours = {
  u = "#151934", -- cloudVoid
  U = "#242c54", -- cloudDark
  z = "#3a457a", -- cloudMid
  Z = "#5c68a6", -- cloudLight
  f = "#6d4cc4", -- cloudBelly
  F = "#d9b3ff", -- cloudFlash
}

local rows = {
  "................uuuuuuuu....................",
  ".............uuuUUzzzzZZuuu.................",
  "...........uuUUzzzZZZZZZZZzuu...............",
  "........uuuUzzzZZZZZZZZZZZZZzuuu............",
  "......uuUUzzZZZzzzZZZZZZZZZZZZzzuu..........",
  "....uuUzzZZZZzzUUzzZZZZZZZzzzZZZzzuu........",
  "...uUzzZZZzzUUUzzZZZZZZZZZzzUUzzZZzzu.......",
  "..uUzzZZzzUUzzzZZZZZZZZZZZZZZzzUUzzZzu......",
  ".uUzzZzzUUzzZZZZZZZzzzzzzZZZZZZzUUzzZzu.....",
  "uUzzzzUUzzZZZZzzzzzUUUUUUzzzZZZZzUUzzzUu....",
  "uUUzzUUUzzzzzUUUUUUzzzzzzUUUUzzzzUUUzzUuu...",
  "uUUUUUUUzzUUUUzzzzzUUUUUUzzzzUUUUUUUUUUUu...",
  ".uUUUUUUUUUUUUffUUUUffffUUUUffUUUUUUUUUUu...",
  ".uuUUUUUUUffffffUUffffffffUUffffffUUUUuu....",
  "..uuuUUUUffffFffffUUffffFffffUUffffUUuu.....",
  "....uuuuuufffffffffffffffffffffffffuuu......",
  ".......uuuuuuufffffffffffffffffuuuuu........",
  "...........uuuuuuufffffffffuuuuuu...........",
  "................uuuuuuuuuuuuu...............",
}

local function thundercloud(x, y, opts)
  gfx.draw(gfx.art(rows, colours), x, y, opts)
end

return thundercloud
