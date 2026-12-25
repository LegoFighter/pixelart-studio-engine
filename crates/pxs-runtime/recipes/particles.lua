-- recipes.particles: pixel bursts and shock rings (our own pixel games: pixel-core, juice.ts; the rings are Glass
-- Parry's). No randomness: the directions are spread evenly with a fixed jitter, so every burst looks made, never
-- noisy.
--
--   local fx = require("recipes.particles")
--   fx.burst(x, y, count, "#ffd75e", { speed = 48, gravity = 70, life = 0.45, size = 2, spread = 2 * math.pi, angle = 0 })
--   fx.ring(x, y, 4, 40, 0.5, "#6ce8ff")      -- a shockwave from radius 4 to 40 in half a second
--   fx.update(dt) in update, fx.draw() in draw (world positions: it follows the camera)
--
-- Sparks of a hit: 4-8 at speed 30-45, life 0.2-0.35. A kill: 14-26 at speed 70-105, life 0.45-0.85. Layer two or
-- three colours for an explosion (fire, plasma, a hot core), or give one burst several: colors = {"#fff", "#ffd452"}
-- takes them in turn. glow = 0.4 lights each particle while it is young (light added, as gfx.glow): for sparks of
-- fire, plasma or magic, not for dust. The last third of a particle's life is one pixel.
-- A ring has a white edge inside it at first and is dashed and turning as it fades (Glass Parry's shockwave);
-- fx.ring(x, y, r0, r1, secs, color, {edge = "#f4feff" or false}).
--
-- What breaks leaves pieces: fx.shards(x, y, n, { "#5c1630", "#b8283c", "#ff9c66" }, { speed = 60, life = 0.9, outline =
-- "#14091a" }) throws tumbling chips of armour, crates or ice (a dark, a middle and a hot colour). fx.cracks(x, y, w, h,
-- hurt), in draw, lights the cracks of a part that is hurt (hurt 0..1; from 0.45 on more of them).
local P = {}
local list = {}
local MOST = 260

function P.burst(x, y, count, color, o)
  o = o or {}
  local speed, grav, life, size = o.speed or 48, o.gravity or 70, o.life or 0.45, o.size or 2
  local spread, angle = o.spread or (2 * math.pi), o.angle or 0
  local colors, glow = o.colors, o.glow
  for i = 0, count - 1 do
    local a = angle - spread / 2 + (i / count) * spread + ((i * 37) % 11) * 0.04
    local v = speed * (0.45 + ((i * 53) % 13) / 16)
    local l = life * (0.65 + ((i * 29) % 10) / 18)
    if #list >= MOST then table.remove(list, 1) end
    local c = colors and colors[i % #colors + 1] or color
    list[#list + 1] = { x = x, y = y, vx = math.cos(a) * v, vy = math.sin(a) * v, g = grav, t = l, life = l, size = size, c = c, glow = glow }
  end
end

function P.ring(x, y, r0, r1, secs, color, o)
  local edge = "#f4feff"
  if o and o.edge ~= nil then edge = o.edge end
  list[#list + 1] = { ring = true, x = x, y = y, r0 = r0, r1 = r1, t = secs, life = secs, c = color, edge = edge, vx = 0, vy = 0, g = 0 }
end

local CHIP = { { "mmh.", "dmmh", ".dm." }, { ".mh.", "mmmh", "dmd." }, { "hm..", "mmm.", ".dmd" }, { ".hm", "mmd", "md." } }
function P.shards(x, y, count, colors, o)
  o = o or {}
  local speed, life = o.speed or 60, o.life or 0.9
  local ink = { d = colors[1], m = colors[2] or colors[1], h = colors[3] or colors[2] or colors[1] }
  for i = 0, count - 1 do
    local a = (i / count) * 2 * math.pi + ((i * 37) % 11) * 0.06
    local v = speed * (0.5 + ((i * 53) % 13) / 14)
    if #list >= MOST then table.remove(list, 1) end
    local l = life * (0.7 + ((i * 29) % 10) / 20)
    list[#list + 1] = { chip = CHIP[i % #CHIP + 1], ink = ink, line = o.outline or "#14091a", hot = ink.h, turn = i * 50, spin = (i % 2 == 0 and 1 or -1) * (240 + (i * 71) % 260),
      x = x, y = y, vx = math.cos(a) * v, vy = math.sin(a) * v, g = o.gravity or 40, t = l, life = l }
  end
end

function P.cracks(x, y, w, h, hurt)
  if hurt <= 0 then return end
  local was = gfx.world(true)
  local hot = gfx.mix("#b8283c", "#ffd452", 0.5 + 0.5 * math.sin(game.time * 18))
  gfx.line(x - w * 0.28, y - h * 0.22, x, y, hot)
  gfx.line(x, y, x + w * 0.24, y - h * 0.14, "#f4feff")
  if hurt > 0.45 then
    gfx.line(x, y, x - w * 0.16, y + h * 0.26, hot)
    gfx.line(x + 1, y + 1, x + w * 0.26, y + h * 0.2, "#ff7a4f")
  end
  gfx.world(was)
end

function P.update(dt)
  for i = #list, 1, -1 do
    local p = list[i]
    p.t = p.t - dt
    if p.t <= 0 then
      table.remove(list, i)
    else
      p.vy = p.vy + p.g * dt
      p.x, p.y = p.x + p.vx * dt, p.y + p.vy * dt
    end
  end
end

function P.draw()
  local was = gfx.world(true) -- (world positions: they move and shake with the world, and are not the HUD)
  local spin = math.floor(game.time * 24)
  for _, p in ipairs(list) do
    local left = p.t / p.life -- (1 when it starts, 0 when it is gone)
    local cx, cy = p.x // 1, p.y // 1 -- (the pixel it is in: a glow or ring round it sits on its chip or dot)
    if p.chip then
      gfx.draw(gfx.art(p.chip, p.ink), p.x, p.y, { angle = math.floor((p.turn + (p.life - p.t) * p.spin) / 45) * 45, anchor = "center", outline = p.line, alpha = left < 0.25 and left * 4 or 1 })
      if left > 0.5 then gfx.glow(cx, cy, 5, p.hot, 0.35 * left) end
    elseif p.ring then
      local k = 1 - left
      local r = p.r0 + (p.r1 - p.r0) * (1 - (1 - k) * (1 - k))
      gfx.ring(cx, cy, r, p.c, left < 0.4 and { dash = 2, phase = spin } or nil)
      if left > 0.5 and p.edge then gfx.ring(cx, cy, math.max(1, r - 1), p.edge) end
    else
      local s = left < 0.35 and 1 or p.size
      if p.glow and left > 0.5 then gfx.glow(cx, cy, p.size + 3, p.c, p.glow * left) end
      if s <= 1 then
        gfx.pixel(p.x, p.y, p.c)
      else
        gfx.rect(math.floor(p.x) - s // 2, math.floor(p.y) - s // 2, s, s, p.c)
      end
    end
  end
  gfx.world(was)
end

function P.clear() list = {} end
function P.count() return #list end

return P
