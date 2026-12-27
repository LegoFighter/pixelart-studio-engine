-- Crucible pouring molten metal
-- Shows: an iron crucible on two chains high up, and a thick stream of white-hot metal that falls from it and
--   splashes where it lands. Four states: resting (embers in the pot), warning (a thin line of light down to the
--   place and single drops), pouring, and frozen to a pillar of pale blue that fades away.
-- How: the stream is four upright rects laid into each other, 20, 12, 10 and 6 pixels wide, from a see-through
--   orange halo over orange to gold. All the movement is in its core: every second row a short yellow piece,
--   moved one pixel left or right by a sine of (row - fall), and white dashes that repeat every eight rows of the
--   same number; as `fall` grows with time, all of it runs down. The splash is two flat rects whose width
--   trembles, a glow, and seven drops that hop. A waterfall is built the same way with blues, a slower fall and a
--   softer splash.
-- Subjects: fire, liquid, metal, machine, light
-- Techniques: nested rects, scrolling sine, modulo rows, glow, splash, telegraph, ascii art
-- Parameters: molten_pour(world_x, pot_y, target_y, pouring, warning, quench, camx, time): the middle of the
--   stream in the world, the pot's top row, the row where the metal lands; pouring and warning true or false;
--   quench: seconds left of the frozen pillar (0.55 whole, 0 none; it goes before pouring); the camera's x; the
--   time in seconds.
-- From: Foundry Skater, https://pixelart.studio/games/foundry-skater

local pal = {
  iron2 = "#473c44",
  slag2 = "#e85c10",
  bronze0 = "#ff8c1a",
  gold0 = "#ffbe2e",
  gold1 = "#ffe76b",
  whiteHot = "#fffce0",
  cryo2 = "#4ef3ff",
  cryo3 = "#d9ffff",
}

local colours = {
  k = "#0e0607", -- void
  d = "#1d171c", -- iron0
  i = "#2f272e", -- iron1
  m = "#473c44", -- iron2
  s = "#6b5c66", -- iron3
  l = "#998790", -- iron4
  r = "#b52f0c", -- slag1
  o = "#e85c10", -- slag2
  g = "#ffbe2e", -- gold0
  y = "#ffe76b", -- gold1
  w = "#fffce0", -- whiteHot
}

local resting = {
  "....kk..........kk....",
  "...ksmk........kmsk...",
  "..kmiimkkkkkkkkmiimk..",
  ".kmiiiiiiiiiiiiiiiimk.",
  ".kmiirroggyyggorriimk.",
  ".kmdimmmmmmmmmmmmidmk.",
  "..kddimmsllllsmmiddk..",
  "..kddimmmmmmmmmmiddk..",
  "...kddiiiiiiiiiiiddk..",
  "....kdddiimmmmiiddk...",
  ".....kddddddddiddk....",
  "......kkddddddddk.....",
  "........kkkkkkkk......",
}
local tipped = {
  "....kk..........kk....",
  "...ksmk........kmsk...",
  "..kmiimkkkkkkkkmiimk..",
  ".kmiiroggyyyyggoriimk.",
  ".kmirggyywwwwyyggirmk.",
  ".kmdimmmrroorrmmmidmk.",
  "..kddimmooggoommmddk..",
  "..kddimmooyyoommiddk..",
  "...kddiiooyyooiiiddk..",
  "....kddiooyyooiiddk...",
  ".....kddooyyoodddk....",
  "......kkooyyookk......",
  "........ooyyoo........",
  "........ogwwgo........",
}

local SCREEN_W = 384

local function round(v)
  return math.floor(v + 0.5)
end

-- a colour, see-through: `a` from 0 to 1
local function faint(c, a)
  return c .. string.format("%02x", round(a * 255))
end

local function stream(sx, top, tall, target_y, time)
  local fall = math.floor(time * 95) -- how far the metal has run down
  gfx.rect(sx - 10, top, 20, tall, faint(pal.slag2, 0.24))
  gfx.rect(sx - 6, top, 12, tall, pal.slag2)
  gfx.rect(sx - 5, top, 10, tall, pal.bronze0)
  gfx.rect(sx - 3, top, 6, tall, pal.gold0)
  for y = top, top + tall - 1, 2 do
    local run = y - fall
    local off = round(math.sin(run * 0.24))
    gfx.rect(sx - 1 + off, y, 2, 2, pal.gold1)
    if run % 8 < 3 then gfx.pixel(sx + off, y, pal.whiteHot) end
    if run % 16 == 0 then -- flecks at its sides
      gfx.pixel(sx - 7, y, pal.bronze0)
      gfx.pixel(sx + 6, y + 3, pal.gold0)
    end
  end

  -- the splash
  local r = 11 + round(math.sin(time * 28) * 2)
  local hit = round(target_y)
  gfx.glow(sx, target_y, r + 5, pal.gold0, 0.45)
  gfx.rect(sx - r, hit - 2, r * 2, 4, pal.gold1)
  gfx.rect(sx - r + 3, hit - 4, math.max(4, r * 2 - 6), 3, pal.whiteHot)
  for i = -3, 3 do
    -- (math.fmod: the remainder towards zero, as the game takes it)
    local hop = math.abs(math.fmod(math.floor(time * 36) + i * 7, 9) - 4)
    gfx.pixel(sx + i * 3, hit - 5 - hop, i % 2 == 0 and pal.whiteHot or pal.gold1)
  end
end

local function molten_pour(world_x, pot_y, target_y, pouring, warning, quench, camx, time)
  local sx = round(world_x - camx)
  if sx < -36 or sx > SCREEN_W + 36 then return end

  -- the chains, link by link from the ceiling
  for y = 16, pot_y - 1, 4 do
    gfx.rect(sx - 6, y, 2, 3, pal.iron2)
    gfx.rect(sx + 5, y, 2, 3, pal.iron2)
  end

  -- what comes out of the pot, drawn behind its lip
  local top = pot_y + 11
  local tall = math.max(0, round(target_y - top))
  if quench > 0 then
    -- frozen: a pillar that gets thinner and fainter, with glints on its left side
    local left_over = math.min(1, quench / 0.55)
    local w = math.max(4, round(12 * left_over))
    local left = sx - w // 2
    gfx.rect(left, top, w, tall, faint(pal.cryo2, 0.55 * left_over))
    gfx.rect(left + 1, top, math.max(2, w - 2), tall, faint(pal.cryo3, 0.65 * left_over))
    for y = top, top + tall - 1, 8 do
      gfx.pixel(left - 2 + (y + math.floor(time * 20)) % 5, y, pal.cryo3)
    end
  elseif pouring and tall > 0 then
    stream(sx, top, tall, target_y, time)
  elseif warning and tall > 0 then
    -- a line of light to where it will land, and five drops on their way
    gfx.rect(sx - 1, top, 2, tall, faint(pal.gold0, 0.25))
    for i = 0, 4 do
      local y = top + (math.floor(time * 130) + i * 32) % math.max(12, tall)
      gfx.rect(sx - 1, y, 2, 4, pal.gold1)
      gfx.pixel(sx, y + 3, pal.whiteHot)
    end
    gfx.glow(sx, top + 2, 10, pal.gold1, 0.5)
  end

  gfx.draw(gfx.art((pouring or warning) and tipped or resting, colours), sx - 11, pot_y)
  if pouring then gfx.glow(sx, pot_y + 5, 14, pal.bronze0, 0.35) end
end

return molten_pour
