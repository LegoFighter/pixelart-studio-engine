-- Glass basin that fills with water
-- Shows: a glass tank, like an aquarium, on a brick ledge, filled with blue water in three clear steps, bright at
--   the top and dark at the bottom, with a wavering pale line as its surface, small glints under it and shine on the
--   glass; rain may drip into it from a copper spout, or an orchid may stand over it with its roots in the water.
-- How: the water is cheap: one bar a row, whose colour depends only on how deep the row lies between surface and
--   floor (first fifth bright, then middle, the last third dark), so the steps move along when the level rises. What
--   makes it water is the line on top: for every column two sines of time and x, running against each other, are
--   added and only decide whether the line lies one pixel higher, level, or one lower; every seventh pixel of it is
--   nearly white and walks along. Five pairs of see-through pixels sink slowly through the water and start again.
--   The glass comes last, over the water: an ink outline, a light wall at the left, a duller one at the right and
--   below, and two faint white stripes inside, which is what makes it glass. Falling drops are a modulo of time
--   between the spout and the surface, with two pixels hopping where they land.
-- Subjects: water, glass, plant, machine, prop
-- Techniques: depth steps, sine surface, alpha, glints, drops, modulo of time, specular stripes, ascii art,
--   outline
-- Parameters: water_basin(o), a table: x, y, w, h: the tank; kind: "basin", "cistern" (with the spout) or
--   "orchid"; fillRatio 0 to 1; time in seconds. Optional: label under it; rainActive: drops fall from the spout;
--   targetFill 0 to 1: the line the orchid wants; bloomProgress 0 to 1, bloomed, species "crimson", "gold", "violet"
--   or "coral"; shallowCollarRatio: a mark at that height; lowIntakeWarn: it blinks red; backwashFlash 0 to 1: foam;
--   highlight: a golden wall.
-- From: Siphon Garden, https://pixelart.studio/games/siphon-garden

local pal = {
  ink = "#0b171a",
  tealDeep = "#13292d",
  ironDark = "#1d3b40",
  ironMid = "#2e585d",
  sunGold = "#ffe99e",
  sunBright = "#fff8d6",
  terraDeep = "#4d2118",
  terraDark = "#753322",
  terraMid = "#a84b2e",
  terraWarm = "#cf683c",
  terraBright = "#e88b54",
  terraLight = "#f7bc83",
  mortar = "#dec6a0",
  brassDeep = "#4f3312",
  brassMid = "#b88228",
  brassGold = "#e6b43e",
  brassBright = "#ffdf78",
  waterDeep = "#0d5785",
  waterMid = "#198ec4",
  waterBright = "#3ac7f2",
  waterFoam = "#9ef0ff",
  waterSpec = "#ebfdff",
  glassDark = "#3e707d",
  glassMid = "#82bfc9",
  glassRim = "#ccf5fa",
  white = "#ffffff",
  warnAmber = "#ff9e2c",
  warnCoral = "#f24848",
  leafDeep = "#14422c",
  leafDark = "#1f613c",
  leafMid = "#348f4e",
  leafBright = "#66c762",
  leafLime = "#b0eb75",
  orchidCrimsonDark = "#8c1942",
  orchidCrimson = "#e03468",
  orchidCrimsonLight = "#ff8ab0",
  orchidGoldDark = "#9c5911",
  orchidGold = "#f0a624",
  orchidGoldLight = "#ffe675",
  orchidVioletDark = "#53248c",
  orchidViolet = "#994be8",
  orchidVioletLight = "#d9a8ff",
  orchidCoralDark = "#992a22",
  orchidCoral = "#f56145",
  orchidCoralLight = "#ffb296",
}

local SCREEN_W = 384 -- a cistern in the right half has its spout at the right

local function round(v)
  return math.floor(v + 0.5)
end

-- a colour with a part of its strength
local function part(c, a)
  return string.format("%s%02x", c, round(math.max(0, math.min(1, a)) * 255))
end

local BACK, TINT = part(pal.tealDeep, 0.52), part(pal.glassDark, 0.22)
local SHINE, SHINE_THIN = part(pal.white, 0.24), part(pal.white, 0.14)

-- ---- the orchid

-- petals dark, middle, light, and the heart of the flower
local function petals(d, m, l, c)
  return {
    k = pal.ink, g = pal.leafDeep, e = pal.leafDark, f = pal.leafMid, b = pal.leafBright, y = pal.leafLime,
    w = pal.white, d = d, m = m, l = l, c = c,
  }
