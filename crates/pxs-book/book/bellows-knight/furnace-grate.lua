-- Furnace behind an iron grate
-- Shows: a barred opening in a wall with a furnace roaring behind it. Patches of heat from dark red over orange and
--   yellow to white wander across it; the hotter it is, the more of it turns white, the bars begin to glow and
--   light spills out round the frame.
-- How: a field of heat, asked for at every pixel: a sine across, a cosine down and a sine along the diagonal, each
--   moving with time at its own speed, added up. That is one number from 0 to 1 a pixel; it fades towards the
--   edges of the opening, the heat is added, and six thresholds turn it into seven colours from dark to white:
--   hard steps, no blending, so it stays pixel art. The bars go over it, each with a light left edge that is mixed
--   towards orange as the fire grows, and one glow over all. The field alone, without bars, is any fire seen from close
--   by: an oven, a kiln, the mouth of a dragon, a burning window.
-- Subjects: fire, light, metal, building
-- Techniques: heat field, sum of sines, colour steps, edge fade, glow, bars, mixed highlight
-- Parameters: furnace_grate(g, time, heat): g = {x, y, w, h, cx, cy, id}: the opening, its middle (for the glow)
--   and a number that sets it apart from other grates (its fire runs in another phase); time in seconds; heat from
--   0 (glowing) to 1 (white-hot).
-- From: Bellows Knight, https://pixelart.studio/games/bellows-knight

local pal = {
  iron0 = "#1c202c",
  iron2 = "#4f5a75",
  brass3 = "#e8af3c",
  magma0 = "#7a1410",
  magma1 = "#c42814",
  magma2 = "#f05418",
  magma3 = "#ff8c1f",
  magma4 = "#ffc93b",
  magma5 = "#fff4a3",
  whiteHot = "#fffef2",
}

-- from this much heat on, this colour
local steps = {
  { 1.02, pal.whiteHot },
  { 0.88, pal.magma5 },
  { 0.72, pal.magma4 },
  { 0.54, pal.magma3 },
  { 0.36, pal.magma2 },
  { 0.2, pal.magma1 },
}

local function colour_of(hot)
  for _, step in ipairs(steps) do
    if hot > step[1] then return step[2] end
  end
  return pal.magma0
end

local function furnace_grate(g, time, heat)
  local x, y, w, h = g.x, g.y, g.w, g.h

  -- the frame: iron with a dark gap inside
  gfx.frame(x - 2, y - 2, w + 4, h + 4, pal.iron2)
  gfx.rect(x - 1, y - 1, w + 2, h + 2, pal.iron0)

  -- the fire: one number a pixel, then a colour for it
  local phase = time * (2.2 + heat * 3.5) + g.id * 1.7 -- a hot fire moves faster
  for py = y + 1, y + h - 2 do
    local down = math.cos((py - y) * 0.24 - phase * 0.8) * 0.35
    local fade_y = math.min(py - y, y + h - 1 - py) / 8
    for px = x + 1, x + w - 2 do
      local wave = math.sin((px - x) * 0.17 + phase) * 0.45 + down + math.sin((px + py) * 0.11 + time * 1.4) * 0.2
      local fade = math.min(1, math.min(px - x, x + w - 1 - px) / 10, fade_y) -- darker towards the edges
      gfx.pixel(px, py, colour_of((wave * 0.5 + 0.5) * fade + heat * 0.36))
    end
  end

  -- the bars: upright ones every 8 pixels, then two across; their lit edge takes on the fire's colour
  local edge = heat > 0.35 and gfx.mix(pal.iron2, pal.magma3, heat * 0.6) or pal.iron2
  for bx = x + 6, x + w - 4, 8 do
    gfx.rect(bx, y + 1, 2, h - 2, pal.iron0)
    gfx.rect(bx, y + 1, 1, h - 2, edge)
  end
  for _, part in ipairs({ 0.33, 0.67 }) do
    local by = y + math.floor(h * part)
    gfx.rect(x + 1, by, w - 2, 2, pal.iron0)
    gfx.rect(x + 1, by, w - 2, 1, edge)
  end

  -- a brass rivet in every corner
  for _, rx in ipairs({ x - 1, x + w }) do
    gfx.pixel(rx, y - 1, pal.brass3)
    gfx.pixel(rx, y + h, pal.brass3)
  end

  -- the light it throws into the room
  gfx.glow(g.cx, g.cy, 28 + heat * 16, heat > 0.3 and pal.magma4 or pal.magma2, 0.24 + heat * 0.35)
end

return furnace_grate
