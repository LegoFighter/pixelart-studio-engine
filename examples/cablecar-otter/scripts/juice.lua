-- What makes a hit felt: the screen's shake, the short freeze, sparks, and the words that float up.
-- One table holds it all (juice.new()); the rules feed it, the picture draws it.
local exact = require("exact")
local sin, cos, round = exact.sin, exact.cos, exact.round
local min, max = math.min, math.max
local TAU = exact.PI * 2

local M = {}

local MOST_PARTICLES, MOST_POPUPS = 260, 24

function M.new()
  return { trauma = 0, hitstop = 0, shake_x = 0, shake_y = 0, particles = {}, popups = {}, tick = 0 }
end

-- Everything away (a new run). The beat of the shake goes on.
function M.clear(j)
  j.trauma, j.hitstop, j.shake_x, j.shake_y = 0, 0, 0, 0
  j.particles, j.popups = {}, {}
end

-- More shake, up to 1; it wears off by itself.
function M.shake(j, amount)
  j.trauma = min(1, j.trauma + amount)
end

-- The rules stand still for this many steps (sparks keep flying).
function M.freeze(j, steps)
  j.hitstop = max(j.hitstop, round(steps))
end

-- `count` sparks from one point: evenly round a circle (or over `spread` round `angle`), each with a speed and a
-- life of its own that depend only on its place in the row, so the same burst always looks the same.
function M.burst(j, x, y, count, colour, o)
  local speed, gravity, life, size = o.speed or 48, o.gravity or 70, o.life or 0.45, o.size or 2
  local spread, base = o.spread or TAU, o.angle or 0
  local ps = j.particles
  for i = 0, count - 1 do
    local frac = count > 1 and i / count or 0.5
    local a = base - spread / 2 + frac * spread + ((i * 37) % 11) * 0.04
    local sp = speed * (0.45 + ((i * 53) % 13) / 16)
    ps[#ps + 1] = {
      x = x, y = y, vx = cos(a) * sp, vy = sin(a) * sp,
      life = life * (0.65 + ((i * 29) % 10) / 18), max_life = life, size = size, colour = colour, gravity = gravity,
    }
  end
  local over = #ps - MOST_PARTICLES
  if over > 0 then
    table.move(ps, over + 1, #ps, 1)
    for i = #ps, MOST_PARTICLES + 1, -1 do ps[i] = nil end
  end
end

-- Words that float up from a point and fade.
function M.popup(j, x, y, text, colour)
  local pops = j.popups
  pops[#pops + 1] = { x = x, y = y, vy = -22, life = 0.85, text = text, colour = colour }
  if #pops > MOST_POPUPS then table.remove(pops, 1) end
end

-- One step. True while the rules are to stand still.
function M.step(j, dt)
  j.tick = j.tick + 1
  if j.trauma > 0 then
    j.trauma = max(0, j.trauma - dt * 2.4)
    local amp = j.trauma * j.trauma * 5
    j.shake_x = round(sin(j.tick * 2.7) * amp)
    j.shake_y = round(cos(j.tick * 3.3) * amp)
  else
    j.shake_x, j.shake_y = 0, 0
  end

  local ps = j.particles
  for i = #ps, 1, -1 do
    local p = ps[i]
    p.life = p.life - dt
    if p.life <= 0 then
      table.remove(ps, i)
    else
      p.vy = p.vy + p.gravity * dt
      p.x = p.x + p.vx * dt
      p.y = p.y + p.vy * dt
    end
  end

  local pops = j.popups
  for i = #pops, 1, -1 do
    local pop = pops[i]
    pop.life = pop.life - dt
    if pop.life <= 0 then
      table.remove(pops, i)
    else
      pop.y = pop.y + pop.vy * dt
    end
  end

  if j.hitstop > 0 then
    j.hitstop = j.hitstop - 1
    return true
  end
  return false
end

local TINY_MIDDLE = { font = "tiny", align = "center" }
local POPUP_SHADOW = "#080a12dc"

-- Sparks and words, in world coordinates; `dx` is added to every column (the scroll of the world, in whole pixels).
-- A spark is a square of its size and shrinks to one pixel in the last third of its life.
function M.draw(j, dx)
  for _, p in ipairs(j.particles) do
    local size = max(0, p.life / p.max_life) < 0.35 and 1 or p.size
    if size <= 1 then
      gfx.pixel(round(p.x) + dx, round(p.y), p.colour)
    else
      local half = size // 2
      local x0, y0 = round(p.x - half), round(p.y - half)
      gfx.rect(x0 + dx, y0, round(p.x - half + size) - x0, round(p.y - half + size) - y0, p.colour)
    end
  end
  for _, pop in ipairs(j.popups) do
    local x, y = round(pop.x) + dx, round(pop.y)
    gfx.text(x + 1, y + 1, pop.text, POPUP_SHADOW, TINY_MIDDLE)
    gfx.text(x, y, pop.text, pop.colour, TINY_MIDDLE)
  end
end

return M
