-- What the colours are for: each thing of the game stands over its own.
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
local TOP_Y = 98
local ROWS = {
  { 24, "pineDeep", "pineMid", "pineLight", "pineTip" },
  { 62, "redDark", "redMid", "redBright", "redHot" },
  { 100, "furDark", "furMid", "furLight", "furBelly" },
  { 134, "tealDark", "tealBright", "amberBright" },
  { 166, "goldDeep", "goldMid", "goldBright", "goldPale" },
  { 196, "iceDeep", "iceCyan", "iceBright" },
  { 226, "snowDeep", "snowShade", "snowLight", "snowPure" },
  { 274, "woodDark", "woodMid", "woodLight" },
}
local back

function init() back = mountains(0, 700, 700, -34) end
function draw()
  local time = game.time
  camera.x, camera.y = 240, 81
  back(700, time)
  gfx.world(true)
  ridge(-10, TOP_Y - 9, 100, false, 7)
  ridge(90, TOP_Y - 9, 420, false, 11)
  gfx.world(false)
  local bob = round(exact.sin(time * 2.2) * 2)
  loaded_cable(-80, 40, 62, 58 + bob, 420, 28, false)
  gondola(62, 74 + bob, 58 + bob, 0, exact.sin(time * 1.4) * 0.15, 0, false, false, 0, "")
  local scarf = {}
  for n = 1, 9 do scarf[n] = { x = 98 - n * 2.6, y = TOP_Y - 9 + exact.sin(time * 9 - n * 0.8) * n * 0.35 } end
  otter(100, TOP_Y - 6, 1, "run", 0, scarf, 0, false, 0)
  skier(128, TOP_Y - 15, time * 5.5 // 1 % 2 == 0 and "a" or "b")
  gfx.glow(166, 80 + bob, 9, "goldBright", 0.25)
  bell(162, 76 + bob)
  gfx.rect(190, 71, 12, 3, "slateMid") gfx.rect(190, 71, 12, 1, "snowPure")
  icicle(191, 74)
  snowball(223, 78 - bob)
  chalet(248, TOP_Y, time, 0)
  for _, r in ipairs(ROWS) do
    for i = 2, #r do
      gfx.rect(r[1] - 9, TOP_Y + 5 + i * 10, 18, 11, "ink")
      gfx.rect(r[1] - 8, TOP_Y + 6 + i * 10, 16, 9, r[i])
    end
  end
end
