-- recipes.beams: rays and shots made of light (our own pixel games: Glass Parry, its drawPrismBeam and drawBullet). A ray
-- is a wide added bloom, a shaft of its colour and a white core, with sparks running along it, a flare where it starts
-- and a turning star where it strikes; it thins and fades. A shot is a halo, a streak behind it and a white heart.
--
--   local beams = require("recipes.beams")
--   beams.fire(x1, y1, x2, y2, "#6ce8ff", { w = 2.5, secs = 0.32, hit = true })   -- a ray that fades by itself
--   beams.update(dt) in update, beams.draw() in draw (world positions); beams.clear() for a new run
--   beams.shot(x, y, vx, vy, "#ff4f6a", { r = 2, tail = 7, dark = "#7a1430" })     -- in draw: a shot, this frame
--
-- hit = false: it strikes nothing (no star). A ray that stays (a boss's beam that sweeps) is held: keep what fire
-- returned, move its x1, y1, x2, y2 and set its t back to its secs each step. A shot's kinds: tail 7 a bolt, 11 a lance
-- that is fast and dangerous, 0 an orb. Three rays at once in three colours, 0.16 apart in angle, are Glass Parry's
-- best moment: keep it for the player's best move.
local B = {}
local list = {}
B.white = "#f4feff"

-- the colour at alpha a (a palette name too)
local function at(c, a) return gfx.mix(c, c, 0) .. string.format("%02x", math.floor(math.max(0, math.min(1, a)) * 255 + 0.5)) end

function B.fire(x1, y1, x2, y2, color, o)
  o = o or {}
  local secs = o.secs or 0.32
  local b = { x1 = x1, y1 = y1, x2 = x2, y2 = y2, c = color or "#6ce8ff", w = o.w or 2.5, secs = secs, t = secs, hit = o.hit ~= false }
  list[#list + 1] = b
  return b
end

function B.update(dt)
  for i = #list, 1, -1 do
    list[i].t = list[i].t - dt
    if list[i].t <= 0 then table.remove(list, i) end
  end
end

local function ray(b)
  local left = math.max(0, math.min(1, b.t / b.secs))
  local dx, dy = b.x2 - b.x1, b.y2 - b.y1
  local len = math.sqrt(dx * dx + dy * dy)
  if len < 1 then return end
  local ux, uy = dx / len, dy / len
  local thick = b.w * (0.45 + left * 0.85)
  local shaft = math.max(1, math.floor(thick * 1.44 + 0.5))
  gfx.blend("add")
  gfx.line(b.x1, b.y1, b.x2, b.y2, at(b.c, 0.14 * left), shaft + 6)
  gfx.line(b.x1, b.y1, b.x2, b.y2, at(b.c, 0.24 * left), shaft + 3)
  gfx.blend("normal")
  gfx.line(b.x1, b.y1, b.x2, b.y2, at(b.c, 0.72 + left * 0.28), shaft)
  if left > 0.22 then
    gfx.line(b.x1, b.y1, b.x2, b.y2, B.white, thick > 2.1 and left > 0.55 and 2 or 1)
  end
  if left > 0.3 then -- (sparks run along both its sides)
    local off = shaft / 2 + 1.5
    for i = 21 - math.floor(game.time * 240) % 22, len, 22 do
      local x, y = b.x1 + ux * i, b.y1 + uy * i
      gfx.pixel(x - uy * off, y + ux * off, B.white)
      gfx.pixel(x + uy * off, y - ux * off, B.white)
    end
  end
  local f = math.floor(5 + left * 6 + 0.5)
  -- (// 1: glow and circle measure from their centre as it is given; rounded down they sit on the pixel the lines
  -- start from)
  gfx.glow(b.x1 // 1, b.y1 // 1, f + 4, b.c, 0.48 * left)
  gfx.line(b.x1 - f, b.y1, b.x1 + f, b.y1, B.white)
  gfx.line(b.x1, b.y1 - f, b.x1, b.y1 + f, B.white)
  if b.hit then
    local r = math.floor(6 + left * 8 + 0.5)
    gfx.glow(b.x2 // 1, b.y2 // 1, r + 6, b.c, 0.6 * left)
    for k = 0, 5 do
      local a = k * math.pi / 3 + game.time * 5
      gfx.line(b.x2, b.y2, b.x2 + math.cos(a) * r, b.y2 + math.sin(a) * r, k % 2 == 0 and B.white or b.c)
    end
    gfx.circle(b.x2 // 1, b.y2 // 1, math.max(1.5, left * 3.5), B.white)
  end
end

function B.draw()
  local ww, wb = gfx.world(true), gfx.blend("normal")
  for _, b in ipairs(list) do ray(b) end
  gfx.blend(wb); gfx.world(ww)
end

function B.shot(x, y, vx, vy, color, o)
  o = o or {}
  local r, tail = o.r or 2, o.tail or 7
  local v = math.sqrt(vx * vx + vy * vy)
  local ux, uy = 0, 0
  if v > 0 then ux, uy = vx / v, vy / v end
  local ww, wb = gfx.world(true), gfx.blend("normal")
  local cx, cy = x // 1, y // 1 -- (the pixel the lines start from)
  gfx.glow(cx, cy, o.glow or 6 + r + tail * 0.3, color, 0.5)
  if tail > 0 then
    gfx.line(x, y, x - ux * tail, y - uy * tail, o.dark or gfx.mix(color, "#14091a", 0.55))
    gfx.line(x + ux * r, y + uy * r, x - ux * tail * 0.6, y - uy * tail * 0.6, color)
  end
  gfx.circle(cx, cy, r, color)
  gfx.circle(cx, cy, math.max(1, r - 1.4), B.white)
  gfx.blend(wb); gfx.world(ww)
end

function B.clear() list = {} end
function B.count() return #list end

return B
