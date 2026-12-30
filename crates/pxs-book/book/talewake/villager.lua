-- Villager with a big head and a hat
-- Shows: a small person of 58 pixels, half of it head: straw hat with a band or bare hair, large eyes with a light in them,
--   red cheeks, a round coat, two boots; standing, walking, waving, happy with closed eyes, from the front and from
--   the side; coat, hair and hat in any colour.
-- How: the look Storybook of Talewake. Charm comes from few rules. The head is as wide as the body and as high as all the
--   rest; the eyes stand low in the face and far apart, three wide and six high: dark lid, coloured lower half, one
--   white pixel on the side of the light. Nose and mouth are one or two pixels, the cheeks two flat dabs. Every form
--   is a round heap of rows in four tones (light from the upper left, a hard edge between two tones, never dither),
--   and the figure as a whole gets a dark plum outline, not black. Hair and hat throw one row of shade on the skin.
--   It lives by offsets only: breathing moves the head by a pixel, a step swings the boots, an eye closes to a line.
--   Other people: change the hair's rows, the hat's shape, the coat's length; keep eyes and head as they are.
-- Subjects: character, cloth
-- Techniques: big head, eyes with a light, four tones, round rows, dark outline, poses, walk cycle, blink
-- Parameters: villager(x, y, pose, time, look): the ground between the feet; pose "stand" (default), "walk", "wave" or
--   "glad"; time in seconds; look = { coat = "moss" | "sea" | "ember" | "plum", hair = "brown" | "straw" | "white" | "red",
--   hat = true or false, side = true: seen from the side, facing right (flip it by drawing on a canvas) }.
-- From: Talewake, https://pixelart.studio/games/talewake

local pal = {
  ink = "#2b2430",
  woodDeep = "#2a1f26",
  woodDark = "#4a3436",
  woodShade = "#714f43",
  skinDark = "#a9694f",
  skinShade = "#dc9f77",
  skin = "#f4cba0",
  cheek = "#f0a184",
  white = "#fffaf0",
  eyeSea = "#2f7a7c",
}
-- four tones each, from dark to light
local cloth = {
  moss = { "#2c4a3e", "#467252", "#5f8f58", "#8fb86c" },
  sea = { "#1f4f5a", "#2f7a7c", "#55a79a", "#93cfb0" },
  ember = { "#5a1f27", "#9c3427", "#c9532c", "#f08a4c" },
  plum = { "#2e1f3d", "#533763", "#85578c", "#bb86ab" },
}
local hairs = {
  brown = { "#3b2529", "#5b3431", "#814b39", "#a96a48" },
  straw = { "#7c4f2c", "#b47a35", "#dba648", "#f6d47c" },
  white = { "#6f8592", "#9fb4b8", "#cfdcd8", "#fffaf0" },
  red = { "#5a1f27", "#8f3527", "#c2572c", "#ea8b47" },
}
local straw = { "#8a4f22", "#c17a2a", "#e9a53a", "#fccb67" }
local floor, sin, sqrt, abs, max, min, pi = math.floor, math.sin, math.sqrt, math.abs, math.max, math.min, math.pi

-- a round heap: rows between two edges, its tone by how far the place lies from the light at the upper left
local function heap(cx, cy, rx, ry, tones, top, bottom, shade)
  for y = floor(cy - ry), floor(cy + ry) do
    if y >= (top or -999) and y <= (bottom or 999) then
      local v = (y + 0.5 - cy) / ry
      if v > -1 and v < 1 then
        local r = rx * sqrt(1 - v * v)
        for x = floor(cx - r + 0.5), floor(cx + r - 0.5) do
          local u = (x + 0.5 - cx) / rx
          local d = sqrt((u + 0.38) ^ 2 + (v + 0.42) ^ 2) + (shade or 0)
          gfx.pixel(x, y, tones[d < 0.5 and 4 or d < 0.98 and 3 or d < 1.32 and 2 or 1])
        end
      end
    end
  end
end

