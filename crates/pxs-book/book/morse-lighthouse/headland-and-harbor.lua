-- Harbour cove and surf under a lighthouse
-- Shows: a cove of dark green water seen from above, its waves long bent bands that roll to the right, with a
--   quay, two piers whose lamps are mirrored in it, and two green buoys bobbing; below it a headland of grey rock
--   and moss with white surf breaking along the whole coast, a cottage and a striped lighthouse whose lamp glows.
-- How: the waves are one formula: sin(y x 0.42 + bend(x)), where bend is a sine of x and time. So the bands lie
--   across the view and the bend runs through them. The value picks one of three tones (above 0.72 light, above
--   -0.15 middle, else dark): hard steps, no blending, which is what makes it look like pixel art. Lamps are
--   mirrored as five short see-through bars under each other, each swaying by its own sine, narrower and fainter
--   further down. The surf: for every screen row the coast has one x, and foam goes out from there by 1 to 6 pixels,
--   a sine of time and y, so it runs along the coast; the first two pixels and every fourth after them are white,
--   the others pale blue. The rock never changes, so it is painted once into a gfx.canvas: a sum of two slanted
--   sines picks its tone, and the distance to the coast the dark rim.
-- Subjects: water, stone, building, light, backdrop
-- Techniques: waves, sine bands, tone steps, surf, shoreline function, reflection, alpha, canvas, ascii art, glow,
--   bobbing
-- Parameters: headland_and_harbor(time, shutter_open, dash, heat, overheated, beam_angle, dawn): time in seconds,
--   the rest is the lamp: shutter open or shut, dash: golden light instead of white, heat 0 to 1 (red from 0.65 on),
--   overheated: dead and red, beam_angle in radians turns the lens, dawn 0 to 1 a stronger halo while shut (default
--   0). It fills the left 96 pixels of a screen of 384 x 216 below y = 20.
-- From: Morse Lighthouse, https://pixelart.studio/games/morse-lighthouse

local pal = {
  seaAbyss = "#091829",
  foam = "#b6dce8",
  foamBright = "#eef9fc",
  harborDeep = "#0e2d3b",
  harborMid = "#164454",
  harborLight = "#256675",
  buoyGreen = "#3be3a8",
  buoyGreenDim = "#177a5f",
  cliffOutline = "#07101a",
  cliffDark = "#1c2b3b",
  cliffMid = "#31485e",
  cliffLight = "#4e6b85",
  cliffRim = "#7898b0",
  cliffMoss = "#2d574c",
  cliffMossHi = "#487d68",
  reefMid = "#2c4459",
  reefLight = "#55748c",
  towerWhite = "#ede8db",
  towerShade = "#afb8c4",
  towerDark = "#6a788c",
  towerRed = "#cf423a",
  towerRedDark = "#8c2320",
  copper = "#3a8778",
  copperHi = "#6ec4b0",
  brass = "#deb049",
  brassDark = "#966b22",
  cottageRoof = "#3b4c5e",
  windowWarm = "#ffc457",
  beamCore = "#fffbe0",
  beamGold = "#ffd859",
  beamAmber = "#f29d2e",
  beamHot = "#ff5c38",
  beamRed = "#e62e3d",
  dotCyan = "#7df4ff",
  hullOutline = "#171110",
  hullDark = "#4d2c1e",
  hullMid = "#824b2c",
  deck = "#d9b382",
}

local TOP, BOTTOM = 20, 216 -- the picture's first row, and the row after its last
local COVE_END, CLIFF_TOP = 120, 122 -- the water ends above this row, the headland begins at this one
local LAMP_X, LAMP_Y = 48, 122 -- the middle of the lighthouse's lamp

local colours = {
  K = pal.hullOutline, O = pal.cliffOutline, w = pal.foamBright, f = pal.foam, C = pal.reefMid, R = pal.reefLight,
  W = pal.towerWhite, A = pal.towerShade, D = pal.towerDark, T = pal.towerRed, t = pal.towerRedDark,
  P = pal.copper, p = pal.copperHi, B = pal.brass, u = pal.brassDark, G = pal.windowWarm,
  n = pal.buoyGreen, N = pal.buoyGreenDim,
}

local buoy = {
  "...n...",
  "..nwn..",
  "...N...",
  "..KOK..",
  ".KNNNK.",
  ".KnnNK.",
  "KNNNNNK",
  ".KKKKK.",
  "ffwwwff",
}

