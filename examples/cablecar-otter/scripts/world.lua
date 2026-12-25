-- The picture of the world: the mountains, the cableways and everything on them, drawn back to front in screen
-- pixels (the world's x less the camera's). The drawings of the single things are in art/; this file says where
-- each stands. The game draws it with gfx.world(true) and the camera moved by the screen's shake, so the whole
-- picture moves with it.
local exact = require("exact")
local juice = require("juice")

local backdrop = require("art.alpine_backdrop")
local avalanche = require("art.avalanche")
local bell = require("art.bell")
local chalet = require("art.chalet")
local gondola = require("art.gondola")
local icicle = require("art.icicle")
local loaded_cable = require("art.loaded_cable")
local otter = require("art.otter")
local pylon = require("art.pylon")
local ridge = require("art.ridge")
local skier = require("art.skier")
local snowball = require("art.snowball")

local sin, round = exact.sin, exact.round
local floor, abs = math.floor, math.abs

local W = 384
local TINY_MIDDLE = { font = "tiny", align = "center" }

local M = {}

-- a rect and a line whose corners may lie between pixels: each corner goes to its nearest pixel
local function rect(x, y, w, h, c)
  local x0, y0 = round(x), round(y)
  gfx.rect(x0, y0, round(x + w) - x0, round(y + h) - y0, c)
end

local function line(ax, ay, bx, by, c)
  gfx.line(round(ax), round(ay), round(bx), round(by), c)
end

-- `moved`: how many pixels to the right the pen that draws this is moved (the shake's x; 0 for an unmoved picture).
function M.draw(st, moved)
  local cam = st.cam_x
  local o = st.otter
  local time = st.time

  -- the sky and the mountains; the nearer the avalanche, the thicker the snow in the air
  local gap = o.x - st.avalanche_x
  local storm = 1 - gap / 210
  if storm < 0 then storm = 0 elseif storm > 1 then storm = 1 end
  backdrop(cam, st.peak - 1, time, storm)

  -- pylons and ropes: the rope is gold while it works (the pair is moving, or the otter slides on it)
  for _, span in ipairs(st.spans) do
    local sx0, sx1, mid = span.x0 - cam, span.x1 - cam, span.mid_x - cam
    if not (sx1 < -40 or sx0 > W + 40) then
      pylon(sx0, span.top0, span.pulley, false, span.balance)
      pylon(mid, span.mid_top, span.pulley * 1.35, true, span.balance)
      pylon(sx1, span.top1, span.pulley, false, span.balance)

      local a, b = span.a, span.b
      local active = abs(span.balance_vel) > 0.45 or o.span == span.id
      loaded_cable(sx0, span.top0 - 2, a.x - cam, a.cable_y, mid, span.mid_top - 2, active)
      loaded_cable(mid, span.mid_top - 2, b.x - cam, b.cable_y, sx1, span.top1 - 2, active)
      -- the thin return rope under it
      line(sx0, span.top0 + 5, mid, span.mid_top + 5, "slateMid")
      line(mid, span.mid_top + 5, sx1, span.top1 + 5, "slateMid")
    end
  end

  for _, r in ipairs(st.ridges) do
    ridge(r.x - cam, r.y, r.w, r.deck, r.seed)
  end
  chalet(st.chalet_x - cam, st.chalet_y, time, st.peak_saved)

  -- icicles hang from a small bracket; the one a throw would go to wears a ring
  for _, ic in ipairs(st.icicles) do
    local ix = ic.x - cam
    if not ic.shattered and not (ix < -16 or ix > W + 16) then
      rect(ix - 6, ic.y - 3, 12, 3, "slateMid")
      rect(ix - 6, ic.y - 3, 12, 1, "snowPure")
      icicle(round(ix - 5), ic.y)
      if st.aim_icicle == ic.id then
        gfx.ring(ix, ic.y + 7, 8, "iceBright", { dash = 2, phase = floor(time * 12) })
      end
    end
  end

  for _, b in ipairs(st.bells) do
    local bx = b.x - cam
    if not b.collected and not (bx < -14 or bx > W + 14) then
      local bob = round(sin(time * 5 + b.bob) * 2)
      gfx.glow(bx, b.y + bob, 9, "goldBright", 0.25)
      bell(round(bx - 4), b.y - 4 + bob)
    end
  end

  -- skiers wave, with "SOS" and an arrow bobbing over them
  for _, sk in ipairs(st.skiers) do
    local sx = sk.x - cam
    if not sk.rescued and not (sx < -20 or sx > W + 20) then
      skier(round(sx - 6), sk.y - 15, floor(time * 5.5 + sk.bob) % 2 == 0 and "a" or "b")
      local arrow_y = sk.y - 24 + round(sin(time * 6 + sk.bob) * 2)
      gfx.text(round(sx + 1), arrow_y - 6, "SOS", "ink", TINY_MIDDLE)
      gfx.text(round(sx), arrow_y - 7, "SOS", "goldBright", TINY_MIDDLE)
      rect(sx - 2, arrow_y, 5, 1, "tealBright")
      rect(sx - 1, arrow_y + 1, 3, 1, "tealBright")
      gfx.pixel(round(sx), arrow_y + 2, "snowPure")
    end
  end

  -- cabins: marked when a throw would go to them, ringed when a jump would catch them
  for _, g in ipairs(st.gondolas) do
    local gx = g.x - cam
    if not (gx < -34 or gx > W + 34) then
      local moving = g.vy < -14 and -1 or g.vy > 14 and 1 or 0
      gondola(gx, g.y, g.cable_y, g.snow, g.sway, g.hit_flash, st.aim_gondola == g.id, st.grapple_gondola == g.id, moving, g.side)
    end
  end

  -- the rope of a swing, behind the otter
  if o.mode == "swing" and o.gondola ~= nil then
    local g = st.gondola_by_id[o.gondola]
    if g then
      local ax, ay = g.x - cam + sin(g.sway) * 4, g.y + 8
      local ox, oy = o.x - cam, o.y - 5
      line(ax, ay + 1, ox, oy + 1, "ink")
      line(ax, ay, ox, oy, "goldBright")
      gfx.circle(ax, ay, 2, "goldPale")
    end
  end

  local pose = "run"
  if o.throw_anim > 0 then
    pose = "throw"
  elseif o.mode == "swing" or o.mode == "cable" then
    pose = "clamp"
  elseif o.mode == "air" then
    pose = "jump"
  end
  local blink = o.invuln > 0 and floor(time * 18) % 2 == 0
  otter(o.x - cam, o.y, o.facing, pose, floor(o.run_cycle), o.scarf, cam, blink, st.carried)

  for _, sb in ipairs(st.snowballs) do
    local sx = sb.x - cam
    if not (sx < -10 or sx > W + 10) then snowball(round(sx - 3), round(sb.y - 3)) end
  end

  -- sparks and floating words live in world pixels: the scroll and the shake are taken off together, in whole pixels
  juice.draw(st.juice, round(moved - cam) - moved)

  avalanche(st.avalanche_x - cam, time)
end

return M