end

local orchids = {
  crimson = petals(pal.orchidCrimsonDark, pal.orchidCrimson, pal.orchidCrimsonLight, pal.brassBright),
  gold = petals(pal.orchidGoldDark, pal.orchidGold, pal.orchidGoldLight, pal.orchidCrimson),
  violet = petals(pal.orchidVioletDark, pal.orchidViolet, pal.orchidVioletLight, pal.brassBright),
  coral = petals(pal.orchidCoralDark, pal.orchidCoral, pal.orchidCoralLight, pal.sunBright),
}

local bud = {
  "................",
  "................",
  "................",
  "................",
  ".......kk.......",
  "......kdmk......",
  "......kdmfk.....",
  ".......kfk......",
  "......kefek.....",
  ".....keffbfk....",
  "....kgffkffgk...",
  "....kggkefggk...",
  ".....kkgeekk....",
  "......kgegk.....",
  ".......kkk......",
}

local half_open = {
  "................",
  "......kkkk......",
  ".....klmmlk.....",
  "....klmddmlk....",
  "....kdmccmdk....",
  ".....kdmmdk.....",
  "......kffk......",
  ".....kefbfk.....",
  "...kkefkffekk...",
  "..kggffkffbbgk..",
  "..kggeekefbbgk..",
  "...kkkgeefkkk...",
  "......kgegk.....",
  ".....kggeggk....",
  "......kkkkk.....",
}

local bloom = { -- two frames, swaying
  {
    "......kkkkkk......",
    ".....kllmmllk.....",
    "..kkkllmddmllkkk..",
    ".kllmlmdwwdmlmllk.",
    ".klmmddmccmddmmlk.",
    "..kdmmdccccdmmdk..",
    "...kkdmmccmmddk...",
    ".....kllmmllk.....",
    "....kllmkkmllk....",
    "....kddkffkddk....",
    ".....kkefbfkk.....",
    "..kkkkefkffekkkk..",
    ".kgbbffkffkffbbgk.",
    ".kgggeekefkeegggk.",
    "..kkkkkgeefkkkkk..",
    "......kggegk......",
    ".....kgggeggk.....",
    "......kkkkkk......",
  },
  {
    ".......kkkkkk.....",
    "......kllmmllk....",
    "...kkkllmddmllkkk.",
    "..kllmlmdwwdmlmllk",
    "..klmmddmccmddmmlk",
    "...kdmmdccccdmmdk.",
    "....kkdmmccmmddk..",
    ".....kllmmllk.....",
    "....kllmkkmllk....",
    "....kddkffkddk....",
    ".....kkefbfkk.....",
    "..kkkkefkffekkkk..",
    ".kgybffkffkffbgyk.",
    ".kgggeekefkeegggk.",
    "..kkkkkgeefkkkkk..",
    "......kggegk......",
    ".....kgggeggk.....",
    "......kkkkkk......",
  },
}

local spout = {
  "kkkkkkkkkk....",
  "kggggggggbk...",
  "kggwwwwgggbkk.",
  "kddggggggggbbk",
  "kddddbbbbggbbk",
  "kkkkkkddbbdbbk",
  "......kkddbbk.",
  "........kddk..",
  ".........kk...",
}
local copper = { k = pal.ink, d = pal.brassDeep, b = pal.brassMid, g = pal.brassGold, w = pal.brassBright }

-- ---- the parts, from the back to the front

-- the brick ledge under the tank: a coping with a lit edge, one course of bricks, two iron brackets
local function ledge(x, y, w)
  gfx.rect(x - 3, y, w + 6, 4, pal.terraWarm)
  gfx.rect(x - 3, y, w + 6, 1, pal.terraLight)
  gfx.rect(x - 2, y + 1, w + 4, 1, pal.terraBright)
  gfx.frame(x - 3, y, w + 6, 5, pal.ink)

  gfx.rect(x, y + 5, w, 6, pal.terraMid)
  gfx.rect(x, y + 5, w, 1, pal.terraDark)
  gfx.rect(x + 1, y + 9, w - 2, 1, pal.terraDark)
  for bx = x + 8, x + w - 5, 12 do
    gfx.rect(bx, y + 6, 1, 3, pal.terraDark)
    gfx.rect(bx + 2, y + 7, math.min(5, x + w - bx - 3), 1, pal.terraWarm)
  end
  gfx.frame(x, y + 4, w, 7, pal.ink)

  for _, b in ipairs({ { x + 4, 1 }, { x + w - 6, -1 } }) do
    local bx, dir = b[1], b[2]
    for i = 0, 8 do
      gfx.pixel(bx + dir * i, y + 19 - i, pal.ironDark)
      gfx.pixel(bx + dir * i, y + 18 - i, pal.ironMid)
    end
    gfx.rect(bx, y + 11, 2, 10, pal.ironDark)
  end
