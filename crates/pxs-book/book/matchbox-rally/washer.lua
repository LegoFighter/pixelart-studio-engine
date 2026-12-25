-- Brass washer
-- Shows: a brass washer to collect, 9 x 9, in two frames: seen flat with a broad shine, and turned to a narrow
--   ring, so it seems to spin.
-- How: ASCII art in two frames of the same height: the second is two pixels narrower, which reads as the ring
--   turning on its upright axis; brass from a near-white glint at the top left to deep brass at the bottom right,
--   the hole see-through, an ink rim outside and inside.
-- Subjects: pickup, metal, gem
-- Techniques: ascii art, two-frame spin, outline, metal shading
-- Parameters: washer(x, y, frame, opts): the top left corner; frame is "a" (flat) or "b" (turned); swap them
--   about six times a second. opts go to gfx.draw.
-- From: Matchbox Rally, https://pixelart.studio/games/matchbox-rally

local colours = {
  k = "#160a07", -- ink
  g = "#f5c445", -- brassGold
  y = "#ffeb82", -- brassBright
  w = "#fffce6", -- brassSpec
  m = "#cf932b", -- brassMid
  d = "#94611d", -- brassDark
  b = "#5e3b12", -- brassDeep
}

local frames = {
  a = {
    "..kkkkk..",
    ".kgyyygk.",
    "kgywkgmgk",
    "kywk.kdgk",
    "kygk.kdgk",
    "kmgk.kdbk",
    "kgmdkmdbk",
    ".kdddbbk.",
    "..kkkkk..",
  },
  b = {
    "...kkk...",
    "..kgygk..",
    ".kgywgmk.",
    ".kyk.kdk.",
    ".kgk.kdk.",
    ".kmk.kbk.",
    ".kmdkdbk.",
    "..kddbk..",
    "...kkk...",
  },
}

local function washer(x, y, frame, opts)
  gfx.draw(gfx.art(frames[frame] or frames.a, colours), x, y, opts)
end

return washer
