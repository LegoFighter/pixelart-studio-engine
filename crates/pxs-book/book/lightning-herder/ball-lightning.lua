-- Ball lightning
-- Shows: a crackling ball of lightning, 11 x 10, in two frames: a white core, lavender arcs and coral sparks that
--   jump.
-- How: ASCII art in two frames that share the core and move every spark, shown in turn a few times a second;
--   loose single pixels round the core read as crackle. No outline: it is light.
-- Subjects: lightning, light, effect, creature
-- Techniques: ascii art, two-frame flicker, loose pixels
-- Parameters: ball_lightning(x, y, frame, opts): the top left corner; frame is "a" or "b" (swapped every few
--   frames it crackles; another word: "a"); opts go to gfx.draw (alpha, tint).
-- From: Lightning Herder, https://pixelart.studio/games/lightning-herder

local colours = {
  l = "#c88aff", -- arcBright
  K = "#ff477e", -- warnCoral
  W = "#ffffff", -- arcWhite
}

local frames = {
  a = {
    "....l......",
    "..K.l.K....",
    "...lWl...K.",
    ".KlWWWl....",
    "..WWWWWll..",
    ".lWWWWW.K..",
    "..lWWWll...",
    "...lWl..K..",
    ".K..l.K....",
    "......l....",
  },
  b = {
    "......K....",
    "...l.K.l...",
    ".K..lWl....",
    "...lWWWlK..",
    ".llWWWWW...",
    "..K.WWWWWl.",
    "...llWWWl..",
    ".K...lWl...",
    "....K.l..K.",
    "....l......",
  },
}

local function ball_lightning(x, y, frame, opts)
  gfx.draw(gfx.art(frames[frame] or frames.a, colours), x, y, opts)
end

return ball_lightning
