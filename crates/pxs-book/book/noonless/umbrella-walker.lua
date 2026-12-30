-- Walker under an umbrella, seen from high above
-- Shows: a person of 34 pixels of whom one sees mostly the umbrella: a tilted oval of oiled paper with ribs, a dark coat, two
--   steps of legs under it, one hand at the stick; the rain springs off the paper; near a lamp the side towards it
--   takes the lamp's colour, else only the wet edges shine.
-- How: the look Wet city from above of Noonless. From far above a crowd is umbrellas; so the oval gets the form and the only
--   strong colour, the person is a dark shape of three tones with one pale wet pixel here and there on its left
--   edge. The oval lies askew, higher at the left: each column has its own top row, moved down by a third of its
--   distance; ribs run from a point that is not its middle (the tip stands towards the light). A light row along the
--   upper left edge, a dark one at the lower right and a black shadow below it make it thick. The lamp's light is
--   added at the end, only on the pixels of the figure that look towards it, in two hard steps, never as a round
--   glow over everything. A crowd: many of them, sorted by their feet, each with its own time.
-- Subjects: character, light, weather
-- Techniques: tilted oval, ribs, rim light, light added in steps, walk cycle, small figure
-- Parameters: umbrella_walker(x, y, time, paper, walks, lamp): the ground between the feet; time in seconds; paper "tarp"
--   (default), "cream", "red" or "ochre"; walks true or false; lamp { from, colour, strength }: from -1 (left) to 1
--   (right), "#rrggbb", strength 0 to 1; nil: no lamp near.
-- From: Noonless, https://pixelart.studio/games/noonless

-- five tones from dark to light, as the shade shows them
local papers = {
  tarp = { "#0c2628", "#194546", "#2d5a50", "#3f7567", "#6fa08c" },
  cream = { "#1f1c14", "#2f3527", "#46503c", "#66705a", "#9aa38a" },
  red = { "#2a0c08", "#561810", "#8b2b19", "#b84a2c", "#e08a5c" },
  ochre = { "#2c1a06", "#54360f", "#8a5c1e", "#bb8630", "#e6be62" },
}
local pal = {
  coatInk = "#040808",
  coatDark = "#0b1214",
  coatMid = "#15201f",
  coatEdge = "#2f4a42",
  coatWet = "#4f7568",
  skinDim = "#6a4632",
}
local floor, sin, abs, sqrt = math.floor, math.sin, math.abs, math.sqrt

local W, H = 44, 48
local sheet, lit
local function paint(time, tones, walks)
  local cx, g = 22, 44
  local a = walks and time * 9 or 0
  local bob = walks and floor(abs(sin(a)) * 1.4) or 0
  -- the legs: the one in front lower and lighter
  local s = walks and floor(sin(a) * 2.4 + 0.5) or 0
  gfx.rect(cx + 1, g - 7, 3, 6 - math.max(0, s), pal.coatInk)
  gfx.rect(cx - 3, g - 7, 3, 6 - math.max(0, -s), pal.coatDark)
  gfx.rect(cx - 3, g - 2 - math.max(0, -s), 4, 2, pal.coatMid)
  gfx.rect(cx + 1, g - 2 - math.max(0, s), 4, 2, pal.coatMid)
  -- the coat: narrow at the shoulders, wider at the hem, folds in the dark
  for y = 0, 17 do
    local half = 3 + floor(y / 7)
    local row = g - 23 - bob + y
    gfx.rect(cx - half - 1, row, half * 2 + 2, 1, pal.coatDark)
    gfx.rect(cx - half - 1, row, 3, 1, pal.coatMid)
    gfx.rect(cx + 1 + y // 9, row, 2, 1, pal.coatInk)
    if y % 5 < 3 then gfx.rect(cx - half - 1, row, 1, 1, y % 5 == 1 and pal.coatWet or pal.coatEdge) end
  end
  gfx.rect(cx + 4, g - 18 - bob, 2, 5, pal.coatMid) -- the arm, the hand, the stick
  gfx.rect(cx + 3, g - 20 - bob, 2, 2, pal.skinDim)
  gfx.rect(cx + 2, g - 26 - bob, 1, 7, pal.coatEdge)
  gfx.rect(cx - 3, g - 25 - bob, 6, 3, pal.coatInk)

  -- the umbrella
  local ux, uy = cx + 2, g - 31 - bob
  local tipx, tipy = ux + 1, uy - 5
  for dx = -12, 12 do
    local half = 6.4 * sqrt(1 - (dx / 12.5) ^ 2)
    local mid = uy + dx * 0.22
    local top, bottom = floor(mid - half + 0.5), floor(mid + half + 0.5)
    gfx.rect(ux + dx, bottom, 1, 2, pal.coatInk)
    for y = top, bottom - 1 do
      local tone = 3
      local far = (y - mid) / half
      if dx < -4 and far < 0.3 or far < -0.6 then tone = 4 end
      if dx > 7 or far > 0.62 then tone = 2 end
      -- eight ribs: where the slope from the tip meets one, a tone darker
      local ang = math.atan((y - tipy) * 1.9, ux + dx - tipx) / (math.pi / 4)
      if abs(ang - floor(ang + 0.5)) < 0.1 and abs(dx) + abs(y - tipy) > 3 then tone = tone - 1 end
      gfx.pixel(ux + dx, y, tones[tone])
    end
    gfx.pixel(ux + dx, top, tones[dx < 5 and 5 or 4])
    if dx > 3 then gfx.pixel(ux + dx, bottom - 1, tones[1]) end
  end
  gfx.rect(tipx, tipy - 2, 1, 3, pal.coatInk)
  gfx.pixel(tipx - 1, tipy - 1, tones[5])
  -- drops spring off it
  for i = 0, 2 do
    local t = (time * 2.7 + i * 0.37) % 1
    local n = floor(time * 2.7 + i * 0.37)
    if t < 0.5 then
      local px = floor(gfx.hash(n, i) * 20) - 10
      gfx.pixel(ux + px, floor(uy - 7 + px * 0.22 - sin(t * 2 * math.pi) * 3), "#7fa89c")
    end
  end
end

local function umbrella_walker(x, y, time, paper, walks, lamp)
  time = time or 0
  local tones = papers[paper or "tarp"] or papers.tarp
  sheet = sheet or gfx.canvas(W, H)
  local was = gfx.target(sheet)
  gfx.clear("#00000000")
  paint(time, tones, walks)
  gfx.target(was)
  local px, py = floor(x) - 22, floor(y) - 44
  gfx.draw(sheet, px, py, { outline = pal.coatInk })
  if lamp then
    -- the figure once more, only in the lamp's colour and only on the side that looks towards it
    lit = lit or gfx.canvas(W, H)
    gfx.target(lit)
    gfx.clear("#000000") -- (black adds nothing: only the figure will shine)
    gfx.draw(sheet, 0, 0)
    local mode = gfx.blend("multiply")
    for i = 0, W - 1 do
      local side = ((i - 22) / 14 * lamp[1] + 1) / 2 -- 0 turned away, 1 towards the lamp
      local much = (side > 0.72 and 1 or side > 0.42 and 0.6 or 0.2) * (lamp[3] or 1)
      gfx.rect(i, 0, 1, H, gfx.mix("#000000", lamp[2], much))
    end
    gfx.target(was)
    gfx.blend("add")
    gfx.draw(lit, px, py)
    gfx.draw(lit, px, py, { alpha = 0.25 })
    gfx.blend(mode)
  end
end

return umbrella_walker
