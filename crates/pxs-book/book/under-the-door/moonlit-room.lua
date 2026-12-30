-- Room of a house cut open, with moonlight and warmth in it
-- Shows: a room seen from the front with its wall taken away: patterned wallpaper, a rail, panels of boards, a floor of
--   tiles, a frosted window, dark beams in the ceiling and the cut walls round it; it is cold and blue, the moon
--   throws the panes of a window over floor, panels and paper; and where warmth has come to, everything has its real
--   colours: honey, green and brick.
-- How: the look A house cut open of Under the Door. For each pixel the room says what lies there (paper, leaf, panel, rail,
--   tile, frame) and how light it is, 1 to 4; the colour is looked up only then, in one of two lists: "cold" is all
--   plum, night blue and bottle green, "warm" is what the thing is by day. Which list holds is decided pixel by
--   pixel: distance to the warm place, plus a coarse noise, plus the 4 x 4 pattern; so warmth has no rim but frays
--   into flakes and dots. Tones too change over a chequer of dots, never in a plain step. The moon is a third list and hard:
--   four panes with their bars between them, leaning, bent where the floor meets the wall: flat and slanted on the
--   floor, upright above. Round it the cut house, nearly black, so that the room glows like a box with a lamp in it.
-- Subjects: building, light, ground, wood
-- Techniques: material and tone, two palettes, ragged border of noise and dots, moon panes, dithered tones, wallpaper
-- Parameters: moonlit_room(x, y, w, h, warm, moon, time, seed): the room with the 14 pixels of beams above it and the 6 of cut
--   wall beside it (h about 120, w from 100 on); warm: a list of { x, y, reach }, places on the screen that are warm;
--   moon: where at the foot of the wall its light lies, from the left border of the room (nil: no moon); time in
--   seconds (dust in the moonlight); seed: frost, stains, how the warmth frays.
-- From: Under the Door, https://pixelart.studio/games/under-the-door

-- four tones from dark to light for each thing, as the cold shows it and as warmth does; the moon has one or two
local cold_of = {
  paper = { "#1e1438", "#332050", "#3b4380", "#465292" },
  leaf = { "#142b3b", "#183646", "#1f4454", "#255162" },
  panel = { "#0f2030", "#183646", "#1f4454", "#255162" },
  rail = { "#1e1438", "#332050", "#4a326a", "#674f8a" },
  tile = { "#1e1438", "#332050", "#4a326a", "#674f8a" },
  tile2 = { "#14123a", "#292a5f", "#30346d", "#3b4380" },
  frame = { "#232652", "#30346d", "#404b88", "#5a6da7" },
}
local warm_of = {
  paper = { "#5c3822", "#915d37", "#be8648", "#dcaa62" },
  leaf = { "#224a42", "#396b50", "#5f8f61", "#99af80" },
  panel = { "#162e2e", "#224a42", "#396b50", "#5f8f61" },
  rail = { "#43261c", "#895330", "#b47d44", "#dcaa62" },
  tile = { "#4c1e20", "#773129", "#9f4e39", "#bf7853" },
  tile2 = { "#4a3226", "#806651", "#b08d66", "#ccb286" },
  frame = { "#43261c", "#895330", "#b47d44", "#e8c288" },
}
local moonlit = {
  paper = { "#8fa6d4", "#c1d2ec" },
  leaf = { "#7f9cc4", "#a3bedf" },
  panel = { "#6a9ba4", "#a5c7cc" },
  rail = { "#89a1cd", "#c6d7ee" },
  tile = { "#5a6da7", "#89a1cd" },
  tile2 = { "#6c84b9", "#a9bfe2" },
  frame = { "#89a1cd", "#dfeaf8" },
}
local pal = {
  cutInk = "#05060f",
  cutDark = "#0a0b1c",
  cutMid = "#0f1128",
  cutLight = "#161938",
  frostDark = "#335380",
  frostMid = "#5279a7",
  frostLight = "#86add0",
  frostPale = "#c6d7ee",
  mote = "#dfeaf8",
}
local BEAMS, WALL, FLOOR = 14, 6, 22 -- the ceiling above, the cut wall beside, how deep the floor is
local floor, abs, sqrt, max, min, sin, hash = math.floor, math.abs, math.sqrt, math.max, math.min, math.sin, gfx.hash

