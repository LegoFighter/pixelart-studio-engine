-- Wood shaving
-- Shows: a curled wood shaving lying on a work bench, in two shapes: a larger curl of 11 x 8 and a smaller of 9 x
--   7.
-- How: ASCII art: a ribbon two pixels wide curling round a hole, sunlit oak on the outside of the curl and darker
--   oak inside; the outline is a warm seam brown instead of ink, so the shaving stays part of the ground and does
--   not read as something to collect.
-- Subjects: prop, wood, ground
-- Techniques: ascii art, soft outline, variants
-- Parameters: shaving(x, y, frame, opts): the top left corner; frame is "a" (the larger curl) or "b"; opts go to
--   gfx.draw (flip and flipy give four more shapes).
-- From: Matchbox Rally, https://pixelart.studio/games/matchbox-rally

local colours = {
  z = "#4f2d1d", -- oakSeam
  s = "#deb076", -- oakSun
  l = "#cc965e", -- oakLight
  o = "#9c663f", -- oakMid
}

local frames = {
  a = {
    "...zzzz....",
    "..zssllz...",
    ".zslzzslz..",
    "zslz..zslz.",
    "zlo..zzllz.",
    ".zlzzoolz..",
    "..zoolzz...",
    "...zzz.....",
  },
  b = {
    "..zzzz...",
    ".zssllz..",
    "zsz..zlz.",
    "zlz.zzoz.",
    ".zlzoolz.",
    "..zoozz..",
    "...zzz...",
  },
}

local function shaving(x, y, frame, opts)
  gfx.draw(gfx.art(frames[frame] or frames.a, colours), x, y, opts)
end

return shaving
