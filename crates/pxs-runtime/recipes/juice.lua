-- recipes.juice: how a hit feels. Taken from our own pixel games (packages/pixel-core/src/juice.ts and
-- the action games on it), with their numbers.
--
--   local juice = require("recipes.juice")
--   function update(dt)
--     if juice.step(dt) then return end   -- true while a hit-stop holds the world still: skip the game this frame
--     ...
--   end
--   function draw() ... juice.draw() end -- the screen flash, before the HUD
--
-- juice.shake(a)          trauma, 0..1, adds up: 0.14-0.24 a small hit, 0.28-0.45 a kill, 0.55-0.65 the player
--                         hurt, 0.8-1 a boss's death. The shake is trauma² * 5 pixels and fades in about 0.4 s.
-- juice.freeze(frames)    hit-stop in frames of 1/60 s: 2-4 a hit, 5-7 a big kill or a boss.
-- juice.flash(color, a)   the whole screen tinted: 0.45 the player hurt (red), 0.7 a boss's death (gold).
-- juice.blink(sprite, s)  the sprite drawn all white for s seconds: 0.09 an enemy, 0.25 the player; then 0.12 s rest.
-- juice.look(x, y)        where the camera looks when it does not shake (a game whose camera moves calls it each frame;
--                         recipes.camera does it for you).
-- juice.view()            where the camera looks, without the shake: x, y (recipes.backdrop draws the sky from it).
-- juice.clear()           a new run.
local J = {}

local trauma, tick, frozen = 0, 0, 0
local flashT, flashC = 0, "#ffffff"
local tinted = {}
local baseX, baseY

function J.shake(a) trauma = math.min(1, trauma + (a or 0.3)) end
function J.freeze(frames) frozen = math.max(frozen, (frames or 3) / 60) end
function J.flash(color, a)
  flashC = color or "#ffffff"
  flashT = math.max(flashT, a or 0.45)
end
-- (a sprite blinks once at a time: a new blink while it is white makes it last longer, never flicker; and after a
-- blink it stays in its own colours for `rest` seconds, so a stream of hits reads as hits, not as a white sprite)
function J.blink(s, secs, color, rest)
  if not s or not s.alive then return end
  secs, rest = secs or 0.09, rest or 0.12
  for _, b in ipairs(tinted) do
    if b.s == s then
      if b.t > 0 then b.t = math.max(b.t, secs) end
      return
    end
  end
  s.tint = color or "#ffffff"
  tinted[#tinted + 1] = { s = s, t = secs, rest = rest }
end
function J.look(x, y) baseX, baseY = x, y end
function J.view()
  if baseX == nil then return camera.x, camera.y end
  return baseX, baseY
end
function J.trauma() return trauma end

function J.step(dt)
  tick = tick + 1
  trauma = math.max(0, trauma - dt * 2.4)
  flashT = math.max(0, flashT - dt * 4.5)
  for i = #tinted, 1, -1 do
    local b = tinted[i]
    local was = b.t
    b.t = b.t - dt
    if was > 0 and b.t <= 0 and b.s.alive then b.s.tint = nil end
    if b.t <= -b.rest or not b.s.alive then table.remove(tinted, i) end
  end
  if baseX == nil then baseX, baseY = camera.x, camera.y end
  local amp = trauma * trauma * 5
  camera.x = baseX + math.floor(math.sin(tick * 2.7) * amp + 0.5)
  camera.y = baseY + math.floor(math.cos(tick * 3.3) * amp + 0.5)
  if frozen > 0 then
    frozen = frozen - dt
    return true
  end
  return false
end

function J.draw()
  if flashT > 0 then
    local a = math.floor(math.min(1, flashT) * 0.22 * 255)
    local was = gfx.world(false) -- (the whole screen, wherever the game's pen stands)
    -- (mixed with itself: a palette name becomes "#rrggbb", which takes the alpha)
    gfx.rect(0, 0, game.width, game.height, gfx.mix(flashC, flashC, 0) .. string.format("%02x", a))
    gfx.world(was)
  end
end

function J.clear()
  trauma, frozen, flashT = 0, 0, 0
  for _, b in ipairs(tinted) do if b.s.alive then b.s.tint = nil end end
  tinted = {}
end

return J
