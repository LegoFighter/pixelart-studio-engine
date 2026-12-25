-- Coffee stain
-- Shows: the ring a coffee mug left on a wooden table: a faint brown circle, slightly out of round, that
--   lets the wood show through.
-- How: one dot for every sixth of a pixel of radius round the circle; the radius wobbles by 0.6 of a pixel
--   five times round, so the ring is not a perfect circle; each dot is a dark see-through pixel with a
--   lighter one a pixel further out, which makes the ring two tones thick. The fourth argument of gfx.pixel
--   is how much of the colour is laid over what is there.
-- Subjects: liquid, ground, prop
-- Techniques: pixel, alpha, wobbling ring, camera offset
-- Parameters: coffee_stain(wx, wy, r, camx, camy): the middle in the world, the radius in pixels (22 in the
--   game), and the top left corner of the view in the world (0, 0 without a camera).
-- From: Matchbox Rally, https://pixelart.studio/games/matchbox-rally

local pal = {
  oakDeep = "#693e26",
  walnutDark = "#36211c",
}

local function round(v)
  return math.floor(v + 0.5)
end

-- how much of each colour is laid over the wood
local RING, RIM = 0.28, 0.22

local function coffee_stain(wx, wy, r, camx, camy)
  local cx, cy = wx - camx, wy - camy
  local steps = round(r * 6)
  for i = 0, steps - 1 do
    local a = i / steps * math.pi * 2
    local wobble = math.sin(a * 5) * 0.6
    local x = cx + math.cos(a) * (r + wobble)
    local y = cy + math.sin(a) * (r + wobble)
    gfx.pixel(round(x), round(y), pal.walnutDark, RING)
    gfx.pixel(round(x + math.cos(a)), round(y + math.sin(a)), pal.oakDeep, RIM)
  end
end

return coffee_stain
