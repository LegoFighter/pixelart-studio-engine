-- Ridge
-- Shows: a platform of granite that stands up from below the screen: a thick cap of snow that hangs over the
--   edge, a cliff face with a shaded left and a lit right side and ledges of rock, a pine or two and a small red
--   flag on top. As the deck of the hut it has a timber rail instead of trees.
-- How: rects only, and gfx.hash for the rock. The face is a slate rect with a darker strip left and a lighter
--   one right. Every 11 rows a layer of ledges: a few blocks whose place, width and tone come from gfx.hash of
--   the column, the row and the ridge's seed, each with a light lip on top and an ink step at its foot, some
--   with a line of snow. The same seed gives the same cliff every frame. The snow cap is three bands (white,
--   pale, shade) with drips every 4 pixels under it, every other one longer. The pines are ASCII art.
-- Subjects: mountain, stone, snow, ground, tree
-- Techniques: rect, hashed detail, strata, lit side, snow cap, ascii art
-- Parameters: ridge(sx, y, w, deck, seed): the left edge and the top of the snow on the screen, the width (from
--   46 a tall pine stands on it, from 76 a small one too), deck true for the hut's deck, seed a whole number.
-- From: Cablecar Otter, https://pixelart.studio/games/cablecar-otter

local pal = {
  ink = "#0c1724",
  slateDeep = "#142638",
  slateMid = "#233f5c",
  slateLight = "#40658a",
  snowPure = "#ffffff",
  snowLight = "#cde7fa",
  snowShade = "#86b5de",
  pineDeep = "#0e2f29",
  pineMid = "#1b5442",
  pineLight = "#30825b",
  pineTip = "#5fb57b",
  redBright = "#f0323c",
  woodDark = "#4d2716",
  woodMid = "#824524",
}

local pine_colours = {
  k = pal.ink,
  p = pal.pineDeep,
  m = pal.pineMid,
  l = pal.pineLight,
  t = pal.pineTip,
  w = pal.snowPure,
  c = pal.snowLight,
  s = pal.snowShade,
  b = pal.woodDark,
  u = pal.woodMid,
}

local pine_tall = {
  "......kk......",
  ".....kwwk.....",
  "....kwwcwk....",
  "....kltlmk....",
  "...kwwctlmk...",
  "..kwwlllmmpk..",
  "...kllmmmpk...",
  "..kwwctlmmpk..",
  ".kwwlllmmppsk.",
  "..kllmmmmmppk.",
  ".kwwctllmmppk.",
  "kwwllllmmmpppk",
  ".kllllmmmmmppk",
  "kwwclllmmmpppk",
  "kllllmmmmppppk",
  ".kkkmmmmppkkk.",
  "....kkubkk....",
  ".....kubk.....",
  ".....kubk.....",
  "....kkkkkk....",
}

local pine_small = {
  "....kk....",
  "...kwwk...",
  "..kwwlmk..",
  "...klmpk..",
  "..kwwlmpk.",
  ".kwwllmpkk",
  "..kllmmppk",
  ".kwwllmmpp",
  "kwwllmmppp",
  ".kllmmmppk",
  "..kkmmpkk.",
  "....kubk..",
  "....kubk..",
  "...kkkkkk.",
}

local SCREEN_W, SCREEN_H = 384, 216 -- the screen this is laid out for

local function round(v)
  return math.floor(v + 0.5)
end

local function ridge(sx, y, w, deck, seed)
  if sx + w < -20 or sx > SCREEN_W + 20 then return end
  local x, top = round(sx), round(y)
  w = round(w)
  local body = math.max(12, SCREEN_H - top + 6)

  -- the cliff: slate, shaded on the left, lit on the right
  gfx.rect(x + 2, top + 5, w - 4, body, pal.slateMid)
  gfx.rect(x + 2, top + 5, 4, body, pal.slateDeep)
  gfx.rect(x + w - 6, top + 5, 4, body, pal.slateLight)

  -- ledges of rock, a layer every 11 rows; the hash decides each block
  for row = 8, body - 5, 11 do
    local by = top + row
    local thick = 7 + math.floor(gfx.hash(seed, row, 19) * 4)
    local blocks = math.max(2, (w - 12) // 14)
    for c = 0, blocks - 1 do
      local v = gfx.hash(c + seed * 3, row, 41)
      local bx = x + 6 + math.floor(c / blocks * (w - 12)) + math.floor((v - 0.5) * 4)
      local bw = math.min(x + w - 6 - bx, 8 + math.floor(v * 8))
      if bw > 2 then
        gfx.rect(bx, by + 1, bw, thick, v > 0.52 and pal.slateDeep or pal.slateMid) -- the pocket of shadow
        gfx.rect(bx + 1, by, math.max(2, bw - 2), 2, pal.slateLight) -- the lit lip
        if v > 0.72 and row < 44 then
          gfx.rect(bx + 2, by, math.max(2, bw - 4), 1, pal.snowLight) -- snow blown into the crevice
        end
        gfx.rect(bx, by + thick - 2, math.max(2, math.floor(bw * 0.55)), 2, pal.ink) -- the step at its foot
      end
    end
  end

  -- the outline down both sides
  gfx.rect(x + 1, top + 4, 1, body, pal.ink)
  gfx.rect(x + w - 2, top + 4, 1, body, pal.ink)

  -- the snow cap, wider than the cliff, with drips under its lip
  gfx.rect(x, top, w, 5, pal.snowPure)
  gfx.rect(x, top + 3, w, 3, pal.snowLight)
  gfx.rect(x + 1, top + 5, w - 2, 2, pal.snowShade)
  gfx.rect(x, top - 1, w, 1, pal.ink)
  for dx = x, x + w - 1, 4 do
    local drip = (dx + seed) % 8 == 0 and 3 or 1
    gfx.rect(dx, top + 6, 3, drip, pal.snowShade)
    gfx.pixel(dx + 1, top + 6 + drip, pal.ink)
  end

  if deck then
    gfx.rect(x + 4, top + 1, w - 8, 2, pal.woodMid) -- the rail of the timber deck
    return
  end

  -- pines on the wider ridges, and a course flag near the far edge
  if w >= 46 then gfx.draw(gfx.art(pine_tall, pine_colours), x + 4, top - 20) end
  if w >= 76 then gfx.draw(gfx.art(pine_small, pine_colours), x + w - 16, top - 14) end
  local fx = x + w - 8
  gfx.rect(fx, top - 11, 1, 11, pal.ink)
  gfx.rect(fx + 1, top - 11, 6, 4, pal.redBright)
  gfx.rect(fx + 2, top - 10, 4, 2, pal.snowPure)
  gfx.rect(fx + 3, top - 10, 2, 2, pal.redBright)
end

return ridge
