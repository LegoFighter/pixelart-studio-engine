-- East Asian tiled roof with hanging lanterns
-- Shows: a roof of glazed teal tiles seen from the side, as wide as asked for: a bright wet ridge, a row of round
--   tiles, corners that turn upwards like a temple's, wooden brackets under the eaves, rain dripping off, and a red
--   paper lantern that sways and glows at each end. It is a house's top or a platform to walk on; dressed up, it is
--   golden and carries a small shrine on red pillars, or it has a red post box on it.
-- How: four flat bands from top to bottom, each darker: one pixel of ridge, three of light tile, three of middle, two
--   of shadow, all inside one dark rect that is the outline. The tiles are only a rib every five pixels: a dark line
--   two rows below the ridge, a glint right of it and a dark dot at its foot; that is enough to read as round tiles.
--   The upturned corner is a 4 x 2 rect set two pixels higher with two glints. Under the eaves a dark board with a
--   bracket every 18 pixels. A lantern is ASCII art on a one-pixel cord, pushed sideways by a sine and the wind, with
--   a gfx.glow behind it. For a village in Japan take slate grey or brown for the teals and put two such roofs, the
--   lower one wider, over a wall with paper windows.
-- Subjects: building, light, wood, weather
-- Techniques: tone bands, repeated ribs, upturned eaves, ascii art, sway, glow, drips, japanese roof, pagoda
-- Parameters: tiled_roof(x, y, w, time, opts): the top left corner of the ridge and its width; time in seconds; opts
--   may hold hasLanterns (true: a lantern at each end, from 48 pixels of width on), windDir (-1 to 1, which way they
--   hang), isRelay (true: the post box) and isSummit (true: golden, with the shrine). A corner turns upwards only
--   where the roof ends 22 pixels or more inside the screen of 384 x 216.
-- From: Monsoon Courier, https://pixelart.studio/games/monsoon-courier

local pal = {
  ink = "#071016",
  wallVoid = "#0f1f28",
  wallMid = "#20404f",
  tileDark = "#0f383e",
  tileMid = "#19696b",
  tileBright = "#2ea8a0",
  tileSpec = "#7ef5e8",
  umbDeep = "#a65d08",
  umbMid = "#ebaa14",
  umbBright = "#ffe433",
  umbSpec = "#fffac2",
  scarfRed = "#ff3b5c",
  amberDark = "#7d3b10",
  amberGlow = "#ff9b2e",
  amberBright = "#ffe285",
  rainBright = "#8be4ed",
}

local SCREEN_W, SCREEN_H = 384, 216

local lantern_rows = {
  "...k...",
  "..kkk..",
  ".krrrk.",
  "krabark",
  "krabwrk",
  "krabwrk",
  "krabark",
  ".krrrk.",
  "..kkk..",
  "...d...",
  "...r...",
}
local lantern_colours = {
  k = pal.ink,
  d = pal.amberDark,
  a = pal.amberGlow,
  b = pal.amberBright,
  w = pal.umbSpec,
  r = pal.scarfRed,
}

local function round(v)
  return math.floor(v + 0.5)
end

-- an upturned corner: the outline's left edge, the tile's in it, and the two glints that run up to its tip
local function corner(x, y, tile, tip, below)
  gfx.rect(x, y - 3, 5, 4, pal.ink)
  gfx.rect(tile, y - 2, 4, 2, pal.tileBright)
  gfx.pixel(tip, y - 2, pal.tileSpec)
  gfx.pixel(below, y - 1, pal.tileSpec)
end

local function lantern(x, y, sway)
  gfx.glow(x + 3 + sway, y + 16, 12, pal.amberGlow, 0.34)
  gfx.line(x + 3, y + 9, x + 3 + sway, y + 12, pal.ink)
  gfx.draw(gfx.art(lantern_rows, lantern_colours), x + sway, y + 11)
end

