-- recipes.figure: what a drawn figure is built of, for sprite.sheet: rounded limbs and bodies with light and shade, every
-- part with its own dark line, a knee that bends, a foot that walks, the trail of a blade. A figure is laid from the back
-- to the front: the far arm and leg, the body, the head, the near leg and arm.
--
--   local figure = require("recipes.figure")
--   local STEEL = figure.ramp("#8ea4c8")                     -- five tones, from light to dark
--   figure.draw(64, 48, "#1a1428", function(part)            -- in draw(f) of sprite.sheet: the frame's size, the line
--     part(function() figure.limb(30, 26, 34, 40, 3, 2, STEEL) end)
--   end)
--
-- The light comes from above and a little from the right, where the figure looks (figure.light changes it).
local F = { light = { 0.42, -0.74, 0.52 } }
local floor, sqrt, max, min = math.floor, math.sqrt, math.max, math.min
local canvases = {}

local function canvas(w, h, n)
  local key = w .. "x" .. h .. "/" .. n
  canvases[key] = canvases[key] or gfx.canvas(w, h)
  return canvases[key]
end

-- Tones of one colour: the lights lean to warm, the shades to a cool violet, as painters mix them.
function F.ramp(c)
  return { gfx.mix(c, "#fff8e0", 0.66), gfx.mix(c, "#fff2d0", 0.3), gfx.mix(c, c, 0), gfx.mix(c, "#1c1440", 0.36), gfx.mix(c, "#1c1440", 0.62) }
end

-- A figure, laid part by part into a frame of w × h. draw gets the function part(paint, line): what paint draws gets a
-- dark line of its own round it (line: another colour, or false for none).
function F.draw(w, h, ink, draw)
  local whole, one = canvas(w, h, "whole"), canvas(w, h, "one")
  gfx.target(whole) gfx.clear("#00000000")
  draw(function(paint, line)
    gfx.target(one) gfx.clear("#00000000")
    paint()
    gfx.target(whole)
    if line == false then gfx.draw(one, 0, 0) else gfx.draw(one, 0, 0, { outline = line or ink }) end
  end)
  gfx.target()
  gfx.draw(whole, 0, 0)
end

-- one pixel of a round body: nx, ny say where on it, -1 to 1; tone is the one its middle has
local function shade(x, y, nx, ny, ramp, tone)
  local l = F.light
  local lit = nx * l[1] + ny * l[2] + sqrt(max(0, 1 - nx * nx - ny * ny)) * l[3]
  local i = tone + (l[3] - lit) * (lit > l[3] and 3.4 or 2.1) + (gfx.bayer(x, y) - 0.5) * 0.4
  gfx.pixel(x, y, ramp[max(1, min(#ramp, floor(i + 0.5)))])
end

-- A limb from one point to the other, r1 thick at the first, r2 at the second: an arm, a leg, a neck, a tail.
-- tone (default 3): 4 for what is on the far side.
function F.limb(x1, y1, x2, y2, r1, r2, ramp, tone)
  r2, tone = r2 or r1, tone or 3
  local dx, dy, r = x2 - x1, y2 - y1, max(r1, r2)
  local long = max(0.001, dx * dx + dy * dy)
  for y = floor(min(y1, y2) - r), floor(max(y1, y2) + r + 1) do
    for x = floor(min(x1, x2) - r), floor(max(x1, x2) + r + 1) do
      local t = max(0, min(1, ((x - x1) * dx + (y - y1) * dy) / long))
      local here = r1 + (r2 - r1) * t
      local ox, oy = x - x1 - dx * t, y - y1 - dy * t
      if ox * ox + oy * oy <= here * here + here * 0.4 then shade(x, y, ox / (here + 0.5), oy / (here + 0.5), ramp, tone) end
    end
  end
end

-- A round body, rx to the sides and ry up and down (default the same): a head, a belly, a shoulder, a slime.
function F.ball(x, y, rx, ry, ramp, tone)
  if type(ry) == "table" then ry, ramp, tone = rx, ry, ramp end
  tone = tone or 3
  for py = floor(y - ry), floor(y + ry + 1) do
    for px = floor(x - rx), floor(x + rx + 1) do
      local nx, ny = (px - x) / (rx + 0.2), (py - y) / (ry + 0.2)
      if nx * nx + ny * ny <= 1 then shade(px, py, nx, ny, ramp, tone) end
    end
  end
end

-- Where a knee or an elbow is, between a hip and a foot (a shoulder and a hand): two bones, each long pixels. It bends to
-- the right, with bend = -1 to the left (an elbow). The second pair says where the foot can be if it was too far.
function F.joint(ax, ay, bx, by, long, bend)
  local dx, dy = bx - ax, by - ay
  local d = max(0.001, sqrt(dx * dx + dy * dy))
  local reach = min(d, long * 2 - 0.05)
  local k = sqrt(max(0, long * long - reach * reach / 4)) * (bend or 1)
  local ux, uy = dx / d, dy / d
  return ax + ux * reach / 2 + uy * k, ay + uy * reach / 2 - ux * k, ax + ux * reach, ay + uy * reach
end

-- A foot in a walk, t from 0 to 1 (f.t; the other foot f.t + 0.5): how far in front of the hip and how high. Half the time
-- it stands and goes back evenly, so it does not slide; then it swings to the front.
function F.step(t, wide, high)
  t = t % 1
  if t < 0.5 then return wide * (1 - 4 * t), 0 end
  local s = (t - 0.5) * 2
  return wide * (2 * s - 1), -math.sin(math.pi * s) * high
end

-- The trail of a blade round x, y: from the angle where it was to the one where it is, degrees (0 right, 90 down, -90 up);
-- inner and outer: from where to where the blade reaches; colours: the edge, the middle, the end.
function F.slash(x, y, inner, outer, from, to, colours)
  local c = colours or { "#ffffff", "#bfe3ff", "#6fa8f0" }
  for py = floor(y - outer), floor(y + outer + 1) do
    for px = floor(x - outer), floor(x + outer + 1) do
      local dx, dy = px - x, py - y
      local d, t = sqrt(dx * dx + dy * dy), (math.deg(math.atan(dy, dx)) - from) / (to - from)
      if from + (to - from) * t > 180 or t < 0 or t > 1 then t = t - 360 / (to - from) * (t > 1 and 1 or -1) end
      if t >= 0 and t <= 1 and d <= outer - 0.3 then
        local at = (d - outer + (outer - inner) * t * t) / max(1, (outer - inner) * t * t)
        if at > 0.6 then gfx.pixel(px, py, c[1]) elseif at > 0.25 then gfx.pixel(px, py, c[2])
        elseif at >= 0 and (px + py) % 2 == 0 then gfx.pixel(px, py, c[3]) end
      end
    end
  end
end

return F
