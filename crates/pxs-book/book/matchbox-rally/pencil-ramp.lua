-- Pencil ramp
-- Shows: a yellow pencil lying on a table at any angle, seen from above: a pink eraser, a ribbed brass
--   ferrule, a six-sided yellow shaft in three tones, a cone of pale wood and a graphite point, with an ink
--   outline and a shadow. In the game it is a jump ramp, so two chalk chevrons beside it point the way over.
-- How: every pixel of the pencil's box is turned into two numbers: how far along the pencil it lies and
--   how far across. Along picks the part (eraser, ferrule, shaft, cone, lead) and how thick the pencil is
--   there, so the cone tapers and the eraser's end is rounded; across picks the tone, lighter on one side
--   and darker on the other. A pixel just outside the shape is ink. The shadow is the same shape, two
--   pixels right and two and a half down, laid over see-through. The loop runs over every pixel of the
--   box: where many pencils lie about, each is drawn once into a gfx.canvas and the canvas each frame.
-- Subjects: tool, prop, wood
-- Techniques: pixel, along and across, rotated shape, three-tone shading, outline, shadow, alpha, line,
--   pulse, camera offset
-- Parameters: pencil_ramp(cx, cy, angle, length, half, dirx, diry, camx, camy, time, boost): the middle in
--   the world, the angle in radians (the point looks that way), the length and half the thickness in
--   pixels (46 and 4.5 in the game), the direction a car jumps over it as a unit vector (for the chevrons),
--   the top left corner of the view in the world (0, 0 without a camera), the time in seconds (the far
--   chevron pulses), and boost from 0 to 1, which whitens the pencil for a moment (default 0).
-- From: Matchbox Rally, https://pixelart.studio/games/matchbox-rally

local pal = {
  brassBright = "#ffeb82",
  brassDark = "#94611d",
  brassGold = "#f5c445",
  brassSpec = "#fffce6",
  eraserDark = "#ba4e62",
  eraserLight = "#ffb8c4",
  eraserPink = "#f28598",
  graphite = "#2e2d36",
  graphiteLight = "#5a5966",
  ink = "#160a07",
  mapleBright = "#fff0c4",
  mapleMid = "#cfa165",
  pencilBright = "#ffdc42",
  pencilDark = "#ba7310",
  pencilMid = "#eba917",
  pencilShine = "#fff6a8",
  tapeBright = "#faf0d4",
  walnutVoid = "#21110d",
}

local function round(v)
  return math.floor(v + 0.5)
end

local function line(ax, ay, bx, by, c)
  gfx.line(round(ax), round(ay), round(bx), round(by), c)
end

local SHADOW = 0.35 -- how much of the shadow's colour is laid over the table

local function pencil_ramp(cx, cy, angle, length, half, dirx, diry, camx, camy, time, boost)
  boost = boost or 0
  cx, cy = cx - camx, cy - camy
  local half_len = length / 2
  local ux, uy = math.cos(angle), math.sin(angle) -- along the pencil, towards the point
  local nx, ny = -uy, ux -- across it

  local pad = half_len + 14
  local x0, x1 = math.floor(cx - pad), math.ceil(cx + pad)
  local y0, y1 = math.floor(cy - pad), math.ceil(cy + pad)

  -- two chalk chevrons, one before and one behind the pencil; the far one pulses
  local pulse = 0.5 + 0.5 * math.sin(time * 7)
  for k = -1, 1, 2 do
    local away = half + 5.5 + (k > 0 and 2 or 0)
    local mx, my = cx + dirx * away, cy + diry * away
    local c = k < 0 and pal.tapeBright or pulse > 0.45 and pal.pencilBright or pal.brassGold
    local tipx, tipy = mx + dirx * 3.5, my + diry * 3.5
    line(mx - dirx * 1.5 - diry * 4.5, my - diry * 1.5 + dirx * 4.5, tipx, tipy, c)
    line(mx - dirx * 1.5 + diry * 4.5, my - diry * 1.5 - dirx * 4.5, tipx, tipy, c)
  end

  -- the shadow on the table
  for y = y0, y1 do
    for x = x0, x1 do
      local rx, ry = x - 2 - cx, y - 2.5 - cy
      local along = rx * ux + ry * uy
      local across = rx * nx + ry * ny
      if along >= -half_len and along <= half_len then
        local thick = half
        if along > half_len - 10 then thick = half * math.max(0.15, (half_len - along) / 10) end
        if math.abs(across) <= thick + 0.5 then gfx.pixel(x, y, pal.walnutVoid, SHADOW) end
      end
    end
  end

  -- the pencil
  for y = y0, y1 do
    for x = x0, x1 do
      local rx, ry = x - cx, y - cy
      local along = rx * ux + ry * uy
      local across = rx * nx + ry * ny
      if along >= -half_len - 1.1 and along <= half_len + 1.1 then
        -- how thick the pencil is at this place along it
        local thick = half
        if along > half_len - 10 then
          thick = half * math.max(0, (half_len - along) / 10) -- the cone, down to the point
        elseif along < -half_len + 2 then
          local t = (-half_len + 2 - along) / 2
          thick = half * math.sqrt(math.max(0, 1 - t * t * 0.45)) -- the eraser's rounded end
        end

        if math.abs(across) > thick + 1.05 then
          -- outside
        elseif along < -half_len or along > half_len - 0.2 or math.abs(across) > thick - 0.05 then
          gfx.pixel(x, y, pal.ink)
        else
          local c
          if along < -half_len + 6.5 then
            -- the eraser
            c = pal.eraserPink
            if across < -thick * 0.2 then c = pal.eraserLight elseif across > thick * 0.35 then c = pal.eraserDark end
          elseif along < -half_len + 11.5 then
            -- the ferrule: brass in ribs, every other pixel along
            local rib = math.floor(along) % 2 == 0
            if across < 0 then
              c = rib and pal.brassSpec or pal.brassBright
            else
              c = rib and pal.brassGold or pal.brassDark
            end
          elseif along > half_len - 3.6 then
            c = across < 0 and pal.graphiteLight or pal.graphite -- the lead
          elseif along > half_len - 10 then
            c = across < 0 and pal.mapleBright or pal.mapleMid -- the cut wood
          else
            -- the shaft: three of its six faces show, each in its own tone
            local face = across / math.max(1, thick)
            c = face < -0.34 and pal.pencilBright or face > 0.36 and pal.pencilDark or pal.pencilMid
            -- the maker's imprint: a few dark dashes in the middle
            if math.abs(face) < 0.18 and math.abs(along) < 4 and math.floor(along) % 2 == 0 then
              c = pal.pencilDark
            end
          end
          if boost > 0 then c = gfx.mix(c, pal.pencilShine, math.min(0.7, boost)) end
          gfx.pixel(x, y, c)
        end
      end
    end
  end
end

return pencil_ramp
