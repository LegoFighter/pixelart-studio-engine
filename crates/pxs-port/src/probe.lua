-- The probe a port is run under (pxs-port): it loads the game as it is, and after every step prints a fingerprint of
-- the game's whole state, and every sound the game asks for. The game's own part (tools/port/games/<game>.lua,
-- here "_game") knows how to reach the state and lists its numbers in the order the original's are listed in.
-- Lines of the probe begin with "~"; everything else the game prints is the game's.
local cfg = require("_probe_cfg")
local own = require("_game")

own.attach()          -- before the game loads: it may wrap what makes the state
require(cfg.entry)

local step = 0
local FNV, PRIME = 0xcbf29ce484222325, 0x100000001b3

-- 64-bit FNV-1a over the bits of every number and the bytes of every word; the upper half is the fingerprint
local function fingerprint(numbers, words)
  local h = FNV
  for i = 1, #numbers do
    h = (h ~ string.unpack("<i8", string.pack("<d", numbers[i] + 0.0))) * PRIME
  end
  for i = 1, #words do
    local w = words[i]
    for k = 1, #w do h = (h ~ w:byte(k)) * PRIME end
    h = (h ~ 0xff) * PRIME
  end
  return string.format("%08x", h >> 32)
end

local function note()
  local numbers, words = own.state()
  print("~s " .. fingerprint(numbers, words))
  if cfg.full then
    local out = {}
    for i = 1, #numbers do out[i] = string.format("%.17g", numbers[i] + 0.0) end
    print("~f " .. table.concat(out, ",") .. "|" .. table.concat(words, "\31"))
  end
  local sx, sy = own.shake()
  print(string.format("~k %d %d", sx, sy))
end

-- every cue the game plays, by what it is and how many voices it has: one of pixelcore's sixteen by its name, or one of its own
local sfx, synth = sound.sfx, sound.synth
sound.sfx = function(name, ...)
  if not sound.mute() then print(("~sfx %s %d"):format(name, #(require("pixelcore").SOUNDS[name] or {}))) end
  return sfx(name, ...)
end
sound.synth = function(voices, ...)
  if not sound.mute() then print("~synth " .. (voices[1] and #voices or 1)) end
  return synth(voices, ...)
end

local game_init, game_update, game_draw = init, update, draw

function init()
  if game_init then game_init() end
  if cfg.start then own.start(cfg.start) end
  note()
end

function update(dt)
  step = step + 1
  for _, s in ipairs(cfg.sounds[step] or {}) do own.sound(s[1], s[2]) end
  if game_update then game_update(dt) end
  note()
end

-- a picture only where the script looks at one (the others would be drawn for nobody); without what the original
-- leaves to its page, unless the run asks for the picture as a player sees it
function draw()
  if not game_draw or not (cfg.draw_all or step % cfg.every == 0 or cfg.shots[step]) then return end
  if cfg.as_seen then game_draw() else own.bare(game_draw) end
end
