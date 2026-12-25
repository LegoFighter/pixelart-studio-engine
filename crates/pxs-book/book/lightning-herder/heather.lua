-- Heather
-- Shows: a tuft of heather, 10 x 6, in three frames bending to the right in the wind: purple blooms over moss.
-- How: ASCII art: the top rows shift a pixel to the right from frame to frame while the foot stays, so the tuft
--   sways; blooms from dark to bright purple with a pale tip, moss green below.
-- Subjects: plant, ground
-- Techniques: ascii art, sway frames, wind
-- Parameters: heather(x, y, frame, opts): the top left corner; frame is "sway0", "sway1" or "sway2" (another
--   word: "sway0"); opts go to gfx.draw.
-- From: Lightning Herder, https://pixelart.studio/games/lightning-herder

local colours = {
  L = "#e69cf5", -- heatherBloom
  B = "#b85ed1", -- heatherBright
  j = "#4e285c", -- heatherDark
  J = "#7d3d91", -- heatherMid
  E = "#3d7a85", -- mossLight
  M = "#285866", -- mossMid
}

local frames = {
  sway0 = {
    "...L...B..",
    "..jBL.jBL.",
    ".jJBBjJBB.",
    "..jJJjJJj.",
    "..EMMjMME.",
    "...MMMMM..",
  },
  sway1 = {
    "....L...B.",
    "...jBL.jBL",
    "..jJBBjJBB",
    "..jJJjJJj.",
    "..EMMjMME.",
    "...MMMMM..",
  },
  sway2 = {
    ".....L..LB",
    "....jBLjBB",
    "...jJBBJBB",
    "..jJJjJJj.",
    "..EMMjMME.",
    "...MMMMM..",
  },
}

local function heather(x, y, frame, opts)
  gfx.draw(gfx.art(frames[frame] or frames.sway0, colours), x, y, opts)
end

return heather
