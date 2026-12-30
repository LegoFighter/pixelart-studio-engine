-- pixelcore: the small engine our own pixel games were written on, as one library. A surface of 384 x 216 pixels and
-- plain calls that draw into it, colours as lists of numbers, noise that is the same every time, juice, sixteen
-- sounds, the best score, and a shell that reads the player's hands and calls the game sixty times a second.
--
--   local pc = require("pixelcore")
--   pc.shell{ slug = "my-game", title = "My Game", controls = {}, onStep = step, onDraw = draw }
--
-- docs/lua.md says what is in it ("pixelcore"). The drawing and the numbers are the engine's own, in Rust.
local native = ...
local floor, max, min = math.floor, math.max, math.min

local M = {}

M.SCREEN_W = 384
M.SCREEN_H = 216

-- the length of one step, in seconds
M.STEP = 1 / 60

for _, name in ipairs({ "sin", "cos", "tan", "asin", "acos", "atan2", "exp", "log", "pow", "hypot", "round", "int",
  "shl", "shr", "imul", "fround", "fixed", "hash2d", "sums", "makeRng" }) do
  M[name] = native[name]
end

-- Calls f(i) for every whole number from `first` to `last`, as a `for` loop does, only many times as fast: the turns are
-- worked out side by side. Made for a picture that is worked out dot by dot, a row at a time:
--
--   for y = y0, y1 do
--     pc.all(x0, x1, function(x)
--       if hash2d(x, y) > 0.8 then return end
--       s:px(x, y, (x + y) % 2 == 0 and light or dark)
--     end)
--   end
--
-- The turns must not build on each other: none reads what another wrote, and each draws dots of its own. It may use
-- numbers, colours, lists and functions like any other (what it does not know side by side, it does one by one).
-- `step` is that of the loop, 1 if it is not given.
function M.all(first, last, f, step)
  if native.all(first, last, f, step) then return end
  for i = first, last, step or 1 do f(i) end
end

-- ---- colours: a colour is a list { red, green, blue, alpha }, each 0 to 255