end

-- the spout and, while it rains, four drops on their way and a tiny crown where they land
local function rain_spout(x, y, w, surface, time, raining)
  local at_right = x + w / 2 > SCREEN_W / 2
  local sx, sy = at_right and x + w - 7 or x - 7, y - 10
  gfx.draw(gfx.art(spout, copper), sx, sy, { flip = at_right })
  if not raining then return end
  local dx = at_right and sx + 1 or sx + 12
  for i = 0, 3 do
    local fall = math.fmod(time * 2.8 + i * 0.25, 1)
    local dy = round(sy + 7 + fall * math.max(8, surface - (sy + 7)))
    gfx.rect(dx, dy, 2, 3, pal.waterBright)
    gfx.pixel(dx, dy, pal.waterSpec)
  end
  local hop = math.sin(time * 16)
  gfx.pixel(dx - 2, surface - 1 - (hop > 0 and 1 or 0), pal.waterFoam)
  gfx.pixel(dx + 3, surface - 1 - (hop < 0 and 1 or 0), pal.waterFoam)
end

-- the water between `surface` and `floor`; x, y are the tank's corner, so no two tanks waver alike
local function water(left, width, surface, floor, ceiling, x, y, time)
  local depth = floor - surface
  for row = surface, floor - 1 do
    local t = (row - surface) / depth
    gfx.rect(left, row, width, 1, t < 0.22 and pal.waterBright or t < 0.65 and pal.waterMid or pal.waterDeep)
  end
  -- the surface: up, level or down by one pixel
  local walk = math.floor(time * 10)
  for dx = 0, width - 1 do
    local wave = math.sin(time * 5.2 + dx * 0.28 + x * 0.1) * 0.9 + math.cos(time * 3.1 - dx * 0.17) * 0.5
    local wy = surface + (wave > 0.45 and -1 or wave < -0.55 and 1 or 0)
    if wy >= ceiling and wy < floor then
      gfx.pixel(left + dx, wy, (dx + walk) % 7 == 0 and pal.waterSpec or pal.waterFoam)
    end
  end
  -- the glints, sinking slowly
  for i = 0, 4 do
    local gx = left + 4 + math.floor(gfx.hash(i, x, 31) * math.max(1, width - 8))
    local gy = surface + 3 + math.floor(math.fmod(gfx.hash(i, y, 73) + time * 0.08, 1) * math.max(1, depth - 5))
    if gy < floor - 1 and gy > surface + 1 then
      gfx.pixel(gx, gy, pal.waterFoam, 0.55)
      gfx.pixel(gx + 1, gy, pal.waterSpec, 0.35)
    end
  end
end

-- the orchid in its cradle on the rim: the line it wants the water at, roots, flower, and a bar while it opens
local function orchid(o, x, y, w, left, width, floor, height)
  local target = round(floor - o.targetFill * (height - 2))
  local line = o.bloomed and pal.leafLime or o.fillRatio >= o.targetFill and pal.brassBright or pal.leafBright
  for dx = 1, width - 2, 2 do gfx.pixel(left + dx, target, line) end
  gfx.rect(x + w, target - 1, 3, 3, line)
  gfx.pixel(x + w - 1, target, pal.white)

  local cx, top = x + w // 2, y - 2
  gfx.rect(cx - 9, top, 18, 4, pal.terraWarm)
  gfx.rect(cx - 9, top, 18, 1, pal.terraLight)
  gfx.frame(cx - 9, top, 18, 4, pal.ink)
  local root = top + 4 + math.min(height - 4, 15)
  gfx.line(cx - 4, top + 4, cx - 6, root, pal.mortar)
  gfx.line(cx, top + 4, cx + 1, root + 2, pal.mortar)
  gfx.line(cx + 4, top + 4, cx + 6, root - 1, pal.mortar)

  local colours = orchids[o.species or "crimson"]
  local open = o.bloomProgress or 0
  if o.bloomed or open >= 0.99 then
    gfx.glow(cx, top - 9, 15, colours.l, 0.26 + math.sin(o.time * 4.5 + x) * 0.08)
    local frame = math.sin(o.time * 3.2 + x * 0.2) > 0 and 1 or 2
    gfx.draw(gfx.art(bloom[frame], colours), cx - 9, top - 17)
  elseif open > 0.3 then
    gfx.glow(cx, top - 8, 10, pal.sunGold, open * 0.22)
    gfx.draw(gfx.art(half_open, colours), cx - 8, top - 14)
  else
    gfx.draw(gfx.art(bud, colours), cx - 8, top - 14)
  end
  if not o.bloomed and open > 0.02 then
    gfx.rect(cx - 8, top - 19, 16, 3, pal.ink)
    gfx.rect(cx - 7, top - 18, math.max(1, round(16 * open) - 2), 1, pal.leafLime)
  end
