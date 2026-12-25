-- recipes.tween: what moves along a curve instead of jumping. Our own pixel games ease whatever arrives or leaves:
-- a panel slides in out-cubic, a title pops out-back, a hit squashes a sprite and it springs back, a needle settles.
-- Penner's easings by name, and tweens of any field of any table or sprite.
--
--   local tween = require("recipes.tween")
--   tween.to(s, 0.3, { y = 40 }, "outBack")                     -- s.y from where it is to 40 in 0.3 s
--   tween.to(s, 0.06, { sx = 1.3, sy = 0.75 }):next(0.2, { sx = 1, sy = 1 }, "outElastic")  -- squash, spring back
--   tween.from(title, 0.45, { y = -30 }, "outBack")             -- from -30 to where it stands now
--   function update(dt) tween.update(dt) end                    -- after juice.step, and a hit-stop holds them too
--
-- tween.to(obj, secs, fields, ease, opts), tween.from(obj, secs, fields, ease, opts): fields are numbers, or colours
--   (palette names or "#rrggbb", mixed by gfx.mix). ease is a name (below) or a function of 0..1, by default
--   "outCubic". opts {delay = 0, done = function(obj) end}. A new tween of a field takes it over from one still
--   running. Returns the tween: t:next(secs, fields, ease, opts) runs after it (from wherever it ended), t:stop()
--   ends it where it is. A sprite's scale is a whole number: tween sx and sy instead.
-- tween.stop(obj, field) (every field without one), tween.clear(), tween.busy(obj): true while something moves it.
-- tween.ease.<name>(t): linear, inQuad, outQuad, inOutQuad, inCubic, outCubic, inOutCubic, inQuart, outQuart,
--   inOutQuart, inSine, outSine, inOutSine, inExpo, outExpo, inOutExpo, inBack, outBack, inOutBack, inElastic,
--   outElastic, inBounce, outBounce.
-- tween.lerp(a, b, t). tween.approach(now, target, rate, dt): closes the same part of the distance every second
--   (never overshoots, the same at any frame rate): rate 8 to 12 snappy, 3 to 5 lazy.
local T = {}
local list = {}

local pi, sin, cos = math.pi, math.sin, math.cos
local c1 = 1.70158
local c2, c3 = c1 * 1.525, c1 + 1

local function outBounce(t)
  local n, d = 7.5625, 2.75
  if t < 1 / d then return n * t * t
  elseif t < 2 / d then t = t - 1.5 / d; return n * t * t + 0.75
  elseif t < 2.5 / d then t = t - 2.25 / d; return n * t * t + 0.9375 end
  t = t - 2.625 / d
  return n * t * t + 0.984375
end

T.ease = {
  linear = function(t) return t end,
  inQuad = function(t) return t * t end,
  outQuad = function(t) return 1 - (1 - t) * (1 - t) end,
  inOutQuad = function(t) return t < 0.5 and 2 * t * t or 1 - (-2 * t + 2) ^ 2 / 2 end,
  inCubic = function(t) return t * t * t end,
  outCubic = function(t) return 1 - (1 - t) ^ 3 end,
  inOutCubic = function(t) return t < 0.5 and 4 * t * t * t or 1 - (-2 * t + 2) ^ 3 / 2 end,
  inQuart = function(t) return t ^ 4 end,
  outQuart = function(t) return 1 - (1 - t) ^ 4 end,
  inOutQuart = function(t) return t < 0.5 and 8 * t ^ 4 or 1 - (-2 * t + 2) ^ 4 / 2 end,
  inSine = function(t) return 1 - cos(t * pi / 2) end,
  outSine = function(t) return sin(t * pi / 2) end,
  inOutSine = function(t) return -(cos(pi * t) - 1) / 2 end,
  inExpo = function(t) return t == 0 and 0 or 2 ^ (10 * t - 10) end,
  outExpo = function(t) return t == 1 and 1 or 1 - 2 ^ (-10 * t) end,
  inOutExpo = function(t)
    if t == 0 or t == 1 then return t end
    return t < 0.5 and 2 ^ (20 * t - 10) / 2 or (2 - 2 ^ (-20 * t + 10)) / 2
  end,
  inBack = function(t) return c3 * t * t * t - c1 * t * t end,
  outBack = function(t) return 1 + c3 * (t - 1) ^ 3 + c1 * (t - 1) ^ 2 end,
  inOutBack = function(t)
    if t < 0.5 then return (2 * t) ^ 2 * ((c2 + 1) * 2 * t - c2) / 2 end
    return ((2 * t - 2) ^ 2 * ((c2 + 1) * (t * 2 - 2) + c2) + 2) / 2
  end,
  inElastic = function(t)
    if t == 0 or t == 1 then return t end
    return -(2 ^ (10 * t - 10)) * sin((t * 10 - 10.75) * 2 * pi / 3)
  end,
  outElastic = function(t)
    if t == 0 or t == 1 then return t end
    return 2 ^ (-10 * t) * sin((t * 10 - 0.75) * 2 * pi / 3) + 1
  end,
  inBounce = function(t) return 1 - outBounce(1 - t) end,
  outBounce = outBounce,
}

