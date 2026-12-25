-- Masking tape roll
-- Shows: a roll of cream masking tape lying flat on a table, seen from above: a thick ring of wound paper
--   round a brown cardboard core, lit from the top left, with a shadow below and a loose end of tape
--   sticking out. In the game it is a bumper: hit, it swells, turns gold and sends out a ring.
-- How: every pixel of the roll's box is asked how far it is from the middle. That distance alone decides
--   the part: ink rim, paper, cardboard, hole. Inside the paper, the direction from the middle against the
--   light (up and left) picks one of three pairs of tones, and every third pixel of distance takes the
--   darker of the pair, which draws the windings as rings. The shadow is the same ring test moved two
--   pixels right and three down, laid over see-through. A roll at rest never changes: a game with many
--   of them draws it once into a gfx.canvas and draws the canvas, and only a roll just hit this way.
-- Subjects: prop, paper, tool
-- Techniques: pixel, distance field, top-left light, concentric rings, shadow, alpha, line, ring, squash
-- Parameters: masking_tape_roll(wx, wy, radius, camx, camy, squish, time): the middle in the world, the
--   outer radius (22 in the game), the top left corner of the view in the world (0, 0 without a camera),
--   squish from 1 (just hit) down to 0 (at rest, the default), and the time in seconds, which lets the loose
--   end flutter.
-- From: Matchbox Rally, https://pixelart.studio/games/matchbox-rally

local pal = {
  bandGold = "#ffbf3d",
  brassSpec = "#fffce6",
  cardboardDark = "#5e3d22",
  cardboardMid = "#875c36",
  ink = "#160a07",
  tapeBright = "#faf0d4",
  tapeDark = "#a68c60",
  tapeMid = "#e8d7ad",
  tapeShade = "#c9b285",
  walnutVoid = "#21110d",
}

local function round(v)
  return math.floor(v + 0.5)
end

local function line(ax, ay, bx, by, c)
  gfx.line(round(ax), round(ay), round(bx), round(by), c)
end

local SHADOW = 0.38 -- how much of the shadow's colour is laid over the table

local function masking_tape_roll(wx, wy, radius, camx, camy, squish, time)
  squish, time = squish or 0, time or 0
  local cx, cy = wx - camx, wy - camy
  local r = radius * (1 + math.sin(squish * math.pi * 2.5) * squish * 0.16) -- a hit makes it swell and settle
  local hole = r * 0.48
  local core = r * 0.57

  -- the ring a fresh hit sends out
  if squish > 0.05 then
    local c = squish > 0.5 and pal.brassSpec or pal.bandGold
    gfx.ring(cx, cy, r + (1 - squish) * 18, c, { dash = 2, phase = math.floor(time * 24) }) -- (its centre may lie between pixels)
  end

  local x0, x1 = math.floor(cx - r - 5), math.ceil(cx + r + 7)
  local y0, y1 = math.floor(cy - r - 5), math.ceil(cy + r + 7)

  -- the shadow on the table: the roll's ring once more, moved right and down
  for y = y0, y1 do
    local dy = y - (cy + 3)
    for x = x0, x1 do
      local dx = x - (cx + 2)
      local d = math.sqrt(dx * dx + dy * dy)
      if d <= r + 1 and d >= hole - 1.5 then gfx.pixel(x, y, pal.walnutVoid, SHADOW) end
    end
  end

  -- the loose end of the tape at the lower right
  local tab = 0.72 + math.sin(time * 3.2 + wx) * 0.08
  local ax, ay = cx + math.cos(tab) * (r - 1), cy + math.sin(tab) * (r - 1)
  local bx, by = cx + math.cos(tab + 0.38) * (r + 5.5), cy + math.sin(tab + 0.38) * (r + 5.5)
  line(ax, ay + 1, bx, by + 1, pal.ink)
  line(ax, ay, bx, by, pal.tapeMid)
  line(ax, ay - 1, bx, by - 1, pal.tapeBright)

  -- the roll: wound paper round a cardboard core
  for y = y0, y1 do
    local dy = y - cy
    for x = x0, x1 do
      local dx = x - cx
      local d = math.sqrt(dx * dx + dy * dy)
      if d > r + 1.1 or d < hole - 1.1 then
        -- outside the roll, or in its hole
      elseif d > r - 0.1 or d < hole + 0.1 then
        gfx.pixel(x, y, pal.ink)
      elseif d < core then
        -- the cardboard tube: lit on its upper left half, with a dark seam
        local seam = math.abs(d - (hole + 1.5)) < 0.7
        gfx.pixel(x, y, (not seam and dx + dy < 0) and pal.cardboardMid or pal.cardboardDark)
      else
        local radial = (d - core) / math.max(1, r - core) -- 0 at the core, 1 at the rim
        local light = (dx * -0.7 + dy * -0.7) / math.max(1, d) -- 1 facing the lamp, -1 facing away
        local winding = math.floor(d) % 3 == 0
        local c
        if squish > 0.35 and radial > 0.75 then
          c = pal.brassSpec
        elseif light > 0.25 then
          c = winding and pal.tapeMid or pal.tapeBright
        elseif light < -0.3 then
          c = winding and pal.tapeDark or pal.tapeShade
        else
          c = winding and pal.tapeShade or pal.tapeMid
        end
        if radial > 0.82 and light > 0.15 then c = pal.tapeBright end -- the rim catches the light
        if squish > 0.15 then c = gfx.mix(c, pal.bandGold, squish * 0.45) end
        gfx.pixel(x, y, c)
      end
    end
  end
end

return masking_tape_roll