end

-- the glass over it all: outline, walls, a bright rim, two faint stripes, brass corners, a scale at the right
local function glass(x, y, w, h, wall)
  gfx.frame(x, y, w, h, pal.ink)
  gfx.rect(x + 1, y + 1, 2, h - 2, wall)
  gfx.rect(x + w - 3, y + 1, 2, h - 2, pal.glassMid)
  gfx.rect(x + 1, y + h - 3, w - 2, 2, pal.glassMid)
  gfx.rect(x + 1, y + 1, 5, 2, pal.white)
  gfx.rect(x + w - 6, y + 1, 5, 2, pal.glassRim)
  gfx.rect(x + 4, y + 4, 2, h - 8, SHINE)
  gfx.rect(x + 7, y + 6, 1, h - 12, SHINE_THIN)
  for _, cx in ipairs({ x, x + w - 3 }) do
    gfx.rect(cx, y + h - 3, 3, 3, pal.brassGold)
    gfx.pixel(cx, y + h - 3, pal.brassBright)
  end
  for ty = y + 8, y + h - 7, 6 do gfx.rect(x + w - 5, ty, 2, 1, pal.glassRim) end
end

local function water_basin(o)
  local x, y, w, h = round(o.x), round(o.y), round(o.w), round(o.h)
  local time = o.time
  local left, width = x + 3, w - 6 -- the inside of the tank
  local ceiling, floor = y + 3, y + h - 3
  local height = floor - ceiling
  local fill = math.max(0, math.min(1, o.fillRatio))
  local surface = floor - round(fill * (height - 2))
  local alarm = o.lowIntakeWarn and math.sin(time * 16) > 0

  ledge(x - 4, y + h - 1, w + 8)
  if o.kind == "cistern" then
    rain_spout(x, y, w, round(floor - fill * (height - 2)), time, o.rainActive)
  end

  -- the back of the tank, seen through the glass
  gfx.rect(left, ceiling, width, height, BACK)
  gfx.rect(left + 1, ceiling + 1, width - 2, height - 2, TINT)

  if surface < floor then
    water(left, width, surface, floor, ceiling, x, y, time)
    local flash = o.backwashFlash or 0
    if flash > 0.05 then
      gfx.rect(left, surface, width, math.min(6, floor - surface), part(pal.warnAmber, flash * 0.55))
      for dx = 1, width - 2, 3 do gfx.pixel(left + dx, surface - 1, pal.white) end
    end
  end

  if (o.shallowCollarRatio or 0) > 0.28 then
    local cy = round(floor - o.shallowCollarRatio * (height - 2))
    for dx = 1, width - 2, 3 do
      gfx.pixel(left + dx, cy, alarm and pal.warnCoral or pal.brassBright)
    end
    local c = alarm and pal.warnCoral or pal.brassGold
    gfx.rect(x - 1, cy - 1, 3, 3, c)
    gfx.rect(x + w - 2, cy - 1, 3, 3, c)
  end

  if o.kind == "orchid" and o.targetFill then
    orchid(o, x, y, w, left, width, floor, height)
  end

  glass(x, y, w, h, alarm and pal.warnCoral or o.highlight and pal.brassBright or pal.glassRim)

  if o.label then
    local cx, ly = x + w // 2, y + h + 3
    local text_w = #o.label * 4 - 1
    gfx.rect(cx - text_w // 2 - 2, ly - 1, text_w + 4, 7, pal.terraDeep)
    gfx.text(cx, ly, o.label, o.bloomed and pal.leafLime or pal.sunBright, { font = "tiny", align = "center" })
  end
end

return water_basin
