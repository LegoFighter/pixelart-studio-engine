-- Hooded walker with a lantern
-- Shows: a person of 52 pixels in a long hooded cloak over a leather apron, seen a little from above: standing, walking,
--   lifting the lantern to see further, and from behind; in three colours of cloth; the lantern burns by itself.
-- How: the look Night and lantern light of Lychmoor. A tall slim figure, the head a seventh of it, and hardly a face: a warm
--   patch in the dark of the hood. Cloth is a sheet between two edges: for each pixel u says how far across it lies, v how
--   far down; the tone falls from the side of the light to the other, folds (a sine along u that opens towards the hem)
--   move it up and down by a step, and what comes out is cut hard to one of six tones, never blended. Three lights make
--   the night: the cloth itself warm and dim, one row of cold pale pixels down its left edge (the sky), black down its
--   right. Skin, apron and glass are the only warm places, so the eye goes there. A step is one number, 0 to 1:
--   the feet, the hem and the lantern all swing by the same sine, the body sinks a pixel where the feet are far apart.
--   Other people: another ramp, a hat instead of the hood, a basket or a stick instead of the lantern.
-- Subjects: character, light, cloth
-- Techniques: cloth as a sheet, folds, hard tones, rim light, walk cycle, poses, glow
-- Parameters: hooded_walker(x, y, pose, step, cloth): the ground between the feet; pose "stand" (default), "walk", "lift"
--   or "back" (walks away); step 0 to 1 is the place in the walk; cloth "slate" (default), "moss" or "rust". Turn it
--   to the other side by drawing it on a canvas and flipping that.
-- From: Lychmoor, https://pixelart.studio/games/lychmoor

-- six tones from dark to light
local pal = {
  slate = { "#0e0d17", "#191a2a", "#27283d", "#393a55", "#50506d", "#6d6b86" },
  moss = { "#0c1110", "#17201c", "#25312a", "#38483a", "#50614a", "#6f7d5f" },
  rust = { "#140b0c", "#28161a", "#432326", "#613431", "#80483f", "#a16552" },
  leather = { "#1a0f0a", "#361e19", "#512d1a", "#734b36", "#8b583c", "#ae784b" },
}
local INK, RIM, IRON = "#07090f", "#aeb7cf", "#3c4c62"
local SKIN = { "#6d3b2c", "#b06b4a", "#dc9a6e", "#f4c9a0" }
local GLASS = { "#d8741c", "#f7b243", "#ffe9a8" }
local floor, sin, abs, max, min, pi = math.floor, math.sin, math.abs, math.max, math.min, math.pi

-- cloth from row y1 to y2; at(v) gives its left and right edge; folds: how many; hang moves them with the walk
local function cloth(y1, y2, at, tones, folds, hang, bright)
  for y = y1, y2 do
    local v = (y - y1) / max(1, y2 - y1)
    local l, r = at(v)
    l, r = floor(l + 0.5), floor(r + 0.5)
    for x = l, r do
      local u = (x - l + 0.5) / (r - l + 1)
      -- lightest a quarter in from the left, falling to the right
      local light = 4.3 + (bright or 0) - abs(u - 0.25) * 4.2
      local fold = sin(u * folds * 2 * pi + 0.8 + (hang or 0) * v)
      light = light + (fold > 0.55 and 0.9 or fold < -0.45 and -1.3 or 0) * (0.35 + 0.65 * v)
      local tone = max(1, min(6, floor(light)))
      gfx.pixel(x, y, tones[tone])
    end
    gfx.pixel(r, y, tones[1])
  end
end

