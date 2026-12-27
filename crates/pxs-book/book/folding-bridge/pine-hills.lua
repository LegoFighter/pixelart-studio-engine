-- Hills with pine trees in the evening sun
-- Shows: a wide, quiet landscape, a whole screen: a sky that goes from slate blue to peach, long flat clouds lit from
--   below, a far mountain with light on its top, a nearer ridge, and in front dark hills with a row of pine trees
--   that sway in the wind, their left side lit. Mist lies in the valley, a few needles and streaks of wind fly past.
--   By day the same in turquoise and white.
-- How: depth is three hill lines, each one a sum of two or three sines of x drawn as columns of 2 pixels: the far one
--   light and bluish, the near one almost black green, and each moves with the camera at its own share (0.14, 0.28,
--   0.45). A warm hour needs only four other sky colours and the same peach on the clouds and the mountain's top; the
--   hills stay. A pine: four tiers, each a triangle of rows that widen downwards, wider and lower tier by tier; the
--   left two thirds of a row are green, the rest dark, every third tree a brighter green; the wind moves the tips
--   most, the lowest tier hardly. Heights and places come from gfx.hash of the tree's number, so the wood is the same
--   whenever one comes back. Under the trees lighter patches of rock keep the slope from being flat.
-- Subjects: sky, mountain, tree, plant, backdrop, cloud, weather
-- Techniques: parallax, sine hills, dithered gradient, hashed places, tiered triangles, wind sway, mist, sunset,
--   conifer, evening light
-- Parameters: pine_hills(camera_x, time, span, wind): how far the camera has moved, in pixels; time in seconds; span,
--   a whole number: from 4 on it is evening, below that day; wind from about -35 to 35, its force and side: beyond 15
--   it blows twice as many streaks. It covers a screen 384 pixels wide down to y = 174; a river or ground goes below.
-- From: Folding Bridge, https://pixelart.studio/games/folding-bridge

local pal = {
  skyTop = "#448696",
  skyMid = "#72b6be",
  skyLow = "#b6ded2",
  skyHorizon = "#e4f2dd",
  cloudLight = "#f7faef",
  cloudShade = "#c4ded6",
  duskTop = "#364f6b",
  duskMid = "#697c8c",
  duskLow = "#c99b7c",
  duskHorizon = "#f2cfa0",
  ridgeFar = "#56858a",
  ridgeMid = "#396868",
  cliffDark = "#1c3634",
  cliffMid = "#2b4d47",
  cliffRock = "#4c5c5d",
  pineDark = "#132c26",
  pineMid = "#1e4738",
  pineLit = "#356e4d",
  pineTip = "#5c9962",
  waterDeep = "#0e5c6b",
  waterWhite = "#effffd",
  woodDark = "#472918",
}

local W = 384

local DAY = {
  sky = { pal.skyTop, pal.skyMid, pal.skyLow, pal.skyHorizon },
  light = pal.cloudLight,
  shade = pal.cloudShade,
  mist = { pal.cliffDark, gfx.mix(pal.cliffDark, pal.ridgeMid, 0.45), gfx.mix(pal.waterDeep, pal.skyMid, 0.32) },
}
local EVENING = {
  sky = { pal.duskTop, pal.duskMid, pal.duskLow, pal.duskHorizon },
  light = pal.duskHorizon,
  shade = pal.duskLow,
  mist = { pal.cliffDark, gfx.mix(pal.cliffDark, pal.duskMid, 0.35), gfx.mix(pal.cliffMid, pal.duskLow, 0.35) },
}

local function round(v)
  return math.floor(v + 0.5)
end

local function clouds(camera_x, time, wind, hour)
  local scroll = camera_x * 0.08 + time * (4 + math.abs(wind) * 0.08)
  for i = 0, 5 do
    local x = round((i * 82 + i * 29 % 27 - scroll) % (W + 96) - 48)
    local y, w, h = 22 + i % 3 * 14, 38 + i % 3 * 14, 9 + i % 2 * 3
    gfx.rect(x + 6, y, w - 12, h, hour.light)
    gfx.rect(x + 2, y + 3, w - 4, h - 2, hour.light)
    gfx.rect(x, y + h - 2, w, 3, hour.shade)
  end
end

local function far_mountain(camera_x, hour)
  for x = 0, W - 1, 2 do
    local wx = x + camera_x * 0.14
    local peak = math.sin(wx * 0.017) * 18 + math.cos(wx * 0.043 + 1.2) * 11 + math.sin(wx * 0.095) * 4
    local top = round(74 - peak)
    gfx.rect(x, top, 2, 138 - top, pal.ridgeFar)
    -- light only where it is high, thicker the higher
    if peak > 15 then gfx.rect(x, top, 2, math.min(5, round((peak - 14) * 0.7)), hour.light) end
  end
