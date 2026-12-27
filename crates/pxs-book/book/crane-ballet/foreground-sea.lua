-- Open sea in rows of waves
-- Shows: a strip of open sea, an ocean seen from the side at dawn: teal at the top, nearly black at the bottom,
--   crossed by six rows of short wave crests that run to the left, white foam in the first row, with the orange
--   light of a low sun under some of them and a small red buoy bobbing at the left.
-- How: three things on top of each other. First one dithered gradient of three blues, lightest at the horizon.
--   Then the waves: six rows, 5 pixels apart, of eleven bars each, 1 pixel high and 7 to 16 long. A row's bars share
--   one speed and come round again by a modulo; the near rows run faster than the far ones, which gives depth
--   without any perspective. The colour steps down row by row: foam, then the light teal, then the middle one, so
--   the crests sink into the dark. Last the light: a bar that is just now inside the sun's strip gets a shorter,
--   half see-through orange bar right under it, so the glitter stays in place while the waves run through it. The
--   buoy and the foam at the wall go up and down by a rounded sine, a whole pixel at a time.
-- Subjects: water, light
-- Techniques: waves, gradient, dither, wrapped bars, parallax rows, sun glitter, alpha, bobbing, sine, glow, blink
-- Parameters: foreground_sea(time): the time in seconds. The sea reaches from LEFT to the right edge and from TOP
--   to the bottom of a screen of 384 x 216; SUN_X0 and SUN_X1 are the strip the sun lights.
-- From: Crane Ballet, https://pixelart.studio/games/crane-ballet

local pal = {
  sea0 = "#0c1e30",
  sea1 = "#143652",
  sea2 = "#1f5573",
  sea3 = "#35849e",
  foam = "#dbf5f7",
  sky6 = "#f2ac68",
  crm1 = "#a81e37",
  crm2 = "#eb3b52",
  white = "#f7fbff",
  ylw0 = "#7d450a",
  ylw2 = "#ffc12e",
  ylw3 = "#fff09c",
}

local SCREEN_W, SCREEN_H = 384, 216 -- the screen this is laid out for
local LEFT, TOP = 124, 184 -- the sea's top left corner
local SUN_X0, SUN_X1 = 152, 228 -- waves between these glitter
local GLINT = pal.sky6 .. "73" -- 0.45 of it

local function round(v)
  return math.floor(v + 0.5)
end

-- a bar 1 pixel high whose ends may lie between pixels
local function bar(x, y, w, c)
  gfx.rect(round(x), y, round(x + w) - round(x), 1, c)
end

local function foreground_sea(time)
  local width = SCREEN_W - LEFT
  gfx.gradient(LEFT, TOP, width, SCREEN_H - TOP, { pal.sea2, pal.sea1, pal.sea0 })

  -- the crests, far rows first
  for row = 0, 5 do
    local y = TOP + 1 + row * 5
    local speed = 10 + row * 3
    local c = row == 0 and pal.foam or row < 3 and pal.sea3 or pal.sea2
    for i = 0, 10 do
      local x = LEFT + (i * 27 + row * 17 - time * speed) % width
      local room = SCREEN_W - x -- a crest is cut off at the screen's edge
      local len = 7 + (i + row) % 4 * 3
      bar(x, y, math.min(len, room), c)
      if x > SUN_X0 and x < SUN_X1 and row < 4 then
        bar(x, y + 1, math.min(len - 2, room), GLINT)
      end
    end
  end

  -- foam lapping at the wall on the left
  local lap = round(math.sin(time * 3.8))
  gfx.rect(LEFT, TOP - 1 + lap, 5, 1, pal.foam)
  gfx.rect(LEFT + 1, TOP + 1 + lap, 3, 1, pal.sea3)

  -- the buoy: hull, body, cap, a lamp that blinks, and the foam it stands in
  local bx, by = 156, TOP + 2 + round(math.sin(time * 2.9 + 0.7) * 1.4)
  gfx.rect(bx - 3, by + 1, 7, 2, pal.crm1)
  gfx.rect(bx - 2, by - 2, 5, 3, pal.crm2)
  gfx.rect(bx - 1, by - 4, 3, 2, pal.white)
  local lit = math.sin(time * 5.2) > 0.25
  gfx.pixel(bx, by - 5, lit and pal.ylw3 or pal.ylw0)
  if lit then gfx.glow(bx, by - 5, 5, pal.ylw2, 0.35) end
  gfx.rect(bx - 4, by + 3, 9, 1, pal.foam)
end

return foreground_sea
