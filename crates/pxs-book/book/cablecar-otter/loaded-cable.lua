-- Loaded cable
-- Shows: a steel cable that runs from one support down to a load hanging on it and up to the next support,
--   sagging a little on both stretches; light steel, or gold while it is in use, with a dark line under it.
-- How: each stretch is cut into short straight pieces (one every 5 pixels, at least 6) whose corners lie on the
--   straight line plus half a sine wave of sag, so the pieces make a curve. Every piece is drawn twice: in ink
--   one pixel lower, then in the cable's colour, which gives the cable its underside.
-- Subjects: rope, track, metal
-- Techniques: line, polyline curve, sine sag, shadow line
-- Parameters: loaded_cable(x0, y0, mx, my, x1, y1, highlight): the first support, the point the load pulls the
--   cable down to and the second support, on the screen; highlight true draws it gold.
-- From: Cablecar Otter, https://pixelart.studio/games/cablecar-otter

local pal = {
  ink = "#0c1724",
  steelBright = "#bcd6eb",
  goldBright = "#ffd447",
}

local SCREEN_W = 384 -- the width of the screen this is laid out for

local function round(v)
  return math.floor(v + 0.5)
end

-- a line between two points that may lie between pixels
local function line(ax, ay, bx, by, c)
  gfx.line(round(ax), round(ay), round(bx), round(by), c)
end

local function loaded_cable(x0, y0, mx, my, x1, y1, highlight)
  if math.max(x0, x1) < -10 or math.min(x0, x1) > SCREEN_W + 10 then return end
  local colour = highlight and pal.goldBright or pal.steelBright

  local function stretch(ax, ay, bx, by, sag)
    local dist = math.max(1, math.sqrt((bx - ax) ^ 2 + (by - ay) ^ 2))
    local steps = math.max(6, math.ceil(dist / 5))
    local px, py = ax, ay
    for i = 1, steps do
      local t = i / steps
      local nx = ax + (bx - ax) * t
      local ny = ay + (by - ay) * t + math.sin(t * math.pi) * sag
      line(px, py + 1, nx, ny + 1, pal.ink)
      line(px, py, nx, ny, colour)
      px, py = nx, ny
    end
  end

  stretch(x0, y0, mx, my, 2.5)
  stretch(mx, my, x1, y1, 2.5)
end

return loaded_cable
