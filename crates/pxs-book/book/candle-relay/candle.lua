-- Candle with a living flame
-- Shows: a lit candle on a brass saucer, with eyes and feet. Its flame flickers, leans back when it walks and
--   bends flat in a draught; a pool of warm light lies round it. The less wax, the shorter candle, flame and
--   light. Burnt out, a thin wisp of grey smoke curls up from the wick.
-- How: the flame is a stack of rows from the wick up: five pixels wide at the foot, then three, then one, orange
--   at the rim, near white inside, red at the tip. It moves by one number, the lean (wind plus a flicker of two
--   fast sines), and each row is pushed sideways by the lean times its height squared: the foot stays on the
--   wick and only the tip whips about. The light is two gfx.glow, a wide orange one and a yellow one half its
--   size, whose radius breathes by a slow sine. Any flame is made so: a torch, a match, a lamp.
-- Subjects: fire, light, smoke, character
-- Techniques: row by row, squared bend, two sine flicker, glow, breathing light, spark, smoke wisp
-- Parameters: candle(c), one table: sx, feetY (the middle of its feet), wax 0 to 100 (its height), facing (1 or
--   -1), vx (its speed in pixels a second: the flame leans back), onGround, drippingTimer (above 0: it drips
--   wax), inDraftDir (-1, 0 or 1: the draught), invulnTimer (above 0: it blinks), dead (true: burnt out),
--   time in seconds.
-- From: Candle Relay, https://pixelart.studio/games/candle-relay

local pal = {
  ink = "#0e0806",
  vault2 = "#3d261a",
  stone2 = "#6c656e",
  wax0 = "#9e5c1f",
  wax1 = "#d68e38",
  wax2 = "#f5c76b",
  wax3 = "#fff2c9",
  ember1 = "#d94b1e",
  fire1 = "#ff8c24",
  fire2 = "#ffd447",
  fire3 = "#fffce3",
}

local function round(v)
  return math.floor(v + 0.5)
end

-- the flame: `wind` is how far it leans, `low` makes it gutter red
local function flame(cx, wick_y, wax, wind, low, time)
  local rows = math.max(3, round(3.5 + wax * 5))
  local flicker = math.sin(time * 22) * 0.8 + math.cos(time * 37) * 0.4
  for row = 0, rows - 1 do
    local up = row / (rows - 1) -- 0 at the wick, 1 at the tip
    local bend = round((wind + flicker * 0.55) * up * up * 1.4)
    local half = up < 0.35 and 2 or up < 0.72 and 1 or 0
    for dx = -half, half do
      local col = pal.fire2
      if low or up > 0.78 then
        col = pal.ember1
      elseif math.abs(dx) == half then
        col = pal.fire1
      elseif up < 0.45 then
        col = pal.fire3
      end
      gfx.pixel(cx + bend + dx, wick_y - 1 - row, col)
    end
  end
  if not low then gfx.rect(cx, wick_y - 2, 1, 2, pal.fire3) end -- the white core on the wick
  -- a spark jumps off a tall flame now and then
  if wax > 0.6 and math.floor(time * 10) % 3 == 0 then
    gfx.pixel(cx + round(wind * 1.3), wick_y - rows - 2, pal.fire2)
  end
end

