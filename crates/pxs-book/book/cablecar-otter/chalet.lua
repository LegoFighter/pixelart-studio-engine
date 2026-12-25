-- Chalet
-- Shows: a timber mountain hut, 52 x 34, under a snowed-in red gable roof with a white cross: two lit windows
--   that glow, a door, a flag and a blinking beacon on a pole, and up to three rescued skiers cheering beside it.
-- How: rects from back to front. The walls are one rect with a darker line every fourth row for the logs. The
--   roof is 15 rows, each two pixels wider on both sides than the one above, with an ink pixel at each end as
--   outline; the top rows are snow, the lowest five red. A window is five rects and a small additive glow over
--   them. The beacon's lamp changes colour and gets a halo on the positive half of a sine of time. The skiers are
--   ASCII art in two frames, each waving out of step with the next.
-- Subjects: building, wood, snow, light, character
-- Techniques: rect, stepped roof, glow, blink, ascii art, two-frame animation
-- Parameters: chalet(sx, ground_y, time, saved): the left wall's x and the ground's y on the screen (the hut
--   stands on it, the skiers to its left), the time in seconds and how many skiers were saved (3 are shown at most).
-- From: Cablecar Otter, https://pixelart.studio/games/cablecar-otter

local pal = {
  ink = "#0c1724",
  slateDeep = "#142638",
  steelBright = "#bcd6eb",
  snowPure = "#ffffff",
  snowCream = "#f0f9ff",
  redMid = "#bf1a2b",
  redBright = "#f0323c",
  goldBright = "#ffd447",
  goldPale = "#fff6bd",
  furBelly = "#e8c8a2",
  tealDark = "#0b6e68",
  tealBright = "#1cd9be",
  amberBright = "#ff9524",
  woodDark = "#4d2716",
  woodMid = "#824524",
  woodLight = "#bd743c",
}

local skier_colours = {
  k = pal.ink,
  t = pal.tealBright,
  d = pal.tealDark,
  a = pal.amberBright,
  r = pal.redBright,
  c = pal.furBelly,
  y = pal.goldBright,
  b = pal.slateDeep,
  s = pal.steelBright,
}

local skier = {
  { -- arms out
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
  { -- arms up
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

local SCREEN_W = 384 -- the width of the screen this is laid out for

local function round(v)
  return math.floor(v + 0.5)
end

-- a lit window of 8 x 8 with a cross of wood and a glow round it
local function window(x, y)
  gfx.rect(x - 1, y - 1, 10, 10, pal.ink)
  gfx.rect(x, y, 8, 8, pal.goldBright)
  gfx.rect(x + 1, y + 1, 6, 6, pal.goldPale)
  gfx.rect(x + 3, y, 2, 8, pal.woodDark)
  gfx.rect(x, y + 3, 8, 2, pal.woodDark)
  gfx.glow(x + 4, y + 4, 12, pal.goldBright, 0.22)
end

local function chalet(sx, ground_y, time, saved)
  if sx < -70 or sx > SCREEN_W + 70 then return end
  local x, ground = round(sx), round(ground_y)
  local w, h = 52, 34
  local top = ground - h

  -- the walls: timber with a seam every fourth row
  gfx.rect(x, top + 12, w, h - 12, pal.woodMid)
  gfx.frame(x, top + 12, w, h - 12, pal.ink)
  for y = top + 16, ground - 1, 4 do
    gfx.rect(x + 1, y, w - 2, 1, pal.woodDark)
  end

  window(x + 6, top + 17)
  window(x + 36, top + 17)

  -- the door, with a brass knob
  gfx.rect(x + 20, ground - 15, 12, 15, pal.ink)
  gfx.rect(x + 21, ground - 14, 10, 14, pal.woodDark)
  gfx.rect(x + 22, ground - 13, 8, 13, pal.woodLight)
  gfx.pixel(x + 28, ground - 7, pal.goldBright)

  -- the gable: every row two pixels wider on each side; snow on top, red eaves below
  local mid = x + w // 2
  for row = 0, 14 do
    local spread = 4 + row * 2
    local y = top + row
    gfx.rect(mid - spread - 1, y, spread * 2 + 2, 1, pal.ink)
    gfx.rect(mid - spread, y, spread * 2, 1, row < 5 and pal.snowPure or row < 10 and pal.snowCream or pal.redMid)
    if row >= 10 then
      gfx.rect(mid - spread + 2, y, spread * 2 - 4, 1, pal.redBright)
    end
  end
  -- the white cross on the gable
  gfx.rect(mid - 3, top + 8, 7, 3, pal.snowPure)
  gfx.rect(mid - 1, top + 6, 3, 7, pal.snowPure)

  -- the pole with its flag and the beacon on top, lit half of the time
  local lit = math.sin(time * 7) > 0
  gfx.rect(mid, top - 12, 1, 13, pal.ink)
  gfx.rect(mid + 1, top - 11, 10, 6, pal.redBright)
  gfx.rect(mid + 4, top - 10, 4, 4, pal.snowPure)
  gfx.circle(mid, top - 13, 2, lit and pal.goldPale or pal.goldBright)
  if lit then gfx.glow(mid, top - 13, 10, pal.goldBright, 0.35) end

  -- the saved skiers, waving in turn
  for i = 0, math.min(3, saved) - 1 do
    local frame = skier[math.floor(time * 5 + i) % 2 + 1]
    gfx.draw(gfx.art(frame, skier_colours), x - 16 - i * 11, ground - 15)
  end
end

return chalet
