-- Little house that hangs on two ropes
-- Shows: a house of 92 pixels in an iron frame, open to the front like a doll's house: porch of boards with a rail and flower
--   boxes, door, two windows, an eave in cream and red, a boarded or a mossy slate roof, a stove pipe that smokes,
--   a lantern swinging under the floor; it hangs askew when more weight stands on one side.
-- How: the look Doll's houses of Underspan. Seen straight from the front, everything small and dense: each thing is a block
--   of one middle tone with one lighter row on top, one darker row or column right and below, and nothing has a black
--   outline; what divides them is the shade under eave and beams. Dusty daylight: walls teal, plum or mint, always
--   beside warm boards and cream frames, the red only at the eave and the curtains. All of it goes through one
--   function, box(), that slides every column by the slope: so a house that hangs askew keeps upright walls and gets
--   the little steps in its floor and roof that one sees in pixel art drawn by hand. Boards are never all
--   alike: every fourth or so is a tone off. Rope: two tones twisted, a light pixel every third row.
-- Subjects: building, wood, rope, smoke
-- Techniques: sheared columns, dense small parts, tone by seed, shade under the eave, moss clusters, twisted rope, smoke
-- Parameters: hung_house(x, y, options): the middle of its floor; options { lean = how many pixels the right side hangs
--   lower (-8 to 8), wall = "teal", "plum" or "mint", roof = "boards" or "slate", rope = how far up its ropes
--   go (default 40), time in seconds (smoke, lantern), seed }.
-- From: Underspan, https://pixelart.studio/games/underspan

-- four tones from dark to light
local walls = {
  teal = { "#252f39", "#374850", "#526665", "#77887c" },
  plum = { "#3b1f31", "#5c2e3f", "#84414a", "#ab5a5b" },
  mint = { "#526665", "#77887c", "#a0ab92", "#c3caa9" },
}
local roofs = {
  boards = { "#2f3956", "#60728d", "#8794a3", "#b4b7b6" },
  slate = { "#5f4f4f", "#7f6a64", "#9f8779", "#bfa58f" },
}
local pal = {
  boardDeep = "#472a2a",
  boardDark = "#663f37",
  boardShade = "#885846",
  boardMid = "#ab775a",
  boardLight = "#cd9874",
  creamShade = "#caa386",
  creamMid = "#e8c29b",
  creamLight = "#ffdcb4",
  redDeep = "#5c1c29",
  redDark = "#a83f37",
  redMid = "#c85d49",
  redLight = "#e28468",
  glassDark = "#374850",
  glassMid = "#505660",
  glassLight = "#828a89",
  ironDark = "#303a38",
  ironMid = "#444d48",
  ironLight = "#63695d",
  beamInk = "#15121b",
  beamDark = "#2b2732",
  beamMid = "#3a363f",
  ropeDark = "#5c3d30",
  ropeMid = "#827666",
  ropeLight = "#ab7e59",
  mossDark = "#5d6a3a",
  mossMid = "#8e8d4e",
  mossLight = "#b6ab67",
  smoke = "#fbe9d4",
}
local floor, sin, abs, hash = math.floor, math.sin, math.abs, gfx.hash

local LEFT, RIGHT = -46, 46
local slope, ox, oy = 0, 0, 0 -- for the house that is being drawn
local function drop(x) return floor(x * slope + 0.5) end
-- every part of the house: a block whose columns slide with the slope
local function box(x, y, w, h, colour)
  local from = x
  while from < x + w do -- (columns that slide alike are drawn as one)
    local to = from + 1
    while to < x + w and drop(to) == drop(from) do to = to + 1 end
    gfx.rect(ox + from, oy + y + drop(from), to - from, h, colour)
    from = to
  end
end

local function window(x, y, curtain)
  box(x - 2, y - 2, 20, 17, pal.creamShade)
  box(x - 2, y - 2, 19, 1, pal.creamMid)
  box(x - 2, y - 2, 1, 16, pal.creamMid)
  box(x, y, 16, 13, pal.glassMid)
  box(x, y, 16, 2, pal.glassDark)
  for i = 0, 3 do box(x + 2 + i, y + 9 - i, 2, 1, pal.glassLight) end
  if curtain then
    box(x, y, 5, 8, pal.redDark)
    box(x, y, 2, 7, pal.redMid)
    box(x + 12, y, 4, 7, pal.redDark)
    box(x + 13, y, 1, 7, pal.redMid)
  end
  box(x + 7, y, 1, 13, pal.creamMid)
  box(x, y + 6, 16, 1, pal.creamMid)
  box(x - 3, y + 13, 22, 2, pal.creamMid)
  box(x - 3, y + 15, 22, 1, pal.boardDark)