local function noise(x, y, seed)
  local i, j = floor(x), floor(y)
  local u, v = x - i, y - j
  u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v)
  local top = hash(i, j, seed) * (1 - u) + hash(i + 1, j, seed) * u
  return top * (1 - v) + (hash(i, j + 1, seed) * (1 - u) + hash(i + 1, j + 1, seed) * u) * v
end

-- a sprig of the wallpaper: 9 wide, 5 high
local SPRIG = { "....l....", "l...l...l", ".l..l..l.", "..l.l.l..", "...lll..." }

-- what lies at u, v (v from the ceiling down, `wall` = where the floor begins) and its tone, with a fraction
local function thing_at(u, v, wall, seed)
  local dado = floor(wall * 0.62) -- the rail
  if v >= wall then
    -- tiles: lozenges, wider than high because one looks along the floor
    local deep = v - wall
    if deep < 1 then return "rail", 1 end
    local a, b = floor((u + deep * 1.8) / 13), floor((u - deep * 1.8) / 13)
    local own = hash(a, b, seed)
    return (a + b) % 2 == 0 and "tile" or "tile2", 2 + own * 1.3 - (deep < 4 and 1 or 0)
  end
  if v > wall - 6 then return "rail", v == wall - 5 and 3.6 or v == wall - 1 and 1 or 2.4 end
  if v >= dado then
    local d = v - dado
    if d < 5 then return "rail", d == 0 and 4 or d < 3 and 3 or d == 3 and 2 or 1 end
    -- boards: a joint every 11, streaks along the grain
    local n, a = u // 11, u % 11
    if a == 0 then return "panel", 1 end
    local streak = noise(u / 1.7, v / 11, seed + 1)
    return "panel", (streak > 0.72 and 3.6 or 2.2) + (a == 1 and 1 or 0) - (d < 8 and 0.8 or 0) + (hash(n, 1, seed) - 0.5) * 0.6
  end
  local row = v // 13
  local su, sv = (u + row % 2 * 9) % 18, v % 13
  local tone = 2.5 + (noise(u / 24, v / 20, seed + 2) - 0.5) * 2.2 - max(0, 7 - v) * 0.2 -- (stains, and dark under the ceiling)
  if sv < 5 and su < 9 and SPRIG[sv + 1]:sub(su + 1, su + 1) == "l" then return "leaf", tone + 0.6 end
  return "paper", tone
end

-- the moon's panes: two wide and three high, thrown from the left; "nil" where a bar or the frame keeps it off
local function moon_at(u, v, wall, moon)
  local p, q
  if v >= wall then p, q = u - moon + (v - wall) * 2.2, (wall - v) / FLOOR else p, q = u - moon - (wall - v) * 0.12, (wall - v) / 26 end
  if p < 0 or p > 42 or q < -0.7 or q > 2.1 then return end
  if abs(p - 21) < 1.6 or q >= 0 and q % 1 > 0.94 then return end
  return true
end