local function eye(x, y, closed, glad)
  if closed then
    gfx.rect(x, y + 3, 3, 1, pal.ink)
    if glad then gfx.pixel(x - 1, y + 4, pal.ink) gfx.pixel(x + 3, y + 4, pal.ink) end
    return
  end
  gfx.rect(x, y, 3, 6, pal.ink)
  gfx.rect(x, y + 3, 3, 2, pal.eyeSea)
  gfx.rect(x + 1, y + 4, 2, 1, "#93cfb0")
  gfx.rect(x, y + 1, 1, 2, pal.white)
end

local function boot(x, y, side)
  gfx.rect(x - 3, y - 5, 6, 3, pal.woodDark)
  gfx.rect(x - 3, y - 3, side and 8 or 6, 3, pal.woodDark)
  gfx.rect(x - 2, y - 4, 2, 2, pal.woodShade)
  gfx.rect(x - 3, y - 1, side and 8 or 6, 1, pal.woodDeep)
end

local function arm(x1, y1, x2, y2, tones, tone)
  for i = 0, 10 do
    local t = i / 10
    local px, py = floor(x1 + (x2 - x1) * t + 0.5), floor(y1 + (y2 - y1) * t + 0.5)
    gfx.rect(px - 2, py - 2, 5, 4, tones[tone - 1])
    gfx.rect(px - 2, py - 2, 3, 3, tones[tone])
  end
  local hand = floor(y2) + (y2 < y1 and -5 or 1) -- (a raised hand is above its sleeve)
  gfx.rect(floor(x2) - 2, hand, 4, 3, pal.skinShade)
  gfx.rect(floor(x2) - 2, hand, 3, 2, pal.skin)
end

