-- Village house in the snow, with a smoking chimney
-- Shows: a small cottage, 22 x 22, from the front: a steep red roof thick with snow, white walls with blue corner
--   stones, two windows lit in gold and orange, a wooden door, a chimney whose smoke drifts up into the night, and a
--   warm shimmer round the house. A second kind is the village chapel, 22 x 26, with a bell tower. Both also with
--   cracks, and as a heap of rubble; three small lights under the house say how whole it is.
-- How: the house is ASCII art. The roof reads because of its layers from the outside in: a dark outline, two pixels
--   of snow along both slopes, then a light red edge, the red, and a dark hollow in the middle, and under it a wide
--   dark beam for the eaves. Walls: white with a shaded right side and base. A window is a dark frame, gold above,
--   orange below, so it burns; an orange gfx.glow that breathes lays its light on the snow round it, drawn before the
--   house. Smoke: three puffs of two pixels, each at another point of the same climb of 12 pixels, swaying by a sine
--   and fading as they rise. For a house without winter give the snow letters w and c the roof's reds; for a thatched
--   hut straw yellows.
-- Subjects: building, snow, smoke, light, stone
-- Techniques: ascii art, breathing glow, lit windows, particles, fading alpha, tint flash, damage states, snowy roof
-- Parameters: snowy_cottage(x, y, kind, health, roof_snow, damage_flash, danger, repair_flash, time): the middle of
--   its foot; kind "chalet" (the house) or "chapel"; health 3 whole, 2 and 1 cracked, 0 rubble; roof_snow above 0.25
--   lays one more line of snow on the roof; damage_flash above 0 (seconds left) blinks red and white, repair_flash
--   pale gold; danger above 0 shows a warning sign over the roof; time in seconds.
-- From: Snowglobe Shaker, https://pixelart.studio/games/snowglobe-shaker

local pal = {
  ink = "#0b1320",
  parlorDeep = "#101c2e",
  snowMid = "#c7e2f5",
  snowLight = "#e8f5fc",
  snowPure = "#ffffff",
  porcelainShade = "#adc4db",
  porcelainBody = "#edf5fa",
  porcelainBlue = "#2e62a3",
  roofDark = "#5c2123",
  roofMid = "#9c3330",
  roofBright = "#d65242",
  timberDark = "#452719",
  timberMid = "#7a492c",
  hearthOrange = "#ff9d2e",
  hearthGold = "#ffe066",
  hearthHot = "#fff9cf",
  brassGold = "#edb739",
  dangerRed = "#ff3b52",
}

local colours = {
  k = pal.ink,
  p = pal.porcelainBody,
  s = pal.porcelainShade,
  b = pal.porcelainBlue,
  r = pal.roofMid,
  R = pal.roofBright,
  d = pal.roofDark,
  w = pal.snowPure,
  c = pal.snowMid,
  t = pal.timberMid,
  T = pal.timberDark,
  o = pal.hearthOrange,
  g = pal.hearthGold,
  h = pal.hearthHot,
  m = pal.brassGold,
}

