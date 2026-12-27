-- Forge with a roaring hearth
-- Shows: the inside of a dwarves' forge, a whole screen: a wide hearth behind iron bars, the fire in it yellow at
--   the bottom and dark red at the top, tongues of flame along its floor, and its light on the stone round it.
--   Brick wall, two pillars with lamps, chains that sway, a flagstone floor, and embers that sail up through the
--   room. A second layout has a smaller hearth on the left, three pillars and a rune circle on the floor.
-- How: the body of the fire is one dithered gradient of five colours from ink at the top to gold at the bottom; it
--   stands still. What moves is small: every seven pixels a tongue of two nested rects (orange, gold inside) whose
--   height is two sines of time shifted by its place, and a white pixel on the tall ones. Then two big gfx.glow
--   over the hearth, orange and gold, whose power breathes: they bind fire, bars and stone together, and make it
--   hot. The embers are 18 places from gfx.hash that rise and wrap round by a modulo of time, each at its own
--   speed. Wall and floor never change, so they are drawn into a gfx.canvas once.
-- Subjects: fire, light, backdrop, stone, building
-- Techniques: dithered gradient, nested rects, sine heights, breathing glow, hashed embers, wrapped particles,
--   canvas, brick rows
-- Parameters: forge_hearth(time, wave, wide): time in seconds; wave, a whole number: from 4 on the lamps on the
--   pillars burn red, from 3 on a crack of lava shines in the floor (second layout only); wide true for the big
--   hearth, false for the second layout. It covers the screen of 384 x 216 below the HUD's strip at y = 20.
-- From: Dice Blacksmith, https://pixelart.studio/games/dice-blacksmith

local pal = {
  ink = "#100806",
  soot = "#1b100c",
  stoneDark = "#2a1914",
  stoneMid = "#3e261e",
  stoneLit = "#59382b",
  stoneWarm = "#7a4d3a",
  stoneRim = "#a67054",
  emberDeep = "#59110a",
  emberRed = "#a82111",
  emberOrange = "#e64e17",
  emberBright = "#ff8c24",
  emberGold = "#ffd24a",
  emberWhite = "#fff7cc",
  ironShadow = "#1b1e26",
  ironDark = "#2f3542",
  ironMid = "#4d5669",
  steelMid = "#748096",
  brassDark = "#593710",
  rubyBright = "#eb2849",
}

local SCREEN_W, SCREEN_H = 384, 216 -- the screen this is laid out for
local HUD_H, FLOOR = 20, 128 -- the rows where the wall begins and where the floor does
local ARCH = 34 -- the top of the hearth

local function round(v)
  return math.floor(v + 0.5)
end

-- the two layouts: where the hearth is and how wide, the pillars, the chains, how far down the floor goes
local WIDE = { x = 104, w = 176, pillars = { 8, 354 }, chains = { 54, 326 }, bottom = SCREEN_H }
local SMALL = { x = 68, w = 96, pillars = { 6, 186, 358 }, chains = { 132, 256, 324 }, bottom = 168 }

-- the wall, with the hearth in it as it is without its flames
local function draw_wall(room)
  local W = SCREEN_W
  local low = room == WIDE and pal.emberDeep or pal.stoneLit -- the big hearth reddens the bricks beside it
  gfx.gradient(0, HUD_H, W, 114, { pal.soot, pal.stoneDark, pal.stoneMid, low, pal.stoneDark })
  for row = 0, 9 do
    local y = 22 + row * 11
    gfx.rect(0, y, W, 1, pal.soot)
    for x = row % 2 * 14, W - 1, 28 do
      gfx.rect(x, y, 1, 11, pal.soot)
      local h = gfx.hash(x, row, 77) -- some bricks catch the light, some are missing
      if h > 0.68 then
        gfx.rect(x + 2, y + 2, 10, 2, pal.stoneLit)
      elseif h < 0.25 then
        gfx.rect(x + 2, y + 2, 8, 7, pal.stoneDark)
      end
    end
  end

  -- the arch round the hearth
  local x, w, h = room.x, room.w, FLOOR - ARCH
  gfx.rect(x - 8, ARCH - 4, w + 16, h + 4, pal.stoneMid)
  gfx.frame(x - 8, ARCH - 4, w + 16, h + 4, pal.ink)
  for ax = x - 6, x + w + 5, 12 do
    gfx.rect(ax, ARCH - 3, 10, 5, pal.stoneWarm)
    gfx.rect(ax, ARCH - 3, 10, 1, pal.stoneRim)
  end
  -- the fire's body, and the bars before it
  gfx.gradient(x, ARCH + 6, w, h - 6, { pal.ink, pal.emberDeep, pal.emberRed, pal.emberOrange, pal.emberGold })
  for bx = x + 8, x + w - 5, 14 do
    gfx.rect(bx, ARCH + 6, 3, h - 6, pal.ironShadow)
    gfx.rect(bx + 1, ARCH + 6, 1, h - 6, pal.ironMid)
  end
end

