-- Sound Board: every built-in effect of the synthesizer on a key, and a cue of the game's own.
-- An example of pixelart.studio Engine. It has no sound file: every sound here is made in code
-- (see "Sound" in the Lua reference).

local NAMES = { "jump", "land", "shoot", "hit", "parry", "pickup", "chime", "powerup",
                "click", "step", "splash", "shatter", "rewind", "alarm", "win", "lose" }
local KEYS = { "1", "2", "3", "4", "5", "6", "7", "8", "q", "w", "e", "r", "t", "y", "u", "i" }
local PITCHES = { 1, 1.25, 1.5, 2, 0.5, 0.75 }
local VOLUMES = { 1, 0.75, 0.5, 0.25 }

local COLS, W, H, GAP = 4, 88, 30, 6
local X0, Y0 = 7, 34

local at = 1                -- the tile the cursor is on
local lit = {}              -- how long each tile still glows, in seconds
local own = 0               -- the same for the game's own cue
local pitch = 1
local held = false          -- the mouse button, the step before

-- A cue of the game's own: defined once, then played by its name like the built-in ones.
sound.define("zap", {
  { wave = "triangle", freq = 880, to = 220, dur = 0.2, vol = 0.05 },
  { wave = "sine", freq = 1320, to = 330, dur = 0.14, vol = 0.02, delay = 0.02 },
  { wave = "noise", dur = 0.06, vol = 0.08, attack = 0.008, filter = { freq = 900, q = 1.5 } },
})

local function tile(i)
  local col, row = (i - 1) % COLS, (i - 1) // COLS
  return X0 + col * (W + GAP), Y0 + row * (H + GAP)
end

local function play(i)
  at = i
  lit[i] = 0.25
  sound.sfx(NAMES[i], pitch)
end

-- A direction, but not by its letter: W, A, S and D mean the directions too, and W plays a tile here.
local function arrow(name, letter)
  return input.pressed(name) and not input.pressed("key:" .. letter)
end

-- the value after `now` in a list (the first one after the last)
local function after(list, now)
  for i, v in ipairs(list) do
    if math.abs(v - now) < 0.001 then return list[i % #list + 1] end
  end
  return list[1]
end

function init()
  pitch = save.get("pitch", 1)
end

function update(dt)
  for i = 1, #NAMES do
    if lit[i] then lit[i] = lit[i] > dt and lit[i] - dt or nil end
    if input.pressed("key:" .. KEYS[i]) then play(i) end
  end
  own = math.max(0, own - dt)

  -- the cursor: the arrows (or the pad of a touch screen) move it, the action button plays its tile
  local col, row = (at - 1) % COLS, (at - 1) // COLS
  if arrow("left", "a") then col = (col - 1) % COLS end
  if arrow("right", "d") then col = (col + 1) % COLS end
  if arrow("up", "w") then row = (row - 1) % 4 end
  if arrow("down", "s") then row = (row + 1) % 4 end
  at = row * COLS + col + 1
  if input.pressed("action") then play(at) end

  -- a click or a tap on a tile
  local mx, my, down = input.mouse()
  if down and not held then
    for i = 1, #NAMES do
      local x, y = tile(i)
      if mx >= x and mx < x + W and my >= y and my < y + H then play(i) end
    end
  end
  held = down

  if input.pressed("key:p") then
    pitch = after(PITCHES, pitch)
    save.set("pitch", pitch)
    sound.sfx("click", pitch)
  end
  if input.pressed("key:v") then
    sound.volume(after(VOLUMES, sound.volume()))   -- the Engine keeps it with the save by itself
    sound.sfx("click")
  end
  if input.pressed("key:m") then
    sound.mute(not sound.mute())                   -- and this
    sound.sfx("click")
  end
  if input.pressed("back") then                    -- X, or the second button of a touch screen
    own = 0.25
    sound.sfx("zap", { pitch = pitch, jitter = 0.08 })   -- never quite the same twice
  end
end

function draw()
  gfx.text(192, 9, "SOUND BOARD", "name", { size = 2, align = "center", shadow = "tileEdge" })
  for i, name in ipairs(NAMES) do
    local x, y = tile(i)
    local on = lit[i] ~= nil
    gfx.rect(x, y, W, H, on and "tileLit" or "tile")
    gfx.frame(x, y, W, H, i == at and "cursor" or "tileEdge")
    gfx.text(x + 6, y + 5, KEYS[i], on and "nameLit" or "key")
    gfx.text(x + W / 2 + 4, y + 13, name, on and "nameLit" or "name", { align = "center" })
  end

  local y = Y0 + 4 * (H + GAP) + 4
  local x = X0
  x = x + gfx.text(x, y, "P PITCH ", "hint")
  x = x + gfx.text(x, y, string.format("%.2f", pitch), "value") + 14
  x = x + gfx.text(x, y, "V VOLUME ", "hint")
  x = x + gfx.text(x, y, string.format("%d%%", math.floor(sound.volume() * 100 + 0.5)), "value") + 14
  x = x + gfx.text(x, y, "M SOUND ", "hint")
  gfx.text(x, y, sound.mute() and "OFF" or "ON", "value")
  gfx.text(X0, y + 14, "X A CUE OF OUR OWN", own > 0 and "value" or "hint")
  gfx.text(384 - X0, y + 14, "ARROWS + SPACE, OR CLICK", "hint", { align = "right" })
end
