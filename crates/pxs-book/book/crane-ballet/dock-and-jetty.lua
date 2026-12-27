-- Harbour water with the sun's path on it
-- Shows: a harbour bay at dawn seen from the side: dark teal water with faint ripples, down the middle the sun's
--   reflection, a shimmering stack of pale gold and orange bars that widens towards the viewer; at the left a
--   concrete quay with arches and hazard stripes, at the right a low jetty on piles.
-- How: the reflection is not a mirrored picture but a stack of bars, one on every second row, so the dark water
--   shows between them. Each row has two see-through bars: a wide orange one and a pale gold one half as wide on top
--   of it. The width grows with every row down, and each row is pushed sideways by a sine of time and of its own y,
--   the gold bar the other way and half as far, so the path flickers like broken light. The water under it is one
--   dithered gradient, dark, light, dark; its ripples are see-through dashes on every fourth row, set out of line by
--   a modulo and swaying a few pixels. Quay and jetty are plain rects laid over the water at the end, lightest on
--   their upper edge.
-- Subjects: water, light, building, stone
-- Techniques: gradient, dither, reflection, sun path, alpha, sine sway, layered rects, hazard stripes
-- Parameters: dock_and_jetty(time, bays): the time in seconds, and a list of x positions of loading bays marked on
--   the quay (empty: none). Laid out for a screen 384 wide; the water lies from y = 152 to 190, SUN_X is the middle
--   of the reflection.
-- From: Crane Ballet, https://pixelart.studio/games/crane-ballet

local pal = {
  ink = "#0a101a",
  sky6 = "#f2ac68",
  sky7 = "#ffe49e",
  sea0 = "#0c1e30",
  sea1 = "#143652",
  sea2 = "#1f5573",
  sea3 = "#35849e",
  steel0 = "#1c2736",
  steel1 = "#3b4c61",
  steel2 = "#6b8096",
  quay0 = "#35404f",
  quay1 = "#586575",
  quay2 = "#8794a3",
  ylw1 = "#d68a18",
  ylw2 = "#ffc12e",
  ylw3 = "#fff09c",
  crm2 = "#eb3b52",
}

local SCREEN_W = 384 -- the screen this is laid out for
local SUN_X = 188
local RIPPLE = pal.sea3 .. "6b" -- 0.42 of it
local SUN_WIDE = pal.sky6 .. "6b" -- 0.42
local SUN_CORE = pal.sky7 .. "94" -- 0.58

local function round(v)
  return math.floor(v + 0.5)
end

-- a bar 1 pixel high whose ends may lie between pixels
local function bar(x, y, w, c)
  gfx.rect(round(x), y, round(x + w) - round(x), 1, c)
end

local function bay_water(time)
  gfx.gradient(0, 152, SCREEN_W, 38, { pal.sea1, pal.sea2, pal.sea1 })
  for y = 156, 184, 4 do
    local shift = round(math.sin(time * 2.1 + y) * 3)
    for x = 128, SCREEN_W - 11, 26 do
      gfx.rect(x + y * 7 % 13 + shift, y, 9, 1, RIPPLE)
    end
  end
  -- the sun's path: wider and wider towards the viewer, every row swaying by itself
  for y = 153, 185, 2 do
    local spread = 18 + (y - 152) * 1.15
    local sway = math.sin(time * 3.1 + y * 0.55) * 3
    bar(SUN_X - spread / 2 + sway, y, spread, SUN_WIDE)
    bar(SUN_X - spread / 4 - sway * 0.5, y, spread * 0.46, SUN_CORE)
  end
end

-- the low jetty at the right: a slab with a lit edge, a hazard stripe, piles that reach into the water
local function jetty()
  gfx.rect(240, 156, 144, 14, pal.quay0)
  gfx.rect(240, 154, 144, 3, pal.quay1)
  gfx.rect(240, 154, 144, 1, pal.quay2)
  for x = 246, 283, 6 do
    gfx.rect(x, 157, 3, 2, pal.crm2)
    gfx.rect(x + 3, 157, 3, 2, pal.steel0)
  end
  for x = 248, 376, 22 do
    gfx.rect(x, 164, 4, 10, pal.steel0)
    gfx.rect(x + 1, 164, 1, 9, pal.steel1)
  end
end

-- the quay at the left: wall, deck, hazard stripe, arches with dark water in them, fender, bollards
local function quay(bays)
  gfx.rect(0, 164, 124, 52, pal.quay0)
  gfx.rect(0, 161, 126, 4, pal.quay1)
  gfx.rect(0, 161, 126, 1, pal.quay2)
  gfx.rect(0, 165, 125, 1, pal.ink)
  for x = 2, 121, 8 do
    gfx.rect(x, 166, 4, 2, pal.ylw2)
    gfx.rect(x + 4, 166, 4, 2, pal.steel0)
  end
  for x = 8, 117, 28 do
    gfx.rect(x, 172, 16, 44, pal.steel0)
    gfx.rect(x + 1, 173, 14, 16, pal.sea0)
    gfx.rect(x + 2, 173, 12, 3, pal.ink)
  end
  gfx.rect(123, 166, 3, 14, pal.ink)
  gfx.rect(124, 167, 1, 12, pal.steel1)
  for _, x in ipairs({ 10, 114 }) do
    gfx.rect(x, 158, 4, 3, pal.steel0)
    gfx.rect(x - 1, 157, 6, 2, pal.steel2)
  end
  -- the rail, and a yellow mark for every loading bay
  gfx.rect(0, 160, 120, 1, pal.steel0)
  for _, at in ipairs(bays) do
    local x = round(at)
    gfx.rect(x - 10, 160, 20, 2, pal.steel0)
    gfx.rect(x - 9, 161, 18, 1, pal.ylw1)
    gfx.pixel(x - 9, 160, pal.ylw3)
    gfx.pixel(x + 8, 160, pal.ylw3)
  end
end

local function dock_and_jetty(time, bays)
  bay_water(time)
  jetty()
  quay(bays)
end

return dock_and_jetty
