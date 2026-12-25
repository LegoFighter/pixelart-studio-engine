-- Alpine backdrop
-- Shows: a winter mountain backdrop that fills the screen: a cobalt sky with a pale sun and wisps of cloud, a far
--   range of jagged snow peaks lit from the right, rolling glacier hills, a row of pines along the valley floor and
--   snowflakes in the wind.
-- How: back to front in one function, every layer moving at its own share of the camera (sun 0.012, clouds 0.045,
--   peaks 0.09, hills 0.2, pines 0.42, flakes 0.55), which is all the parallax there is. The sky is one dithered
--   gradient. The peaks are made per screen column: gfx.hash gives every 68 pixels of world an apex, the column's
--   height lies on the line to it, and the column is filled in bands counted down from its top (rim, snow, low
--   snow, rock), paler on the side that faces the sun. The hills are three sines added up, banded the same way. A
--   pine is rows that widen in tiers, dark left, light right, with a cap of snow. The flakes are places from
--   gfx.hash moved by time and wrapped at the screen's edge. It is about 6000 small draws a frame; for a camera
--   that stands still, draw it into a gfx.canvas once and draw the canvas instead.
-- Subjects: backdrop, sky, mountain, snow, tree, cloud, weather
-- Techniques: parallax, gradient, hashed terrain, column bands, sine hills, glow, wrapped particles
-- Parameters: alpine_backdrop(cam_x, peak, time, storm): the camera's x in world pixels; peak 0 to 3 picks the sky
--   and reseeds the land; time in seconds moves the flakes; storm 0 to 1 makes them more and faster. It fills a
--   screen of 384 x 216 (the two numbers at the top; the heights of the layers are laid out for it).
-- From: Cablecar Otter, https://pixelart.studio/games/cablecar-otter

local pal = {
  slateDeep = "#142638",
  slateMid = "#233f5c",
  slateLight = "#40658a",
  skyDeep = "#134287",
  skyCobalt = "#2167bd",
  skyAzure = "#4694e3",
  skyIce = "#88c8f7",
  skyMist = "#d6f0ff",
  skyAlpen = "#5d6bc4",
  sunGlow = "#fff7cc",
  snowPure = "#ffffff",
  snowCream = "#f0f9ff",
  snowLight = "#cde7fa",
  snowShade = "#86b5de",
  snowDeep = "#4b7aa8",
  iceBright = "#8cf5ff",
  pineDeep = "#0e2f29",
  pineMid = "#1b5442",
  pineLight = "#30825b",
}

-- the sky of each peak, top to bottom
local skies = {
  { pal.skyDeep, pal.skyCobalt, pal.skyAzure, pal.skyIce, pal.skyMist },
  { gfx.mix(pal.skyDeep, pal.pineDeep, 0.14), pal.skyCobalt, pal.skyAzure, pal.iceBright, pal.skyMist },
  { pal.slateDeep, pal.skyDeep, pal.skyAlpen, pal.skyIce, pal.sunGlow },
  { pal.skyDeep, pal.skyCobalt, pal.skyAzure, pal.sunGlow, pal.snowCream },
}

local SCREEN_W, SCREEN_H = 384, 216 -- the screen this is laid out for

local function round(v)
  return math.floor(v + 0.5)
end

-- a piece of one screen column: the rows from y0 up to, not with, y1, and none above `ceiling`
local function column(x, y0, y1, ceiling, c)
  if y0 < ceiling then y0 = ceiling end
  if y1 > y0 then gfx.rect(x, y0, 1, y1 - y0, c) end
end

