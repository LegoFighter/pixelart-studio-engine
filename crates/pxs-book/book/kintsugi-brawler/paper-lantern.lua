-- Red paper lantern that sways in the wind
-- Shows: a round red paper lantern as it hangs over a village street or under a roof: a brown cord, a dark cap with a
--   gold band, a body that is crimson at the edge and pale yellow in the middle where the flame is, two darker ribs
--   of the paper, a gold tassel; round it a warm halo. It swings slowly and its light breathes.
-- How: nested rects, 9, 7, 5 and 3 pixels wide, each lighter than the one round it: that alone makes paper lit from
--   within. The ribs are see-through dark lines over all of them. Two halos lie behind: a wide gold one whose power
--   is a quick small sine, and a tight red one. The swing is one slow sine rounded to whole pixels, so the lantern
--   moves in steps of a pixel as pixel art does; the cord's upper end stays, and the tassel hangs a little further
--   out. Give every lantern of a row its own phase, or they swing like soldiers.
-- Subjects: light, prop, paper
-- Techniques: nested rects, glow, breathing light, sway, phase, alpha, chinese lantern, japanese lantern
-- Parameters: paper_lantern(x, y, time, phase): where the middle of its body hangs at rest; time in seconds; phase in
--   radians, another for each lantern. Its cord comes down from CEILING, y = 11.
-- From: Kintsugi Brawler, https://pixelart.studio/games/kintsugi-brawler

local pal = {
  lacquerDark = "#1c1310",
  cedar = "#472c22",
  crimson = "#a82438",
  crimsonBright = "#d63648",
  crimsonGlow = "#f05e54",
  paperWarm = "#f48766",
  gold = "#e89b24",
  goldBright = "#ffc93c",
  goldHot = "#fff3a6",
}

local RIB = "#781828a0" -- a dark red one can see through
local CEILING = 11

local function round(v)
  return math.floor(v + 0.5)
end

local function paper_lantern(x, y, time, phase)
  x, y = round(x), round(y)
  local sway = round(math.sin(time * 2.1 + phase) * 1.4)
  local lx = x + sway

  gfx.line(x, CEILING, lx, y - 5, pal.cedar)
  gfx.glow(lx, y + 1, 20, pal.gold, 0.22 + math.sin(time * 5.2 + phase) * 0.04)
  gfx.glow(lx, y + 1, 11, pal.crimsonGlow, 0.24)

  -- the cap
  gfx.rect(lx - 3, y - 5, 7, 2, pal.lacquerDark)
  gfx.rect(lx - 2, y - 4, 5, 1, pal.gold)
  -- the paper, from the edge to the flame
  gfx.rect(lx - 4, y - 3, 9, 8, pal.crimson)
  gfx.rect(lx - 3, y - 2, 7, 6, pal.crimsonBright)
  gfx.rect(lx - 2, y - 1, 5, 4, pal.paperWarm)
  gfx.rect(lx - 1, y, 3, 2, pal.goldHot)
  gfx.rect(lx - 4, y - 1, 9, 1, RIB)
  gfx.rect(lx - 4, y + 2, 9, 1, RIB)
  -- the base and the tassel
  gfx.rect(lx - 3, y + 5, 7, 2, pal.lacquerDark)
  gfx.rect(lx - 2, y + 5, 5, 1, pal.gold)
  gfx.line(lx, y + 7, lx + round(sway * 0.6), y + 11, pal.goldBright)
end

return paper_lantern
