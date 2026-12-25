-- recipes.telegraph: an attack shows itself before it comes (our own pixel games: Glass Parry, its drawTelegraph): a
-- dotted line with a white glint by each dot and a light growing where it starts, or a band with dashed edges, both
-- pulsing faster than the eye can count and brighter until it fires. 0.6-0.75 s for an aimed shot, about 1.2 s for
-- something that fills the screen; shorten it as a boss gets angrier.
--
--   local warn = require("recipes.telegraph")
--   warn.line(x1, y1, x2, y2, 0.72, "#ff4f6a", function() shoot(...) end)
--   warn.band(x, y, w, h, 1.2, "#ff4f6a", function() wall(...) end)
--   warn.update(dt) in update, warn.draw() in draw; warn.clear() cancels every warning (a phase change)
--
-- Each returns the warning; its x1, y1, x2, y2 (or x, y, w, h) may be moved while it shows (a gun that turns). The
-- line's glints are "#f4feff" (warn.glint changes it).
local T = {}
local list = {}
T.glint = "#f4feff"

function T.line(x1, y1, x2, y2, secs, color, fire)
  list[#list + 1] = { kind = "line", x1 = x1, y1 = y1, x2 = x2, y2 = y2, secs = secs, t = 0, c = color or "#ff4f6a", fire = fire }
  return list[#list]
end

function T.band(x, y, w, h, secs, color, fire)
  list[#list + 1] = { kind = "band", x = x, y = y, w = w, h = h, secs = secs, t = 0, c = color or "#ff4f6a", fire = fire }
  return list[#list]
end

function T.update(dt)
  for i = #list, 1, -1 do
    local w = list[i]
    w.t = w.t + dt
    if w.t >= w.secs then
      table.remove(list, i)
      if w.fire then w.fire() end
    end
  end
end

-- the colour at alpha a (a palette name too)
local function at(c, a) return gfx.mix(c, c, 0) .. string.format("%02x", math.floor(math.max(0, math.min(1, a)) * 255 + 0.5)) end

function T.draw()
  local was = gfx.world(true) -- (world positions: they move and shake with the world)
  local pulse = 0.45 + 0.55 * math.abs(math.sin(game.time * 24))
  for _, w in ipairs(list) do
    local p = math.min(1, w.t / w.secs)
    local a = (0.28 + p * 0.55) * pulse
    local c = at(w.c, a)
    if w.kind == "line" then
      local dx, dy = w.x2 - w.x1, w.y2 - w.y1
      local len = math.sqrt(dx * dx + dy * dy)
      if len >= 1 then
        local ux, uy, g = dx / len, dy / len, at(T.glint, a * 0.65)
        for i = 0, len, 4 do
          gfx.pixel(w.x1 + ux * i, w.y1 + uy * i, c)
          gfx.pixel(w.x1 + ux * (i + 1), w.y1 + uy * (i + 1), g)
        end
        gfx.glow(w.x1 // 1, w.y1 // 1, 8 + p * 8, w.c, 0.5 * pulse) -- (on the pixel the line starts from)
      end
    else
      local x, y, bw, bh = math.floor(w.x), math.floor(w.y), math.floor(w.w), math.floor(w.h)
      gfx.rect(x, y, bw, bh, at(w.c, a * 0.25))
      if bw >= bh then -- (dashes along its long sides: a pair of pixels every 6)
        for i = 0, bw - 1, 6 do
          gfx.pixel(x + i, y, c); gfx.pixel(x + i + 2, y, c)
          gfx.pixel(x + i, y + bh - 1, c); gfx.pixel(x + i + 2, y + bh - 1, c)
        end
      else
        for i = 0, bh - 1, 6 do
          gfx.pixel(x, y + i, c); gfx.pixel(x, y + i + 2, c)
          gfx.pixel(x + bw - 1, y + i, c); gfx.pixel(x + bw - 1, y + i + 2, c)
        end
      end
    end
  end
  gfx.world(was)
end

function T.clear() list = {} end
function T.count() return #list end

return T