local function candle(c)
  if c.invulnTimer > 0 and math.floor(c.invulnTimer * 18) % 2 == 1 then return end
  local cx, feet, time = round(c.sx), round(c.feetY), c.time
  local wax = math.max(0, math.min(1, c.wax / 100))
  local right = c.facing > 0
  local lit = not c.dead and c.wax > 0

  -- 6 pixels of wax at the end, 17 when new; one less while it drips
  local tall = math.max(5, round(6 + wax * 11) - (c.drippingTimer > 0 and 1 or 0))
  local saucer = feet - 3
  local top = saucer - tall
  local wick = top - 2

  -- 1. the pool of light, under everything
  if lit then
    local r = round(34 + wax * 36 + math.sin(time * 9) * 2)
    local power = 0.3 + wax * 0.24
    gfx.glow(cx, wick - 3, r, pal.fire1, power * 0.72)
    gfx.glow(cx, wick - 3, round(r * 0.56), pal.fire2, power)
  end

  -- 2. the feet: tucked in the air, else two steps in turn
  if not c.onGround then
    gfx.rect(cx - 3 - c.facing, feet - 2, 2, 2, pal.ink)
    gfx.rect(cx + 1 - c.facing, feet - 3, 2, 2, pal.ink)
  elseif math.abs(c.vx) > 8 and math.floor(time * 14) % 2 == 1 then
    gfx.rect(cx - 4, feet - 2, 2, 2, pal.ink)
    gfx.rect(cx + 2, feet - 3, 2, 2, pal.ink)
  else
    gfx.rect(cx - 3, feet - 2, 2, 2, pal.ink)
    gfx.rect(cx + 1, feet - 2, 2, 2, pal.ink)
  end

  -- 3. the saucer and its handle
  gfx.rect(cx - 5, saucer, 10, 2, pal.ink)
  gfx.rect(cx - 4, saucer, 8, 1, pal.wax2)
  gfx.rect(cx - 3, saucer + 1, 6, 1, pal.wax0)
  local handle = right and cx - 6 or cx + 5
  gfx.pixel(handle, saucer, pal.wax1)
  gfx.pixel(handle, saucer + 1, pal.wax0)

  -- 4. the wax: six columns, the lightest a little off the middle, one step lighter in the rows next to the flame
  local left = cx - 3
  gfx.rect(left - 1, top, 8, tall, pal.ink)
  gfx.rect(left, top - 1, 6, 1, pal.ink)
  for row = 0, tall - 1 do
    local near = row < 3 and not c.dead
    local light = near and pal.fire3 or pal.wax3
    local mid = near and pal.wax3 or pal.wax2
    local dark = near and pal.wax2 or pal.wax1
    local shades = { pal.wax0, mid, light, mid, dark, pal.wax0 }
    if not right then shades = { pal.wax0, dark, mid, light, mid, pal.wax0 } end
    for i, col in ipairs(shades) do gfx.pixel(left + i - 1, top + row, col) end
  end
  -- the melted rim, and wax running down on both sides
  gfx.rect(left, top, 6, 1, pal.wax3)
  gfx.rect(left, top + 1, 1, math.min(tall - 1, 2 + math.floor(time * 4) % 2), pal.wax3)
  gfx.rect(left + 5, top + 1, 1, math.min(tall - 1, 2), pal.wax2)
  if c.drippingTimer > 0 then
    gfx.rect(cx - 1, saucer + 1, 2, 4, pal.fire2)
    gfx.pixel(cx, saucer + 4, pal.fire3)
  end

  -- 5. the eyes: dots when burnt out, lines in a blink, squeezed in the draught, else open
  local eye_y = math.min(saucer - 3, top + math.max(2, math.floor(tall * 0.35)))
  local ex = cx + (right and 1 or -1)
  local blink = c.inDraftDir == 0 and math.floor(time * 2.1) % 7 == 0 and time * 2.1 % 1 < 0.08
  if c.dead or (c.inDraftDir ~= 0 and not blink) then
    gfx.pixel(ex - 1, eye_y, pal.ink)
    gfx.pixel(ex + 1, eye_y, pal.ink)
    if not c.dead then
      gfx.pixel(ex - 1, eye_y - 1, pal.wax0)
      gfx.pixel(ex + 1, eye_y - 1, pal.wax0)
    end
  elseif blink then
    gfx.rect(ex - 2, eye_y, 2, 1, pal.ink)
    gfx.rect(ex + 1, eye_y, 2, 1, pal.ink)
  else
    gfx.rect(ex - 2, eye_y, 1, 2, pal.ink)
    gfx.rect(ex + 1, eye_y, 1, 2, pal.ink)
    if c.wax > 25 and tall >= 8 then
      gfx.pixel(ex - 2, eye_y, pal.vault2)
      gfx.pixel(ex + 1, eye_y, pal.vault2)
    end
  end

  -- 6. the wick, and on it the flame or the last smoke
  gfx.rect(cx, wick, 1, 2, pal.ink)
  if lit then
    local wind = c.inDraftDir ~= 0 and c.inDraftDir * 3.8 or -math.max(-1.6, math.min(1.6, c.vx / 55))
    flame(cx, wick, wax, wind, c.wax < 24 and math.floor(time * 16) % 2 == 0, time)
  else
    for i = 0, 3 do
      gfx.pixel(cx + round(math.sin(time * 6 + i) * 1.5), wick - 1 - i * 2, pal.stone2)
    end
  end
end

return candle
