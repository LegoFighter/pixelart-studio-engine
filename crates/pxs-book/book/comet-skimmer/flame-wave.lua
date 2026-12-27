-- Wave of flame
-- Shows: a tongue of fire about 150 pixels long that sweeps across the screen from left to right: a white-hot
--   front that ripples, a body of gold and orange patches that flow, frayed dark red edges above and below, and a
--   tail that dissolves. Before it comes, a dashed band with a flashing sign shows where.
-- How: every pixel of its box is asked four things: how far it is from the front, how far from the tail, how far
--   from the middle line (0 there, 1 at the edge), and what the flow says (two sines, one bent by another, moving
--   with time). Front and tail are not straight: a sine of the row moves them back and forth; the edges ride on
--   sines of the column. Near the front it is white, then gold; inside, the flow decides between gold, amber and
--   orange; at the edge it is red and a 4 x 4 dither eats holes into it. Behind, the alpha falls to nothing. It
--   is about 10000 gfx.pixel a frame, so one of them at a time. Smaller, and turned another way, it is a dragon's
--   breath, a rocket's exhaust, a burst out of a cannon.
-- Subjects: fire, light, effect, weather
-- Techniques: distance fields, domain warp, dithered edge, colour steps, alpha fade, streaks, telegraph
-- Parameters: flame_wave(y_min, y_max, phase, progress, time): the rows between which it runs; phase "warn" (the
--   band that announces it) or "sweep" (the fire); progress from 0 to 1 through that phase (the front goes from
--   left of the screen to right of it); time in seconds.
-- From: Comet Skimmer, https://pixelart.studio/games/comet-skimmer

local pal = {
  rockInk = "#070b1a",
  flareRed = "#d64218",
  flareOrange = "#ff7a18",
  flareAmber = "#ffba26",
  flareGold = "#ffec7d",
  flareCore = "#fffbe3",
}

local SCREEN_W, SCREEN_H = 384, 216 -- the screen this is laid out for
local HUD_H = 17 -- it stays below the strip at the top

local function round(v)
  return math.floor(v + 0.5)
end

-- a colour, see-through: `a` from 0 to 1
local function faint(c, a)
  return c .. string.format("%02x", round(a * 255))
end

-- the announcement: a tinted band between two running dashed lines, brighter at the left where it will come from
local function warn(top, bot, progress, time)
  local W, h = SCREEN_W, bot - top
  local pulse = 0.5 + 0.5 * math.sin(time * 26)
  gfx.rect(0, top, W, h, faint(pal.flareOrange, (0.14 + progress * 0.22 + pulse * 0.1) * 0.45))
  local shift = math.floor(time * 90) % 6
  for x = 0, W - 1, 6 do
    gfx.rect((x + shift) % W, top, 3, 1, pal.flareGold)
    gfx.rect((x + shift) % W, bot, 3, 1, pal.flareGold)
  end
  local w = round(14 + progress * 24)
  gfx.rect(0, top, w, h, faint(pal.flareAmber, 0.45 + pulse * 0.25))
  gfx.rect(0, top + 2, math.max(4, w - 8), math.max(2, h - 4), faint(pal.flareCore, 0.5))
  local x, y = 8 + round(progress * 10), round((top + bot) / 2) - 3
  gfx.text(x, y, "FLARE!", pulse > 0.5 and pal.flareCore or pal.flareGold, { font = "tiny", shadow = pal.rockInk })
end

local function sweep(top, bot, progress, time)
  local head = round(-40 + progress * (SCREEN_W + 170))
  local tail = head - 156
  local x0, x1 = math.max(0, tail), math.min(SCREEN_W - 1, head + 16)
  if x1 <= x0 then return end
  local sin, cos = math.sin, math.cos
  local mid = (top + bot) * 0.5
  local half = math.max(4, (bot - top) * 0.5)

  -- the front and the tail of every row
  local front, rear = {}, {}
  for y = HUD_H, SCREEN_H - 1 do
    front[y] = head + sin(y * 0.21 - time * 20) * 8 + cos(y * 0.09 + time * 14) * 5
    rear[y] = tail + sin(y * 0.16 + time * 15) * 14
  end

  for x = x0, x1 do
    -- the upper and the lower edge of this column: wavy, and narrower towards the tail
    local along = math.max(0, math.min(1, (x - tail) / (head - tail)))
    local open = half * (0.68 + 0.32 * math.min(1, along * 1.45))
    local upper = mid - open + sin(x * 0.065 - time * 12) * 4.5 + cos(x * 0.032 + time * 7) * 2.5
    local lower = mid + open + cos(x * 0.058 - time * 11) * 4.5 + sin(x * 0.038 - time * 6) * 2.5
    local centre = (upper + lower) * 0.5
    local reach = math.max(4, (lower - upper) * 0.5)
    local warp = sin(x * 0.045 - time * 9) * 2.6

    for y = math.max(HUD_H, math.floor(upper) - 2), math.min(SCREEN_H - 1, math.ceil(lower) + 2) do
      local out = math.abs(y - centre) / reach -- 0 on the middle line, 1 at the edge
      local dither = (x % 2 * 2 + y % 2) * 0.25 + (x // 2 % 2 * 2 + y // 2 % 2) * 0.0625
      if x <= front[y] and x >= rear[y] and out <= 0.84 + dither * 0.2 then
        local ahead = front[y] - x
        local flow = sin(y * 0.24 + warp - time * 4) * 0.5 + cos(x * 0.055 - y * 0.12 - time * 12) * 0.5
        local fade = math.min(1, (x - rear[y]) / 48)
        local col, a
        if ahead < 6 and out < 0.76 then
          col, a = pal.flareCore, 1
        elseif ahead < 15 and out < 0.88 then
          col, a = pal.flareGold, 1
        elseif along > 0.36 and out < 0.66 and flow > 0.15 then
          col, a = pal.flareGold, 0.82 * fade
        elseif out < 0.78 and flow > -0.35 then
          col, a = pal.flareAmber, 0.74 * fade
        elseif out < 0.9 then
          col, a = pal.flareOrange, 0.64 * fade
        else
          col, a = pal.flareRed, 0.48 * fade
        end
        gfx.pixel(x, y, col, a)
      end
    end
  end

  -- streaks that race along inside it, half white and half gold
  for i = 0, 9 do
    local y = top + 5 + (i * 17 + math.floor(time * 20)) % math.max(4, bot - top - 10)
    local x = head - 8 - (i * 23 + math.floor(time * 165)) % 112
    if x > x0 and x < math.min(SCREEN_W - 8, head) then
      gfx.rect(x, y, 9, 1, pal.flareCore)
      gfx.rect(x - 7, y, 7, 1, pal.flareGold)
    end
  end
end

local function flame_wave(y_min, y_max, phase, progress, time)
  local top = math.max(HUD_H, round(y_min))
  local bot = math.min(SCREEN_H - 2, round(y_max))
  if bot - top <= 2 then return end
  if phase == "warn" then
    warn(top, bot, progress, time)
  else
    sweep(top, bot, progress, time)
  end
end

return flame_wave