-- A colour from "#rrggbb", "#rgb" or "#rrggbbaa"; `alpha` for the ones that do not say it.
function M.hex(code, alpha)
  local s = code:gsub("^#", "")
  if #s == 3 then s = s:gsub(".", "%0%0") end
  local function part(i) return tonumber(s:sub(i, i + 1), 16) end
  return { part(1), part(3), part(5), #s == 8 and part(7) or alpha or 255 }
end

-- A table of names and hex codes as a table of names and colours.
function M.makePalette(spec)
  local out = {}
  for name, code in pairs(spec) do out[name] = M.hex(code) end
  return out
end

-- The colour on the way from a to b: t = 0 is a, t = 1 is b.
function M.mixColor(a, b, t)
  local k, round = max(0, min(1, t)), native.round
  return {
    round(a[1] + (b[1] - a[1]) * k), round(a[2] + (b[2] - a[2]) * k),
    round(a[3] + (b[3] - a[3]) * k), round(a[4] + (b[4] - a[4]) * k),
  }
end

-- ---- the surface: a picture one draws into; it stays as it is until something is drawn over it

local Surface = native.surface
Surface.__index = Surface

-- A new surface. The shell makes the one of the screen; a game makes its own for what it draws once and shows often.
function M.surface(width, height)
  width, height = width or M.SCREEN_W, height or M.SCREEN_H
  local data = native.bytes(width, height)
  return setmetatable({ data, data = data, width = width, height = height, ox = 0, oy = 0 }, Surface)
end

-- A copy of all its bytes (red, green, blue, alpha of every pixel); surface.data:set(copy) puts them back.
function Surface:cloneData() return native.copy(self[1]) end

-- The surface as an image of `gfx`, as it is now: gfx.draw(surface:image(), x, y).
function Surface:image()
  self.shown = native.image(self[1], self.shown)
  return self.shown
end

-- So many bytes, all 0, or a copy of others.
function M.bytes(n) return type(n) == "number" and native.bytes(n) or native.copy(n) end

-- ---- juice: what makes a hit felt

local Juice = {}
Juice.__index = Juice
M.Juice = Juice

function Juice.new()
  return setmetatable({ trauma = 0, hitstop = 0, shakeX = 0, shakeY = 0, particles = {}, popups = {}, tick = 0 }, Juice)
end

-- More shake, up to 1; it wears off by itself.
function Juice:shake(amount) self.trauma = min(1, self.trauma + amount) end

-- The game stands still for so many steps (the sparks fly on).
function Juice:freeze(frames) self.hitstop = max(self.hitstop, native.round(frames)) end

-- `count` sparks from one point, round a circle or over `spread` round `angle`. The same burst always looks the same.
-- opts: speed = 48, gravity = 70, life = 0.45, size = 2, spread = a whole circle, angle = 0
function Juice:burst(x, y, count, color, opts)
  opts = opts or {}
  local speed, gravity, life, size = opts.speed or 48, opts.gravity or 70, opts.life or 0.45, opts.size or 2
  local spread, base = opts.spread or math.pi * 2, opts.angle or 0
  local ps = self.particles
  for i = 0, count - 1 do
    local frac = count > 1 and i / count or 0.5
    local a = base - spread / 2 + frac * spread + ((i * 37) % 11) * 0.04
    local sp = speed * (0.45 + ((i * 53) % 13) / 16)
    ps[#ps + 1] = {
      x = x, y = y, vx = native.cos(a) * sp, vy = native.sin(a) * sp,
      life = life * (0.65 + ((i * 29) % 10) / 18), maxLife = life, size = size, color = color, gravity = gravity,
    }
  end
  M.splice(ps, 0, max(0, #ps - 260))
end

-- A word or a number that rises from a point and fades.
function Juice:popup(x, y, text, color)
  local pops = self.popups
  pops[#pops + 1] = { x = x, y = y, vy = -22, life = 0.85, text = text, color = color }
  if #pops > 24 then table.remove(pops, 1) end
end

-- One step of it all. True while the game is to stand still.
function Juice:step(dt)
  self.tick = self.tick + 1
  if self.trauma > 0 then
    self.trauma = max(0, self.trauma - dt * 2.4)
    local amp = self.trauma * self.trauma * 5
    self.shakeX = native.round(native.sin(self.tick * 2.7) * amp)
    self.shakeY = native.round(native.cos(self.tick * 3.3) * amp)
  else
    self.shakeX, self.shakeY = 0, 0
  end
  local ps = self.particles
  for i = #ps, 1, -1 do
    local p = ps[i]
    p.life = p.life - dt
    if p.life <= 0 then
      table.remove(ps, i)
    else
      p.vy = p.vy + p.gravity * dt
      p.x = p.x + p.vx * dt
      p.y = p.y + p.vy * dt
    end
  end
  local pops = self.popups
  for i = #pops, 1, -1 do
    local pop = pops[i]
    pop.life = pop.life - dt
    if pop.life <= 0 then table.remove(pops, i) else pop.y = pop.y + pop.vy * dt end
  end
  if self.hitstop > 0 then
    self.hitstop = self.hitstop - 1
    return true
  end
  return false
end

local SHADOW = { 8, 10, 18, 220 }

function Juice:draw(s)
  local round = native.round
  for _, p in ipairs(self.particles) do
    local size = max(0, p.life / p.maxLife) < 0.35 and 1 or p.size
    if size <= 1 then
      s:px(p.x, p.y, p.color)
    else
      s:rect(p.x - floor(size / 2), p.y - floor(size / 2), size, size, p.color)
    end
  end
  for _, pop in ipairs(self.popups) do
    s:drawTiny(pop.text, round(pop.x) + 1, round(pop.y) + 1, SHADOW, "center")
    s:drawTiny(pop.text, round(pop.x), round(pop.y), pop.color, "center")
  end
end

function Juice:clear()
  self.trauma, self.hitstop, self.shakeX, self.shakeY = 0, 0, 0, 0
  M.clear(self.particles)
  M.clear(self.popups)
end

-- ---- sound: tones and noise bursts of one voice each, and sixteen made ones

local Audio = {}
Audio.__index = Audio

-- A tone of one voice. wave: "sine", "triangle", "square", "sawtooth"; it slides to `slideTo` where that is given.
function Audio:tone(freq, dur, wave, gain, slideTo, delay)
  if self.muted then return end
  local to = slideTo and slideTo > 20 and slideTo or nil
  sound.synth({ { wave = wave or "triangle", freq = max(40, freq), to = to, dur = dur, vol = gain or 0.09, delay = delay or 0 } })
end

-- A burst of noise round the frequency `filterFreq`.
function Audio:noise(dur, gain, filterFreq, delay)
  if self.muted then return end
  sound.synth({ { wave = "noise", dur = dur, vol = gain or 0.06, filter = filterFreq or 1200, delay = delay or 0 } })
end

-- The sixteen as these games have always had them, each a list of voices for sound.define. (Those the Engine itself plays by
-- these names are softer since 2026-12-28.) The shell brings them along, but for a name the game defines itself.
local C5, E5, G5, C6 = 523.25, 659.25, 783.99, 1046.5
local function row(wave, notes, vol, every)
  local out = {}
  for i, f in ipairs(notes) do out[i] = { wave = wave, freq = f, dur = 0.18, vol = vol, delay = (i - 1) * every } end
  return out
end
M.SOUNDS = {
  jump = { { wave = "square", freq = 240, to = 560, dur = 0.13, vol = 0.05 } },
  land = {
    { wave = "noise", dur = 0.05, vol = 0.05, filter = 420 },
    { wave = "triangle", freq = 110, to = 65, dur = 0.06, vol = 0.07 },
  },
  shoot = { { wave = "square", freq = 580, to = 220, dur = 0.08, vol = 0.045 } },
  hit = {
    { wave = "noise", dur = 0.09, vol = 0.08, filter = 700 },
    { wave = "sawtooth", freq = 170, to = 60, dur = 0.11, vol = 0.06 },
  },
  parry = {
    { wave = "triangle", freq = 720, to = 1340, dur = 0.11, vol = 0.09 },
    { wave = "sine", freq = 1080, to = 1620, dur = 0.15, vol = 0.07, delay = 0.02 },
  },
  pickup = {
    { wave = "triangle", freq = 520, to = 780, dur = 0.07, vol = 0.075 },
    { wave = "triangle", freq = 780, to = 1040, dur = 0.1, vol = 0.075, delay = 0.055 },
  },
  chime = {
    { wave = "sine", freq = C5, dur = 0.34, vol = 0.085 },
    { wave = "triangle", freq = C6, dur = 0.22, vol = 0.035, delay = 0.01 },
  },
  powerup = {
    { wave = "triangle", freq = 330, to = 440, dur = 0.08, vol = 0.07 },
    { wave = "triangle", freq = 440, to = 660, dur = 0.09, vol = 0.07, delay = 0.07 },
    { wave = "triangle", freq = 660, to = 880, dur = 0.16, vol = 0.08, delay = 0.14 },
  },
  click = { { wave = "triangle", freq = 420, to = 320, dur = 0.035, vol = 0.06 } },
  step = { { wave = "noise", dur = 0.025, vol = 0.03, filter = 900 } },
  splash = {
    { wave = "noise", dur = 0.16, vol = 0.07, filter = 1600 },
    { wave = "sine", freq = 300, to = 150, dur = 0.12, vol = 0.05 },
  },
  shatter = {
    { wave = "noise", dur = 0.14, vol = 0.09, filter = 2400 },
    { wave = "square", freq = 860, to = 240, dur = 0.09, vol = 0.04 },
    { wave = "triangle", freq = 620, to = 180, dur = 0.12, vol = 0.05, delay = 0.03 },
  },
  rewind = {
    { wave = "sawtooth", freq = 240, to = 740, dur = 0.18, vol = 0.045 },
    { wave = "triangle", freq = 360, to = 920, dur = 0.18, vol = 0.05, delay = 0.03 },
  },
  alarm = {
    { wave = "sawtooth", freq = 440, to = 320, dur = 0.1, vol = 0.055 },
    { wave = "sawtooth", freq = 320, to = 220, dur = 0.12, vol = 0.055, delay = 0.1 },
  },
  win = row("triangle", { C5, E5, G5, C6 }, 0.08, 0.085),
  lose = row("sawtooth", { 330, 293.66, 246.94, 196 }, 0.045, 0.095),
}

-- One of the sixteen by its name, or a cue the game defined; pitch from 0.4 to 2.4
function Audio:play(kind, pitch)
  if not self.muted then sound.sfx(kind, pitch or 1) end
end

function Audio:setMuted(off)
  self.muted = off
  sound.mute(off)
end

function Audio:toggleMute()
  self:setMuted(not self.muted)
  return self.muted
end

-- ---- the best score, kept with the game's save (from init() on)

function M.loadBest() return save.get("best", 0) end

function M.saveBest(_, score) return save.best("best", floor(score)) end

-- ---- sets and maps that remember the order in which their things came

local GONE = {}
local Map = {}
Map.__index = Map
local Set = setmetatable({}, { __index = Map })
Set.__index = Set

local function fresh(class) return setmetatable({ size = 0, keys_ = {}, values_ = {}, at = {}, last = 0 }, class) end

-- pc.Map({ { key, value }, ... }) or pc.Map()
function M.Map(list)
  local m = fresh(Map)
  for _, e in ipairs(list or {}) do m:set(e[1], e[2]) end
  return m
end

-- pc.Set({ thing, thing, ... }) or pc.Set()
function M.Set(list)
  local s = fresh(Set)
  if getmetatable(list) == Set then list = list:keys() end
  for _, v in ipairs(list or {}) do s:add(v) end
  return s
end

function Map:has(key) return self.at[key] ~= nil end

function Map:get(key) return self.values_[key] end

function Map:set(key, value)
  if not self.at[key] then
    self.last = self.last + 1
    self.keys_[self.last], self.at[key] = key, self.last
    self.size = self.size + 1
  end
  self.values_[key] = value
  return self
end

function Set:add(key) return self:set(key, true) end

function Map:delete(key)
  local at = self.at[key]
  if not at then return false end
  self.keys_[at], self.at[key], self.values_[key] = GONE, nil, nil
  self.size = self.size - 1
  if self.size == 0 then self:clear() end
  return true
end

function Map:clear()
  self.size, self.keys_, self.values_, self.at, self.last = 0, {}, {}, {}, 0
end

-- for key, value in map:each() do … end; for thing in set:each() do … end
function Map:each()
  local i = 0
  return function()
    while i < self.last do
      i = i + 1
      local key = self.keys_[i]
      if key ~= GONE then return key, self.values_[key] end
    end
  end
end

function Map:keys()
  local out = {}
  for key in self:each() do out[#out + 1] = key end
  return out
end

function Map:values()
  local out = {}
  for _, value in self:each() do out[#out + 1] = value end
  return out
end

function Map:entries()
  local out = {}
  for key, value in self:each() do out[#out + 1] = { key, value } end
  return out
end

-- ---- lists. A function given to one of these gets the thing and its place counted from 0.

-- (where f gives nothing the new list holds false: a list cannot hold nil)
function M.map(list, f)
  local out = {}
  for i = 1, #list do
    local v = f(list[i], i - 1)
    if v == nil then v = false end
    out[i] = v
  end
  return out
end

function M.filter(list, f)
  local out = {}
  for i = 1, #list do
    if f(list[i], i - 1) then out[#out + 1] = list[i] end
  end
  return out
end

function M.find(list, f)
  for i = 1, #list do
    if f(list[i], i - 1) then return list[i] end
  end
end

-- the place counted from 0, or -1
function M.findIndex(list, f)
  for i = 1, #list do
    if f(list[i], i - 1) then return i - 1 end
  end
  return -1
end

function M.some(list, f)
  for i = 1, #list do
    if f(list[i], i - 1) then return true end
  end
  return false
end

function M.every(list, f)
  for i = 1, #list do
    if not f(list[i], i - 1) then return false end
  end
  return true
end

function M.reduce(list, f, start)
  local out = start
  for i = 1, #list do out = f(out, list[i], i - 1) end
  return out
end

function M.forEach(list, f)
  for i = 1, #list do f(list[i], i - 1) end
end

function M.includes(list, thing)
  for i = 1, #list do
    if list[i] == thing then return true end
  end
  return false
end

-- the place counted from 0, or -1
function M.indexOf(list, thing)
  for i = 1, #list do
    if list[i] == thing then return i - 1 end
  end
  return -1
end

-- The part from place `from` up to but not with `to`, both counted from 0; below 0 they count from the end.
function M.slice(list, from, to)
  local n = #list
  from, to = floor(from or 0), floor(to or n)
  if from < 0 then from = max(0, n + from) end
  if to < 0 then to = n + to end
  return table.move(list, from + 1, min(to, n), 1, {})
end

-- Takes `count` things out from place `from` (counted from 0) and puts others in; gives back what it took.
function M.splice(list, from, count, ...)
  local n, new = #list, { ... }
  from = floor(from)
  from = from < 0 and max(0, n + from) or min(from, n)
  count = max(0, min(count or n, n - from))
  local out = table.move(list, from + 1, from + count, 1, {})
  if count ~= #new then
    table.move(list, from + count + 1, n, from + #new + 1)
    for i = n, n - count + #new + 1, -1 do list[i] = nil end
  end
  table.move(new, 1, #new, from + 1, list)
  return out
end

-- Everything out of the list.
function M.clear(list)
  for i = #list, 1, -1 do list[i] = nil end
end

-- Lists one behind the other, as a new one.
function M.concat(...)
  local out = {}
  for _, list in ipairs({ ... }) do table.move(list, 1, #list, #out + 1, out) end
  return out
end

function M.reverse(list)
  local n = #list
  for i = 1, n // 2 do list[i], list[n + 1 - i] = list[n + 1 - i], list[i] end
  return list
end

-- n things: `value`, or what value(i) gives for i = 0 to n - 1. With a list instead of n: `value` in every place of it.
function M.fill(n, value)
  local out = {}
  if type(n) == "table" then n, out = #n, n end
  if type(value) == "function" then
    for i = 1, n do out[i] = value(i - 1) end
  else
    for i = 1, n do out[i] = value end
  end
  return out
end

-- Sorts the list where it is, and things that are equal stay in their order (table.sort promises that to nobody).
-- `compare(a, b)` is below 0 where a comes first, above 0 where b does.
function M.sort(list, compare)
  compare = compare or function(a, b) return a < b and -1 or a > b and 1 or 0 end
  local n, from, to, width = #list, list, {}, 1
  while width < n do
    for lo = 1, n, 2 * width do
      local mid, hi = min(lo + width, n + 1), min(lo + 2 * width, n + 1)
      local a, b = lo, mid
      for k = lo, hi - 1 do
        if a < mid and (b >= hi or compare(from[a], from[b]) <= 0) then
          to[k], a = from[a], a + 1
        else
          to[k], b = from[b], b + 1
        end
      end
    end
    from, to, width = to, from, width * 2
  end
  if from ~= list then table.move(from, 1, n, 1, list) end
  return list
end

-- A new table with everything of the ones given; a later one wins.
function M.merge(...)
  local out = {}
  for i = 1, select("#", ...) do
    for key, value in pairs((select(i, ...)) or {}) do out[key] = value end
  end
  return out
end

-- Everything of `new` in the place of everything `old` holds: the table stays the same one.
function M.replace(old, new)
  for key in pairs(old) do old[key] = nil end
  for key, value in pairs(new) do old[key] = value end
  return old
end

-- `value`, or `other` where there is none (false is a value: `value or other` would take the other).
function M.default(value, other)
  if value == nil then return other end
  return value
end

-- ---- numbers and texts

-- Whether x is a number that is neither endless nor none.
function M.finite(x) return type(x) == "number" and x - x == 0 end

function M.sign(x) return x > 0 and 1 or x < 0 and -1 or 0 end

-- Towards zero.
function M.trunc(x) return x < 0 and math.ceil(x) or floor(x) end

-- A number as a text, a whole one without a point: 7, 7.5
function M.str(x)
  if math.type(x) ~= "float" then return tostring(x) end
  if x == floor(x) and x > -1e15 and x < 1e15 then return ("%d"):format(x) end
  for digits = 15, 17 do
    local s = ("%." .. digits .. "g"):format(x)
    if tonumber(s) == x then return s end
  end
  return tostring(x)
end

-- A text (or a number) made so many characters long with `fill` in front.
function M.padStart(s, n, fill)
  s = type(s) == "number" and M.str(s) or s
  return (fill or " "):rep(n - utf8.len(s)) .. s
end

-- A text in capitals, the letters of Western Europe included (s:upper() knows only a to z).
function M.upper(s)
  return (s:upper():gsub("\xc3([\xa0-\xb6\xb8-\xbe])", function(c) return "\xc3" .. string.char(c:byte() - 32) end))
end

-- The parts of a text between the marks: split("3,4", ",") is { "3", "4" }.
function M.split(s, mark)
  local out, from = {}, 1
  while true do
    local a, b = s:find(mark, from, true)
    out[#out + 1] = s:sub(from, (a or 0) - 1)
    if not a then return out end
    from = b + 1
  end
end

-- The characters of a text, one by one.
function M.chars(s)
  local out = {}
  for _, c in utf8.codes(s) do out[#out + 1] = utf8.char(c) end
  return out
end

-- The character at a place counted from 0, and a part of a text the same way (for texts beyond plain letters; for
-- the others s:sub does).
function M.charAt(s, i)
  local a = i >= 0 and i < utf8.len(s) and utf8.offset(s, i + 1)
  return a and s:sub(a, utf8.offset(s, 2, a) - 1) or ""
end

function M.substring(s, from, to) return table.concat(M.slice(M.chars(s), from, to)) end

-- ---- the shell

-- the keys by the names a browser has for them ("KeyA", "ArrowLeft", "Space", "Digit1"), as the games ask for them
local KEYS = {
  { "key:left", "ArrowLeft" }, { "key:right", "ArrowRight" }, { "key:up", "ArrowUp" }, { "key:down", "ArrowDown" },
  { "key:space", "Space" }, { "key:enter", "Enter" }, { "key:shift", "ShiftLeft" }, { "key:ctrl", "ControlLeft" },
  { "key:tab", "Tab" }, { "key:backspace", "Backspace" }, { "key:escape", "Escape" }, { "key:.", "Period" },
  { "key:,", "Comma" }, { "key:/", "Slash" }, { "key:-", "Minus" }, { "key:=", "Equal" }, { "key:;", "Semicolon" },
  { "key:'", "Quote" }, { "key:[", "BracketLeft" }, { "key:]", "BracketRight" }, { "touch:a", "Space" }, { "touch:b", "KeyX" },
}
for c in ("abcdefghijklmnopqrstuvwxyz"):gmatch(".") do KEYS[#KEYS + 1] = { "key:" .. c, "Key" .. c:upper() } end
for d in ("0123456789"):gmatch(".") do KEYS[#KEYS + 1] = { "key:" .. d, "Digit" .. d } end

-- What the card says of itself, in every language the fonts write.
local WORDS = {
  en = { "Controls", "H or a click: back to the game" },
  de = { "Steuerung", "H oder ein Klick: zurück zum Spiel" },
  fr = { "Commandes", "H ou un clic : retour au jeu" },
  es = { "Controles", "H o un clic: volver al juego" },
  pt = { "Controles", "H ou um clique: voltar ao jogo" },
  it = { "Comandi", "H o un clic: torna al gioco" },
  nl = { "Besturing", "H of een klik: terug naar het spel" },
  pl = { "Sterowanie", "H lub kliknięcie: powrót do gry" },
  cs = { "Ovládání", "H nebo kliknutí: zpět do hry" },
  sv = { "Kontroller", "H eller ett klick: tillbaka till spelet" },
  da = { "Styring", "H eller et klik: tilbage til spillet" },
  no = { "Styring", "H eller et klikk: tilbake til spillet" },
  fi = { "Ohjaus", "H tai napsautus: takaisin peliin" },
  ro = { "Comenzi", "H sau un clic: înapoi la joc" },
  hu = { "Irányítás", "H vagy kattintás: vissza a játékhoz" },
  tr = { "Kontroller", "H ya da tıklama: oyuna dön" },
  el = { "Χειρισμός", "H ή κλικ: πίσω στο παιχνίδι" },
  ru = { "Управление", "H или щелчок: назад в игру" },
  uk = { "Керування", "H або клац: назад до гри" },
  ja = { "操作", "H かクリックでゲームに戻る" },
  zh = { "操作", "按 H 或点击返回游戏" },
  ko = { "조작", "H 또는 클릭: 게임으로 돌아가기" },
  th = { "การควบคุม", "H หรือคลิก: กลับไปที่เกม" },
  ar = { "التحكم", "H أو نقرة: العودة إلى اللعبة" },
  he = { "שליטה", "H או לחיצה: חזרה למשחק" },
  hi = { "नियंत्रण", "H या क्लिक: खेल पर वापस" },
}
WORDS.nb = WORDS.no
-- The tiny font has no letters for these, or none one can read a sentence in, so they take the larger one; two are read
-- from the right.
local LARGER = { ru = true, uk = true, el = true, ja = true, zh = true, ko = true, th = true, hi = true, ar = true, he = true }
local FROM_RIGHT = { ar = true, he = true }

local INK, EDGE, LIGHT = "#0c1020f0", "#5e729e", "#8ca4cc"

-- The language the card can be written in as a whole: the player's, if every row has it, else English.
local function cardIn(rows, lang)
  if not WORDS[lang] then return "en" end
  for _, row in ipairs(rows) do
    if type(row.label) == "table" and not row.label[lang] then return "en" end
  end
  return lang
end

-- The card of controls, over the picture. `controls`: { keys = { "A / D" }, label = { en = "Steer" } } each.
local function card(cfg, lang, w, h)
  local rows = cfg.controls or {}
  lang = cardIn(rows, lang)
  local words, back = WORDS[lang], FROM_RIGHT[lang]
  local font, step = not LARGER[lang] and "tiny" or nil, LARGER[lang] and 15 or 13
  local cw, ch = min(w - 16, 300), 38 + #rows * step
  local x, y = (w - cw) // 2, (h - ch) // 2
  local near, far = back and x + cw - 10 or x + 10, back and x + 10 or x + cw - 10
  local from, to = back and "right" or "left", back and "left" or "right"
  gfx.rect(0, 0, w, h, "#05070eb0")
  gfx.panel(x, y, cw, ch, INK, EDGE, LIGHT)
  gfx.text(near, y + 8, cfg.title, "#eef5ff", { shadow = true, align = from })
  gfx.text(far, y + (font and 9 or 8), words[1], LIGHT, { font = font, align = to })
  for i, row in ipairs(rows) do
    local ry = y + 25 + (i - 1) * step
    local label = type(row.label) == "table" and row.label[lang] or row.label
    gfx.text(near, ry, label or "", "#cbd8ee", { font = font, align = from })
    gfx.text(far, ry, table.concat(row.keys, "  "), "#ffd447", { font = "tiny", align = to })
  end
  gfx.text(x + cw // 2, y + ch - (font and 10 or 13), words[2], "#7083a8", { font = font, align = "center" })
end

-- The language a game is told: the player's, if it is one of `languages` (a list; true: any), else English. A game that
-- lists none is told "de", "zh" or "en", as all were until 2026-12-30: their tables of words have no others.
local function tongue(languages)
  local mine = game.language
  if languages == true then return mine end
  for _, l in ipairs(languages or { "de", "zh" }) do
    if l == mine then return mine end
  end
  return "en"
end

-- Runs a game: call it once, from init(). It makes the surface, and from then on calls
--   cfg.onStep(dt, input, audio)   sixty times a second, dt is always 1 / 60
--   cfg.onDraw(surface, lang)      when a picture is due; what was drawn before is still there
--   cfg.onRestart()                when the player presses R (may be left out)
-- cfg.languages: those the game's words are in, { "en", "es", "ja" }; `lang` is the player's, or "en" (true: any).
-- cfg.slug, cfg.title and cfg.controls name the game and fill the card that H or ? shows; M turns the sound off.
-- `input`: held, pressed and released (sets of keys: input.pressed:has("KeyE")), pointer { x, y, inside, down,
-- justPressed, justReleased, rightPressed }, and left, right, up, down, a, aPressed, b, bPressed. A is Space, Z, J or
-- Enter, B is X, K or Shift; the two buttons of a touch screen are A and B.
function M.shell(cfg)
  local w, h = cfg.width or M.SCREEN_W, cfg.height or M.SCREEN_H
  native.sounds(M.SOUNDS)
  local audio = setmetatable({ muted = sound.mute() }, Audio)
  local surface = M.surface(w, h)
  local held, pressed, released = M.Set(), M.Set(), M.Set()
  local px, py, inside, taken = w // 2, h // 2, false, false
  local st = { steps = 0, help = false, surface = surface, audio = audio, cfg = cfg }
  M.running = st

  local function keys()
    pressed:clear()
    released:clear()
    for _, key in ipairs(KEYS) do
      local name, code = key[1], key[2]
      if input.pressed(name) then
        if code == "KeyH" then
          st.help = not st.help
        elseif code == "Escape" and st.help then
          st.help = false
        elseif code == "KeyM" then
          audio:toggleMute()
        elseif code == "KeyR" and cfg.onRestart then
          cfg.onRestart()
          audio:play("click", 1.1)
        else
          st.help = false
          if not held:has(code) then pressed:add(code) end
          held:add(code)
        end
      end
      if input.released(name) and held:has(code) then released:add(code) end
    end
    for _, key in ipairs(KEYS) do
      if input.released(key[1]) and not input.down(key[1]) then held:delete(key[2]) end
    end
    if input.pressed("key:?") then st.help = not st.help end
  end

  local function pointer()
    local x, y = input.mouse()
    x, y = floor(x), floor(y)
    local click, right = input.pressed("mouse:left"), input.pressed("mouse:right")
    if x ~= 0 or y ~= 0 or click or right then inside = true end
    if inside then px, py = max(0, min(w - 1, x)), max(0, min(h - 1, y)) end
    -- (while the card lies over the picture a press closes it and is not the game's)
    local card = st.help
    if click then taken = card end
    if click or right then st.help = false end
    return {
      x = px, y = py, inside = inside, down = input.down("mouse:left") and not taken,
      justPressed = click and not card, justReleased = input.released("mouse:left"), rightPressed = right and not card,
      rightDown = input.down("mouse:right"),
    }
  end

  local function any(set, ...)
    for i = 1, select("#", ...) do
      if set:has((select(i, ...))) then return true end
    end
    return false
  end

  local fingers = false
  function _G.update()
    local card = pointer()
    keys()
    fingers = fingers or #input.touches() > 0 or input.down("touch:a") or input.down("touch:b")
    cfg.onStep(M.STEP, {
      held = held, pressed = pressed, released = released, pointer = card,
      left = any(held, "ArrowLeft", "KeyA"), right = any(held, "ArrowRight", "KeyD"),
      up = any(held, "ArrowUp", "KeyW"), down = any(held, "ArrowDown", "KeyS"),
      a = any(held, "Space", "KeyZ", "KeyJ", "Enter"), aPressed = any(pressed, "Space", "KeyZ", "KeyJ", "Enter"),
      b = any(held, "KeyX", "KeyK", "ShiftLeft"), bPressed = any(pressed, "KeyX", "KeyK", "ShiftLeft"),
      touch = fingers,
    }, audio)
    st.steps = st.steps + 1
  end

  function _G.draw()
    local lang = tongue(cfg.languages)
    surface:setOffset(0, 0)
    cfg.onDraw(surface, lang)
    gfx.draw(surface:image(), 0, 0)
    if st.help then card(cfg, lang, w, h) end
  end

  return st
end

return M
