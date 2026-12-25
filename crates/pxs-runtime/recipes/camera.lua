-- recipes.camera: a camera that follows the way the cameras of our own pixel games do: smoothly (each second it closes
-- the same part of the distance, so it never jerks and never overshoots), with a dead zone (the hero moves inside it
-- and the screen keeps still), looking ahead where the hero is going, held inside the level, and leaving the shake to
-- juice: it tells juice.look where it looks, and juice.step shakes around that.
--
--   local cam = require("recipes.camera")
--   function init() cam.follow(hero, { ahead = 48, bounds = { 0, 0, 1600, 270 } }) end
--   function update(dt)
--     -- … move the hero …
--     cam.update(dt)                      -- after the hero moved, before juice.step
--     if juice.step(dt) then return end
--   end
--
-- cam.follow(target, opts): a sprite or any table with x and y; nil stops following (the camera stays). opts:
--   zone = {24, 16}     half the dead zone's width and height in pixels ({0, 0}: always in the middle)
--   ahead = 40          how far it looks ahead where the target is going, at most (0: not at all); aheadY = 0 the
--                       same up and down (a platformer looks ahead sideways only)
--   smooth = 6          how quickly it closes the distance: 3 lazy, 6 a hero, 12 snappy, 0 at once
--   offset = {0, 0}     where the target sits from the middle of the screen ({0, 24}: more room above)
--   bounds = {x, y, w, h} the level: the screen never shows past it
-- cam.focus(x, y, secs): looks at a point for secs (a boss arrives, a door opens), then goes back to the target.
-- cam.snap(): stands at the target at once (a new level, a respawn).
-- cam.x, cam.y: where it looks, without the shake. cam.screen(x, y): where a world point is on the screen.
-- Name it cam, not camera: the engine's camera stays itself. What the recipe does not have (cam.shake) is the
-- engine camera's, so a game that names it camera all the same still works.
local juice = require("recipes.juice")

local engine = camera
local C = setmetatable({}, { __index = engine })
C.x, C.y = engine.x, engine.y

local target, o = nil, nil
local ax, ay = 0, 0               -- how far it looks ahead now
local lastX, lastY
local focusX, focusY, focusT = 0, 0, 0

local function approach(now, to, rate, dt)
  if rate <= 0 then return to end
  return to + (now - to) * math.exp(-rate * dt)
end

local function clamp(v, lo, hi) return math.max(lo, math.min(hi, v)) end

-- the middle of the screen as the level's bounds allow it (a level narrower than the screen: its middle)
local function inside(x, y)
  local b = o and o.bounds
  if not b then return x, y end
  local hw, hh = game.width / 2, game.height / 2
  local bx, by, bw, bh = b[1] or b.x or 0, b[2] or b.y or 0, b[3] or b.w or game.width, b[4] or b.h or game.height
  x = bw <= game.width and bx + bw / 2 or clamp(x, bx + hw, bx + bw - hw)
  y = bh <= game.height and by + bh / 2 or clamp(y, by + hh, by + bh - hh)
  return x, y
end

local function alive(t)
  if type(t) ~= "userdata" then return t ~= nil end
  local ok, a = pcall(function() return t.alive end)
  return not ok or a ~= false
end

-- where it wants to look now: the target, ahead of it, outside the dead zone
local function wanted(dt)
  if focusT > 0 then return focusX, focusY end
  if not alive(target) then return C.x, C.y end
  local tx, ty = target.x, target.y
  local vx = (lastX and dt > 0) and (tx - lastX) / dt or 0
  local vy = (lastY and dt > 0) and (ty - lastY) / dt or 0
  lastX, lastY = tx, ty
  -- (where it will be in half a second, at most `ahead` away; the look-ahead itself turns slowly, so a hero who turns
  -- round does not swing the screen)
  ax = approach(ax, clamp(vx * 0.5, -o.ahead, o.ahead), 3, dt)
  ay = approach(ay, clamp(vy * 0.5, -o.aheadY, o.aheadY), 3, dt)
  local off = o.offset
  tx, ty = tx + ax - (off[1] or 0), ty + ay - (off[2] or 0)
  local zw, zh = o.zone[1] or 0, o.zone[2] or 0
  local wx, wy = C.x, C.y
  if tx > C.x + zw then wx = tx - zw elseif tx < C.x - zw then wx = tx + zw end
  if ty > C.y + zh then wy = ty - zh elseif ty < C.y - zh then wy = ty + zh end
  return wx, wy
end

-- tells the world where it looks: juice shakes around it, and a game without juice sees it at once
local function show()
  if juice.look then juice.look(C.x, C.y) end
  engine.x, engine.y = C.x, C.y
end

function C.follow(t, opts)
  target = t
  opts = opts or {}
  o = {
    zone = opts.zone or { 24, 16 }, ahead = opts.ahead or 40, aheadY = opts.aheadY or 0,
    smooth = opts.smooth or 6, offset = opts.offset or { 0, 0 }, bounds = opts.bounds,
  }
  lastX, lastY = nil, nil
end

function C.update(dt)
  if not o then C.follow(nil) end
  if focusT > 0 then focusT = focusT - dt end
  local wx, wy = wanted(dt)
  wx, wy = inside(wx, wy)
  C.x, C.y = approach(C.x, wx, o.smooth, dt), approach(C.y, wy, o.smooth, dt)
  C.x, C.y = inside(C.x, C.y)
  show()
end

function C.focus(x, y, secs)
  focusX, focusY, focusT = x, y, secs or 1.2
end

function C.snap()
  if not o then C.follow(nil) end
  focusT = 0
  ax, ay = 0, 0
  if alive(target) then
    local off = o.offset
    C.x, C.y = inside(target.x - (off[1] or 0), target.y - (off[2] or 0))
    lastX, lastY = target.x, target.y
  end
  show()
end

function C.screen(x, y)
  return x - (C.x - game.width / 2), y - (C.y - game.height / 2)
end

return C
