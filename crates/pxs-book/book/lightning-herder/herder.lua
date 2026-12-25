-- Herder
-- Shows: a small storm herder in a saffron coat and a dark hat with a brass badge, 12 x 16, facing right:
--   standing, three run frames, planting a rod, dashing with cyan sparks behind, and struck white by lightning.
-- How: ASCII art, one character a pixel: a coat in three tones with a highlight column on the lit side, a red
--   scarf as the one hot accent, dark boots with one lit pixel each; the run moves the legs and lifts the body by
--   a row; the struck frame is the same outline in white and violet. Drawn with a dark 1 px outline.
-- Subjects: character
-- Techniques: ascii art, animation frames, outline, three-tone shading
-- Parameters: herder(x, y, frame, opts): the top left corner; frame is "idle", "run1", "run2", "run3", "plant",
--   "dash" or "zap" (another word: "idle"); opts go to gfx.draw (flip = true faces left, tint, alpha; outline =
--   false takes the outline off, a colour changes it: the game outlines the dash in cyan).
-- From: Lightning Herder, https://pixelart.studio/games/lightning-herder

local colours = {
  h = "#1c2440", -- hatDark
  H = "#344470", -- hatMid
  a = "#f5c249", -- brassBright
  A = "#fff0a6", -- brassShine
  s = "#ffd2b3", -- skin
  n = "#d49879", -- skinShade
  C = "#b55d2e", -- copperMid
  r = "#ff477e", -- scarf
  d = "#8f420e", -- coatDark
  b = "#ffb732", -- coatBright
  y = "#ffe680", -- coatHighlight
  c = "#5e2d16", -- copperDark
  m = "#e07b16", -- coatMid
  t = "#181d33", -- bootDark
  T = "#4d5e8c", -- bootHighlight
  P = "#ffc980", -- copperShine
  p = "#e88b48", -- copperBright
  q = "#45f0ff", -- cyanGlow
  Q = "#b8fbff", -- cyanBright
  l = "#c88aff", -- arcBright
  W = "#ffffff", -- arcWhite
}

local frames = {
  idle = {
    "....hhhh....",
    "..hhHHHahh..",
    ".hHHHHHAAHh.",
    "..hhsnnshh..",
    "...Crssrr...",
    "..Cdbbbbyr..",
    ".Ccdmbbbyd..",
    ".ccdmbbmmd..",
    "..cdmmmmmd..",
    "..cdmbbmmd..",
    "..ddbbbbdd..",
    "...ddmmdd...",
    "...tT..tT...",
    "...tt..tt...",
    "..ttt..ttt..",
    "............",
  },
  run1 = {
    "....hhhh....",
    "..hhHHHahh..",
    ".hHHHHHAAHh.",
    "..hhsnnshh..",
    "..Crssrrr...",
    ".CCdbbbbyrr.",
    ".ccdmbbbyd..",
    "..cdmbbmmd..",
    "..cdmmmmmd..",
    "...dmbbmmd..",
    "..ddbbbbdd..",
    "..tTddmmd...",
    ".ttt...tT...",
    ".......ttt..",
    "............",
    "............",
  },
  run2 = {
    "............",
    "....hhhh....",
    "..hhHHHahh..",
    ".hHHHHHAAHh.",
    "..hhsnnshh..",
    "...Crssrr...",
    "..Cdbbbbyrr.",
    ".Ccdmbbbyd..",
    ".ccdmbbmmd..",
    "..cdmmmmmd..",
    "..ddbbbbdd..",
    "...tT..tT...",
    "...tt..tt...",
    "....tt..tt..",
    "............",
    "............",
  },
  run3 = {
    "....hhhh....",
    "..hhHHHahh..",
    ".hHHHHHAAHh.",
    "..hhsnnshh..",
    "..Crssrrr...",
    ".CCdbbbbyrr.",
    ".ccdmbbbyd..",
    "..cdmbbmmd..",
    "..cdmmmmmd..",
    "...dmbbmmd..",
    "..ddbbbbdd..",
    "...dmmddtT..",
    "...tT...ttt.",
    "..ttt.......",
    "............",
    "............",
  },
  plant = {
    "............",
    "....hhhh....",
    "..hhHHHahh..",
    ".hHHHHHAAHh.",
    "..hhsnnshh..",
    "...Crssrr...",
    "..Cdbbbbyra.",
    "..cdmbbbyaA.",
    "..cdmmmmmdP.",
    "..ddbbbbddp.",
    "...ddmmdd.C.",
    "..tT...tT.c.",
    ".ttt...ttt..",
    "............",
    "............",
    "............",
  },
  dash = {
    "............",
    ".....hhhh...",
    "...hhHHHahh.",
    "..hHHHHHAAHh",
    "...hhsnnshh.",
    ".rrrCrssrr..",
    "qQrrdbbbby..",
    "..qcdmbbbyd.",
    "...cdmmmmmd.",
    "..qddbbbbdd.",
    ".qTtdmmddtT.",
    "..tt....ttt.",
    "............",
    "............",
    "............",
    "............",
  },
  zap = {
    "..l.hhhh.l..",
    ".WhhWWWWhhW.",
    "..hWWllWWh..",
    ".l.hWWWWWh..",
    "...WllllW.W.",
    ".W.WllWWlW..",
    "..lWWllWWl..",
    ".W.WllllW.l.",
    "..lWWllWW...",
    "...WllllW.W.",
    "..l.W..W....",
    ".W.WW..WW.l.",
    "...W....W...",
    "............",
    "............",
    "............",
  },
}

-- the game draws it with a 1 px outline in this colour
local outline = "#090b18" -- ink

local function herder(x, y, frame, opts)
  local look = { outline = outline } -- opts.outline = false leaves it off
  for k, v in pairs(opts or {}) do look[k] = v end
  gfx.draw(gfx.art(frames[frame] or frames.idle, colours), x, y, look)
end

return herder
