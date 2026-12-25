-- recipes.hud: the game's own screen as Glass Parry draws it (one of our own pixel games): dark panels a little see-through with
-- a 1 px border and a light line under their top, bars with a dark back and a bright line along their fill, shards or
-- hearts for lives, a score with its shadow and the best under it, the boss's bar with its name, its phases or parts
-- and a trail where the last hits took it, and a banner across the screen for a phase, a wave or a warning. All of it
-- in screen pixels over everything, wherever the game's pen stands. Its colours are the game's palette's when the
-- palette names them (hudBg, hudBorder, hudHi, hudDim, hudText, hudShadow, hudGold), else Glass Parry's: hud.bg,
-- hud.border, hud.hi, hud.dim, hud.bright, hud.shadow and hud.gold hold them.
--
--   local hud = require("recipes.hud")
--   function draw()
--     hud.lives(4, 4, lives, 4)                                  -- shards at the top left; { kind = "heart" }
--     hud.boss("CRIMSON CRUISER", hp / most, { marks = { 0.66, 0.33 }, tag = "P2" })
--     hud.score(score, best)                                     -- at the bottom right, six digits
--     hud.draw()                                                 -- the banner while one shows: last
--   end
--   hud.banner("PHASE 2", { sub = "SHIELDS UP", colour = "#ffd452" })   -- anywhere: it shows for 1.6 s
--
-- hud.panel(x, y, w, h, border, light)       the panel (light = false: no light line)
-- hud.bar(x, y, w, h, frac, colour, opts)     opts {back (false: none), shine, marks = {0.66, 0.33}, mark}
-- hud.meter(x, y, w, label, frac, colour)     a small word over a bar (heat, a charge, a dash)
-- hud.lives(x, y, n, most, opts)              opts {kind = "shard" | "heart", panel = true, w, h (a larger panel, with
--                                             room for a meter beside them)}; returns the panel's width
-- hud.score(score, best, opts)                opts {x, y, w, digits = 6, label = "SCORE"}; best may be nil
-- hud.text(x, y, text, colour, opts)          gfx.text with the HUD's shadow (opts as gfx.text's)
-- hud.boss(name, frac, opts)                  opts {tag, tagColour, marks, parts = {fracs}, colour, shine, y, w}
-- hud.banner(text, opts)                      opts {sub, colour, secs = 1.6, size = 2, y}; hud.draw() shows it
local ease = require("recipes.tween").ease

local H = {}

local function pal(name, d) return palette[name] or d end
H.bg = pal("hudBg", "#0d0c24")
H.border = pal("hudBorder", "#3a3673")
H.hi = pal("hudHi", "#6d68ba")
H.dim = pal("hudDim", "#6f6c9c")
H.bright = pal("hudText", "#f4feff")
H.shadow = pal("hudShadow", "#14091a")
H.gold = pal("hudGold", "#ffd452")

local function clamp01(v) return math.max(0, math.min(1, v or 0)) end

-- (everything here is the HUD: screen pixels on the top layer, normal blending, the pen put back after)
local function onScreen(f, ...)
  local wl, ww, wb = gfx.layer(), gfx.world(false), gfx.blend("normal")
  local a, b = f(...)
  gfx.layer(wl); gfx.world(ww); gfx.blend(wb)
  return a, b
end

function H.panel(x, y, w, h, border, light)
  onScreen(gfx.panel, x, y, w, h, H.bg .. "dc", border or H.border, light == nil and H.hi or light)
end

local function bar(x, y, w, h, frac, colour, opts)
  opts = opts or {}
  h = h or 5
  if opts.back ~= false then gfx.rect(x, y, w, h, opts.back or H.shadow) end
  local fw = math.floor((w - 2) * clamp01(frac) + 0.5)
  if fw > 0 then
    gfx.rect(x + 1, y + 1, fw, math.max(1, h - 2), colour or H.gold)
    if h > 3 then gfx.rect(x + 1, y + 1, fw, 1, opts.shine or H.bright) end
  end
  for _, m in ipairs(opts.marks or {}) do
    gfx.rect(x + 1 + math.floor((w - 2) * m), y - 1, 1, h + 2, opts.mark or H.hi)
  end
