-- Cablecar Otter. An otter of the mountain rescue crosses four peaks over cableways, brings stranded skiers to the
-- chalet at the end of each and keeps ahead of an avalanche. The two cabins of a span hang on one rope: snow thrown
-- on one sinks it and lifts the other.
--
-- This file ties the parts together: controls.lua reads the keys and the pointer, rules.lua is the game, world.lua,
-- hud.lua and screens.lua draw it, sounds.lua plays what the rules name. R starts again, M turns the sound off and
-- on, H or ? shows the controls. The best score is kept in the save, and whether the sound is off.
local rules = require("rules")
local controls = require("controls")
local world = require("world")
local hud = require("hud")
local screens = require("screens")
local sounds = require("sounds")

-- the length of a step: the rules count in it, in full precision
local DT = 1 / 60

local st          -- the game's whole state (rules.new)
local best = 0    -- the best score, as it is kept in the save

function init()
  best = save.get("best", 0)
  if save.get("muted", false) then sound.mute(true) end
  st = rules.new({ seed = 2026, peak = 1, best = best })
end

-- every key a keyboard has a name for, but the four that belong to the card and the page (H, ?, M, R, Escape)
local ANY_KEY = { "left", "right", "up", "down", "space", "enter", "shift", "ctrl", "alt", "tab", "backspace" }
for c in ("abcdefgijklnopqstuvwxyz0123456789"):gmatch(".") do ANY_KEY[#ANY_KEY + 1] = c end

local function any_key()
  for _, key in ipairs(ANY_KEY) do
    if input.pressed("key:" .. key) then return true end
  end
  return false
end

-- The keys that are not the rules' own, and the card of controls. H or ? opens and closes the card; while it is
-- open the game runs on under it, Escape closes it, any other key closes it and still counts for the game, and a
-- click closes it (beside the card or on its button) and does not. Returns false when the card took the pointer.
local function shell()
  local open = screens.open
  if input.pressed("key:h") or input.pressed("key:?") then
    screens.open = not screens.open
  elseif open and input.pressed("key:escape") then
    screens.open = false
  end
  if input.pressed("key:m") then
    -- (kept in the save: who turned the sound off finds it off the next time)
    local off = not sound.mute()
    sound.mute(off)
    save.set("muted", off or nil)
  end
  if input.pressed("key:r") then
    st.best = best
    rules.start_run(st, 1)
    sounds.click()
  end
  if not open then return true end
  if input.pressed("mouse:left") or input.pressed("mouse:right") then
    if screens.open and screens.help_closes_at(controls.pointer()) then screens.open = false end
  elseif screens.open and any_key() then
    screens.open = false
  end
  return false
end

-- What a run came to, once it is over, for the page round the game to offer (game.share); none any more in the next run.
local shared = "playing"
local function share()
  if st.status == shared then return end
  local over = st.status == "victory" or st.status == "gameover"
  if over then
    game.share(string.format("%s %d points, %d skiers saved.", st.status == "victory" and "Everybody is off the mountain!" or "The avalanche got me.", st.score, st.rescued_total))
  elseif shared == "victory" or shared == "gameover" then
    game.share(nil)
  end
  shared = st.status
end

function update()
  local pointer = shell()
  rules.step(st, DT, controls.read(st, pointer))

  for _, e in ipairs(st.sfx) do sounds.play(e.kind, e.pitch) end
  st.sfx = {}

  if st.score > best then
    best = save.best("best", st.score)
    st.best = best
  end
  share()
end

function draw()
  -- The world moves with the shake, by whole pixels: the camera is moved against it. Where the world moved away
  -- from two edges of the screen, the world as it stands shows through from underneath, so an edge never flashes
  -- empty. (Underneath is a layer below, in screen pixels: the camera moves everything drawn in world pixels.)
  local j = st.juice
  if j.shake_x ~= 0 or j.shake_y ~= 0 then
    gfx.layer(-1)
    world.draw(st, 0)
    gfx.layer()
  end
  camera.x, camera.y = game.width / 2 - j.shake_x, game.height / 2 - j.shake_y
  gfx.world(true)
  world.draw(st, j.shake_x)
  gfx.world(false)
  hud.draw(st, rules)
  screens.draw(st, rules)
  if screens.open then screens.help() end
end
