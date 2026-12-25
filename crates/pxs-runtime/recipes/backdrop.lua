-- recipes.backdrop: the sky behind a game, drawn once and flying by (our own pixel games: Glass Parry, its
-- drawCosmicBackdrop): a dithered sky, a nebula ribbon, a lit planet with a ring and its halo, three layers of stars
-- that twinkle and drift, and far debris. make() draws the sky, the nebula, the planet and the debris into canvases
-- once; a frame lays those canvases and about a hundred star pixels, so a whole sky costs almost nothing.
--
--   local backdrop = require("recipes.backdrop")
--   function init() backdrop.make() end      -- Glass Parry's sky; backdrop.make{ ... } for one of your own
--   function draw() backdrop.draw() end      -- on layer -100, under every sprite, wherever the pen stands
--
-- backdrop.make(opts): every option may be left out; colours are names of the game's palette or "#rrggbb".
--   seed = 0        another seed, another sky (where the stars, the debris and the nebula's grain fall)
--   sky = {…}       the gradient from top to bottom (Glass Parry's seven: dark, lighter to the middle, dark again)
--   nebula = {a, b, accent}  the ribbon's two tints and its brightest grain; false: no nebula
--   planet = {x = 0.69, y = 0.29, r = 26, lit, mid, ring, shine, inner, halo}: x and y as parts of the screen, r in
--                   pixels at 384 × 216 (a larger screen, a larger planet); false: no planet
--   stars = {far = {…}, mid = {…}, near = {…}}  each layer's colours (86 stars: 44 far, 28 mid, 14 near); false: none
--   debris = 9      far rocks drifting through (rock = {edge, fill} their colours); 0: none
--   speed = 1       how fast it flies by: 1 is Glass Parry's (stars 7, 19 and 38 px a second, the nebula 3); 0 holds
--                   it still. backdrop.speed = 2 changes it while it flies, without a jump.
--   layer = -100    the layer it is drawn in
-- backdrop.tint(nebula, halo) colours the nebula (and the planet's halo) anew: a new boss, a new act, a phase.
--
-- The layers follow the camera left and right, each at its depth (the sky a twelfth, the far stars a fifth, the near
-- stars all of it), so a game whose camera moves gets parallax for nothing. Juice's shake is left out: the backdrop
-- follows where the camera looks, not how it shakes (Glass Parry: "no shake on deep space").
local juice = require("recipes.juice")

local B = {}
B.speed = 1
B.layer = -100

-- Glass Parry's colours (its 28-colour palette: sky0 … sky3, sky4, nebGlow, rainPink, skiffCyan, rainViolet …)
local SKY = { "#070717", "#09091c", "#141236", "#241b52", "#141236", "#09091c", "#070717" }
local NEBULA = { "#3b226b", "#5e2d8c", "#ff5c8a" }
local PLANET = { lit = "#6ce8ff", mid = "#5e2d8c", ring = "#c97aff", shine = "#dff8ff", inner = "#2d86c4", halo = "#c97aff" }
local STARS = { far = { "#6f6c9c", "#3b226b" }, mid = { "#c97aff", "#dff8ff", "#6ce8ff" }, near = { "#ffd452", "#f4feff" } }
local ROCK = { "#3b226b", "#141236" }

local o                          -- what make() was given
local W, H, k                    -- the screen, and how much larger it is than Glass Parry's 384 × 216
local deep                       -- the sky and the nebula, as wide as the screen (it wraps round)
local planet, planetImg          -- where the planet stands, and its picture (ring and sphere; its halo is light)
local rocks = {}                 -- far debris, each a small picture
local stars = { {}, {}, {} }     -- far, mid, near
local clock, last = 0, nil       -- the drift's own clock (speed × game time), and the game time it last saw

-- the three depths of stars: how fast each drifts, how often it twinkles, how far it follows the camera
local LAYERS = { { speed = 7, rate = 2.4, depth = 0.2 }, { speed = 19, rate = 3.5, depth = 0.5 }, { speed = 38, rate = 4.6, depth = 1 } }

-- "#rrggbb" for a colour or a palette name, and with an alpha (0..1)
local function hex(c) return gfx.mix(c, c, 0) end
local function alpha(c, a) return hex(c) .. string.format("%02x", math.floor(math.max(0, math.min(1, a)) * 255 + 0.5)) end

-- a colour at 16 strengths, so a star that twinkles builds no strings while it flies
local function steps(c)
  local t = {}
  for i = 1, 16 do t[i] = alpha(c, i / 16) end
  return t
end

-- where the camera looks, without the shake (an older juice of a game's own may not say)
local function view()
  if juice.view then return juice.view() end
  return camera.x, camera.y
end

-- the sky and the nebula ribbon, into a canvas that wraps round: Glass Parry's numbers with its time held at 0
local function paintDeep()
  gfx.target(deep)
  gfx.gradient(0, 0, W, H, o.sky)
  local neb = o.nebula
  if neb then
    local tintA, tintB, accent = neb[1] or NEBULA[1], neb[2] or NEBULA[2], neb[3] or NEBULA[3]
    local acc22, b28, b26, a18, a16 = alpha(accent, 0.22), alpha(tintB, 0.28), alpha(tintB, 0.26), alpha(tintA, 0.18), alpha(tintA, 0.16)
    local reach, seed = 78 * k, o.seed
    for y = math.floor(10 * k), H - math.floor(10 * k) - 1, 2 do
      local wave = (math.sin(y / k * 0.028) * 32 + math.cos(y / k * 0.055) * 12) * k
      local centre = W * 0.41 + (y - H / 2) * 0.62 + wave
      for x = 0, W - 1, 2 do
        local d = math.abs(x - centre) % W
        d = math.min(d, W - d) -- (the canvas wraps round, and so does the ribbon)
        if d <= reach then
          local fall = 1 - d / reach
          local density = fall * fall + gfx.hash(x // 4, y // 4, 42 + seed) * 0.32 + gfx.hash(x // 8, y // 8, 108 + seed) * 0.24
          if density > 0.96 then
            gfx.pixel(x, y, acc22); gfx.pixel(x + 1, y + 1, b28)
          elseif density > 0.72 then
            gfx.pixel(x, y, b26); gfx.pixel(x + 1, y, a18)
          elseif density > 0.56 then
            gfx.pixel(x, y, a16)
          end
        end
      end
    end
  end
  gfx.target()
end

-- the planet: the back of its ring, the sphere lit from the upper left (bands, and a crescent of shade stepping
-- down the sky's own colours), the front of its ring over it
local function paintPlanet()
  local p, r = planet, planet.r
  local cw, ch = math.ceil(52 * k) * 2 + 4, math.max(2 * r + 4, math.ceil(30 * k) * 2 + 4)
  planetImg = gfx.canvas(cw, ch)
  local cx, cy = cw // 2, ch // 2
  p.ox, p.oy = cx, cy
  local low, shade, dark = o.sky[4] or SKY[4], o.sky[3] or SKY[3], o.sky[2] or SKY[2]
  local rx, ry = 48 * k, 10 * k
  local function ringAt(a, s) -- a point of the ring (an ellipse, leaning), s along its radius
    local x, y = math.cos(a) * rx, math.sin(a) * ry
    return cx + (x * 0.92 - y * 0.38) * s, cy + (x * 0.38 + y * 0.92) * s
  end
  gfx.target(planetImg)
  local ringA, lowA, innerA = alpha(p.ring, 0.62), alpha(low, 0.62), alpha(p.inner, 0.38)
  for i = 0, 119 do
    local a = math.pi + i / 120 * math.pi
    local x, y = ringAt(a, 1)
    gfx.pixel(x, y, i % 3 == 0 and ringA or lowA)
    x, y = ringAt(a, 0.88)
    gfx.pixel(x, y, innerA)
  end
  for dy = -r, r do
    for dx = -r, r do
      if dx * dx + dy * dy <= r * r then
        local v = (-dx * 0.75 - dy * 0.45) / r + math.sin((dy + dx * 0.28) * 0.45 / k) * 0.14
        gfx.pixel(cx + dx, cy + dy, v > 0.72 and p.lit or v > 0.38 and p.mid or v > 0.02 and low or v > -0.35 and shade or dark)
      end
    end
  end
  local litA, ring8, shine45, low5 = alpha(p.lit, 0.8), alpha(p.ring, 0.8), alpha(p.shine, 0.45), alpha(low, 0.5)
  for i = 0, 129 do
    local a = i / 130 * math.pi
    local x, y = ringAt(a, 1)
    gfx.pixel(x, y, i % 4 == 0 and litA or ring8)
    x, y = ringAt(a, 0.9)
    gfx.pixel(x, y, shine45)
    x, y = ringAt(a, 0.8)
    gfx.pixel(x, y, low5)
  end
  gfx.target()
end

-- far debris: a few pixels of grain each, lit along the top and the left
local function paintRocks(n, cols)
  rocks = {}
  local edge, fill = cols and cols[1] or ROCK[1], cols and cols[2] or ROCK[2]
  local s = 303 + o.seed
  for i = 0, n - 1 do
    local w, h = 5 + math.floor(gfx.hash(i, 61, s) * 6), 4 + math.floor(gfx.hash(i, 71, s) * 5)
    local img = gfx.canvas(w, h)
    gfx.target(img)
    for dy = 0, h - 1 do
      for dx = 0, w - 1 do
        if gfx.hash(dx, dy, i * 19 + 7) > 0.25 then gfx.pixel(dx, dy, (dx == 0 or dy == 0) and edge or fill) end
      end
    end
    gfx.target()
    rocks[#rocks + 1] = { img = img, x = gfx.hash(i, 11, s) * W, y = 26 * k + gfx.hash(i, 29, s) * (H - 52 * k), speed = 11 + gfx.hash(i, 41, s) * 16, seed = i * 19 + 7 }
  end
end

local function placeStars(cols)
  stars = { {}, {}, {} }
  if not cols then return end
  local far, mid, near = cols.far or STARS.far, cols.mid or STARS.mid, cols.near or STARS.near
  local s = 91 + o.seed
  for i = 0, 85 do
    local h1, h2, h3 = gfx.hash(i, 17, s), gfx.hash(i, 53, s), gfx.hash(i, 89, s)
    local l = i < 44 and 1 or i < 72 and 2 or 3
    local c
    if l == 1 then c = h3 > 0.5 and far[1] or far[2] or far[1]
    elseif l == 2 then c = h3 > 0.7 and mid[1] or h3 > 0.35 and (mid[2] or mid[1]) or (mid[3] or mid[1])
    else c = h3 > 0.6 and near[1] or near[2] or near[1] end
    table.insert(stars[l], { x = h1 * W, y = math.floor(h2 * H), c = steps(c), phase = h3 * math.pi * 2, cross = l == 3 and h3 > 0.45 })
  end
end

function B.make(opts)
  opts = opts or {}
  W, H = game.width, game.height
  k = math.min(W / 384, H / 216)
  o = { seed = opts.seed or 0, sky = opts.sky or SKY, nebula = opts.nebula == nil and NEBULA or opts.nebula }
  B.speed = opts.speed or 1
  B.layer = opts.layer or -100
  deep = gfx.canvas(W, H)
  paintDeep()
  planet, planetImg = nil, nil
  if opts.planet ~= false then
    local p = opts.planet or {}
    planet = {
      x = (p.x or 0.69) * W, y = (p.y or 0.29) * H, r = math.floor((p.r or 26) * k + 0.5),
      lit = p.lit or PLANET.lit, mid = p.mid or (o.nebula and o.nebula[2]) or PLANET.mid, ring = p.ring or PLANET.ring,
      shine = p.shine or PLANET.shine, inner = p.inner or PLANET.inner, halo = p.halo or PLANET.halo,
    }
    paintPlanet()
  end
  paintRocks(opts.debris == false and 0 or (opts.debris or 9), opts.rock)
  placeStars(opts.stars ~= false and (opts.stars or STARS) or nil)
  clock, last = 0, nil
end

function B.tint(nebula, halo)
  if not deep then B.make() end
  o.nebula = nebula or NEBULA
  if planet and halo then planet.halo = halo end
  paintDeep()
end

local function drawStars(l, now, vx)
  local L = LAYERS[l]
  local drift, tw = clock * L.speed + vx * L.depth, now * L.rate
  for _, s in ipairs(stars[l]) do
    local x, t = math.floor((s.x - drift) % W), 0.55 + 0.45 * math.sin(tw + s.phase)
    if l == 1 then
      gfx.pixel(x, s.y, s.c[math.max(1, math.floor(t * 12 + 0.5))]) -- (a far star shows three quarters at most)
    elseif l == 2 then
      gfx.pixel(x, s.y, s.c[math.max(1, math.floor(t * 16 + 0.5))])
    else
      gfx.pixel(x, s.y, s.c[16])
      if s.cross and t > 0.7 then -- (a near star at its brightest: a cross of four)
        local c = s.c[9]
        gfx.pixel(x - 1, s.y, c); gfx.pixel(x + 1, s.y, c); gfx.pixel(x, s.y - 1, c); gfx.pixel(x, s.y + 1, c)
      end
    end
  end
  if l == 2 then -- (a mid star at the top of its twinkle flares: a little light added)
    gfx.blend("add")
    for _, s in ipairs(stars[2]) do
      if 0.55 + 0.45 * math.sin(tw + s.phase) > 0.88 then gfx.pixel(math.floor((s.x - drift) % W), s.y, s.c[6]) end
    end
    gfx.blend("normal")
  end
end

function B.draw()
  if not deep then B.make() end
  local now = game.time
  clock = clock + (last and math.max(0, now - last) or 0) * B.speed
  last = now
  local vx = view() - W / 2
  local wl, ww, wb, wt = gfx.layer(B.layer), gfx.world(false), gfx.blend("normal"), gfx.target()
  local ox = math.floor(clock * 3 + vx / 12) % W -- the sky and the nebula, twice where it wraps round
  gfx.draw(deep, -ox, 0)
  if ox > 0 then gfx.draw(deep, W - ox, 0) end
  drawStars(1, now, vx)
  if planet then
    local px = planet.x - math.sin(now * 0.08) * 3 * k - vx / 16
    gfx.glow((px - 6 * k) // 1, (planet.y - 4 * k) // 1, 38 * k, planet.halo, 0.24) -- (on a pixel, as the planet is)
    gfx.draw(planetImg, px - planet.ox, planet.y - planet.oy)
  end
  drawStars(2, now, vx)
  drawStars(3, now, vx)
  for _, r in ipairs(rocks) do
    local x = (r.x - clock * r.speed - vx * 0.6) % (W + 24) - 12
    gfx.draw(r.img, x, r.y + math.sin(now * 0.7 + r.seed) * 3)
  end
  gfx.layer(wl); gfx.world(ww); gfx.blend(wb); gfx.target(wt)
end

return B