function T.lerp(a, b, t) return a + (b - a) * t end

function T.approach(now, target, rate, dt)
  if not rate or rate <= 0 then return target end
  return target + (now - target) * math.exp(-rate * dt)
end

local function easeOf(e)
  if type(e) == "function" then return e end
  local f = T.ease[e or "outCubic"]
  if not f then error("tween: there is no easing called " .. tostring(e), 3) end
  return f
end

-- a sprite that was removed is not moved any more (and an object without `alive` always is)
local function gone(obj)
  if type(obj) ~= "userdata" then return false end
  local ok, alive = pcall(function() return obj.alive end)
  return ok and alive == false
end

local Tween = {}
Tween.__index = Tween

local function make(obj, secs, fields, ease, opts)
  opts = opts or {}
  local to = {}
  for k, v in pairs(fields) do to[k] = v end
  return setmetatable({ obj = obj, secs = math.max(0, secs or 0), to = to, ease = easeOf(ease), t = -(opts.delay or 0), done = opts.done }, Tween)
end

-- a field of obj is moved by one tween at a time: the newest
local function takeOver(tw)
  for _, other in ipairs(list) do
    if other ~= tw and other.obj == tw.obj and not other.dead then
      for k in pairs(tw.to) do other.to[k] = nil end
      if next(other.to) == nil then other.dead = true end
    end
  end
end

local function add(tw)
  takeOver(tw)
  list[#list + 1] = tw
  return tw
end

-- starts it: where each field is now is where it moves from
local function start(tw)
  tw.from = {}
  for k, target in pairs(tw.to) do
    local now = tw.obj[k]
    if now == nil or type(now) ~= type(target) then now = target end
    tw.from[k] = now
  end
  tw.started = true
end

local function step(tw, dt)
  tw.t = tw.t + dt
  if tw.t < 0 then return end
  if gone(tw.obj) then tw.dead = true; return end
  if not tw.started then start(tw) end
  local p = tw.secs > 0 and math.min(1, tw.t / tw.secs) or 1
  local e = tw.ease(p)
  for k, target in pairs(tw.to) do
    local a = tw.from[k]
    if type(target) == "number" then
      tw.obj[k] = a + (target - a) * e
    else
      tw.obj[k] = gfx.mix(a, target, math.max(0, math.min(1, e)))
    end
  end
  if p >= 1 then
    tw.dead = true
    if tw.done then tw.done(tw.obj) end
    if tw.after then add(tw.after) end
  end
end

function T.to(obj, secs, fields, ease, opts)
  return add(make(obj, secs, fields, ease, opts))
end

function T.from(obj, secs, fields, ease, opts)
  local to = {}
  for k, v in pairs(fields) do
    to[k] = obj[k]
    obj[k] = v
  end
  return add(make(obj, secs, to, ease, opts))
end

function Tween:next(secs, fields, ease, opts)
  self.after = make(self.obj, secs, fields, ease, opts)
  return self.after
end

function Tween:stop()
  self.dead = true
  self.after = nil
end

function T.update(dt)
  local n = #list
  for i = 1, n do
    local tw = list[i]
    if not tw.dead then step(tw, dt) end
  end
  local j = 0
  for i = 1, #list do
    local tw = list[i]
    if not tw.dead then j = j + 1; list[j] = tw end
  end
  for i = #list, j + 1, -1 do list[i] = nil end
end

function T.stop(obj, field)
  for _, tw in ipairs(list) do
    if tw.obj == obj then
      if field == nil then
        tw:stop()
      else
        tw.to[field] = nil
        if next(tw.to) == nil then tw:stop() end
      end
    end
  end
end

function T.busy(obj)
  for _, tw in ipairs(list) do
    if tw.obj == obj and not tw.dead then return true end
  end
  return false
end

function T.clear() list = {} end
function T.count() return #list end

return T