-- the cold light of the sky down a left edge, with gaps, so that it does not look like a wire
local function rim(y1, y2, at, seed)
  for y = y1, y2 do
    if gfx.hash(y // 2, seed) < 0.62 then gfx.pixel(floor(at((y - y1) / (y2 - y1)) + 0.5), y, gfx.mix(RIM, INK, gfx.hash(y, seed) * 0.45)) end
  end
end

local function boot(x, y)
  gfx.rect(x - 2, y - 4, 4, 3, pal.leather[2])
  gfx.rect(x - 2, y - 2, 5, 2, pal.leather[3])
  gfx.rect(x - 2, y - 2, 2, 1, pal.leather[5])
end

-- a sleeve from the shoulder over the elbow to the hand, thick, lit from the left
local function sleeve(x1, y1, x2, y2, x3, y3, tones, shade)
  local steps = 16
  local flat = y3 < y1 and 4 or 1 -- (an arm held out needs its thickness downwards)
  for i = 0, steps do
    local t = i / steps
    local px = t < 0.5 and x1 + (x2 - x1) * t * 2 or x2 + (x3 - x2) * (t * 2 - 1)
    local py = t < 0.5 and y1 + (y2 - y1) * t * 2 or y2 + (y3 - y2) * (t * 2 - 1)
    local w = 5 + floor(t * 1.5)
    px, py = floor(px - w / 2 + 0.5), floor(py + 0.5)
    for k = 0, w - 1 do
      local tone = 5 - shade - (k == 0 and 0 or k < 3 and 1 or k < w - 1 and 2 or 4)
      gfx.pixel(px + k, py, tones[max(1, tone)])
      if t < 0.9 then gfx.rect(px + k, py + 1, 1, flat, tones[max(1, tone)]) end
    end
  end
  gfx.rect(floor(x3 - 1), floor(y3) + 2, 3, 2, SKIN[shade > 0 and 2 or 3])
  gfx.pixel(floor(x3 - 1), floor(y3) + 2, SKIN[shade > 0 and 3 or 4])
end

local function lantern(x, y)
  gfx.rect(x, y, 1, 2, IRON)
  gfx.rect(x - 2, y + 2, 5, 1, RIM)
  gfx.rect(x - 3, y + 3, 7, 8, INK)
  gfx.rect(x - 2, y + 4, 5, 6, GLASS[2])
  gfx.rect(x - 1, y + 5, 3, 4, GLASS[3])
  gfx.rect(x, y + 4, 1, 1, GLASS[1])
  gfx.rect(x - 2, y + 11, 5, 1, IRON)
end

local W, H = 64, 72
local sheet
local function hooded_walker(x, y, pose, step, colour)
  pose = pose or "stand"
  local tones = pal[colour or "slate"] or pal.slate
  local a = (step or 0) * 2 * pi
  local goes = pose == "walk" or pose == "back"
  local stride = goes and sin(a) or 0
  local sink = goes and floor(abs(stride) + 0.4) or 0
  local back = pose == "back"

  sheet = sheet or gfx.canvas(W, H)
  local was = gfx.target(sheet)
  gfx.clear("#00000000")
  local cx, g = 32, 64 -- where the ground is in the sheet
  local s = g - 52 + sink -- the top of the hood

  -- the feet: one comes forward (down the picture) while the other goes back
  boot(cx - 4, g - floor(stride * 2 + 0.5) - (goes and 1 or 0))
  boot(cx + 3, g + floor(stride * 2 + 0.5) - (goes and 1 or 0))

  local sway = stride * 1.4
  local function skirt(v) return cx - 7 - v * 3 + sway * v, cx + 7 + v * 3 + sway * v end
  local function chest(v) return cx - 7 - sin(min(1, v * 2) * pi / 2) * 2.5 + v * 1.5, cx + 7 + sin(min(1, v * 2) * pi / 2) * 2.5 - v * 1.5 end

  -- the arm on the far side first
  local lift = pose == "lift"
  if not back then sleeve(cx + 8, s + 15, cx + 11, s + 23, cx + 10 - stride * 1.5, s + 30, tones, 1) end
  cloth(s + 28, g - 4, skirt, tones, 3.2, 1.5 + stride)
  rim(s + 29, g - 5, skirt, 3)
  cloth(s + 12, s + 29, chest, tones, 2.1, 0.6)
  if back then
    -- the cape of the hood lies over the shoulders, the seam runs down the back
    cloth(s + 12, s + 22, function(v) return cx - 8 - v * 2.5, cx + 8 + v * 2.5 end, tones, 2.6, 0.4, 0.4)
    gfx.line(cx - 9, s + 23, cx + 9, s + 23, tones[1])
    sleeve(cx + 9, s + 17, cx + 11, s + 24, cx + 9 - stride * 1.5, s + 30, tones, 1)
  else
    -- the apron: a bib, a belt, and leather that opens towards the hem
    cloth(s + 17, s + 28, function(v) return cx - 3 - v * 1.5, cx + 4 + v * 0.6 end, pal.leather, 1.4, 0.3, 0.6)
    cloth(s + 28, g - 7, function(v) return cx - 5 - v * 1.2 + sway * v, cx + 5 + v * 1.2 + sway * v end, pal.leather, 2.2, 1 + stride, 0.8)
    gfx.rect(cx - 7, s + 27, 14, 2, pal.leather[2])
    gfx.rect(cx - 6, s + 27, 5, 1, pal.leather[5])
    gfx.rect(cx + 1, s + 27, 2, 2, GLASS[2])
    -- the collar of the hood, thrown over the shoulders
    cloth(s + 11, s + 17, function(v) return cx - 6 - v * 3.4, cx + 6 + v * 3.4 end, tones, 1.6, 0.5, 0.5)
    gfx.tri(cx - 3, s + 12, cx + 3, s + 12, cx, s + 17, tones[1])
  end
  rim(s + 13, s + 27, chest, 5)

  -- the hood: a round that ends in a soft point, open to the front
  cloth(s, s + 13, function(v)
    local r = v < 0.55 and 1 + sin(v / 0.55 * pi / 2) * 5 or 6 - (v - 0.55) * 1.5
    return cx - r - (1 - v) * 0.6, cx + r - (1 - v) * 1.2
  end, tones, 1.2, 0.9, 0.5)
  rim(s + 2, s + 11, function(v) return cx - 2 - sin(min(1, v * 1.7) * pi / 2) * 4 end, 8)
  if not back then
    gfx.rect(cx - 3, s + 4, 6, 8, INK)
    gfx.rect(cx - 2, s + 3, 4, 1, INK)
    gfx.rect(cx - 2, s + 5, 4, 6, SKIN[2])
    gfx.rect(cx - 2, s + 6, 3, 4, SKIN[3])
    gfx.rect(cx - 2, s + 8, 1, 2, SKIN[4])
    gfx.pixel(cx - 2, s + 7, SKIN[1])
    gfx.pixel(cx + 1, s + 7, SKIN[1])
    gfx.rect(cx - 1, s + 10, 2, 1, SKIN[1])
  end

  -- the arm that carries the light
  local hx, hy = cx - 11 + (back and 0 or stride), s + 29
  if lift then hx, hy = cx - 18, s + 12 end
  sleeve(cx - 8, s + 15, lift and cx - 14 or cx - 11, lift and s + 20 or s + 22, hx, hy, tones, 0)
  lantern(floor(hx), hy + 3)
  gfx.target(was)

  -- the light it lays around itself, then the figure with its dark edge
  local lx, ly = floor(x) - cx + floor(hx), floor(y) - g + hy + 10
  gfx.glow(lx, ly, 22, "#f7b24330")
  gfx.glow(lx, ly, 11, "#ffd98a50")
  gfx.draw(sheet, floor(x) - cx, floor(y) - g, { outline = INK })
end

return hooded_walker
