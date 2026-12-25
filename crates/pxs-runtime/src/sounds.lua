-- The sixteen effects of our own pixel games (pixel-core's RetroAudio.play), voice for voice with their numbers,
-- written the way a game writes its own: sound.define(name, voices), then sound.sfx(name) wherever it sounds.
-- A tone rises for 12 ms (a quarter of its length when that is shorter) and falls away over the rest; a noise burst
-- begins at once and falls away. A game that defines one of these names anew gets its own.

sound.define("jump", { { wave = "square", freq = 240, to = 560, dur = 0.13, vol = 0.05 } })

sound.define("land", {
  { wave = "noise", dur = 0.05, vol = 0.05, filter = 420 },
  { wave = "triangle", freq = 110, to = 65, dur = 0.06, vol = 0.07 },
})

sound.define("shoot", { { wave = "square", freq = 580, to = 220, dur = 0.08, vol = 0.045 } })

sound.define("hit", {
  { wave = "noise", dur = 0.09, vol = 0.08, filter = 700 },
  { wave = "sawtooth", freq = 170, to = 60, dur = 0.11, vol = 0.06 },
})

sound.define("parry", {
  { wave = "triangle", freq = 720, to = 1340, dur = 0.11, vol = 0.09 },
  { wave = "sine", freq = 1080, to = 1620, dur = 0.15, vol = 0.07, delay = 0.02 },
})

sound.define("pickup", {
  { wave = "triangle", freq = 520, to = 780, dur = 0.07, vol = 0.075 },
  { wave = "triangle", freq = 780, to = 1040, dur = 0.1, vol = 0.075, delay = 0.055 },
})

sound.define("chime", {
  { wave = "sine", freq = 523.25, dur = 0.34, vol = 0.085 },
  { wave = "triangle", freq = 1046.5, dur = 0.22, vol = 0.035, delay = 0.01 },
})

sound.define("powerup", {
  { wave = "triangle", freq = 330, to = 440, dur = 0.08, vol = 0.07 },
  { wave = "triangle", freq = 440, to = 660, dur = 0.09, vol = 0.07, delay = 0.07 },
  { wave = "triangle", freq = 660, to = 880, dur = 0.16, vol = 0.08, delay = 0.14 },
})

sound.define("click", { { wave = "triangle", freq = 420, to = 320, dur = 0.035, vol = 0.06 } })

sound.define("step", { { wave = "noise", dur = 0.025, vol = 0.03, filter = 900 } })

sound.define("splash", {
  { wave = "noise", dur = 0.16, vol = 0.07, filter = 1600 },
  { wave = "sine", freq = 300, to = 150, dur = 0.12, vol = 0.05 },
})

sound.define("shatter", {
  { wave = "noise", dur = 0.14, vol = 0.09, filter = 2400 },
  { wave = "square", freq = 860, to = 240, dur = 0.09, vol = 0.04 },
  { wave = "triangle", freq = 620, to = 180, dur = 0.12, vol = 0.05, delay = 0.03 },
})

sound.define("rewind", {
  { wave = "sawtooth", freq = 240, to = 740, dur = 0.18, vol = 0.045 },
  { wave = "triangle", freq = 360, to = 920, dur = 0.18, vol = 0.05, delay = 0.03 },
})

sound.define("alarm", {
  { wave = "sawtooth", freq = 440, to = 320, dur = 0.1, vol = 0.055 },
  { wave = "sawtooth", freq = 320, to = 220, dur = 0.12, vol = 0.055, delay = 0.1 },
})

-- four notes up, one every 85 ms
local win = {}
for i, f in ipairs({ 523.25, 659.25, 783.99, 1046.5 }) do
  win[i] = { wave = "triangle", freq = f, dur = 0.18, vol = 0.08, delay = (i - 1) * 0.085 }
end
sound.define("win", win)

-- four notes down, one every 95 ms
local lose = {}
for i, f in ipairs({ 330, 293.66, 246.94, 196 }) do
  lose[i] = { wave = "sawtooth", freq = f, dur = 0.18, vol = 0.045, delay = (i - 1) * 0.095 }
end
sound.define("lose", lose)
