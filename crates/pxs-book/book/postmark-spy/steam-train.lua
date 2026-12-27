-- Steam train with a trail of smoke
-- Shows: an express train seen from the side, driving to the right: a dark blue engine with brass bands, a
--   smokestack, a lamp that lights the way and red wheels with a rod that turns, three carriages with lit windows
--   behind it. White puffs leave the stack, swell, turn grey and drift back over the roofs.
-- How: a puff is one disc whose age runs from 0 to 1 in a loop (a modulo of time; six puffs, each a sixth later).
--   With its age it moves back by up to 34 pixels and up by 11, its radius grows from 1.6 to 4 and it turns from
--   white to pale blue halfway; a slow sine sways it. Back is what makes it a trail: a train that stands lets it
--   rise more steeply (18 back) and slower, with four puffs. The train is rects: a dark body, a light roof line, a
--   red stripe; the windows are two rects each and the wheels two discs and a pixel.
-- Subjects: smoke, vehicle, metal, light
-- Techniques: looping particles, growing circles, colour by age, drift against the motion, rects, turning rod, glow
-- Parameters: steam_train(x, y, wheels, time, moving): the top left corner of the engine's cab (the carriages reach
--   132 pixels to the left of it, the stack 36 to the right); wheels: how far it has rolled, any number that grows;
--   time in seconds; moving true or false.
-- From: Postmark Spy, https://pixelart.studio/games/postmark-spy

local pal = {
  woodVoid = "#170f0a",
  woodDeep = "#241811",
  woodLight = "#76533a",
  brassGold = "#dca94c",
  brassBright = "#f7d478",
  brassSpec = "#fff3c4",
  lampGlow = "#ffbe5c",
  steamMid = "#cde1ed",
  steamBright = "#eef8ff",
  skyDusk = "#293563",
  trainBody = "#243042",
  trainTrim = "#c9383c",
  trainBrass = "#f0c154",
}

local function round(v)
  return math.floor(v + 0.5)
end

local function carriage(x, y, n, wheels)
  gfx.rect(x, y, 40, 13, pal.trainBody)
  gfx.rect(x + 1, y - 1, 38, 2, pal.woodLight) -- the roof
  gfx.rect(x, y + 9, 40, 2, pal.trainTrim)
  gfx.rect(x, y + 11, 40, 2, pal.woodVoid)
  for i = 0, 3 do
    local wx = x + 4 + i * 9
    gfx.rect(wx, y + 3, 6, 5, pal.brassBright)
    gfx.rect(wx + 1, y + 4, 4, 3, pal.brassSpec)
    if (n + i) % 3 == 0 then gfx.rect(wx + 2, y + 5, 2, 3, pal.woodDeep) end -- somebody sits there
  end
  gfx.rect(x + 40, y + 10, 4, 2, pal.woodVoid) -- the coupling
  local spoke = math.floor(wheels) % 2
  for _, dx in ipairs({ 6, 13, 27, 34 }) do
    gfx.rect(x + dx, y + 13, 4, 3, pal.woodVoid)
    gfx.pixel(x + dx + 1 + spoke, y + 14, pal.brassGold)
  end
end

local function engine(x, y, wheels)
  -- the cab with its window
  gfx.rect(x, y, 16, 15, pal.trainBody)
  gfx.rect(x - 1, y - 1, 18, 2, pal.trainTrim)
  gfx.rect(x + 3, y + 3, 8, 5, pal.brassBright)
  gfx.rect(x + 4, y + 4, 6, 3, pal.lampGlow)
  -- the boiler: a lighter band where the sky falls on it, a red one below, brass hoops round it
  gfx.rect(x + 16, y + 3, 24, 11, pal.trainBody)
  gfx.rect(x + 16, y + 4, 24, 2, pal.skyDusk)
  gfx.rect(x + 16, y + 11, 24, 2, pal.trainTrim)
  for _, dx in ipairs({ 21, 28, 35 }) do gfx.rect(x + dx, y + 3, 1, 10, pal.trainBrass) end
  -- the dome and the smokestack
  gfx.rect(x + 23, y, 5, 3, pal.trainBrass)
  gfx.rect(x + 24, y - 1, 3, 1, pal.brassSpec)
  gfx.rect(x + 34, y - 2, 4, 5, pal.woodVoid)
  gfx.rect(x + 33, y - 3, 6, 2, pal.trainBrass)
  -- the nose, its lamp, the rail guard
  gfx.rect(x + 40, y + 5, 3, 9, pal.woodVoid)
  gfx.rect(x + 41, y + 6, 2, 3, pal.brassSpec)
  gfx.glow(x + 44, y + 7, 7, pal.lampGlow, 0.55)
  gfx.line(x + 40, y + 14, x + 46, y + 16, pal.trainTrim)
  gfx.rect(x + 40, y + 15, 6, 1, pal.trainTrim)
  -- four wheels, and the rod that goes round with them
  for _, dx in ipairs({ 5, 16, 25, 34 }) do
    gfx.circle(x + dx, y + 15, 3, pal.trainTrim)
    gfx.circle(x + dx, y + 15, 2, pal.woodVoid)
    gfx.pixel(x + dx, y + 15, pal.trainBrass)
  end
  local rx, ry = round(math.cos(wheels * 0.9)), round(math.sin(wheels * 0.9))
  gfx.line(x + 16 + rx, y + 15 + ry, x + 34 + rx, y + 15 + ry, pal.brassSpec)
end

-- the smoke: x, y is the mouth of the stack
local function smoke(x, y, time, moving)
  local puffs = moving and 6 or 4
  for i = 0, puffs - 1 do
    local age = (time * (moving and 1.8 or 0.95) + i / puffs) % 1
    local px = x - age * (moving and 34 or 18) + math.sin(time * 3 + i) * 2
    gfx.circle(px, y - age * 11, 1.6 + age * 2.5, age < 0.45 and pal.steamBright or pal.steamMid)
  end
end

local function steam_train(x, y, wheels, time, moving)
  x, y = round(x), round(y)
  for n = 0, 2 do carriage(x - (n + 1) * 44, y + 2, n, wheels) end
  engine(x, y, wheels)
  smoke(x + 36, y - 4, time, moving)
end

return steam_train
