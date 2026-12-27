-- Brazier with rising embers
-- Shows: an iron fire bowl on crossed legs, 16 x 16. Unlit: a bed of dim red coals with one spark that wanders.
--   Lit: a fire that flickers between two shapes, in a wide pool of golden light that pulses, with embers that
--   sail up out of it and cool from white to orange.
-- How: the fire is ASCII art in two frames, swapped nine times a second: rings of colour from red outside over
--   orange and yellow to a white heart, the tip one pixel left in one frame and right in the other. Behind it lie
--   two gfx.glow, orange and wide, yellow and half as wide, their radius on a sine. An ember has an age from 0 to
--   1 that runs in a loop (a modulo of time, each ember shifted): its height is the age, its way sideways a sine
--   of the age, its colour changes halfway up. Nothing is stored. A campfire is the same with logs for the bowl.
-- Subjects: fire, light, metal, prop
-- Techniques: ascii art, two-frame flicker, glow, pulse, looping particles, colour by age
-- Parameters: brazier(sx, feet_y, lit, just_lit, time): the middle of its feet; lit true or false; just_lit from
--   1 down to 0 in the moment after it was lit (the light flares up); time in seconds.
-- From: Candle Relay, https://pixelart.studio/games/candle-relay

local colours = {
  k = "#0e0806", -- ink
  ["0"] = "#1f1c22", -- iron0
  ["1"] = "#3e3a42", -- iron1
  ["2"] = "#6b6570", -- iron2
  r = "#8c2214", -- ember0
  o = "#d94b1e", -- ember1
  a = "#ff8c24", -- fire1
  y = "#ffd447", -- fire2
  w = "#fffce3", -- fire3
}

-- the upper half: the rim of the bowl with coals or fire in it
local cold = {
  "................",
  "................",
  "................",
  "................",
  "................",
  "....k......k....",
  "...k2krrrrk2k...",
  "..k11rorork11k..",
}
local fire_a = {
  ".......a........",
  "......aya.......",
  ".....oayao......",
  "....oaywyao.....",
  "...oaywwwyao....",
  "...koywwwyok....",
  "..k2karyrak2k...",
  "..k11oaaao11k...",
}
local fire_b = {
  "........a.......",
  "......oay.......",
  ".....oayao......",
  "....oaywya......",
  "...oaywwwyao....",
  "...koaywwyok....",
  "..k2karyrak2k...",
  "..k11oaaao11k...",
}
-- the lower half: the bowl and its legs, always the same
local stand = {
  "..k0111211110k..",
  "...k00111100k...",
  "....kk0110kk....",
  ".....k0110k.....",
  "....k101101k....",
  "...k01k00k10k...",
  "..k01k....k10k..",
  "..kkk......kkk..",
}

local SCREEN_W = 384

local function round(v)
  return math.floor(v + 0.5)
end

local function brazier(sx, feet_y, lit, just_lit, time)
  if sx < -24 or sx > SCREEN_W + 24 then return end
  local x, y = round(sx - 8), round(feet_y - 16)

  if lit then
    local r = 38 + math.sin(time * 7 + sx * 0.1) * 3 + just_lit * 24
    gfx.glow(sx, y + 5, r, colours.a, 0.36)
    gfx.glow(sx, y + 5, r * 0.55, colours.y, 0.48)
  else
    gfx.glow(sx, y + 7, 13, colours.o, 0.24 + 0.08 * math.sin(time * 4))
  end

  local frame = math.floor(time * 9) % 2 == 0 and fire_a or fire_b
  gfx.draw(gfx.art(lit and frame or cold, colours), x, y)
  gfx.draw(gfx.art(stand, colours), x, y + 8)

  if lit then
    for i = 0, 2 do
      local age = (time * 1.4 + i * 0.37) % 1
      local ex = sx - 3 + round(math.sin(age * 8 + i * 2) * 3)
      gfx.pixel(round(ex), y + 3 - round(age * 18), age < 0.5 and colours.w or colours.a)
    end
  elseif math.floor(time * 4 + sx) % 3 == 0 then
    gfx.pixel(round(sx - 1 + math.floor(time * 7) % 3), y + 4, colours.a)
  end
end

return brazier
