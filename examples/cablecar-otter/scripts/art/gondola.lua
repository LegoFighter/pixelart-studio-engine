-- Gondola
-- Shows: a red cable car cabin, 26 x 18, hanging from its cable by a steel arm and a two-wheel bogie: lit glass,
--   a white stripe, a letter on a brass plate; with a heap of snow on the roof, a white flash outline when hit,
--   an arrow beside it while it moves, cyan corner brackets when aimed at and a dashed gold ring under it when in
--   reach.
-- How: the cabin is one piece of ASCII art; everything that changes is drawn round it by code. The arm is three
--   lines side by side (ink, light steel, dark steel) from the bogie, which stays on the cable, to the roof,
--   which swings by up to 4 pixels with a sine. The snow heap is stacked rects, one level more for every unit of
--   load. The hit flash is the sprite's outline in white, so the red never washes out. The brackets are four
--   corners of two short rects; the ring is gfx.ring with a dash whose phase follows the swing.
-- Subjects: vehicle, machine, metal, glass, snow, hud
-- Techniques: ascii art, outline flash, line, ring, dashes, text, state overlays
-- Parameters: gondola(sx, sy, cable_y, snow, sway, hit, aimed, in_reach, moving, label): the cabin's middle on
--   the screen and the cable's y above it; snow 0 to 3 is the load on the roof; sway an angle in radians; hit
--   above 0 flashes the outline; aimed and in_reach are true or false; moving is -1 (up), 0 or 1 (down); label
--   is one letter.
-- From: Cablecar Otter, https://pixelart.studio/games/cablecar-otter

local pal = {
  ink = "#0c1724",
  steelDark = "#4b6782",
  steelMid = "#7697b5",
  steelBright = "#bcd6eb",
  snowPure = "#ffffff",
  snowLight = "#cde7fa",
  iceBright = "#8cf5ff",
  iceCyan = "#35d4f2",
  redDark = "#6e101d",
  redMid = "#bf1a2b",
  redBright = "#f0323c",
  redHot = "#ff786b",
  glassDeep = "#183859",
  glassLit = "#7be5ff",
  goldBright = "#ffd447",
}

local colours = {
  k = pal.ink,
  r = pal.redBright,
  m = pal.redMid,
  d = pal.redDark,
  h = pal.redHot,
  w = pal.snowPure,
  c = pal.snowLight,
  g = pal.glassDeep,
  l = pal.glassLit,
  y = pal.goldBright,
  s = pal.steelBright,
  a = pal.steelMid,
}

local cabin = {
  ".........kkkkkkkk.........",
  "........ksaaaaaaak........",
  "....kkkkkrrrrrrrrkkkkk....",
  "..kkhhhrrrrrrrrrrrrhhmkk..",
  ".khhrrrrrrrrrrrrrrrrrrmmk.",
  ".krkkkkkkkkkkkkkkkkkkkkdk.",
  ".krkggllgggkrrkggllgggkdk.",
  ".krkgglggggkrrkgglggggkdk.",
  ".krkgggggggkrrkgggggggkdk.",
  ".krkgggggggkrrkgggggggkdk.",
  ".krkkkkkkkkkkkkkkkkkkkkdk.",
  ".kwwwwwwwwwwwwwwwwwwwwcck.",
  ".krrrrrrrrrrrrrrrrrrrrmmk.",
  ".kmmmmmmmmmmmmmmmmmmmmddk.",
  "..kmmmmmmmyyyyyymmmmmmddk.",
  "...kkdddddddddddddddddkk..",
  ".....kkkkkkkkkkkkkkkkk....",
  "...........kyyk...........",
}

local SCREEN_W = 384 -- the width of the screen this is laid out for

local function round(v)
  return math.floor(v + 0.5)
end

local function gondola(sx, sy, cable_y, snow, sway, hit, aimed, in_reach, moving, label)
  if sx < -34 or sx > SCREEN_W + 34 then return end
  local cx, cy, cable = round(sx), round(sy), round(cable_y)

  -- the bogie on the cable: two brass wheels and a steel clamp
  gfx.rect(cx - 5, cable - 3, 11, 4, pal.ink)
  gfx.rect(cx - 4, cable - 2, 3, 2, pal.goldBright)
  gfx.rect(cx + 2, cable - 2, 3, 2, pal.goldBright)
  gfx.rect(cx - 1, cable - 2, 3, 2, pal.steelBright)

  -- the arm down to the roof; the cabin swings, the bogie does not
  local roof = cy - 9
  local mid = cx + round(math.sin(sway) * 4)
  gfx.line(cx - 1, cable + 1, mid - 1, roof + 1, pal.ink)
  gfx.line(cx, cable + 1, mid, roof + 1, pal.steelBright)
  gfx.line(cx + 1, cable + 1, mid + 1, roof + 1, pal.steelDark)

  -- the cabin; a hit flashes its outline white
  gfx.draw(gfx.art(cabin, colours), mid - 13, roof, { outline = hit > 0 and pal.snowPure or nil })
  gfx.text(mid, roof + 13, label, pal.ink, { font = "tiny", align = "center" })

  -- snow on the roof: one more step of the heap for every unit of load
  if snow > 0.15 then
    local level = math.min(3, math.ceil(snow))
    local w, h = 12 + level * 4, 2 + level * 2
    local x, y = mid - w // 2, roof + 2 - h
    gfx.rect(x - 1, y, w + 2, h + 1, pal.ink)
    gfx.rect(x, y, w, h, pal.snowPure)
    gfx.rect(x, y + h - 2, w, 2, pal.snowLight)
    if level >= 2 then
      gfx.rect(x + 3, y - 2, w - 6, 2, pal.snowPure)
      gfx.pixel(x + 2, y - 1, pal.iceBright)
    end
    if level >= 3 then
      gfx.rect(x + 6, y - 4, w - 12, 2, pal.snowPure)
      gfx.pixel(x + w - 5, y - 2, pal.iceCyan)
    end
  end

  -- an arrow beside the cabin while it is hoisted or sinks
  if moving ~= 0 then
    local up = moving < 0
    gfx.text(mid + 16, cy - 2, up and "\u{2191}" or "\u{2193}", up and pal.goldBright or pal.iceBright, { shadow = pal.ink })
  end

  -- aimed at: four corner brackets round the cabin
  if aimed then
    local x, y, w, h = mid - 15, roof - 2, 30, 21
    for side = 0, 1 do -- left, right
      gfx.rect(x + side * (w - 4), y, 4, 1, pal.iceBright)
      gfx.rect(x + side * (w - 4), y + h - 1, 4, 1, pal.iceBright)
      gfx.rect(x + side * (w - 1), y, 1, 4, pal.iceBright)
      gfx.rect(x + side * (w - 1), y + h - 4, 1, 4, pal.iceBright)
    end
  end

  -- in reach of the grapple: a dashed ring under the cabin that turns as it swings
  if in_reach then
    gfx.ring(mid, roof + 17, 6, pal.goldBright, { dash = 2, phase = math.floor(math.abs(sway) * 20) })
    gfx.pixel(mid, roof + 17, pal.snowPure)
  end
end

return gondola