end

local function middle_ridge(camera_x)
  for x = 0, W - 1, 2 do
    local wx = x + camera_x * 0.28
    local top = round(98 - math.sin(wx * 0.025 + 2.1) * 15 - math.cos(wx * 0.062) * 8)
    gfx.rect(x, top, 2, 152 - top, pal.ridgeMid)
  end
end

-- the height of the near hill at a place of the world; the trees ask it too
local function near_hill(wx)
  return math.sin(wx * 0.021) * 14 + math.cos(wx * 0.051 + 0.7) * 9
end

local function hillside(scroll)
  for x = 0, W - 1, 2 do
    local wx = x + scroll
    local top = round(114 - near_hill(wx))
    gfx.rect(x, top, 2, 175 - top, pal.cliffDark)
    if (math.floor(wx / 6) + top // 4) % 4 == 0 then gfx.rect(x, top + 2, 2, 16, pal.cliffMid) end
    if math.floor(wx / 10) & 5 == 0 then gfx.rect(x, top + 4, 2, 7, pal.cliffRock) end
  end
end

local function pine(x, foot, tall, sway, sunlit)
  local rows = round(tall * 0.36) -- of each tier
  for tier = 0, 3 do
    local down = tier / 4 -- 0 at the tip
    local top = round(foot - tall + down * tall * 0.68)
    local widest = round(3 + down * 7 + (tall > 32 and 2 or 0))
    local cx = x + round(sway * (1 - down))
    for dy = 0, rows - 1 do
      local w = math.max(1, round(dy / math.max(1, rows - 1) * widest))
      gfx.rect(cx - w, top + dy, w * 2 + 1, 1, tier == 0 and pal.pineMid or pal.pineDark)
      if w >= 2 then
        local lit = math.max(1, math.floor(w * 0.65))
        gfx.rect(cx - w + 1, top + dy, lit, 1, sunlit and pal.pineTip or pal.pineLit)
      end
    end
  end
  gfx.rect(x - 1, foot - 3, 2, 8, pal.woodDark)
end

local function pines(scroll, time, wind)
  local gust = math.sin(time * 3.1) * 1.2 + wind * 0.02
  for n = math.floor((scroll - 32) / 22), math.ceil((scroll + W + 32) / 22) do
    local wx = n * 22 + (gfx.hash(n, 7, 13) - 0.5) * 10
    local tall = 22 + math.floor(gfx.hash(n, 19, 3) * 18)
    local sway = round(gust * (0.7 + gfx.hash(n, 5, 9) * 0.6) * math.sin(time * 2.4 + n))
    pine(round(wx - scroll), round(118 - near_hill(wx)), tall, sway, n % 3 == 0)
  end
end

local function mist(camera_x, time, hour)
  gfx.gradient(0, 144, W, 29, hour.mist)
  for i = 0, 7 do
    local x = i * 64 + gfx.hash(i, 71, 13) * 28 - (camera_x * 0.65 + time * 18)
    x = round(x % (W + 64) - 32)
    local y, w = 160 + i % 3 * 4, 22 + i % 3 * 10
    gfx.rect(x, y, w, 3, pal.skyHorizon .. "2e") -- 0.18 of it
    gfx.rect(x + 4, y - 2, w - 8, 2, pal.waterWhite .. "24") -- 0.14
  end
end

-- short slanted lines that fly with the wind: white air, and every third one a green needle
local function streaks(time, wind)
  local strong = math.abs(wind) > 15
  local speed, dir = 65 + math.abs(wind) * 1.8, wind < -8 and -1 or 1
  for i = 0, strong and 15 or 7 do
    local x = (gfx.hash(i, 31, 41) * W + dir * time * speed * (0.7 + i % 4 * 0.2)) % W
    local y = 24 + gfx.hash(i, 17, 53) * 116 + math.sin(time * 2.6 + i) * 3
    local needle = i % 3 == 0
    for k = 0, (strong and 12 + i % 7 or 6 + i % 5) - 1 do
      local c, alpha = needle and pal.pineTip or pal.waterWhite, needle and 0.65 or 0.28
      gfx.pixel(round(x + k * dir), round(y + k // 4), c, alpha)
    end
  end
end

local function pine_hills(camera_x, time, span, wind)
  local hour = span >= 4 and EVENING or DAY
  gfx.gradient(0, 0, W, 136, hour.sky)
  clouds(camera_x, time, wind, hour)
  far_mountain(camera_x, hour)
  middle_ridge(camera_x)
  hillside(camera_x * 0.45)
  pines(camera_x * 0.45, time, wind)
  mist(camera_x, time, hour)
  streaks(time, wind)
end

return pine_hills
