-- Brass compass
-- Shows: a pair of brass compasses lying on a work bench, seen from above: two tapering legs with steel
--   tips joined by a round brass hinge, a cross bar between them, a shadow under everything, and the
--   dashed blue arc the moving leg sweeps along. One leg is fixed, the other swings.
-- How: a leg is drawn from the hinge outwards in steps of a pixel; at each step a stroke across it, wide at
--   the hinge and narrow at the tip, coloured by which side of the leg a pixel lies on (bright brass on one
--   side, gold in the middle, dark on the other, ink outside): that gives a round, lit bar at any angle. The
--   last quarter is steel. A see-through copy two pixels right and three down is the shadow. The hinge is
--   five circles, each smaller and lighter and moved up and left, which reads as a polished dome.
-- Subjects: tool, metal, prop
-- Techniques: pixel, circle, line, tapered stroke, line normal, shadow, alpha, stacked circles, dashed arc,
--   camera offset
-- Parameters: brass_compass(hx, hy, arm, fixed, sweep, arcmin, arcmax, camx, camy, flash): the hinge in the
--   world, the length of a leg, the angle of the fixed leg and of the swinging one in radians, the two ends
--   of the swing (for the arc), the top left corner of the view in the world (0, 0 without a camera), and
--   flash from 0 to 1, which whitens the swinging leg when it hits something (default 0).
-- From: Matchbox Rally, https://pixelart.studio/games/matchbox-rally

local pal = {
  brassBright = "#ffeb82",
  brassDark = "#94611d",
  brassDeep = "#5e3b12",
  brassGold = "#f5c445",
  brassSpec = "#fffce6",
  chalkBlue = "#4d91b5",
  chalkCyan = "#80d4f0",
  ink = "#160a07",
  steelDark = "#4e5b6b",
  steelLight = "#cad8e6",
  steelMid = "#8294a8",
  walnutVoid = "#21110d",
}

local function round(v)
  return math.floor(v + 0.5)
end

-- pixels and lines at places that may lie between pixels (gfx.circle takes such a centre as it is); `a` is how
-- much of the colour is laid over what is there, all of it when left out
local function pixel(x, y, c, a)
  gfx.pixel(round(x), round(y), c, a)
end

local function line(ax, ay, bx, by, c)
  gfx.line(round(ax), round(ay), round(bx), round(by), c)
end

local ARC, ARC_EDGE, SHADOW = 0.78, 0.42, 0.32

local function brass_compass(hx, hy, arm, fixed, sweep, arcmin, arcmax, camx, camy, flash)
  flash = flash or 0
  hx, hy = hx - camx, hy - camy

  -- 1. the arc the swinging tip follows, on the wood: three dots on, one off
  local steps = math.max(20, round(math.abs(arcmax - arcmin) * arm * 0.55))
  for i = 0, steps do
    if i % 4 ~= 3 then
      local a = arcmin + (arcmax - arcmin) * i / steps
      local x, y = hx + math.cos(a) * arm, hy + math.sin(a) * arm
      pixel(x, y, pal.chalkCyan, ARC)
      pixel(x + 1, y + 1, pal.chalkBlue, ARC_EDGE)
    end
  end

  -- one tapering leg of brass with a steel tip
  local function leg(angle, swings)
    local ux, uy = math.cos(angle), math.sin(angle) -- along the leg
    local nx, ny = -uy, ux -- across it
    local len = math.ceil(arm)

    -- its shadow, a little to the right and below
    for i = 3, len do
      local half = (1 - i / len * 0.72) * 2.5
      local bx, by = hx + ux * i + 2, hy + uy * i + 3
      for w = -half, half, 1 do
        pixel(bx + nx * w, by + ny * w, pal.walnutVoid, SHADOW)
      end
    end

    -- the metal: a stroke across the leg at every step, narrower towards the tip
    for i = 3, len do
      local t = i / len
      local half = math.max(0.6, (1 - t * 0.76) * 2.7)
      local bx, by = hx + ux * i, hy + uy * i
      for w = -half - 1, half + 1, 0.8 do
        local c
        if math.abs(w) > half then
          c = pal.ink
        elseif t > 0.72 then
          c = w < 0 and pal.steelLight or pal.steelDark
        else
          c = w < -0.5 and pal.brassBright or w > 0.8 and pal.brassDark or pal.brassGold
          if swings and flash > 0 then c = gfx.mix(c, pal.brassSpec, math.min(0.8, flash)) end
        end
        pixel(bx + nx * w, by + ny * w, c)
      end
    end
    -- a glint on the needle's point
    pixel(hx + ux * arm, hy + uy * arm, pal.brassSpec)
  end

  -- 2. the cross bar between the legs: three lines, dark below, light on top
  local mid = arm * 0.44
  local ax, ay = hx + math.cos(fixed) * mid, hy + math.sin(fixed) * mid
  local bx, by = hx + math.cos(sweep) * mid, hy + math.sin(sweep) * mid
  line(ax, ay + 1, bx, by + 1, pal.ink)
  line(ax, ay, bx, by, pal.steelMid)
  line(ax, ay - 1, bx, by - 1, pal.steelLight)

  -- 3. the legs
  leg(fixed, false)
  leg(sweep, true)

  -- 4. the hinge: a shadow, an ink rim, then brass circles, each smaller, lighter and further up and left
  gfx.circle(hx + 2, hy + 2, 7.5, pal.walnutVoid .. "64") -- (see-through: 100 of 255)
  gfx.circle(hx, hy, 7.2, pal.ink)
  gfx.circle(hx, hy, 6.1, pal.brassDark)
  gfx.circle(hx - 0.6, hy - 0.6, 5.0, flash > 0.2 and pal.brassSpec or pal.brassGold)
  gfx.circle(hx - 1.5, hy - 1.5, 2.4, pal.brassBright)
  pixel(hx - 2, hy - 2, pal.brassSpec)
  line(hx - 2, hy + 1, hx + 2, hy - 1, pal.brassDeep) -- the slot of its screw
end

return brass_compass