local function draw_floor(room)
  local W, bottom = SCREEN_W, room.bottom
  gfx.gradient(0, FLOOR, W, bottom - FLOOR, { pal.stoneWarm, pal.stoneLit, pal.stoneMid, pal.stoneDark, pal.soot })
  gfx.rect(0, FLOOR, W, 2, pal.ink)
  gfx.rect(0, FLOOR + 2, W, 1, pal.stoneRim)
  -- the slabs: wider the nearer they are
  for row = 0, 3 do
    local y, step = 136 + row * 10, 34 + row * 6
    if y >= bottom then break end
    gfx.rect(0, y, W, 1, pal.stoneDark)
    for x = row * 17 % step, W - 1, step do gfx.rect(x, y, 1, 10, pal.stoneDark) end
  end
end

-- a drawing that never changes, kept on a canvas of the screen's size
local function kept(room, name, draw)
  if not room[name] then
    room[name] = gfx.canvas(SCREEN_W, SCREEN_H)
    local was = gfx.target(room[name])
    draw(room)
    gfx.target(was)
  end
  gfx.draw(room[name], 0, 0)
end

local function flames(room, time)
  local x, w = room.x, room.w
  for fx = x + 3, x + w - 6, 7 do
    local flick = math.sin(time * 7.5 + fx * 0.37) * 4 + math.cos(time * 11 + fx * 0.19) * 2
    local h = math.max(5, round(12 + flick))
    local inner = math.max(3, h - 3)
    gfx.rect(fx, FLOOR - h, 5, h, pal.emberOrange)
    gfx.rect(fx + 1, FLOOR - inner, 3, inner, pal.emberGold)
    if h > 13 then gfx.pixel(fx + 2, FLOOR - h + 1, pal.emberWhite) end
  end
  -- the light of it
  local power = 0.38 + math.sin(time * 5.2) * 0.06
  local wide = room == WIDE
  gfx.glow(x + w / 2, FLOOR - 16, wide and 118 or 74, pal.emberOrange, power)
  gfx.glow(x + w / 2, FLOOR - 8, wide and 68 or 42, pal.emberGold, power * 0.7)
end

local function pillar(x, red)
  gfx.rect(x, HUD_H, 20, 114, pal.stoneMid)
  gfx.rect(x + 2, HUD_H, 4, 114, pal.stoneLit)
  gfx.rect(x + 16, HUD_H, 3, 114, pal.stoneDark)
  gfx.frame(x, HUD_H, 20, 114, pal.ink)
  -- the lamp in its niche
  gfx.rect(x + 6, 46, 8, 12, pal.stoneDark)
  gfx.rect(x + 8, 48, 4, 8, red and pal.rubyBright or pal.emberOrange)
  gfx.rect(x + 9, 50, 2, 4, pal.emberGold)
  gfx.pixel(x + 9, 51, pal.emberWhite)
  gfx.glow(x + 10, 52, 30, red and pal.emberOrange or pal.emberBright, 0.34)
end

local function torch(x, y, time)
  gfx.rect(x - 4, y, 9, 4, pal.ironDark)
  gfx.rect(x - 2, y - 4, 5, 4, pal.emberOrange)
  gfx.rect(x - 1, y - 6 + math.floor(time * 7) % 2, 3, 4, pal.emberGold)
  gfx.pixel(x, y - 5, pal.emberWhite)
  gfx.glow(x, y - 2, 48, pal.emberOrange, 0.32 + math.sin(time * 6.5) * 0.05)
end

local function forge_hearth(time, wave, wide)
  local room = wide and WIDE or SMALL
  kept(room, "wall", draw_wall)
  flames(room, time)
  for _, x in ipairs(room.pillars) do pillar(x, wave >= 4) end
  if not wide then torch(276, 60, time) end

  -- chains from the ceiling: the lower a link, the further it swings
  for i, x in ipairs(room.chains) do
    local long = i % 2 == 1 and 32 or 48
    local sway = math.sin(time * 1.4 + (i - 1) * 2.1) * 1.5
    for d = 0, long - 1, 4 do
      local cx = round(x + sway * (d / long))
      gfx.rect(cx, HUD_H + d, 3, 3, pal.ironDark)
      gfx.pixel(cx + 1, HUD_H + d + 1, pal.steelMid)
    end
  end

  kept(room, "floor", draw_floor)
  if not wide then
    gfx.ring(150, 146, 22, pal.stoneWarm, { dash = 2 })
    gfx.ring(150, 146, 14, pal.brassDark)
    if wave >= 3 then
      gfx.line(238, 152, 266, 155, pal.emberRed)
      gfx.line(266, 155, 294, 150, pal.emberOrange)
      gfx.line(294, 150, 330, 156, pal.emberRed)
      gfx.pixel(266, 155, pal.emberGold)
      gfx.pixel(294, 150, pal.emberGold)
    end
  end

  -- embers: up at four speeds, the even ones drifting right, the odd ones left
  for i = 0, 17 do
    local from = gfx.hash(i, 13, 99)
    local drift = (10 + i % 3 * 5) * (i % 2 == 0 and 1 or -0.5)
    local x = math.floor((from * SCREEN_W + time * drift) % SCREEN_W)
    local y = math.floor(148 - (time * (16 + i % 4 * 7) + from * 120) % 126)
    if y > 22 and y < 156 then
      gfx.pixel(x, y, i % 3 == 0 and pal.emberGold or i % 2 == 0 and pal.emberBright or pal.emberOrange)
      if i % 5 == 0 then gfx.pixel(x, y + 1, pal.emberRed) end
    end
  end
end

return forge_hearth
