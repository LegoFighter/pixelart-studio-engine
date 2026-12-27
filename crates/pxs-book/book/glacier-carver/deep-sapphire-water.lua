-- Deep clear water down to the sea bed
-- Shows: a look under water, into a deep clear sea from the side: bright blue at the surface, almost black at the
--   bottom, slanted shafts of sunlight that sway and fade with depth, and an icy sea bed with a pale rim and a
--   speckled body. Where asked for, blocks of ice rise from the bed, with a dashed line that shows how deep a ship
--   may go.
-- How: four things. The depth is one dithered gradient of four blues. A shaft of light is a slanted band in which
--   only every second pixel of every second row is lit, added onto the water with a strength that falls to nothing
--   towards the bed; the whole band sways by a slow sine, each one with its own phase. So the light has the grain of
--   the dither and never lies on the water like a flat pane. The bed is made per column: its top is two sines added
--   up, higher at both ends of the screen, and the column goes down in bands: rim, stripes, then two tones mixed by
--   gfx.hash. It never moves, so it is painted once into a gfx.canvas. A block of ice is made the same way, with
--   small teeth on top and diagonal veins.
-- Subjects: water, light, ice, ground
-- Techniques: gradient, dither, light shafts, additive light, column bands, hashed speckle, canvas, dashed line
-- Parameters: deep_sapphire_water(surface, bed, time, sills): the y of the water's surface and the y the bed lies
--   around (126 and 204 in the game); the time in seconds; sills: a list of blocks of ice, each { xLeft =, xRight =,
--   topY =, endangered = } (true: in red, for a ship that is about to touch it), or an empty list. It fills a screen
--   of 384 x 216 from the surface down.
-- From: Glacier Carver, https://pixelart.studio/games/glacier-carver

local pal = {
  waterTop = "#1a6699",
  waterMid = "#114170",
  waterDeep = "#0a274a",
  waterAbyss = "#05142b",
  subEdge = "#63e0f2",
  shelfTop = "#3694c4",
  shelfMid = "#195282",
  shelfDark = "#0c2b4f",
  shelfEdge = "#7ee8ff",
  shelfDanger = "#ff6e78",
  beaconRed = "#ff4258",
  bridgeWarn = "#ffbe42",
}

local SCREEN_W, SCREEN_H = 384, 216 -- the screen this is laid out for

local function round(v)
  return math.floor(v + 0.5)
end

-- the sunlight: five slanted bands, every second pixel of every second row
local function shafts(surface, bed, time)
  local pen = gfx.blend("add")
  for k = 0, 4 do
    local left = 48 + k * 74 + math.sin(time * 0.6 + k * 1.7) * 8
    local width = 14 + k % 2 * 6
    for y = surface + 2, bed - 5, 2 do
      local depth = (y - surface) / (bed - surface) -- 0 at the surface, 1 at the bed
      local x = left + (y - surface) * 0.24
      for dx = 0, width - 2, 2 do
        gfx.pixel(round(x + dx), y, pal.subEdge, (1 - depth) * 0.11)
      end
    end
  end
  gfx.blend(pen)
end

local bed_image, painted_for -- the sea bed on a canvas, and the `bed` it was painted for

local function sea_bed(bed)
  bed_image = bed_image or gfx.canvas(SCREEN_W, SCREEN_H)
  if painted_for ~= bed then
    painted_for = bed
    local before = gfx.target(bed_image)
    gfx.clear("#00000000")
    for x = 0, SCREEN_W - 1 do
      local wave = math.sin(x * 0.045) * 4 + math.cos(x * 0.11 + 1.2) * 2
      if x < 40 then wave = wave - 12 * (1 - x / 40) end
      if x > 344 then wave = wave - 12 * ((x - 344) / 40) end
      local top = round(bed + wave)
      gfx.rect(x, top, 1, 2, pal.shelfTop)
      for y = top + 2, SCREEN_H - 1 do
        local c
        if y <= top + 5 then
          c = (x + y) % 4 == 0 and pal.shelfTop or pal.shelfMid
        else
          c = gfx.hash(x, y, 23) > 0.72 and pal.shelfMid or pal.shelfDark
        end
        gfx.pixel(x, y, c)
      end
    end
    gfx.target(before)
  end
  return bed_image
end

-- a block of ice on the bed, with the line that shows how deep its top lies
local function sill(s, surface, bed, time)
  local middle = (s.xLeft + s.xRight) * 0.5
  for x = round(s.xLeft - 10), round(s.xRight + 10) do
    local top
    if x < s.xLeft then -- the slopes at both sides, 10 pixels wide
      top = round(s.topY + (s.xLeft - x) / 10 * (bed - s.topY))
    elseif x > s.xRight then
      top = round(s.topY + (x - s.xRight) / 10 * (bed - s.topY))
    else -- the teeth
      top = round(s.topY + math.abs(math.sin((x - s.xLeft) * 0.32)) * 3)
    end
    gfx.pixel(x, top, s.endangered and pal.shelfDanger or pal.shelfEdge)
    gfx.rect(x, top + 1, 1, 3, pal.shelfTop)
    gfx.rect(x, top + 4, 1, 10, pal.shelfMid)
    gfx.rect(x, top + 14, 1, math.max(0, SCREEN_H - top - 14), pal.shelfDark)
    for y = top + 4, SCREEN_H - 1 do
      if (x - math.floor(middle) + y) % 8 < 2 then gfx.pixel(x, y, pal.shelfTop) end -- the veins
    end
  end

  local c = s.endangered and pal.beaconRed or pal.shelfEdge
  local x0, y0 = round(s.xLeft), round(s.topY)
  for x = math.max(44, round(s.xLeft - 150)), x0 - 1 do
    if (x + math.floor(time * 16)) % 8 < 4 then gfx.pixel(x, y0, c, s.endangered and 0.85 or 0.45) end
  end
  gfx.rect(x0 - 2, y0 - 1, 5, 2, c)
  if round(s.xRight - s.xLeft) >= 26 then
    local ink = s.endangered and pal.bridgeWarn or pal.shelfEdge
    gfx.text(round(middle), y0 + 6, round(s.topY - surface) .. "M", ink, { font = "tiny", align = "center" })
  end
end

local function deep_sapphire_water(surface, bed, time, sills)
  local depths = { pal.waterTop, pal.waterMid, pal.waterDeep, pal.waterAbyss }
  gfx.gradient(0, surface, SCREEN_W, SCREEN_H - surface, depths)
  shafts(surface, bed, time)
  gfx.draw(sea_bed(bed), 0, 0)
  for _, s in ipairs(sills) do sill(s, surface, bed, time) end
end

return deep_sapphire_water
