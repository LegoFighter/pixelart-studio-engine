-- The sixteen sounds of the game, made by the synthesizer: each is a built-in effect at a pitch, a few voices of
-- its own, or both. The rules name the sound and a pitch (a higher combo rings higher, a third snowball flies
-- higher than the first); here is what each name sounds like.
local M = {}

-- (the sixteen of our small pixel games, which this is one of: the Engine's own are softer)
for name, voices in pairs(require("pixelcore").SOUNDS or {}) do sound.define(name, voices) end

local function tone(wave, freq, to, dur, vol, delay)
  return { wave = wave, freq = freq, to = to, dur = dur, vol = vol, delay = delay }
end

local function noise(dur, vol, filter)
  return { wave = "noise", dur = dur, vol = vol, filter = filter }
end

local PLAY = {
  jump = function(p) sound.sfx("jump", 1.05 * p) end,
  land = function(p) sound.sfx("land", 1.1 * p) end,
  -- the clamp bites: a short rising ping with a click of steel
  clamp = function(p)
    sound.synth({ tone("triangle", 920 * p, 1380 * p, 0.05, 0.075), noise(0.03, 0.04, 2900 * p) })
  end,
  swing_launch = function(p)
    sound.synth({ noise(0.07, 0.045, 1800 * p), tone("triangle", 360 * p, 740 * p, 0.14, 0.07) })
  end,
  catapult = function(p)
    sound.sfx("powerup", 1.15 * p)
    sound.synth({ tone("sine", 783.99 * p, 1318.5 * p, 0.18, 0.065, 0.04) })
  end,
  throw = function(p)
    sound.synth({ noise(0.065, 0.05, 1600 * p), tone("triangle", 310 * p, 520 * p, 0.07, 0.055) })
  end,
  snow_hit = function(p)
    sound.synth({ noise(0.09, 0.085, 820 * p), tone("triangle", 195 * p, 110 * p, 0.09, 0.075) })
  end,
  -- the wheel takes the weight: two rising notes
  pulley_shift = function(p)
    sound.synth({ tone("sawtooth", 440 * p, 660 * p, 0.11, 0.04), tone("triangle", 660 * p, 880 * p, 0.14, 0.055, 0.04) })
  end,
  rescue = function(p)
    sound.sfx("pickup", 1.08 * p)
    sound.synth({ tone("triangle", 783.99 * p, 1046.5 * p, 0.14, 0.075, 0.05), tone("sine", 1046.5 * p, 1567.98 * p, 0.22, 0.07, 0.11) })
  end,
  bell = function(p) sound.sfx("chime", 1.32 * p) end,
  shatter = function(p) sound.sfx("shatter", 1.1 * p) end,
  hurt = function(p) sound.sfx("hit", 0.94 * p) end,
  avalanche_warn = function(p)
    sound.synth({ noise(0.22, 0.075, 340 * p), tone("sawtooth", 110 * p, 78 * p, 0.18, 0.045) })
  end,
  peak_clear = function()
    sound.sfx("powerup", 1.06)
    sound.synth({ tone("sine", 1046.5, 1318.5, 0.28, 0.07, 0.14) })
  end,
  victory = function()
    sound.sfx("win", 1.12)
    sound.synth({ tone("sine", 1046.5, 1567.98, 0.44, 0.075, 0.26) })
  end,
  gameover = function() sound.sfx("lose", 0.94) end,
}

-- Plays the sound the rules named, at their pitch (1 when they name none).
function M.play(kind, pitch)
  local play = PLAY[kind]
  if play then play(pitch or 1) end
end

-- The click of starting again.
function M.click()
  sound.sfx("click", 1.1)
end

M.names = {}
for name in pairs(PLAY) do M.names[#M.names + 1] = name end
table.sort(M.names)

return M