local function paint(w, h, warm, moon, seed)
  local img = gfx.canvas(w + WALL * 2, h + BEAMS)
  local was = gfx.target(img)
  gfx.clear(pal.cutMid)
  -- the cut house: bricks at the sides, holes between the beams above
  for y = 0, h + BEAMS - 1, 5 do
    for _, x in ipairs({ 0, w + WALL }) do
      gfx.rect(x, y + 4, WALL, 1, pal.cutDark)
      gfx.rect(x + (y // 5 % 2) * 3 + 1, y, 1, 4, pal.cutDark)
      if hash(x, y, seed) < 0.3 then gfx.rect(x + 1, y, 3, 2, pal.cutLight) end
    end
  end
  for x = WALL + 4, w + WALL - 8, 30 do
    gfx.rect(x, 3, 23, BEAMS - 6, pal.cutInk)
    gfx.rect(x + 23, 3, 7, BEAMS - 6, pal.cutLight)
    gfx.rect(x + 23, 3, 1, BEAMS - 6, pal.cutDark)
  end
  gfx.rect(WALL, BEAMS - 3, w, 2, pal.cutLight)
  gfx.rect(WALL, BEAMS - 1, w, 1, pal.cutDark)

  local wall = h - FLOOR
  for u = 0, w - 1 do
    for v = 0, h - 1 do
      local what, tone = thing_at(u, v, wall, seed)
      -- how near the next warm place is: 1 at it, 0 at the end of its reach
      local near = 0
      for _, p in ipairs(warm) do near = max(near, 1 - sqrt((u - p[1]) ^ 2 + (v - p[2]) ^ 2) / p[3]) end
      local frayed = near + (noise(u / 7, v / 5, seed + 3) - 0.5) * 0.7 + (gfx.bayer(u, v) - 0.5) * 0.22
      local shade = max(1, min(4, floor(tone + gfx.bayer(u, v)))) -- (halves become a chequer of dots)
      local colour
      if moon and moon_at(u, v, wall, moon) then
        colour = moonlit[what][tone + gfx.bayer(u, v) * 0.6 > 1.9 and 2 or 1]
        if frayed > 0.42 and gfx.bayer(u, v) < 0.3 then colour = warm_of[what][4] end
      elseif near > 0 and frayed > 0.24 then colour = warm_of[what][max(1, min(4, floor(tone + near * 1.4 - 0.2 + gfx.bayer(u, v))))]
      else colour = cold_of[what][shade] end
      gfx.pixel(WALL + u, BEAMS + v, colour)
    end
  end

  -- the window: a frame, eight panes, frost that grows from the corners
  local wx, wy, ww, wh = WALL + w - 58, BEAMS + 8, 38, floor(wall * 0.62) - 18
  local lit = 0
  for _, p in ipairs(warm) do lit = max(lit, 1 - sqrt((w - 40 - p[1]) ^ 2 + (30 - p[2]) ^ 2) / p[3]) end
  local wood = lit > 0.3 and warm_of.frame or cold_of.frame
  gfx.rect(wx - 4, wy - 4, ww + 8, wh + 8, wood[2])
  gfx.rect(wx - 4, wy - 4, ww + 7, 1, wood[4])
  gfx.rect(wx - 4, wy - 4, 1, wh + 7, wood[3])
  gfx.rect(wx - 1, wy - 1, ww + 2, wh + 2, wood[1])
  gfx.rect(wx - 7, wy + wh + 3, ww + 14, 4, wood[3])
  gfx.rect(wx - 7, wy + wh + 3, ww + 14, 1, wood[4])
  gfx.rect(wx - 7, wy + wh + 7, ww + 14, 1, wood[1])
  for i = 0, ww - 1 do
    for j = 0, wh - 1 do
      local pw, ph = ww // 2, wh // 3
      local a, b = i % pw, j % ph
      local edge = min(a, pw - 1 - a, b, ph - 1 - b)
      local n = noise(i / 5, j / 4, seed + 4) * 0.7 + noise(i / 2, j / 2, seed + 5) * 0.3 + (edge < 4 and 0.06 * (4 - edge) or 0) + (gfx.bayer(i, j) - 0.5) * 0.1
      gfx.pixel(wx + i, wy + j, n > 0.8 and pal.frostPale or n > 0.63 and pal.frostLight or n > 0.42 and pal.frostMid or pal.frostDark)
      if a == 0 and i > 0 or b == 0 and j > 0 then gfx.pixel(wx + i, wy + j, wood[4]) elseif a == 1 and i > 1 or b == 1 and j > 1 then gfx.pixel(wx + i, wy + j, wood[1]) end
    end
  end
  gfx.target(was)
  return img
end

local rooms = {} -- each room's picture, and the warm places it was painted with
local function moonlit_room(x, y, w, h, warm, moon, time, seed)
  x, y, warm, time, seed = floor(x), floor(y), warm or {}, time or 0, seed or 1
  h = h - BEAMS
  w = w - WALL * 2
  local room, at, key = w .. "," .. h .. "," .. tostring(moon) .. "," .. seed, {}, ""
  for i, p in ipairs(warm) do
    at[i] = { floor(p[1] - x - WALL), floor(p[2] - y - BEAMS), floor(p[3]) }
    key = key .. ";" .. at[i][1] .. "," .. at[i][2] .. "," .. at[i][3]
  end
  -- (painting takes several frames' time: let warmth grow in a few steps, not a little in every frame)
  if not rooms[room] or rooms[room].key ~= key then rooms[room] = { key = key, img = paint(w, h, at, moon, seed) } end
  gfx.draw(rooms[room].img, x, y)
  if moon then
    for i = 1, 12 do -- dust that turns in the moonlight
      local v = (hash(i, 8) * 70 + time * (1 + i % 3)) % 70
      local u = moon + 4 + hash(i, 9) * 36 + v * 0.12 + sin(time * 0.8 + i) * 3
      if (time * 0.7 + i * 0.3) % 1 < 0.6 then gfx.pixel(x + WALL + floor(u), y + BEAMS + h - FLOOR - floor(v), pal.mote) end
    end
  end
end

return moonlit_room
