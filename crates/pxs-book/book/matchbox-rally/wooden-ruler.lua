-- Wooden ruler
-- Shows: a wooden ruler lying on a table from one point to another, seen from above: pale maple with a
--   darker bevel on one long side, a brass edge with glints on the other, tick marks in three lengths, a
--   hole to hang it by, an ink outline and a shadow. In the game it is a wall that cars bank off.
-- How: every pixel of the ruler's box is turned into two numbers: how far along the ruler it lies and how
--   far across. Across picks the band (bevel, wood, brass edge), along places the ticks (every 4 pixels a
--   short one, every 8 a middle one, every 16 a long one) and the glints; the grain is a sine of both. A
--   pixel just outside the shape is ink. The shadow is the same rectangle two pixels right and three down,
--   laid over see-through. So the ruler may lie at any angle and be of any length. It is a loop over
--   every pixel of the box, too dear for many rulers every frame: a game draws each once into a gfx.canvas
--   (gfx.target, with camx, camy the canvas's corner in the world) and draws the canvas from then on.
-- Subjects: tool, wood, prop, metal
-- Techniques: pixel, along and across, rotated shape, tick marks, wood grain, outline, shadow, alpha,
--   camera offset
-- Parameters: wooden_ruler(x1, y1, x2, y2, half, camx, camy, flash): the two ends in the world, half the
--   width in pixels (6 in the game), the top left corner of the view in the world (0, 0 without a camera),
--   and flash from 0 to 1, which whitens the ruler when something hits it (default 0).
-- From: Matchbox Rally, https://pixelart.studio/games/matchbox-rally

local pal = {
  brassBright = "#ffeb82",
  brassGold = "#f5c445",
  brassSpec = "#fffce6",
  ink = "#160a07",
  mapleBright = "#fff0c4",
  mapleLight = "#ebd096",
  mapleMid = "#cfa165",
  mapleShade = "#9e6d3d",
  oakDark = "#825132",
  rulerInk = "#3b2314",
  walnutVoid = "#21110d",
}

local function round(v)
  return math.floor(v + 0.5)
end

local SHADOW = 0.36 -- how much of the shadow's colour is laid over the table

local function wooden_ruler(x1, y1, x2, y2, half, camx, camy, flash)
  flash = flash or 0
  local ax, ay = x1 - camx, y1 - camy
  local bx, by = x2 - camx, y2 - camy
  local dx, dy = bx - ax, by - ay
  local len = math.sqrt(dx * dx + dy * dy)
  if len < 2 then return end

  local ux, uy = dx / len, dy / len -- along the ruler
  local nx, ny = -uy, ux -- across it

  local pad = half + 5
  local x0, xn = math.floor(math.min(ax, bx) - pad), math.ceil(math.max(ax, bx) + pad)
  local y0, yn = math.floor(math.min(ay, by) - pad), math.ceil(math.max(ay, by) + pad)

  -- 1. the shadow on the table
  for y = y0, yn do
    for x = x0, xn do
      local rx, ry = x - 2 - ax, y - 3 - ay
      local along = rx * ux + ry * uy
      local across = rx * nx + ry * ny
      if along >= -1 and along <= len + 1 and math.abs(across) <= half + 0.5 then gfx.pixel(x, y, pal.walnutVoid, SHADOW) end
    end
  end

  -- 2. the ruler
  for y = y0, yn do
    for x = x0, xn do
      local rx, ry = x - ax, y - ay
      local along = rx * ux + ry * uy
      local across = rx * nx + ry * ny
      if along >= -1.2 and along <= len + 1.2 and math.abs(across) <= half + 1.1 then
        local c
        local hx, hy = along - 5.5, across -- from the hole
        -- a tick mark here? Every 4 pixels along a short one, every 8 a middle one, every 16 a long one
        local mark = round(along)
        local from_brass = half - 1.9 - across
        local reach = mark % 16 == 0 and 4.5 or mark % 8 == 0 and 3.1 or mark % 4 == 0 and 1.9 or 0
        local tick = mark >= 4 and mark <= len - 4 and from_brass < reach
        if along < 0 or along > len or math.abs(across) > half - 0.1 then
          c = pal.ink -- the outline
        elseif flash > 0.25 and math.abs(across) > half - 2.6 then
          c = pal.brassSpec
        elseif across > half - 1.9 then
          -- the brass edge, with a glint now and then
          c = flash > 0 and pal.brassSpec or math.sin(along * 0.22) > 0.45 and pal.brassBright or pal.brassGold
        elseif tick then
          c = pal.rulerInk
        elseif len > 28 and math.sqrt(hx * hx + hy * hy) < 1.4 then
          c = pal.oakDark -- the hole shows the table
        else
          -- the wood: a shaded bevel, a lit band beside the brass, grain between
          if across < -half + 1.5 then
            c = pal.mapleShade
          elseif across < -half + 2.8 then
            c = pal.mapleMid
          elseif across > half - 3.6 then
            c = pal.mapleBright
          else
            c = math.sin(along * 0.12 + across * 0.9) > 0.55 and pal.mapleMid or pal.mapleLight
          end
          if flash > 0 then c = gfx.mix(c, pal.brassSpec, math.min(0.75, flash)) end
        end
        gfx.pixel(x, y, c)
      end
    end
  end
end

return wooden_ruler
