-- Checkered tape
-- Shows: a strip of black and cream checkered tape stuck across a table from one point to another, pinned
--   down by a thumbtack at each end: a checkpoint gate or a finish line. The gate to drive through next has
--   gold edges, gold tacks and a soft glow at both ends that pulses.
-- How: every pixel of the strip's box is turned into two numbers, how far along the tape it lies and how
--   far across; pixels outside are skipped, the outermost pixel across is the edge, and the rest picks
--   black or cream from the 4 pixel cell it falls into, so the checks follow the tape at any angle. All of
--   it is laid over see-through, so the table's grain stays visible. The tacks are ASCII art.
-- Subjects: track, paper, prop
-- Techniques: pixel, alpha, check pattern, along and across, ascii art, glow, pulse, camera offset
-- Parameters: checkered_tape(x1, y1, x2, y2, camx, camy, opts): the two ends in the world, the top left
--   corner of the view in the world (0, 0 without a camera), and opts: isFinish (a wider strip, nearly
--   opaque), isNext (the gate to take next: gold and pulsing), passed (green edges), time in seconds (for
--   the pulse).
-- From: Matchbox Rally, https://pixelart.studio/games/matchbox-rally

local pal = {
  brassBright = "#ffeb82",
  brassDark = "#94611d",
  brassDeep = "#5e3b12",
  brassGold = "#f5c445",
  brassSpec = "#fffce6",
  checkBlack = "#1e1716",
  ink = "#160a07",
  mintMid = "#199475",
  redBright = "#fa4141",
  redHot = "#ff9480",
  redMid = "#c71e29",
  tapeBright = "#faf0d4",
  tapeShade = "#c9b285",
}

local tack_colours = {
  k = pal.ink,
  b = pal.brassDeep,
  d = pal.brassDark,
  g = pal.brassGold,
  y = pal.brassBright,
  w = pal.brassSpec,
  r = pal.redBright,
  c = pal.redMid,
  h = pal.redHot,
}

local tack_red = {
  ".kkkkk.",
  "khrrrck",
  "khrccck",
  "krcccck",
  "kccddck",
  ".kkkkk.",
  "...k...",
}

local tack_gold = {
  ".kkkkk.",
  "kwyyggk",
  "kyyggdk",
  "kggdddk",
  "kddbbdk",
  ".kkkkk.",
  "...k...",
}

local function round(v)
  return math.floor(v + 0.5)
end

local function checkered_tape(x1, y1, x2, y2, camx, camy, opts)
  local ax, ay = x1 - camx, y1 - camy
  local bx, by = x2 - camx, y2 - camy
  local dx, dy = bx - ax, by - ay
  local len = math.sqrt(dx * dx + dy * dy)
  if len < 2 then return end

  local ux, uy = dx / len, dy / len -- along the tape
  local nx, ny = -uy, ux -- across it
  local half = opts.isFinish and 5 or 3.5
  local cell = 4
  local pulse = 0.5 + 0.5 * math.sin(opts.time * 8.5)

  -- the three colours of this strip, and how much of each is laid over the table
  local edge, edge_alpha
  if opts.isNext then
    edge, edge_alpha = pulse > 0.5 and pal.brassBright or pal.brassGold, 0.95
  else
    edge, edge_alpha = opts.passed and pal.mintMid or pal.tapeShade, 0.72
  end
  local alpha = opts.isFinish and 0.92 or opts.isNext and 0.9 or 0.45
  local dark = pal.checkBlack
  local light = opts.isNext and gfx.mix(pal.tapeBright, pal.brassBright, pulse * 0.45) or pal.tapeBright

  local pad = half + 8
  local x0, xn = math.floor(math.min(ax, bx) - pad), math.ceil(math.max(ax, bx) + pad)
  local y0, yn = math.floor(math.min(ay, by) - pad), math.ceil(math.max(ay, by) + pad)

  for y = y0, yn do
    for x = x0, xn do
      local rx, ry = x - ax, y - ay
      local along = rx * ux + ry * uy
      local across = rx * nx + ry * ny
      if along >= 0 and along <= len and math.abs(across) <= half then
        if math.abs(across) > half - 0.9 then
          gfx.pixel(x, y, edge, edge_alpha)
        else
          local cx, cy = math.floor(along / cell), math.floor((across + half) / cell)
          gfx.pixel(x, y, (cx + cy) % 2 == 0 and dark or light, alpha)
        end
      end
    end
  end

  -- a thumbtack on each end
  local tack = gfx.art((opts.isNext or opts.isFinish) and tack_gold or tack_red, tack_colours)
  gfx.draw(tack, round(ax - 3), round(ay - 3))
  gfx.draw(tack, round(bx - 3), round(by - 3))

  -- the next gate glows at both ends (a glow's centre may lie between pixels)
  if opts.isNext then
    gfx.glow(ax, ay, 8 + pulse * 3, pal.brassGold, 0.32)
    gfx.glow(bx, by, 8 + pulse * 3, pal.brassGold, 0.32)
  end
end

return checkered_tape
