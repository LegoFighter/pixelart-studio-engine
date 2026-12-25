-- Copper rod
-- Shows: a telescoping copper lightning rod on a brass foot, 8 x 15, in five states: short, half out, full, live
--   with a violet-white crown, and overheated in amber and coral.
-- How: ASCII art in the same 8 x 15 box, so a state swaps for another in place: the rod grows upwards frame by
--   frame; copper and brass in dark, mid, bright and shine; teal insulator rings that turn cyan when live. Drawn
--   with a dark 1 px outline.
-- Subjects: machine, metal, prop
-- Techniques: ascii art, state frames, outline, metal shading
-- Parameters: copper_rod(x, y, frame, opts): the top left corner; frame is "short", "mid", "full", "live" or
--   "hot" (another word: the first); opts go to gfx.draw (tint, alpha; outline = false takes the outline off).
-- From: Lightning Herder, https://pixelart.studio/games/lightning-herder

local colours = {
  a = "#f5c249", -- brassBright
  A = "#fff0a6", -- brassShine
  g = "#704914", -- brassDark
  P = "#ffc980", -- copperShine
  p = "#e88b48", -- copperBright
  G = "#c28425", -- brassMid
  i = "#246670", -- ceramicDark
  I = "#3da9b5", -- ceramicMid
  c = "#5e2d16", -- copperDark
  C = "#b55d2e", -- copperMid
  x = "#12172e", -- slateDark
  X = "#252f54", -- slateMid
  W = "#ffffff", -- arcWhite
  l = "#c88aff", -- arcBright
  v = "#5a28b8", -- arcDeep
  q = "#45f0ff", -- cyanGlow
  Q = "#b8fbff", -- cyanBright
  O = "#ff9e3d", -- warnAmber
  Y = "#ffe169", -- warnGold
  K = "#ff477e", -- warnCoral
  D = "#8f1d4c", -- warnDark
}

local frames = {
  short = {
    "........",
    "........",
    "........",
    "........",
    "........",
    "........",
    "........",
    "........",
    "...aA...",
    "..gPpG..",
    "..iIIi..",
    "..cCPc..",
    ".gGaaGg.",
    ".ccCCcc.",
    "..xXXx..",
  },
  mid = {
    "........",
    "........",
    "........",
    "........",
    "...aA...",
    "..gPpG..",
    "...iI...",
    "...Cp...",
    "..iIIi..",
    "...Cp...",
    "..cCPc..",
    "..cCPc..",
    ".gGaaGg.",
    ".ccCCcc.",
    "..xXXx..",
  },
  full = {
    "...AW...",
    "..aPPA..",
    "...gG...",
    "..iIIi..",
    "...Cp...",
    "...Cp...",
    "..iIIi..",
    "..cCPc..",
    "...Cp...",
    "..cCPc..",
    "..cCPc..",
    ".gcCPcg.",
    ".gGaaGg.",
    ".ccCCcc.",
    "..xXXx..",
  },
  live = {
    "..lWWl..",
    ".lWWWWl.",
    "..vllv..",
    "..qQQq..",
    "...pW...",
    "...pW...",
    "..qQQq..",
    "..CPWP..",
    "...pW...",
    "..cCPc..",
    "..cCPc..",
    ".gcCPcg.",
    ".gGaaGg.",
    ".ccCCcc.",
    "..xXXx..",
  },
  hot = {
    "..OYYO..",
    ".KYYYYK.",
    "..DKKD..",
    "..OYYO..",
    "...pO...",
    "...pK...",
    "..OYYO..",
    "..CPOP..",
    "...pK...",
    "..cCPc..",
    "..cCPc..",
    ".gcCPcg.",
    ".gGaaGg.",
    ".ccCCcc.",
    "..xXXx..",
  },
}

-- the game draws it with a 1 px outline in this colour
local outline = "#090b18" -- ink

local function copper_rod(x, y, frame, opts)
  local look = { outline = outline } -- opts.outline = false leaves it off
  for k, v in pairs(opts or {}) do look[k] = v end
  gfx.draw(gfx.art(frames[frame] or frames.short, colours), x, y, look)
end

return copper_rod