end

function H.bar(x, y, w, h, frac, colour, opts) onScreen(bar, x, y, w, h, frac, colour, opts) end

function H.meter(x, y, w, label, frac, colour)
  onScreen(function()
    gfx.text(x, y, label, colour or H.gold, { font = "tiny" })
    bar(x, y + 7, w, 5, frac, colour)
  end)
end

function H.text(x, y, text, colour, opts)
  local o = { shadow = H.shadow }
  if type(opts) == "number" then o.size = opts
  elseif type(opts) == "table" then for k, v in pairs(opts) do o[k] = v end end
  return onScreen(gfx.text, x, y, text, colour or H.bright, o)
end

-- Glass Parry's hull shards (7 × 9) and a heart (7 × 7), full and spent
local SHARD = { "...w...", "..pwp..", ".pcwcp.", "pccwccp", "pccbccp", ".pcbcp.", "..pbp..", "..dbd..", "...d..." }
local SHARD_OUT = { "...o...", "..olo..", ".ol.lo.", "ol...lo", "ok...ko", ".ok.ko.", "..oko..", "..oko..", "...k..." }
local HEART = { ".hh.hh.", "hwhhhhh", "hhhhhhh", "hhhhhhd", ".hhhhd.", "..hhd..", "...d..." }
local HEART_OUT = { ".oo.oo.", "ol.o.lo", "o.....o", "o.....o", ".o...o.", "..o.o..", "...o..." }
local ICONS = {
  shard = { SHARD, SHARD_OUT, { w = "#f4feff", p = "#dff8ff", c = "#6ce8ff", b = "#2d86c4", d = "#163e73", o = "#2b1429", l = "#4c2247", k = "#14091a" }, 9 },
  heart = { HEART, HEART_OUT, { h = "#e83b59", w = "#ffb8c6", d = "#8c1d40", o = "#4c2247", l = "#713b6c" }, 7 },
}

function H.lives(x, y, n, most, opts)
  opts = opts or {}
  local icon = ICONS[opts.kind or "shard"] or ICONS.shard
  local cols = opts.colours or icon[3]
  local w, h = opts.w or most * 9 + 6, opts.h or icon[4] + 6
  if opts.panel ~= false then H.panel(x, y, w, h) end
  local full, spent = gfx.art(icon[1], cols), gfx.art(icon[2], cols)
  onScreen(function()
    local top = y + (h - icon[4]) // 2
    for i = 1, most do gfx.draw(i <= n and full or spent, x + 4 + (i - 1) * 9, top) end
  end)
  return w
end

function H.score(score, best, opts)
  opts = opts or {}
  local digits = opts.digits or 6
  local fmt = "%0" .. digits .. "d"
  local w, h = opts.w or math.max(84, digits * 6 + 44), best and 22 or 14
  local x, y = opts.x or game.width - w - 4, opts.y or game.height - h - 4
  H.panel(x, y, w, h)
  onScreen(function()
    gfx.text(x + 5, y + 4, opts.label or "SCORE", H.dim, { font = "tiny" })
    gfx.text(x + w - 5, y + 3, string.format(fmt, math.floor(score or 0)), H.bright, { align = "right", shadow = H.shadow })
    if best then
      gfx.text(x + 5, y + 13, "BEST", H.dim, { font = "tiny" })
      gfx.text(x + w - 5, y + 13, string.format(fmt, math.floor(best)), H.gold, { align = "right", font = "tiny" })
    end
  end)
end

-- the boss bar: a trail of light shows where the last hits took it and runs down after them
local trail, trailName, trailAt, trailHold = 1, nil, nil, 0