local tower = {
  "...........OO...........",
  "..........OppO..........",
  ".........OPppPO.........",
  "........OPPPPPPO........",
  ".......OPPPPPPPPO.......",
  "......OOBBBBBBBBOO......",
  "......OOB......BOO......",
  ".....OOB........BOO.....",
  ".....OOB........BOO.....",
  ".....OOB........BOO.....",
  ".....OOB........BOO.....",
  ".....OOB........BOO.....",
  ".....OOB........BOO.....",
  "....OOOBBBBBBBBBBOOO....",
  "....ODDDDDDDDDDDDDDO....",
  ".....OOWWWWWWWWAAOO.....",
  "......OWWWWWWWAAAO......",
  "......OWWWWWWWAAAO......",
  "......OTTTTTTTtttO......",
  "......OTTTTTTTtttO......",
  "......OTTTTTTTtttO......",
  "......OTTTTTTTtttO......",
  ".....OOWWWWWWWWAAOO.....",
  ".....OWWWWWWWWWAAAO.....",
  ".....OWWWWOGOWWAAAO.....",
  ".....OWWWWOGOWWAAAO.....",
  ".....OWWWWWWWWWAAAO.....",
  ".....OTTTTTTTTTtttO.....",
  ".....OTTTTTTTTTtttO.....",
  ".....OTTTTTTTTTtttO.....",
  ".....OTTTTTTTTTtttO.....",
  "....OOWWWWWWWWWWAAOO....",
  "....OWWWWWWWWWWWAAAO....",
  "....OWWWWWWWWWWWAAAO....",
  "....OWWWWWWWWWWWAAAO....",
  "....OWWWWWOGOWWWAAAO....",
  "....OWWWWWOGOWWWAAAO....",
  "....OTTTTTTTTTTTtttO....",
  "....OTTTTTTTTTTTtttO....",
  "....OTTTTTTTTTTTtttO....",
  "....OTTTTTTTTTTTtttO....",
  "...OOWWWWWWWWWWWWAAOO...",
  "...OWWWWWWWWWWWWWAAAO...",
  "...OWWWWWWWWWWWWWAAAO...",
  "...OWWWWWWWWWWWWWAAAO...",
  "...OWWWWWDDDDWWWWAAAO...",
  "...OWWWWWDuuDWWWWAAAO...",
  "...OWWWWWDuuDWWWWAAAO...",
  "..OODDDDDDDDDDDDDDDDOO..",
  "..ODDDDDDDDDDDDDDDDDDO..",
}

local cottage = {
  "....OOOOOOOOOOOO....",
  "...OCCCCCCCCCCCCO...",
  "..OCRRRRRRRRRRRCCO..",
  ".OCCCCCCCCCCCCCCCCO.",
  "OOOOOOOOOOOOOOOOOOOO",
  "..OWWWWWWWWWWWWAAO..",
  "..OWWOGGOWWOGGOAAO..",
  "..OWWOGGOWWOGGOAAO..",
  "..OWWWWWWWWWWWWAAO..",
  "..OWWWWODDOWWWWAAO..",
  "..OWWWWODDOWWWWAAO..",
  ".OODDDDDDDDDDDDDDOO.",
}

local function round(v)
  return math.floor(v + 0.5)
end

-- a colour with a part of its strength, for a bar that lets the water through
local function part(c, a)
  return string.format("%s%02x", c, round(a * 255))
end

-- the cove: bands of three tones, each row drawn as runs of one tone
local function cove(time)
  local bend = {} -- how far the bands are pushed in every column: the same for all rows
  for x = 0, 89 do bend[x] = math.sin(x * 0.12 - time * 1.1) * 1.6 end
  for y = TOP, COVE_END - 1 do
    local last = math.floor(80 + math.sin(y * 0.055) * 5) -- the breakwater's line, where the open sea begins
    local from, tone = 0, nil
    for x = 0, last do
      local wave = math.sin(y * 0.42 + bend[x])
      local c = wave > 0.72 and pal.harborLight or wave > -0.15 and pal.harborMid or pal.harborDeep
      if c ~= tone then
        if tone then gfx.rect(from, y, x - from, 1, tone) end
        from, tone = x, c
      end
    end
    gfx.rect(from, y, last + 1 - from, 1, tone)
  end
