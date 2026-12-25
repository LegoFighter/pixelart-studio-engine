-- The avalanche close behind, played by the hands of the game's own first picture.
-- The mountains of art/alpine_backdrop.lua for a picture of 480 x 270, by the same numbers. Each layer is painted once,
-- as long as the camera goes (from `from` to `to`), and drawn at its own share of the camera.
-- A screen of the game lies OY rows further down here.
local SKIES = {
  { "skyDeep", "skyCobalt", "skyAzure", "skyIce", "skyMist" },
  { gfx.mix("skyDeep", "pineDeep", 0.14), "skyCobalt", "skyAzure", "iceBright", "skyMist" },
  { "slateDeep", "skyDeep", "skyAlpen", "skyIce", "sunGlow" },
  { "skyDeep", "skyCobalt", "skyAzure", "sunGlow", "snowCream" },
}
local function round(v) return math.floor(v + 0.5) end
local LEFT, TOP = -80, -45 -- the picture's upper left corner
local function mountains(peak, from, to, OY, W, sun)
  W = W or 480
  local T = OY - TOP
  local function layer(share, paint)
    local a, b = from * share // 1 + LEFT, to * share // 1 + LEFT + 2 + W
    local img = gfx.canvas((b - a) // 1, 270)
    gfx.target(img) paint(a, b) gfx.target()
    return function(cam) gfx.draw(img, a - round(cam * share), TOP) end
  end
  local function column(x, y0, y1, c) if y1 > y0 then gfx.rect(x, y0 + T, 1, y1 - y0, c) end end
  local sky = gfx.canvas(W, 270)
  gfx.target(sky)
  gfx.clear(SKIES[peak + 1][1])
  gfx.gradient(0, T, W, 216, SKIES[peak + 1])
  gfx.target()
  -- one apex in every 68 pixels, shaded left of it, sunlit right of it
  local far = layer(0.09, function(a, b) for wx = a, b - 1 do
    local seg = wx // 68
    local on = wx - seg * 68
    local h0, h1 = 42 + math.floor(gfx.hash(seg, 1, peak + 3) * 46), 42 + math.floor(gfx.hash(seg + 1, 1, peak + 3) * 46)
    local apex_x = 24 + math.floor(gfx.hash(seg, 2, peak + 7) * 20)
    local apex_h = math.max(h0, h1) + 22 + math.floor(gfx.hash(seg, 3, peak + 11) * 26)
    local lit = on >= apex_x
    local height = lit and apex_h + (h1 - apex_h) * ((on - apex_x) / math.max(1, 68 - apex_x)) or h0 + (apex_h - h0) * (on / math.max(1, apex_x))
    local top, snow = math.floor(160 - height), 16 + math.floor(math.sin(wx * 0.14) * 4)
    column(wx - a, top, top + 2, lit and "snowPure" or "snowLight")
    column(wx - a, top + 2, top + snow, lit and "snowCream" or "snowShade")
    column(wx - a, top + snow, top + snow + 8, lit and "snowLight" or "snowDeep")
    column(wx - a, top + snow + 8, 270, lit and "slateLight" or "slateMid")
  end end)
  local hills = layer(0.2, function(a, b) for wx = a, b - 1 do
    local top = 178 - math.floor(18 + math.sin(wx * 0.018 + peak) * 14 + math.cos(wx * 0.041) * 7 + math.sin(wx * 0.089) * 3)
    column(wx - a, top, top + 3, "snowCream")
    column(wx - a, top + 3, top + 9, "snowLight")
    column(wx - a, top + 9, top + 19, "snowShade")
    column(wx - a, top + 19, 270, "slateMid")
  end end)
  local pines = layer(0.42, function(a, b) for i = a // 13 - 1, b // 13 + 1 do
    local sx, h = i * 13 - a, 16 + math.floor(gfx.hash(i, 9, peak + 5) * 18)
    local base, half = 204 - math.floor(math.sin(i * 0.45 + peak) * 9) + T, 4 + math.floor(h * 0.24)
    for row = 0, h - 1 do
      local t = row / h * 3.5
      local tier = math.floor(t)
      local span, y = math.max(1, round((tier * 0.24 + (t - tier) * 0.45) * half)), base - h + row
      gfx.rect(sx - span, y, span, 1, "pineDeep") gfx.pixel(sx, y, "pineMid") gfx.rect(sx + 1, y, span, 1, "pineLight")
      if row < 3 then gfx.rect(sx - 1, y, 3, 1, "snowLight") end
    end
    gfx.rect(sx - 6, base, 13, 270, "pineDeep")
  end end)
  return function(cam, time, storm)
    gfx.draw(sky, LEFT, TOP)
    local sx, sy = (sun or 262) - math.fmod(cam * 0.012, 36), 40 + OY
    gfx.glow(sx, sy, 34, "sunGlow", 0.34) gfx.circle(sx, sy, 10, "sunGlow") gfx.circle(sx - 1, sy - 1, 7, "snowPure")
    for i = 0, 5 do
      local cx, cy, cw = (i * 92 + 28 - cam * 0.045) % (W + 76) // 1 - 38 + LEFT, 28 + i % 3 * 16 + OY, 26 + i % 3 * 12
      gfx.rect(cx, cy + 2, cw, 3, "skyMist") gfx.rect(cx + 4, cy, cw - 8, 3, "snowCream") gfx.rect(cx + 8, cy - 1, math.max(6, cw - 18), 2, "snowPure")
    end
    far(cam) hills(cam) pines(cam)
    storm = storm or 0
    for i = 0, 38 + round(storm * 42) do
      local x = (gfx.hash(i, 1, 77) * W + time * (16 + storm * 68) - cam * 0.55) % W + LEFT
      local y = (gfx.hash(i, 2, 77) * 270 + time * (12 + gfx.hash(i, 3, 77) * 20)) % 270 + TOP
      gfx.pixel(round(x), round(y), i % 4 == 0 and "snowPure" or "skyMist")
    end
  end
end
local rules, exact = require("rules"), require("exact")
local pylon, loaded_cable, ridge, gondola = require("art.pylon"), require("art.loaded_cable"), require("art.ridge"), require("art.gondola")
local otter, skier, bell, icicle, chalet, snowball = require("art.otter"), require("art.skier"), require("art.bell"), require("art.icicle"), require("art.chalet"), require("art.snowball")
local DT, NOTHING = 1 / 60, {}

-- The drawings leave out what lies beside the game's own screen, and this picture is wider and a little longer than that:
-- what stands in it is drawn 80 pixels further in and 9 higher, and the camera takes both back. (Not on a canvas: NEAR.)
local NEAR = false
local function put(x, draw)
  if NEAR or x > 320 then draw(x, 0) return end
  gfx.world(true) draw(x + 80, -9) gfx.world(false)
end
-- Everything that stands and moves in the world, from the back to the front, as world.lua draws it; a cabin goes without its letter.
local function scene(st, cam, OY)
  camera.x, camera.y = 240, 81
  local o, time = st.otter, st.time
  for _, s in ipairs(st.spans) do if s.x1 - cam > -140 and s.x0 - cam < 460 then
    for _, p in ipairs { { s.x0, s.top0, 1 }, { s.mid_x, s.mid_top, 1.35, true }, { s.x1, s.top1, 1 } } do
      put(p[1] - cam, function(x, y) pylon(x, p[2] + OY + y, s.pulley * p[3], p[4] or false, s.balance) end)
    end
    local works = math.abs(s.balance_vel) > 0.45 or o.span == s.id
    local function rope(x0, y0, g, x1, y1)
      put(x0 - cam, function(x, y)
        y = y + OY
        loaded_cable(x, y0 - 2 + y, x + g.x - x0, g.cable_y + y, x + x1 - x0, y1 - 2 + y, works)
      end)
      gfx.line(round(x0 - cam), y0 + 5 + OY, round(x1 - cam), y1 + 5 + OY, "slateMid")
    end
    rope(s.x0, s.top0, s.a, s.mid_x, s.mid_top)
    rope(s.mid_x, s.mid_top, s.b, s.x1, s.top1)
  end end
  for _, r in ipairs(st.ridges) do put(r.x - cam, function(x, y) ridge(x, r.y + OY + y, r.w, r.deck, r.seed) end) end
  put(st.chalet_x - cam, function(x, y) chalet(x, st.chalet_y + OY + y, time, st.peak_saved) end)
  for _, i in ipairs(st.icicles) do if not i.shattered then
    local x = round(i.x - cam)
    gfx.rect(x - 6, i.y - 3 + OY, 12, 3, "slateMid") gfx.rect(x - 6, i.y - 3 + OY, 12, 1, "snowPure")
    icicle(x - 5, i.y + OY)
    if st.aim_icicle == i.id then gfx.ring(x, i.y + 7 + OY, 8, "iceBright", { dash = 2, phase = time * 12 // 1 }) end
  end end
  for _, b in ipairs(st.bells) do if not b.collected then
    local x, y = round(b.x - cam), b.y + round(exact.sin(time * 5 + b.bob) * 2) + OY
    gfx.glow(x, y, 9, "goldBright", 0.25)
    bell(x - 4, y - 4)
  end end
  for _, k in ipairs(st.skiers) do if not k.rescued then
    local x, y = round(k.x - cam), k.y - 24 + round(exact.sin(time * 6 + k.bob) * 2) + OY
    skier(x - 6, k.y - 15 + OY, (time * 5.5 + k.bob) // 1 % 2 == 0 and "a" or "b")
    gfx.rect(x - 2, y, 5, 1, "tealBright") gfx.rect(x - 1, y + 1, 3, 1, "tealBright") gfx.pixel(x, y + 2, "snowPure")
  end end
  for _, g in ipairs(st.gondolas) do
    put(g.x - cam, function(x, y) gondola(x, g.y + OY + y, g.cable_y + OY + y, g.snow, g.sway, g.hit_flash, st.aim_gondola == g.id, st.grapple_gondola == g.id, 0, "") end)
  end
  if o.mode == "swing" and o.gondola then
    local g = st.gondola_by_id[o.gondola]
    local ax, ay, x, y = round(g.x - cam + exact.sin(g.sway) * 4), round(g.y + 8) + OY, round(o.x - cam), round(o.y - 5) + OY
    gfx.line(ax, ay + 1, x, y + 1, "ink") gfx.line(ax, ay, x, y, "goldBright") gfx.circle(ax, ay, 2, "goldPale")
  end
  local pose = o.throw_anim > 0 and "throw" or (o.mode == "swing" or o.mode == "cable") and "clamp" or o.mode == "air" and "jump" or "run"
  local scarf = {}
  for i, p in ipairs(o.scarf) do scarf[i] = { x = p.x, y = p.y + OY } end
  otter(o.x - cam, o.y + OY, o.facing, pose, o.run_cycle // 1, scarf, cam, false, st.carried)
  for _, b in ipairs(st.snowballs) do snowball(round(b.x - cam - 3), round(b.y - 3) + OY) end
  for _, p in ipairs(st.juice.particles) do
    local size = p.life / p.max_life < 0.35 and 1 or p.size
    gfx.rect(round(p.x - cam) - size // 2, round(p.y) - size // 2 + OY, size, size, p.colour)
  end
end
-- the hands of the game's own preview: which key is held from which step to which
local function hands(keys, n)
  local inp = { right = true }
  for i = 1, #keys, 3 do
    local k, from, to = keys[i], keys[i + 1], keys[i + 2]
    if n >= from and n < to then
      if k == "jump" then inp.jump_pressed, inp.jump_held = inp.jump_pressed or n == from, true
      elseif k == "throw" then inp.throw_pressed = n == from
      else inp[k] = true end
    end
  end
  return inp
end
local avalanche = require("art.avalanche")
local OY = -20
local KEYS = { "throw", 2, 3, "throw", 20, 21, "jump", 31, 37, "jump", 54, 55, "jump", 80, 86, "jump", 101, 102, "jump", 108, 114,
  "throw", 155, 156, "jump", 173, 179, "jump", 214, 215, "jump", 261, 267, "jump", 305, 306, "jump", 323, 329, "jump", 345, 346 }
local st, back, wall, n, cam = nil, nil, nil, 0, 0

local function start()
  rules.start_run(st, 1)
  n, cam = 0, st.otter.x - 130
end
function init()
  st = rules.new({ seed = 2026, peak = 1 })
  back = mountains(0, -100, 700, OY)
  wall = gfx.canvas(384, 216)
  start()
end
function update()
  if n == 370 then start() end
  -- (as near as it comes without catching the otter)
  st.avalanche_x, st.avalanche_warn = math.max(st.avalanche_x, st.otter.x - 78), 9
  rules.step(st, DT, hands(KEYS, n))
  n = n + 1
  cam = cam + (st.otter.x - 130 - cam) * 0.12
end
function draw()
  local x = round(cam)
  back(x, st.time, 0.65)
  scene(st, x, OY)
  gfx.target(wall)
  gfx.clear("#00000000")
  avalanche(round(st.avalanche_x) - x + 80, st.time)
  gfx.target()
  -- (it is as high as the game's screen, and a tall picture is higher: three of them, one over the other)
  for y = 9, -63, -36 do gfx.draw(wall, -80, y) end
end