function H.boss(name, frac, opts)
  opts = opts or {}
  frac = clamp01(frac)
  local W = game.width
  local w = opts.w or math.floor(W * 0.47)
  local x, y = math.floor((W - w) / 2), opts.y or 4
  local now = game.time
  if trailName ~= name or frac >= trail then
    trail, trailHold = frac, 0
  else
    local dt = trailAt and math.max(0, now - trailAt) or 0
    trailHold = trailHold + dt
    if trailHold > 0.35 then trail = math.max(frac, trail - dt * 0.6) end
  end
  if frac >= trail then trailHold = 0 end
  trailName, trailAt = name, now
  H.panel(x, y, w, 22)
  onScreen(function()
    gfx.text(x + 5, y + 3, name, H.bright, { font = "tiny" })
    if opts.tag then gfx.text(x + w - 5, y + 3, opts.tag, opts.tagColour or H.dim, { font = "tiny", align = "right" }) end
    local colour, shine = opts.colour or "#e83b59", opts.shine or "#ff9c66"
    local bx, by, bw = x + 5, y + 10, w - 10
    if opts.parts then
      -- a block for each part, then the core in gold (Glass Parry's segmented bar)
      local n, coreW = #opts.parts, math.floor(bw * 0.3)
      local slot = math.floor((bw - coreW - 4 - (n - 1) * 2) / math.max(1, n))
      for i, f in ipairs(opts.parts) do
        local px = bx + (i - 1) * (slot + 2)
        if f > 0 then bar(px, by, slot, 6, f, colour, { shine = shine }) else gfx.rect(px, by, slot, 6, H.shadow); gfx.pixel(px + slot // 2, by + 3, H.border) end
      end
      bar(bx + bw - coreW, by, coreW, 6, frac, H.gold)
    else
      gfx.rect(bx, by, bw, 6, H.shadow)
      local tw = math.floor((bw - 2) * trail + 0.5)
      if tw > 0 then gfx.rect(bx + 1, by + 1, tw, 4, H.bright .. "b0") end
      bar(bx, by, bw, 6, frac, colour, { shine = shine, marks = opts.marks, back = false })
    end
  end)
end

local banner

function H.banner(text, opts)
  opts = opts or {}
  banner = {
    text = text, sub = opts.sub, colour = opts.colour or H.gold, secs = opts.secs or 1.6, size = opts.size or 2,
    y = opts.y or math.floor(game.height * 0.3), at = game.time,
  }
end

function H.draw()
  if not banner then return end
  local b = banner
  local t = game.time - b.at
  if t >= b.secs then banner = nil; return end
  -- (the band opens with a little overshoot, holds, and closes; the words come once it is open: pixel text does not
  -- squash, and blink in the last half second)
  local open = ease.outBack(math.min(1, t / 0.2)) * (1 - ease.inCubic(math.max(0, (t - b.secs + 0.22) / 0.22)))
  local full = 7 * b.size + (b.sub and 12 or 0) + 12
  local h = math.floor(full * open + 0.5)
  if h < 2 then return end
  onScreen(function()
    local W = game.width
    local y = math.floor(b.y + full / 2 - h / 2)
    gfx.rect(0, y, W, h, H.bg .. "e0")
    gfx.rect(0, y, W, 1, b.colour)
    gfx.rect(0, y + h - 1, W, 1, b.colour)
    local blink = t < b.secs - 0.5 or math.floor(game.time * 10) % 2 == 0
    if open > 0.9 and blink then
      gfx.text(W // 2, b.y + 6, b.text, b.colour, { size = b.size, align = "center", shadow = H.shadow })
      if b.sub then gfx.text(W // 2, b.y + 6 + 7 * b.size + 5, b.sub, H.bright, { align = "center", shadow = H.shadow }) end
    end
  end)
end

function H.clear() banner = nil end

return H
