-- The sixteen built-in effects, one family, soft: written the way a game writes its own, sound.define(name, voices), then
-- sound.sfx(name) wherever it sounds. A game that defines one of these names anew gets its own.
--
-- What makes them soft holds for any sound of a game: nothing begins within less than 5 ms (that would be a click), tones are
-- sines and triangles, noise lies in a low and rather narrow band (at most 1700 Hz, q 1.3 or more: above that it hisses), no tone
-- is louder than 0.06. A blow is felt in a low tone that falls, and the noise over it is only its breath. Such a band lets little
-- through, so its vol is larger than a tone's. What is heard all the time (step, click) is quieter than the rest, what happens
-- once in a while (win, chime) a little louder, and all the others are as loud as each other: tests/synth.rs holds them to it.
--
-- Until 2026-12-28 these were the effects of our small pixel games, whose engine still has them: require("pixelcore").SOUNDS.

sound.define("jump", {
  { wave = "triangle", freq = 262, to = 523, dur = 0.17, vol = 0.06, attack = 0.01 },
  { wave = "noise", dur = 0.11, vol = 0.08, attack = 0.025, filter = { freq = 620, q = 1.5 } },
})

sound.define("land", {
  { wave = "sine", freq = 190, to = 95, dur = 0.12, vol = 0.055, attack = 0.008 },
  { wave = "noise", dur = 0.09, vol = 0.11, attack = 0.01, filter = { freq = 420, q = 1.4 } },
})

sound.define("shoot", {
  { wave = "triangle", freq = 622, to = 262, dur = 0.14, vol = 0.055, attack = 0.007 },
  { wave = "noise", dur = 0.07, vol = 0.08, attack = 0.008, filter = { freq = 900, q = 1.5 } },
})

sound.define("hit", {
  { wave = "sine", freq = 220, to = 92, dur = 0.16, vol = 0.06, attack = 0.006 },
  { wave = "triangle", freq = 440, to = 208, dur = 0.09, vol = 0.03, attack = 0.006 },
  { wave = "noise", dur = 0.11, vol = 0.14, attack = 0.006, filter = { freq = 520, q = 1.4 } },
})

sound.define("parry", {
  { wave = "triangle", freq = 698, to = 1047, dur = 0.14, vol = 0.055, attack = 0.007 },
  { wave = "sine", freq = 1047, to = 1568, dur = 0.24, vol = 0.034, attack = 0.012, delay = 0.02 },
})

sound.define("pickup", {
  { wave = "triangle", freq = 523, to = 784, dur = 0.09, vol = 0.055, attack = 0.01 },
  { wave = "triangle", freq = 784, to = 1047, dur = 0.17, vol = 0.055, attack = 0.01, delay = 0.06 },
})

-- a small bell: its tone, the octave and the fifth over it, each gone sooner than the one below
sound.define("chime", {
  { wave = "sine", freq = 523.25, dur = 0.55, vol = 0.045, attack = 0.01 },
  { wave = "sine", freq = 1046.5, dur = 0.4, vol = 0.02, attack = 0.01 },
  { wave = "sine", freq = 1567.98, dur = 0.24, vol = 0.007, attack = 0.01 },
})

sound.define("powerup", {
  { wave = "triangle", freq = 330, to = 440, dur = 0.12, vol = 0.045, attack = 0.012 },
  { wave = "triangle", freq = 440, to = 660, dur = 0.13, vol = 0.045, attack = 0.012, delay = 0.075 },
  { wave = "triangle", freq = 660, to = 880, dur = 0.3, vol = 0.05, attack = 0.012, delay = 0.15 },
})

sound.define("click", { { wave = "triangle", freq = 440, to = 330, dur = 0.045, vol = 0.055, attack = 0.006 } })

sound.define("step", {
  { wave = "noise", dur = 0.07, vol = 0.06, attack = 0.014, filter = { freq = 480, q = 1.5 } },
  { wave = "sine", freq = 170, to = 115, dur = 0.06, vol = 0.014, attack = 0.012 },
})

-- the plunge, the water that closes over it, and one drop that comes back up
sound.define("splash", {
  { wave = "noise", dur = 0.2, vol = 0.09, attack = 0.012, filter = { freq = 860, q = 1.9 } },
  { wave = "noise", dur = 0.28, vol = 0.12, attack = 0.04, delay = 0.03, filter = { freq = 480, q = 1.7 } },
  { wave = "sine", freq = 330, to = 170, dur = 0.13, vol = 0.042, attack = 0.01 },
  { wave = "sine", freq = 390, to = 660, dur = 0.1, vol = 0.028, attack = 0.02, delay = 0.11 },
})

-- the knock, and three pieces of glass that fall after it
sound.define("shatter", {
  { wave = "noise", dur = 0.12, vol = 0.08, attack = 0.005, filter = { freq = 1500, q = 1.5 } },
  { wave = "sine", freq = 260, to = 110, dur = 0.12, vol = 0.045, attack = 0.006 },
  { wave = "triangle", freq = 1245, to = 932, dur = 0.12, vol = 0.026, attack = 0.006 },
  { wave = "sine", freq = 1661, to = 1319, dur = 0.14, vol = 0.017, attack = 0.006, delay = 0.045 },
  { wave = "sine", freq = 1109, to = 831, dur = 0.2, vol = 0.022, attack = 0.008, delay = 0.085 },
})

-- it swells and breaks off, as a sound played backwards does
sound.define("rewind", {
  { wave = "triangle", freq = 247, to = 740, dur = 0.26, vol = 0.034, attack = 0.13 },
  { wave = "sine", freq = 370, to = 1109, dur = 0.26, vol = 0.02, attack = 0.15, delay = 0.03 },
})

-- high, low, high, low: two notes that do not go together (a tritone), so it warns without being shrill
sound.define("alarm", {
  { wave = "triangle", freq = 494, to = 466, dur = 0.15, vol = 0.05, attack = 0.01 },
  { wave = "triangle", freq = 349, to = 330, dur = 0.15, vol = 0.05, attack = 0.01, delay = 0.1 },
  { wave = "triangle", freq = 494, to = 466, dur = 0.15, vol = 0.05, attack = 0.01, delay = 0.2 },
  { wave = "triangle", freq = 349, to = 330, dur = 0.2, vol = 0.05, attack = 0.01, delay = 0.3 },
})

-- four notes up, one every 90 ms, and the last one rings
local win = {}
for i, f in ipairs({ 523.25, 659.25, 783.99, 1046.5 }) do
  win[i] = { wave = "triangle", freq = f, dur = i == 4 and 0.5 or 0.26, vol = 0.045, attack = 0.01, delay = (i - 1) * 0.09 }
end
sound.define("win", win)

-- four notes down, one every 115 ms, and the last one sinks
local lose = {}
for i, f in ipairs({ 329.63, 293.66, 246.94, 196 }) do
  lose[i] = { wave = "triangle", freq = f, to = i == 4 and 185 or nil, dur = i == 4 and 0.5 or 0.24, vol = 0.045, attack = 0.014, delay = (i - 1) * 0.115 }
end
sound.define("lose", lose)
