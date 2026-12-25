-- Skier
-- Shows: a skier waiting for rescue, 12 x 15, seen from the front in a teal jacket and an amber cap, on short
--   skis: two frames, arms out and arms up.
-- How: ASCII art with an ink outline drawn into the rows. Only the arms change between the two frames, shown in
--   turn a few times a second, which reads as waving. Loud colours on a snow scene (teal, amber, a red band) make
--   the figure easy to find.
-- Subjects: character
-- Techniques: ascii art, two-frame animation, built-in outline, signal colours
-- Parameters: skier(x, y, frame, opts): the top left corner; frame is "a" (arms out) or "b" (arms up); opts go to
--   gfx.draw (flip, tint, alpha).
-- From: Cablecar Otter, https://pixelart.studio/games/cablecar-otter

local pal = {
  ink = "#0c1724",
  slateDeep = "#142638",
  steelBright = "#bcd6eb",
  redBright = "#f0323c",
  goldBright = "#ffd447",
  furBelly = "#e8c8a2",
  tealDark = "#0b6e68",
  tealBright = "#1cd9be",
  amberBright = "#ff9524",
}

local colours = {
  k = pal.ink,
  a = pal.amberBright,
  r = pal.redBright,
  c = pal.furBelly,
  b = pal.slateDeep,
  t = pal.tealBright,
  d = pal.tealDark,
  y = pal.goldBright,
  s = pal.steelBright,
}

local frames = {
  a = {
    "....kkkk....",
    "...kaaaak...",
    "..krrrrrrk..",
    "..kcbbbbck..",
    "kk.kcccck.kk",
    "ktkttttttktk",
    ".kttttttttk.",
    "..ktddddtk..",
    "..ktyyyytk..",
    "..kttttttk..",
    "..kbbkkbbk..",
    "..kbb..bbk..",
    ".kbbk..kbbk.",
    "kssskkkksssk",
    ".kkkkkkkkkk.",
  },
  b = {
    "kk..kkkk..kk",
    "ktkkaaaakktk",
    ".ktkrrrrktk.",
    "..kcbbbbck..",
    "..kkcccckk..",
    "..kttttttk..",
    "..ktddddtk..",
    "..ktyyyytk..",
    "..kttttttk..",
    "..kddddddk..",
    "..kbbkkbbk..",
    "..kbb..bbk..",
    ".kbbk..kbbk.",
    "kssskkkksssk",
    ".kkkkkkkkkk.",
  },
}

local function skier(x, y, frame, opts)
  gfx.draw(gfx.art(frames[frame] or frames.a, colours), x, y, opts)
end

return skier