end

local function rope(x1, y1, x2, y2)
  local long = abs(y2 - y1)
  for i = 0, long do
    local x = floor(x1 + (x2 - x1) * i / long + 0.5)
    gfx.pixel(x, y1 - i, i % 3 == 0 and pal.creamShade or pal.ropeLight)
    gfx.pixel(x + 1, y1 - i, i % 3 == 1 and pal.ropeMid or pal.ropeDark)
  end
end

local function hung_house(x, y, options)
  local o = options or {}
  local wall, roof = walls[o.wall or "teal"] or walls.teal, roofs[o.roof or "boards"] or roofs.boards
  local seed, time = o.seed or 1, o.time or 0
  slope, ox, oy = (o.lean or 0) / (RIGHT - LEFT), floor(x), floor(y)

  -- the ropes, from the hooks up and a little outwards
  local up = o.rope or 40
  for side = -1, 1, 2 do
    local hx = side < 0 and LEFT + 3 or RIGHT - 4
    rope(ox + hx, oy - 63 + drop(hx), ox + hx + side * up // 5, oy - 63 + drop(hx) - up)
  end

  -- smoke: puffs that grow and thin out
  local px = 14
  for i = 0, 5 do
    local t = (time * 0.35 + i / 6) % 1
    local r = 1 + floor(t * 5)
    gfx.circle(ox + px + 1 + floor(sin(t * 5 + i) * 2 + t * 9), oy - 78 + drop(px) - floor(t * 26), r, pal.smoke .. ("%02x"):format(floor(230 * (1 - t))))
  end

  -- the roof: rows that get longer downwards, each of boards or slates
  for row = 0, 5 do
    local half = math.min(41, 35 + row * 2)
    local ry = -66 + row * 4
    local cell = o.roof == "slate" and 7 or 15
    box(-half, ry, half * 2, 4, roof[4])
    for i = -half // cell - 1, half // cell do
      local own = hash(i, row, seed)
      local from = i * cell + (row % 2) * (cell // 2)
      local a, b = math.max(-half, from), math.min(half, from + cell)
      if a < b then
        if own < 0.4 then box(a, ry, b - a, 4, roof[3]) end
        if own > 0.9 then box(a, ry, b - a, 2, roof[3]) end
        if o.roof == "slate" then box(a, ry, 1, 4, roof[2]) elseif own > 0.55 then box(a, ry + 3, b - a, 1, roof[3]) end
      end
    end
    if o.roof == "slate" or row % 2 == 1 then box(-half, ry + 3, half * 2, 1, roof[2]) end
    box(-half, ry, 3 + row, 4, roof[1]) -- the left end turns away from the light
  end
  box(-37, -68, 74, 2, pal.boardMid)
  box(-37, -68, 74, 1, pal.boardLight)
  if o.roof == "slate" then -- moss, in heaps that hang downwards
    for i = 1, 9 do
      local mx, my = floor(hash(i, 1, seed) * 64) - 32, -66 + floor(hash(i, 2, seed) * 15)
      box(mx, my, 6, 3, pal.mossMid)
      box(mx + 1, my + 3, 3, 3 + i % 3, pal.mossMid)
      box(mx + 1, my, 3, 1, pal.mossLight)
      box(mx + 2, my + 2, 2, 2, pal.mossLight)
      box(mx + 4, my + 2, 2, 1, pal.mossDark)
    end
  else -- a patch where it leaked
    box(-28, -47, 6, 4, pal.boardMid)
    box(-27, -46, 3, 3, pal.boardDeep)
  end
  -- the stove pipe
  box(px, -76, 4, 18, roof == roofs.slate and pal.redMid or pal.glassLight)
  box(px + 3, -76, 1, 18, pal.glassMid)
  box(px, -76, 1, 17, pal.creamShade)
  box(px - 1, -78, 6, 2, pal.beamMid)

  -- the wall: upright boards; dark under the eave
  box(-40, -38, 80, 33, wall[2])
  for i = -40, 37, 5 do
    local own = hash(i, 7, seed)
    box(i, -38, 5, 33, own < 0.3 and wall[1] or own > 0.72 and wall[3] or wall[2])
    box(i, -38, 1, 33, wall[1])
  end
  box(36, -38, 4, 33, wall[1])
  box(-40, -38, 2, 33, wall[3])
  window(-34, -27, true)
  window(18, -27, false)
  -- the door, with a pane and a lamp over it
  box(-11, -32, 20, 27, pal.boardDeep)
  box(-9, -30, 16, 25, pal.boardShade)
  for i = 0, 3 do box(-9 + i * 4, -30, 1, 25, pal.boardDark) end
  box(-9, -30, 2, 25, pal.boardMid)
  box(-5, -27, 8, 8, pal.glassMid)
  box(-5, -27, 8, 1, pal.glassDark)
  box(-1, -27, 1, 8, pal.redMid)
  box(4, -16, 1, 2, pal.creamLight)
  box(-40, -38, 80, 4, wall[1])
  box(-38, -34, 76, 1, wall[1])
  box(11, -36, 3, 7, pal.ironMid)
  box(11, -34, 2, 4, pal.creamLight)

  -- the eave: cream above, red below, and its patches
  box(-43, -44, 86, 4, pal.creamLight)
  box(-43, -42, 86, 2, pal.creamMid)
  for i = 0, 4 do box(-40 + floor(hash(i, 8, seed) * 76), -44, 5, 3, i % 2 == 0 and pal.creamShade or pal.creamMid) end
  box(-44, -40, 88, 3, pal.redLight)
  box(-44, -38, 88, 1, pal.redDark)
  box(8, -40, 36, 2, pal.redMid)
  box(-44, -40, 3, 3, pal.redDeep)

  -- the floor of boards, their ends to the front, and the beam under it
  box(LEFT, -5, 92, 8, pal.boardShade)
  for i = LEFT, RIGHT - 5, 6 do
    local wide = math.min(6, RIGHT - i)
    local own = hash(i, 9, seed)
    box(i, -5, wide, 7, own < 0.35 and pal.boardShade or own < 0.85 and pal.boardMid or pal.boardLight)
    box(i, -5, wide, 1, pal.boardLight)
    box(i + wide - 1, -5, 1, 8, pal.boardDark)
  end
  box(LEFT, 2, 92, 1, pal.boardDark)
  box(LEFT + 2, 3, 88, 4, pal.beamMid)
  box(LEFT + 2, 6, 88, 1, pal.beamInk)
  for i = LEFT + 8, RIGHT - 6, 17 do box(i, 4, 1, 1, pal.ironLight) end

  -- what stands on the porch: flower boxes behind a thin rail
  for _, fx in ipairs({ -33, 19 }) do
    box(fx, -11, 16, 5, pal.boardMid)
    box(fx, -11, 16, 1, pal.boardLight)
    box(fx, -7, 16, 1, pal.boardDark)
    for i = 0, 14 do
      local high = 1 + floor(hash(i, fx, seed) * 4)
      box(fx + i, -11 - high, 2, high, i % 3 == 0 and pal.mossDark or pal.mossMid)
      if hash(i, fx, seed + 1) < 0.35 then box(fx + i, -12 - high, 1, 1, i % 2 == 0 and pal.redLight or pal.creamLight) end
    end
  end
  for _, r in ipairs({ { -43, 32 }, { 12, 31 } }) do
    box(r[1], -13, r[2], 1, pal.boardLight)
    box(r[1], -12, r[2], 1, pal.boardShade)
    for i = 0, r[2], 10 do box(r[1] + math.min(i, r[2] - 1), -13, 1, 10, pal.boardMid) end
  end

  -- the frame: two iron posts with a hook at the top and rust where they are bolted
  for side = -1, 1, 2 do
    local fx = side < 0 and LEFT or RIGHT - 5
    box(fx + 1, -58, 3, 62, pal.ironMid)
    box(fx + 1, -58, 1, 62, pal.ironLight)
    box(fx - 1, 1, 7, 7, pal.ironMid)
    box(fx - 1, 1, 6, 1, pal.ironLight)
    box(fx + 1, -24, 3, 6, pal.redDark)
    box(fx + 1, -24, 2, 2, pal.boardMid)
    box(fx - 1, -64, 7, 7, pal.ironMid)
    box(fx, -64, 5, 1, pal.ironLight)
    box(fx + 1, -62, 3, 3, pal.beamDark)
  end

  -- the lantern under the floor
  local swing = sin(time * 1.6 + seed) * 2.5
  for i = 0, 9 do gfx.pixel(ox - 12 + floor(swing * i / 9 + 0.5), oy + 7 + i + drop(-12), pal.ropeDark) end
  local lx, ly = ox - 14 + floor(swing + 0.5), oy + 17 + drop(-12)
  gfx.rect(lx + 1, ly - 1, 3, 1, pal.beamMid)
  gfx.rect(lx, ly, 5, 7, pal.beamMid)
  gfx.rect(lx + 1, ly + 1, 3, 5, pal.creamLight)
  gfx.rect(lx + 1, ly + 4, 3, 2, pal.redLight)
end

return hung_house
