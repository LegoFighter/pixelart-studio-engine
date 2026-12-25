-- Avalanche
-- Shows: an avalanche rolling in from the left: a pale body of snow with churning pockets and, along its front, a
--   column of billowing powder clouds that throw spray ahead. While it is still off the screen, puffs of spray at
--   the left edge warn of it.
-- How: circles only. A billow is four circles laid over each other, each smaller and paler and further up and
--   right, so it reads as a lit ball with a shadow under it; 14 of them stand in a column, pushed left and right
--   by two sines of time with a different phase each, the lower ones leading. Pockets drift through the body by a
--   modulo of time. Nothing is stored between frames: everything is a function of time.
-- Subjects: snow, weather, effect
-- Techniques: circle, layered circles, sine motion, modulo drift, telegraph
-- Parameters: avalanche(wall_x, time): the front's x on the screen (below -6 only the warning shows; nothing
--   from about -100 down) and the time in seconds. It covers the screen's height below y = 18, the HUD's strip.
-- From: Cablecar Otter, https://pixelart.studio/games/cablecar-otter

local pal = {
  skyMist = "#d6f0ff",
  snowPure = "#ffffff",
  snowCream = "#f0f9ff",
  snowLight = "#cde7fa",
  snowShade = "#86b5de",
  snowDeep = "#4b7aa8",
  iceBright = "#8cf5ff",
}

local SCREEN_W, SCREEN_H = 384, 216 -- the screen this is laid out for

local function round(v)
  return math.floor(v + 0.5)
end

local function avalanche(wall_x, time)
  local W, H = SCREEN_W, SCREEN_H
  local edge = round(wall_x)

  -- still off the screen: spray drifting in at the left edge, more of it the nearer the wall is
  if edge < -6 then
    local near = math.max(0, 1 + edge / 95)
    if near > 0.05 then
      for i = 0, math.ceil(near * 14) - 1 do
        -- (math.fmod: the remainder towards zero, as the game takes it, also for a time below zero)
        local py = 24 + math.fmod(i * 29 + math.floor(time * 40), H - 30)
        local px = math.floor(math.fmod(time * 95 + i * 17, 22) * near)
        gfx.rect(px, py, 3, 2, i % 2 == 0 and pal.snowPure or pal.skyMist)
      end
    end
    return
  end

  -- the body behind the front, with pockets of shade and light drifting to the right
  if edge > 0 then
    gfx.rect(0, 18, math.min(W, edge), H - 18, pal.snowLight)
    for i = 0, 15 do
      local sy = 24 + (i * 17) % (H - 28)
      local sx = round(math.fmod(i * 23 + time * 55, math.max(12, edge)) - 6)
      local r = 7 + (i % 4) * 3
      if sx < edge - 4 then
        gfx.circle(sx, sy + 2, r, pal.snowShade)
        gfx.circle(sx + 2, sy, math.max(3, r - 2), pal.snowCream)
      end
    end
  end

  -- the front: a column of billows, each rolling on its own phase
  for i = 0, 13 do
    local by = 22 + i * 15
    local roll = math.sin(time * 7.5 + i * 1.35)
    local curl = math.cos(time * 5.2 + i * 0.9)
    local lead = (i / 13) ^ 1.25 * 18 -- the foot of the wall runs ahead of its top
    local cx = edge + round(roll * 6 + curl * 4 + lead) - 10
    local r = 10 + (i * 5) % 4 * 2 + (i > 9 and 3 or 0)

    gfx.circle(cx - 2, by + 3, r + 1, pal.snowDeep) -- the shadow under the curl
    gfx.circle(cx, by + 1, r, pal.snowShade)
    gfx.circle(cx + 3, by - 2, math.max(4, r - 2), pal.snowLight)
    gfx.circle(cx + 5, by - 3, math.max(3, r - 5), pal.snowPure) -- the lit crest

    -- spray thrown ahead of the billow
    local jet = math.abs(math.sin(time * 11 + i * 2.3))
    local sx = cx + r + 2 + round(jet * 16)
    local sy = by - 4 + round(math.cos(time * 9 + i) * 5)
    gfx.rect(sx, sy, 3, 2, pal.snowPure)
    gfx.rect(sx + 5, sy - 2, 2, 1, pal.iceBright)
    if i % 3 == 0 then gfx.pixel(sx + 9, sy + 2, pal.snowCream) end
  end
end

return avalanche