local function alpine_backdrop(cam_x, peak, time, storm)
  local W, H = SCREEN_W, SCREEN_H
  gfx.gradient(0, 0, W, H, skies[math.max(0, math.min(#skies - 1, peak)) + 1])

  -- the sun: a halo, a disc, a paler disc a pixel up and left
  -- (it drifts with the camera and stands between pixels: glow and circle take such a centre as it is)
  local sun_x, sun_y = 274 - math.fmod(cam_x * 0.012, 36), 40
  gfx.glow(sun_x, sun_y, 34, pal.sunGlow, 0.34)
  gfx.circle(sun_x, sun_y, 10, pal.sunGlow)
  gfx.circle(sun_x - 1, sun_y - 1, 7, pal.snowPure)

  -- six wisps of cloud, three bars each, coming round again at the screen's edge
  for i = 0, 5 do
    local cx = math.floor((i * 92 + 28 - cam_x * 0.045) % (W + 76)) - 38
    local cy = 28 + (i % 3) * 16
    local cw = 26 + (i % 3) * 12
    gfx.rect(cx, cy + 2, cw, 3, pal.skyMist)
    gfx.rect(cx + 4, cy, cw - 8, 3, pal.snowCream)
    gfx.rect(cx + 8, cy - 1, math.max(6, cw - 18), 2, pal.snowPure)
  end

  -- the far peaks: one apex in every 68 pixels of world, shaded left of it, sunlit right of it
  local far = cam_x * 0.09
  for x = 0, W - 1 do
    local wx = x + far
    local seg = math.floor(wx / 68)
    local at = wx - seg * 68
    local h0 = 42 + math.floor(gfx.hash(seg, 1, peak + 3) * 46)
    local h1 = 42 + math.floor(gfx.hash(seg + 1, 1, peak + 3) * 46)
    local apex_x = 24 + math.floor(gfx.hash(seg, 2, peak + 7) * 20)
    local apex_h = math.max(h0, h1) + 22 + math.floor(gfx.hash(seg, 3, peak + 11) * 26)
    local sunlit = at >= apex_x
    local height
    if sunlit then
      height = apex_h + (h1 - apex_h) * ((at - apex_x) / math.max(1, 68 - apex_x))
    else
      height = h0 + (apex_h - h0) * (at / math.max(1, apex_x))
    end
    local top = math.floor(160 - height)
    local snow = 16 + math.floor(math.sin(wx * 0.14) * 4) -- how deep the snow reaches, wavering
    column(x, top, top + 2, 18, sunlit and pal.snowPure or pal.snowLight)
    column(x, top + 2, top + snow, 18, sunlit and pal.snowCream or pal.snowShade)
    column(x, top + snow, top + snow + 8, 18, sunlit and pal.snowLight or pal.snowDeep)
    column(x, top + snow + 8, H, 18, sunlit and pal.slateLight or pal.slateMid)
  end

  -- the glacier hills: three sines of different length added up
  local mid = cam_x * 0.2
  for x = 0, W - 1 do
    local wx = x + mid
    local top = 178 - math.floor(18 + math.sin(wx * 0.018 + peak) * 14 + math.cos(wx * 0.041) * 7 + math.sin(wx * 0.089) * 3)
    column(x, top, top + 3, 40, pal.snowCream)
    column(x, top + 3, top + 9, 40, pal.snowLight)
    column(x, top + 9, top + 19, 40, pal.snowShade)
    column(x, top + 19, H, 40, pal.slateMid)
  end

  -- the pines, one every 13 pixels of world, each on its own strip of valley floor
  local scroll = cam_x * 0.42
  local first = math.floor(scroll / 13) - 2
  for i = first, first + math.ceil(W / 13) + 4 do
    local sx = round(i * 13 - scroll)
    local h = 16 + math.floor(gfx.hash(i, 9, peak + 5) * 18)
    local base = 204 - math.floor(math.sin(i * 0.45 + peak) * 9)
    local half = 4 + math.floor(h * 0.24)
    for row = 0, h - 1 do
      -- three and a half tiers, each starting narrower than the one above ended
      local t = row / h * 3.5
      local tier = math.floor(t)
      local span = math.max(1, round((tier * 0.24 + (t - tier) * 0.45) * half))
      local py = base - h + row
      if py >= 20 and py < H then
        gfx.rect(sx - span, py, span, 1, pal.pineDeep)
        gfx.pixel(sx, py, pal.pineMid)
        gfx.rect(sx + 1, py, span, 1, pal.pineLight)
        if row < 3 then gfx.rect(sx - 1, py, 3, 1, pal.snowLight) end
      end
    end
    if sx >= -6 and sx < W + 6 then
      gfx.rect(sx - 6, base, 13, H - base, pal.pineDeep)
    end
  end

  -- flakes: each has its place from the hash, drifts with time and comes round again
  local flakes = 26 + round(storm * 28)
  local wind = 16 + storm * 68
  for i = 0, flakes - 1 do
    local fx = (gfx.hash(i, 1, 77) * W + time * wind - cam_x * 0.55) % W
    -- (math.fmod: the remainder towards zero, so with a time below zero the flakes stay where the game has them)
    local fy = math.fmod(gfx.hash(i, 2, 77) * H + time * (12 + gfx.hash(i, 3, 77) * 20), H - 18) + 18
    gfx.pixel(round(fx), round(fy), i % 4 == 0 and pal.snowPure or pal.skyMist)
  end
end

return alpine_backdrop