-- a shrine in the middle of the ridge: two red pillars, a golden roof of three steps, an orb of light
local function shrine(x, y, pulse)
  gfx.glow(x, y - 16, 36, pal.umbBright, 0.42 * pulse)
  gfx.rect(x - 18, y - 4, 36, 4, pal.umbDeep)
  gfx.rect(x - 16, y - 5, 32, 2, pal.umbBright)
  gfx.rect(x - 12, y - 22, 3, 18, pal.scarfRed)
  gfx.rect(x + 9, y - 22, 3, 18, pal.scarfRed)
  gfx.rect(x - 19, y - 26, 38, 4, pal.ink)
  gfx.rect(x - 18, y - 25, 36, 2, pal.umbBright)
  gfx.rect(x - 14, y - 28, 28, 3, pal.umbMid)
  gfx.rect(x - 10, y - 29, 20, 1, pal.umbSpec)
  gfx.circle(x, y - 14, 5, pal.amberGlow)
  gfx.circle(x, y - 14, 3, pal.umbSpec)
  gfx.text(x, y - 36, "APEX", pal.umbBright, { font = "tiny", align = "center" })
end

local function post_box(x, y, pulse)
  gfx.glow(x + 5, y - 9, 15, pal.amberGlow, 0.35 * pulse)
  gfx.rect(x, y - 15, 10, 15, pal.ink)
  gfx.rect(x + 1, y - 14, 8, 13, pal.scarfRed)
  gfx.rect(x + 2, y - 12, 6, 3, pal.umbBright)
  gfx.rect(x + 1, y - 15, 8, 2, pal.umbSpec)
  gfx.rect(x + 3, y - 7, 4, 4, pal.amberBright)
end

local function tiled_roof(x, y, w, time, opts)
  opts = opts or {}
  x, y, w = round(x), round(y), round(w)
  if y < -32 or y > SCREEN_H + 32 then return end
  local right = x + w
  local golden = opts.isSummit

  gfx.rect(x - 1, y - 1, w + 2, 11, pal.ink)
  if x > 22 then corner(x - 4, y, x - 3, x - 3, x - 2) end
  if right < SCREEN_W - 22 then corner(right - 1, y, right - 1, right + 2, right + 1) end

  -- the bands, light to dark
  local ridge = golden and pal.umbBright or opts.isRelay and pal.amberBright or pal.tileSpec
  gfx.rect(x, y, w, 1, ridge)
  gfx.rect(x, y + 1, w, 3, golden and pal.umbBright or pal.tileBright)
  gfx.rect(x, y + 4, w, 3, golden and pal.umbMid or opts.isRelay and pal.tileBright or pal.tileMid)
  gfx.rect(x, y + 7, w, 2, pal.tileDark)
  -- the ribs that make tiles of them
  for tx = x + 2, right - 3, 5 do
    gfx.pixel(tx, y + 1, ridge)
    gfx.rect(tx, y + 2, 1, 5, pal.tileDark)
    gfx.pixel(tx + 1, y + 2, ridge)
    gfx.pixel(tx + 2, y + 6, pal.ink)
  end

  -- under the eaves: a board, its shadow, the brackets
  gfx.rect(x + 2, y + 9, w - 4, 3, pal.wallVoid)
  gfx.rect(x + 2, y + 11, w - 4, 1, pal.ink)
  for bx = x + 8, right - 9, 18 do
    gfx.rect(bx, y + 9, 2, 5, pal.wallMid)
    gfx.pixel(bx, y + 9, pal.amberDark)
  end

  -- rain: a drop falls 8 pixels, then the next one gathers
  for dx = x + 6, right - 5, 19 do
    local fall = math.fmod(time * 3.2 + dx * 0.13, 1)
    if fall < 0.7 then gfx.pixel(dx, y + 9 + round(fall * 11), pal.rainBright) end
  end

  if opts.hasLanterns and w >= 48 then
    local sway = round(math.sin(time * 5.2 + x * 0.1) * 1.4 + (opts.windDir or 0) * 1.8)
    lantern(x + 3, y, sway)
    lantern(right - 10, y, sway)
  end

  local pulse = 0.65 + 0.35 * math.sin(time * 6)
  if golden then
    shrine(round(x + w / 2), y, pulse)
  elseif opts.isRelay then
    post_box(x + 22, y, pulse)
  end
end

return tiled_roof