local W, H = 72, 84
local sheet
local function villager(x, y, pose, time, look)
  pose, time, look = pose or "stand", time or 0, look or {}
  local coat, hair = cloth[look.coat or "moss"] or cloth.moss, hairs[look.hair or "brown"] or hairs.brown
  local side, hat = look.side, look.hat ~= false
  local step = pose == "walk" and time * 2.4 * pi or nil
  local swing = step and sin(step) or 0
  local up = step and floor(abs(sin(step)) * 1.6 + 0.3) or 0
  if pose == "glad" then up = floor(abs(sin(time * 7)) * 5 + 0.5) end
  local breath = (not step and sin(time * 2.2) > 0.3) and 1 or 0

  sheet = sheet or gfx.canvas(W, H)
  local was = gfx.target(sheet)
  gfx.clear("#00000000")
  local cx, g = 36, 78
  local b = g - up -- the body's own ground
  local hx, hy = cx + (side and 1 or 0), b - 32 + breath -- the middle of the head

  -- hair behind the head
  heap(hx - (side and 3 or 0), hy + 2, side and 14 or 16, 14, hair, nil, hy + 11, 0.35)

  -- boots, the far one first
  if side then
    boot(cx - 1 - floor(swing * 6), g - (swing < 0 and up or 0), true)
    boot(cx - 1 + floor(swing * 6), g - (swing > 0 and up or 0), true)
  else
    boot(cx - 5, b - (swing > 0.3 and 2 or 0) + (step and up or 0), false)
    boot(cx + 5, b - (swing < -0.3 and 2 or 0) + (step and up or 0), false)
  end

  -- the coat: a bell, buttons or a seam, the arms
  local wave = pose == "wave"
  if not side and pose ~= "glad" then arm(cx + 9, b - 18, cx + 12, b - 9 + floor(swing * 2), coat, 2) end
  heap(cx, b - 11, side and 10 or 12, 11, coat, nil, b - 4)
  gfx.rect(cx - (side and 9 or 11), b - 4, side and 18 or 22, 1, coat[1])
  if side then
    arm(cx + 1, b - 17, cx + 1 + floor(swing * -6), b - 9, coat, 3)
  else
    gfx.rect(cx, b - 18, 1, 14, coat[2])
    for i = 0, 1 do gfx.rect(cx + 2, b - 15 + i * 5, 2, 2, pal.white) end
    if wave then
      local a = sin(time * 9) * 3
      arm(cx - 8, b - 16, cx - 20 + a, b - 24, coat, 3)
    elseif pose == "glad" then
      arm(cx - 8, b - 16, cx - 19, b - 23, coat, 3)
      arm(cx + 8, b - 16, cx + 19, b - 23, coat, 2)
    else
      arm(cx - 9, b - 18, cx - 12, b - 9 - floor(swing * 2), coat, 3)
    end
  end

  -- the face: skin with a shaded cheek on the right, a row of shade under the hair
  local skins = { pal.skinDark, pal.skinShade, pal.skin, pal.skin }
  heap(hx + (side and 2 or 0), hy + 2, side and 11 or 13, 11, skins, nil, nil, -0.12)
  local blink = pose ~= "glad" and time % 3.7 > 3.55
  local closed = blink or pose == "glad"
  if side then
    eye(hx + 7, hy + 1, closed, pose == "glad")
    gfx.rect(hx + 2, hy + 7, 4, 2, pal.cheek)
    gfx.rect(hx + 12, hy + 5, 2, 2, pal.skin)
    gfx.rect(hx + 10, hy + 9, 2, 1, pal.skinDark)
  else
    eye(hx - 8, hy + 1, closed, pose == "glad")
    eye(hx + 5, hy + 1, closed, pose == "glad")
    gfx.rect(hx - 10, hy + 7, 4, 2, pal.cheek)
    gfx.rect(hx + 6, hy + 7, 4, 2, pal.cheek)
    gfx.pixel(hx, hy + 6, pal.skinShade)
    if pose == "glad" or wave then
      gfx.rect(hx - 2, hy + 8, 4, 2, "#9c3427")
      gfx.rect(hx - 1, hy + 10, 2, 1, "#f08a4c")
    else
      gfx.rect(hx - 1, hy + 9, 3, 1, pal.skinDark)
      gfx.pixel(hx - 2, hy + 8, pal.skinDark)
    end
  end

  -- the fringe: strands of different length, each with its own light
  for i = -13, 12 do
    local far = abs(i + 0.5) / 13
    local top = hy - floor(12 * sqrt(max(0, 1 - far * far))) - 1
    local lock = floor(gfx.hash(i // 3, 5) * 3) -- (three strands make a lock, all of one length)
    local foot = hy - 3 + lock + (far > 0.76 and (side and i > 0 and 0 or 13 - lock * 2) or 0)
    local tone = i % 3 == 0 and 2 or i < 2 and 4 or 3
    if side and i < 0 then foot = hy + 10 - i % 2 - lock end
    gfx.rect(hx + i, top, 1, max(1, foot - top), hair[tone])
    if i % 3 > 0 then gfx.rect(hx + i, top + 4 + lock, 1, 2, hair[min(4, tone + 1)]) end
    if far <= 0.76 and not (side and i < 0) then gfx.pixel(hx + i, foot, pal.skinShade) end
  end
  if side then -- the ear shows between the locks
    gfx.rect(hx - 1, hy + 3, 3, 4, pal.skinShade)
    gfx.rect(hx - 1, hy + 3, 2, 3, pal.skin)
  end

  if hat then -- crown, band, brim; the brim is a flat ellipse that dips at both ends
    heap(hx, hy - 9, 11, 13, straw, nil, hy - 8)
    for i = -10, 10, 4 do gfx.line(hx + floor(i * 0.5), hy - 20, hx + i, hy - 12, straw[i < 0 and 3 or 2]) end
    gfx.rect(hx - 11, hy - 11, 22, 3, "#9c3427")
    gfx.rect(hx - 10, hy - 11, 9, 1, "#d9622b")
    for i = -18, 17 do
      local far = (i + 0.5) / 18
      local yy = hy - 8 + floor(far * far * 4)
      gfx.rect(hx + i, yy, 1, 3, straw[i < -6 and 4 or i < 7 and 3 or 2])
      gfx.pixel(hx + i, yy + 3, straw[1])
    end
  end
  gfx.target(was)
  gfx.draw(sheet, floor(x) - cx, floor(y) - g, { outline = pal.ink })
end

return villager