local houses = {
  chalet = {
    chimney = 6, -- how far right of the middle the smoke rises
    ridge = 6, -- the row the extra snow lies on
    whole = {
      "..........kk..........",
      ".........kwwk....kTk..",
      "........kwwwwk...ktk..",
      ".......kwwccwwk..ktk..",
      "......kwwRrrRwwk.ktk..",
      ".....kwwRrrrrRwwkktk..",
      "....kwwRrrddrrRwwkk...",
      "...kwwRrrddddrrRwwk...",
      "..kwwRrrrrrrrrrrRwwk..",
      ".kccddddddddddddddcck.",
      ".kkTTTTTTTTTTTTTTTTkk.",
      "..kbbppppppppppppbbk..",
      "..kppkggkppkggkpppsk..",
      "..kppkhhkppkhhkpppsk..",
      "..kppkoookpkoookppsk..",
      "..kbbkbbkppkbbkppbbk..",
      "..kpppppTttTpppppppk..",
      "..kppppptTTtppkggksk..",
      "..kbbppptmTtppkooksk..",
      "..kssppptTTtpppppssk..",
      ".kssssssTTTTsssssssk..",
      ".kkkkkkkkkkkkkkkkkkkk.",
    },
    cracked = {
      "..........kk..........",
      ".........kwwk....kTk..",
      "........kwwck....ktk..",
      ".......kwwccwwk..ktk..",
      "......kwwRrkRwwk.ktk..",
      ".....kwwRrrkrRwwkktk..",
      "....kwwRrkddrrRwwkk...",
      "...kwwRrrddddrrRwwk...",
      "..kwwRrrrrrrrrrrRwwk..",
      ".kccddddddddddddddcck.",
      ".kkTTTTTTTTTTTTTTTTkk.",
      "..kbbpppkppppppppbbk..",
      "..kppkoookppkggkpppk..",
      "..kppkggkpkpkhhkpppk..",
      "..kppkoookppkoookpsk..",
      "..kbbkbbkppkkbkpbbbk..",
      "..kppppkTttTppkpppsk..",
      "..kpppkptTTtppkggksk..",
      "..kbbppptmTtppkooksk..",
      "..kssppptTTtppkpppsk..",
      ".kssssssTTTTsssssssk..",
      ".kkkkkkkkkkkkkkkkkkkk.",
    },
  },
  chapel = {
    chimney = 5,
    ridge = 12,
    whole = {
      "..........kk..........",
      "..........kmk.........",
      ".........kwwk.........",
      "........kwwcwk........",
      ".......kwwRrwwk.......",
      "......kwwRrrRwwk......",
      "......kccddddcck......",
      ".......kpbmmbpk.......",
      ".......kpkmkkpk.......",
      ".......kpkkkkpk.......",
      "......kwwRrrRwwk......",
      ".....kwwRrrrrRwwk.....",
      "....kwwRrrddrrRwwk....",
      "...kwwRrrrrrrrrRwwk...",
      "..kccddddddddddddcck..",
      "..kkTTTTTTTTTTTTTTkk..",
      "...kbbpppkggkpppbkk...",
      "...kppkpkghhgkpkpsk...",
      "...kppkppkoookpkpsk...",
      "...kbbppppbbppppbbk...",
      "...kppppTttttTpppsk...",
      "...kpppptTTTTtpppsk...",
      "...kbbpptTmmTtppbbk...",
      "...ksspptTTTTtppssk...",
      "..ksssssTTTTTTsssssk..",
      "..kkkkkkkkkkkkkkkkkk..",
    },
    cracked = {
      "..........kk..........",
      "..........kmk.........",
      ".........kwwk.........",
      "........kwwcwk........",
      ".......kwwrkwwk.......",
      "......kwwRkrRwwk......",
      "......kccddddcck......",
      ".......kpbmmbpk.......",
      ".......kpkmkkpk.......",
      ".......kpkkkkpk.......",
      "......kwwRrrRwwk......",
      ".....kwwRrrkrRwwk.....",
      "....kwwRrkddrrRwwk....",
      "...kwwRrrrrrrrrRwwk...",
      "..kccddddddddddddcck..",
      "..kkTTTTTTTTTTTTTTkk..",
      "...kbbppkkoookppbkk...",
      "...kppkppkggkppkpsk...",
      "...kppkpkkoookpkpsk...",
      "...kbbpppkbbppppbbk...",
      "...kpppkTttttTpppsk...",
      "...kpppptTTTTtpppsk...",
      "...kbbpptTmmTtppbbk...",
      "...ksspptTTTTtppssk...",
      "..ksssssTTTTTTsssssk..",
      "..kkkkkkkkkkkkkkkkkk..",
    },
  },
}

local rubble = {
  "......................",
  "......kk....kk........",
  ".....kppk..krrk.......",
  "...kkpsskkkdrdkk......",
  "..kwwpkssppkTtkwwk....",
  ".kwwwsbbpsssTTkwwwk...",
  "kwwccsssspbbssccwwwk..",
  "kccccccccccccccccck...",
  ".kkkkkkkkkkkkkkkkkk...",
}

local function round(v)
  return math.floor(v + 0.5)
end

local function snowy_cottage(x, y, kind, health, roof_snow, damage_flash, danger, repair_flash, time)
  x, y = round(x), round(y)
  if health <= 0 then
    gfx.draw(gfx.art(rubble, colours), x - 11, y - 8)
    return
  end

  local house = kind == "chapel" and houses.chapel or houses.chalet
  local rows = health >= 3 and house.whole or house.cracked
  local top = y - #rows + 1

  -- the light of its windows on the snow; weaker when the house is nearly gone
  local power = 0.26 + 0.06 * math.sin(time * 7.5 + x * 0.13)
  gfx.glow(x, y - 7, 17, pal.hearthOrange, health == 1 and power * 0.55 or power)

  -- smoke: rise goes from 0 at the chimney to 1, where the puff is gone
  for i = 0, 2 do
    local rise = math.fmod(time * 1.1 + i * 0.33 + x * 0.01, 1)
    local px, py = x + house.chimney + math.sin(rise * 5 + x) * 2, round(top - 2 - rise * 12)
    local alpha = (1 - rise) * 0.55
    gfx.pixel(round(px), py, pal.snowLight, alpha)
    if rise > 0.3 then gfx.pixel(round(px + 1), py, pal.snowMid, alpha * 0.7) end
  end

  local flash
  if damage_flash > 0 then
    flash = math.floor(damage_flash * 25) % 2 == 0 and pal.dangerRed or pal.snowPure
  elseif repair_flash > 0 and math.floor(repair_flash * 18) % 2 == 0 then
    flash = pal.hearthHot
  end
  gfx.draw(gfx.art(rows, colours), x - 11, top, { tint = flash })
  if roof_snow > 0.25 then gfx.rect(x - 5, top + house.ridge, 10, 1, pal.snowPure) end

  for i = 0, 2 do
    gfx.rect(x - 4 + i * 3, y + 2, 2, 2, i < health and pal.hearthGold or pal.parlorDeep)
  end

  if danger > 0 then
    local blink = math.floor(time * 14) % 2 == 0
    local sign = top - (blink and 10 or 9)
    gfx.circle(x, sign + 2, 4.5, pal.ink)
    gfx.circle(x, sign + 2, 3.5, blink and pal.dangerRed or pal.hearthOrange)
    gfx.rect(x, sign, 1, 3, pal.snowPure)
    gfx.pixel(x, sign + 4, pal.snowPure)
  end
end

return snowy_cottage