end

local PIERS = { 38, 72 } -- the y of the two piers

-- a pier's lamp in the water: five bars, each swaying by itself, narrower and fainter downwards
local function lamp_in_water(y, time)
  for dy = 6, 14, 2 do
    local sway = round(math.sin(time * 3.5 + dy * 0.7 + y) * 1.5)
    local w = math.max(1, 5 - (dy - 6) // 2)
    gfx.rect(39 + sway - w // 2, y + dy, w, 1, part(pal.windowWarm, 0.42 - (dy - 6) * 0.03))
  end
end

local function pier(y, time)
  gfx.rect(18, y, 24, 6, pal.hullDark)
  gfx.rect(18, y + 1, 23, 3, pal.hullMid)
  gfx.rect(18, y + 1, 22, 1, pal.deck)
  for x = 21, 39, 4 do
    gfx.pixel(x, y + 2, pal.hullOutline)
    gfx.pixel(x, y + 5, pal.hullOutline)
  end
  gfx.rect(39, y - 3, 2, 5, pal.cliffOutline)
  gfx.pixel(39, y - 3, pal.windowWarm)
  gfx.pixel(40, y - 3, pal.beamCore)
  gfx.glow(40, y - 2, 10, pal.windowWarm, 0.34 * (0.8 + math.sin(time * 7 + y) * 0.2))
end

-- the quay at the left edge, three roofs on it, and the breakwater at the top
local function quay()
  gfx.rect(0, TOP, 18, 88, pal.cliffDark)
  gfx.rect(16, TOP, 3, 88, pal.cliffMid)
  gfx.rect(19, TOP, 1, 88, pal.cliffOutline)
end

local function roofs_and_breakwater()
  gfx.rect(2, 26, 12, 14, pal.cottageRoof)
  gfx.rect(3, 27, 10, 4, pal.cliffMid)
  gfx.rect(5, 34, 3, 3, pal.windowWarm)
  gfx.rect(2, 50, 12, 16, pal.cottageRoof)
  gfx.rect(3, 51, 10, 4, pal.cliffMid)
  gfx.rect(6, 58, 3, 3, pal.windowWarm)
  gfx.rect(2, 82, 13, 14, pal.cottageRoof)
  gfx.rect(5, 87, 3, 3, pal.windowWarm)
  gfx.rect(66, TOP, 18, 7, pal.cliffDark)
  gfx.rect(67, TOP + 1, 15, 4, pal.cliffMid)
  gfx.rect(68, TOP + 1, 13, 1, pal.cliffRim)
end

local function buoys(time)
  local pulse = 0.45 + math.sin(time * 4.5) * 0.2
  local y1 = 29 + round(math.sin(time * 2.8) * 1.2)
  local y2 = 96 + round(math.sin(time * 2.8 + 1.9) * 1.2)
  local img = gfx.art(buoy, colours)
  gfx.draw(img, 80, y1)
  gfx.draw(img, 80, y2)
  gfx.glow(83, y1 + 1, 12, pal.buoyGreen, pulse)
  gfx.glow(83, y2 + 1, 12, pal.buoyGreen, pulse)
end

-- the coast: the x where the rock ends in screen row y, a quarter of a sine with two small ones for the jags
local function coast(y)
  local t = math.min(1, (y - CLIFF_TOP) / (BOTTOM - CLIFF_TOP))
  local cape = 20 + math.sin(math.min(1, t * 1.25) * math.pi * 0.5) * 64
  local jag = round(math.sin(y * 0.27) * 4 + math.cos(y * 0.63) * 2.5)
  return math.min(94, math.max(12, round(cape + jag)))
end

-- foam along the coast, running out and back
local function surf(time)
  local shift = math.floor(time * 10)
  for y = CLIFF_TOP, BOTTOM - 1 do
    local x0 = coast(y)
    for x = x0 + 1, x0 + round(math.sin(time * 3.8 - y * 0.18) * 2.5 + 3.5) do
      local bright = x <= x0 + 2 or (x + shift) % 4 == 0
      gfx.pixel(x, y, bright and pal.foamBright or pal.foam)
    end
  end
end

-- three boulders: dark, then smaller and lighter circles moved up and left
local boulders = {
  { 68, 178, 7, pal.cliffDark }, { 67, 176, 5, pal.cliffMid }, { 66, 175, 2, pal.cliffLight },
  { 26, 194, 8, pal.cliffDark }, { 25, 192, 6, pal.cliffMid }, { 24, 190, 3, pal.cliffLight },
  { 78, 200, 6, pal.cliffDark }, { 77, 199, 4, pal.cliffMid },
}

local rock -- the headland on a canvas, painted at the first call

local function headland()
  if not rock then
    rock = gfx.canvas(96, BOTTOM)
    local before = gfx.target(rock)
    for y = CLIFF_TOP, BOTTOM - 1 do
      local x0 = coast(y)
      for x = 0, x0 do
        local inland = x0 - x
        local ridge = math.sin(x * 0.19 + y * 0.11) + math.cos(x * 0.08 - y * 0.22)
        local c = pal.cliffMid
        if inland <= 3 then
          c = pal.cliffDark
        elseif y < 168 and inland > 8 and ridge > 0.55 then
          c = pal.cliffMoss
        elseif y < 164 and inland > 14 and ridge > 1.05 then
          c = pal.cliffMossHi
        elseif ridge > 0.45 then
          c = pal.cliffLight
        elseif ridge < -0.55 then
          c = pal.cliffDark
        end
        if y < 146 and inland >= 3 and inland <= 6 and ridge > 0 then c = pal.cliffRim end -- lit by the lamp
        if inland == 0 or y == CLIFF_TOP then c = pal.cliffOutline end
        gfx.pixel(x, y, c)
      end
    end
    for _, b in ipairs(boulders) do gfx.circle(b[1], b[2], b[3], b[4]) end
    gfx.draw(gfx.art(cottage, colours), 11, 152)
    gfx.target(before)
  end
  gfx.draw(rock, 0, 0)
  gfx.glow(20, 159, 9, pal.windowWarm, 0.28) -- the cottage's window
end

-- the tower, the turning lens in its lamp room, and the halo
local function lighthouse(time, open, dash, heat, overheated, angle, dawn)
  gfx.draw(gfx.art(tower, colours), LAMP_X - 12, LAMP_Y - 14)

  local x, y = LAMP_X - 4, LAMP_Y - 7
  gfx.rect(x, y, 8, 7, overheated and pal.cliffDark or pal.seaAbyss)
  -- the lens: light and dark stripes that change places as it turns
  local a, b, core
  if overheated then
    a, b = pal.beamRed, pal.towerRedDark
  elseif open then
    a, b, core = pal.beamCore, dash and pal.beamGold or pal.dotCyan, pal.beamCore
  else
    a, b = pal.brass, pal.brassDark
    if heat > 0.65 then a, b = pal.beamHot, pal.beamAmber end
    core = heat > 0.7 and pal.beamHot or pal.windowWarm
  end
  local turn = round((angle + math.pi) / (math.pi * 2) * 12)
  for i = 0, 7 do
    gfx.rect(x + i, y + 1, 1, 5, (i + turn) % 2 == 0 and a or b)
  end
  if core then gfx.rect(LAMP_X - 2, LAMP_Y - 5, 4, 3, core) end

  if overheated then
    gfx.glow(LAMP_X, LAMP_Y - 3, 18, pal.beamRed, 0.35 + math.sin(time * 16) * 0.2)
  elseif open then
    gfx.glow(LAMP_X, LAMP_Y - 3, dash and 34 or 26, dash and pal.beamGold or pal.beamCore, dash and 0.85 or 0.72)
    if heat > 0.65 then gfx.glow(LAMP_X, LAMP_Y - 3, 20, pal.beamHot, (heat - 0.65) * 1.4) end
  else
    gfx.glow(LAMP_X, LAMP_Y - 3, 15, pal.beamAmber, 0.32 + dawn * 0.15)
  end
end

local function headland_and_harbor(time, shutter_open, dash, heat, overheated, beam_angle, dawn)
  cove(time)
  for _, y in ipairs(PIERS) do lamp_in_water(y, time) end
  quay()
  for _, y in ipairs(PIERS) do pier(y, time) end
  roofs_and_breakwater()
  buoys(time)
  surf(time)
  headland()
  lighthouse(time, shutter_open, dash, heat, overheated, beam_angle, dawn or 0)
end

return headland_and_harbor
