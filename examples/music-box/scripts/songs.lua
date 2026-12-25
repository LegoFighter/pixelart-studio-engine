-- The four tunes of the Music Box, written for the Engine: one for the title, one for calm play, one for danger, one
-- for a victory. Each is a table for music.define (see "Music" in the Lua reference); nothing else plays them.
-- A line has one word for each step: a note begins, "-" lets it go on, "." rests, "x" strikes a drum, "|" is a bar line.

-- the drums all four share: a thud that falls, a burst of noise over a short tone, a hiss
local kick = { wave = "sine", freq = 140, to = 46, decay = 0.24, vol = 1 }
local snare = {
  { wave = "noise", filter = { freq = 1900, q = 0.7 }, decay = 0.17, vol = 0.9 },
  { wave = "triangle", freq = 210, to = 130, decay = 0.1, vol = 0.5 },
}
local hat = { wave = "noise", filter = { freq = 9000, q = 0.8 }, decay = 0.05, vol = 0.4 }

local songs = {}

-- Lanterns: warm and open, in G. Two bars of the accompaniment, then two melodies in turn.
songs.title = {
  tempo = 104, steps = 2,
  instruments = {
    lead = {
      { wave = "square", vol = 0.42, decay = 0.6, sustain = 0.55, release = 0.12 },
      { wave = "triangle", tune = 12, vol = 0.22, decay = 0.4, sustain = 0.4, release = 0.12 },
    },
    arp = { wave = "square", vol = 0.4, decay = 0.35, sustain = 0, filter = { freq = 1200, q = 0.6 } },
    pad = { wave = "triangle", vol = 0.2, attack = 0.12, decay = 0.5, sustain = 0.7, release = 0.3 },
    bass = { wave = "triangle", vol = 0.95, decay = 0.7, sustain = 0.6, release = 0.06 },
    kick = kick, snare = snare, hat = hat,
  },
  patterns = {
    intro = {
      arp = "G3 B3 D4 B3 G3 B3 D4 B3 | A3 C4 D4 C4 A3 C4 D4 F#4",
      bass = "G2 - - - - - - - | D3 - - - - - - -",
      hat = "x . x . x . x .",
    },
    a = {
      lead = [[ B4 - D5 - G5 - - F#5 | E5 - D5 - A4 - - . | B4 - D5 - G5 - A5 - | G5 - E5 - C5 - - .
              | B4 - D5 - G5 - - A5 | B5 - A5 - F#5 - - . | E5 - G5 - E5 - C5 - | D5 - - - A4 - - - ]],
      arp = [[ G3 B3 D4 B3 G3 B3 D4 B3 | F#3 A3 D4 A3 F#3 A3 D4 A3 | G3 B3 E4 B3 G3 B3 E4 B3 | G3 C4 E4 C4 G3 C4 E4 C4
             | G3 B3 D4 B3 G3 B3 D4 B3 | F#3 A3 D4 A3 F#3 A3 D4 A3 | G3 C4 E4 C4 G3 C4 E4 C4 | A3 D4 F#4 D4 A3 D4 F#4 D4 ]],
      bass = [[ G2 - - G2 - - D3 - | F#2 - - F#2 - - A2 - | E2 - - E2 - - B2 - | C3 - - C3 - - G2 -
              | G2 - - G2 - - D3 - | D3 - - D3 - - A2 - | C3 - - C3 - - G2 - | D3 - - D3 - - F#2 - ]],
      kick = "x . . . x . . . | x . . x x . . .",
      snare = ". . x . . . x .",
      hat = "x x x x x x x x",
    },
    b = {
      lead = [[ G5 - F#5 G5 B5 - G5 - | F#5 - E5 D5 B4 - - . | E5 - D5 E5 G5 - E5 - | D5 - - - B4 - D5 -
              | C5 - B4 C5 E5 - C5 - | B4 - A4 G4 E4 - - . | G4 - C5 - E5 - G5 - | F#5 - E5 - D5 - C5 - ]],
      pad = [[ G3+B3+E4:8 | F#3+B3+D4:8 | G3+C4+E4:8 | G3+B3+D4:8
             | A3+C4+E4:8 | G3+B3+E4:8 | G3+C4+E4:8 | A3+D4+F#4:8 ]],
      bass = [[ E2 - - - B2 - E3 - | B2 - - - F#2 - B2 - | C3 - - - G2 - C3 - | G2 - - - D3 - G2 -
              | A2 - - - E3 - A2 - | E2 - - - B2 - E3 - | C3 - - - G2 - C3 - | D3 - - - A2 - F#2 - ]],
      kick = "x . . . x . . .",
      snare = ". . x . . . x . | . . x . . . x . | . . x . . . x . | . . x . . . x x",
      hat = ". x . x . x . x",
    },
  },
  order = { "intro", "a", "b" }, loop = 2,
}

-- Slow River: quiet, in C, with room between the notes. Three more channels, pulse, drum and tick, follow the same
-- chords and make it tense; the game keeps them at 0 until it needs them.
songs.calm = {
  tempo = 80, steps = 2,
  instruments = {
    bell = {
      { wave = "sine", vol = 0.6, decay = 1.6, sustain = 0, release = 0.6 },
      { wave = "triangle", tune = 12, vol = 0.12, decay = 0.7, sustain = 0, release = 0.3 },
    },
    pad = { wave = "triangle", vol = 0.26, attack = 0.5, decay = 1, sustain = 0.8, release = 0.9 },
    bass = { wave = "triangle", vol = 0.75, attack = 0.02, decay = 1.5, sustain = 0.5, release = 0.2 },
    pulse = { wave = "sawtooth", vol = 0.7, decay = 0.22, sustain = 0, filter = { freq = 420, q = 0.8 } },
    drum = { wave = "sine", freq = 110, to = 48, decay = 0.3, vol = 0.9 },
    tick = { wave = "noise", filter = { freq = 5200, q = 2 }, decay = 0.05, vol = 0.7 },
  },
  patterns = {
    a = {
      bell = [[ . . E5 - G5 - - - | A5 - G5 - E5 - - - | . . C5 - E5 - - . | D5 - - - - - . .
              | . . E5 - G5 - - - | B5 - A5 - G5 - - - | . . A5 - G5 - E5 - | D5 - - - G4 - - - ]],
      pad = [[ E3+G3+B3:8 | E3+G3+C4:8 | E3+A3+C4:8 | D3+G3+B3:8 | E3+G3+C4:8 | D3+G3+B3:8 | E3+A3+C4:8 | D3+G3+B3:8 ]],
      bass = [[ C3 - - - - - G2 - | A2 - - - - - E2 - | F2 - - - - - C3 - | G2 - - - - - D3 -
              | C3 - - - - - G2 - | E2 - - - - - B2 - | F2 - - - - - C3 - | G2 - - - - - B2 - ]],
      pulse = [[ C3 C3 C3 C3 C3 C3 C3 C3 | A2 A2 A2 A2 A2 A2 A2 A2 | F2 F2 F2 F2 F2 F2 F2 F2 | G2 G2 G2 G2 G2 G2 G2 G2
               | C3 C3 C3 C3 C3 C3 C3 C3 | E2 E2 E2 E2 E2 E2 E2 E2 | F2 F2 F2 F2 F2 F2 F2 F2 | G2 G2 G2 G2 G2 G2 B2 B2 ]],
      drum = "x . . x x . . .",
      tick = "x x . x x x . x",
    },
    b = {
      bell = [[ C5 - - E5 A5 - - - | G5 - - E5 B4 - - - | A4 - - C5 E5 - - - | G4 - - - - - . .
              | D5 - - F5 A5 - - - | G5 - - E5 C5 - - - | A4 - C5 - E5 - C5 - | D5 - - - . . . . ]],
      pad = [[ E3+A3+C4:8 | E3+G3+B3:8 | F3+A3+C4:8 | E3+G3+C4:8 | F3+A3+D4:8 | E3+A3+C4:8 | F3+A3+C4:8 | D3+G3+B3:8 ]],
      bass = [[ A2 - - - - - E3 - | E2 - - - - - B2 - | F2 - - - - - C3 - | C3 - - - - - G2 -
              | D3 - - - - - A2 - | A2 - - - - - E2 - | F2 - - - - - A2 - | G2 - - - - - G2 - ]],
      pulse = [[ A2 A2 A2 A2 A2 A2 A2 A2 | E2 E2 E2 E2 E2 E2 E2 E2 | F2 F2 F2 F2 F2 F2 F2 F2 | C3 C3 C3 C3 C3 C3 C3 C3
               | D3 D3 D3 D3 D3 D3 D3 D3 | A2 A2 A2 A2 A2 A2 A2 A2 | F2 F2 F2 F2 F2 F2 F2 F2 | G2 G2 G2 G2 G2 G2 G2 G2 ]],
      drum = "x . . x x . . .",
      tick = "x x . x x x . x",
    },
  },
  order = { "a", "b" },
}

-- Under the Ice: fast, in E minor with the flat second that pulls down. A riff, a melody over broken chords, and a
-- middle part where one line climbs by half steps over a bass that stays.
songs.danger = {
  tempo = 152, steps = 2,
  instruments = {
    lead = {
      { wave = "sawtooth", vol = 0.34, decay = 0.4, sustain = 0.6, release = 0.08 },
      { wave = "square", tune = 0.08, vol = 0.24, decay = 0.4, sustain = 0.5, release = 0.08 },
    },
    arp = { wave = "square", vol = 0.45, decay = 0.2, sustain = 0, filter = { freq = 1500, q = 0.6 } },
    stab = { wave = "sawtooth", vol = 0.5, decay = 0.35, sustain = 0, filter = { freq = 800, q = 0.6 } },
    bass = {
      { wave = "triangle", vol = 0.9, decay = 0.25, sustain = 0.4, release = 0.03 },
      { wave = "sawtooth", vol = 0.35, decay = 0.2, sustain = 0.2, release = 0.03, filter = { freq = 380, q = 0.7 } },
    },
    kick = kick, snare = snare, hat = hat,
  },
  patterns = {
    riff = {
      lead = [[ E4 - - G4 F4 - E4 - | B4 - - - A4 G4 F4 - | E4 - - G4 F4 - E4 - | D4 - F4 - E4 - - .
              | G4 - - C5 B4 - G4 - | A4 - - D5 C5 - A4 - | B4 - - E5 D5 - B4 - | D#5 - - - F#5 - D#5 - ]],
      bass = [[ E2 E2 E3 E2 F2 E2 E3 E2 | E2 E2 E3 E2 C3 B2 A2 F2 | E2 E2 E3 E2 F2 E2 E3 E2 | D3 D3 A2 D2 E2 E2 E3 E2
              | C3 C3 G2 C3 G2 C3 G2 C3 | D3 D3 A2 D3 A2 D3 A2 D3 | E2 E2 E3 E2 G2 E2 E3 E2 | B2 B2 F#2 B2 B2 F#2 B2 B2 ]],
      kick = "x . . x x . x .",
      snare = ". . x . . . x .",
      hat = "x x x x x x x x",
    },
    chase = {
      lead = [[ E5 - - - - - D5 - | C5 - - - - - B4 - | A4 - - - C5 - E5 - | D#5 - - - - - B4 -
              | G5 - - - - - F#5 - | E5 - - - - - C5 - | A4 - - - C5 - F5 - | F#5 - - - D#5 - B4 - ]],
      arp = [[ E4 G4 B4 E5 B4 G4 E4 G4 | E4 G4 C5 E5 C5 G4 E4 G4 | E4 A4 C5 E5 C5 A4 E4 A4 | F#4 B4 D#5 F#5 D#5 B4 F#4 B4
             | E4 G4 B4 E5 B4 G4 E4 G4 | E4 G4 C5 E5 C5 G4 E4 G4 | F4 A4 C5 F5 C5 A4 F4 A4 | F#4 B4 D#5 F#5 D#5 B4 F#4 B4 ]],
      bass = [[ E2 E2 E2 E2 E2 E2 D3 B2 | C3 C3 C3 C3 C3 C3 C3 B2 | A2 A2 A2 A2 A2 A2 A2 A2 | B2 B2 B2 B2 B2 B2 A2 F#2
              | E2 E2 E2 E2 E2 E2 D3 B2 | C3 C3 C3 C3 C3 C3 C3 G2 | F2 F2 F2 F2 F2 F2 F2 F2 | B2 B2 B2 B2 B2 B2 A2 F#2 ]],
      kick = "x . x . x . x .",
      snare = [[ . . x . . . x . | . . x . . . x . | . . x . . . x . | . . x . . . x x
               | . . x . . . x . | . . x . . . x . | . . x . . . x . | . . x . x x x x ]],
      hat = ". x . x . x . x",
    },
    climb = {
      lead = "E4:8 | F4:8 | F#4:8 | G4:8 | G#4:8 | A4:8 | A#4:8 | B4:8",
      stab = "E3+B3 . . E3+B3 . . . . | . . E3+B3 . . . E3+B3 .",
      bass = "E2 - - - - - - - | E2 - - - - - E2 E2",
      kick = "x . . . x . . . | x . . . x . . . | x . . . x . . . | x . . . x . x x",
      hat = "x x x x x x x x",
    },
  },
  order = { "riff", "chase", "climb", "chase" },
}

-- Home with the Light: three steps a beat, so it swings, in D. Two bars of a call, then a dance that goes round.
songs.victory = {
  tempo = 126, steps = 3,
  instruments = {
    lead = {
      { wave = "square", vol = 0.42, decay = 0.4, sustain = 0.6, release = 0.1 },
      { wave = "triangle", tune = 12, vol = 0.25, decay = 0.3, sustain = 0.4, release = 0.1 },
    },
    strum = { wave = "triangle", vol = 0.36, decay = 0.3, sustain = 0 },
    bass = { wave = "triangle", vol = 0.95, decay = 0.5, sustain = 0.5, release = 0.06 },
    kick = kick, snare = snare, hat = hat,
  },
  patterns = {
    call = {
      lead = "D4 F#4 A4 D5 - F#5 E5 - D5 A5 - - | B5 - A5 G5 - B5 A5 - G5 F#5 - -",
      strum = "A3+D4+F#4:12 | B3+D4+G4:6 A3+C#4+G4:3 A3+D4+F#4:3",
      bass = "D3 - - D3 - - D3 - - A2 - - | G2 - - G2 - - A2 - - D3 - -",
      snare = ". . . . . . . . . . . . | x . . x . . x . x x x x",
    },
    dance = {
      lead = [[ F#5 - - A5 - F#5 D5 - - F#5 - A5 | B5 - - A5 - G5 B4 - - D5 - G5
              | E5 - - G5 - E5 C#5 - - E5 - A4 | D5 - - F#5 - A5 D5 - - - - .
              | D5 - - F#5 - D5 B4 - - D5 - F#5 | G5 - - F#5 - E5 D5 - - B4 - D5
              | E5 - - G5 - B5 A5 - - G5 - E5 | D5 - - A4 - F#4 D4 - - A4 - D5 ]],
      strum = [[ . . . A3+D4+F#4 - A3+D4+F#4 . . . A3+D4+F#4 - . | . . . B3+D4+G4 - B3+D4+G4 . . . B3+D4+G4 - .
               | . . . A3+C#4+E4 - A3+C#4+E4 . . . A3+C#4+E4 - . | . . . A3+D4+F#4 - A3+D4+F#4 . . . A3+D4+F#4 - .
               | . . . B3+D4+F#4 - B3+D4+F#4 . . . B3+D4+F#4 - . | . . . B3+D4+G4 - B3+D4+G4 . . . B3+D4+G4 - .
               | . . . B3+E4+G4 - B3+E4+G4 . . . A3+C#4+E4 - . | . . . A3+D4+F#4 - A3+D4+F#4 A3+D4+F#4 - - . . A3+D4+F#4 ]],
      bass = [[ D3 - - - - A2 D3 - - - - A2 | G2 - - - - D3 G2 - - - - B2 | A2 - - - - E3 A2 - - - - C#3 | D3 - - - - A2 D3 - - - - A2
              | B2 - - - - F#2 B2 - - - - F#2 | G2 - - - - D3 G2 - - - - D3 | E2 - - - - B2 A2 - - - - C#3 | D3 - - A2 - - D3 - - - - A2 ]],
      kick = "x . . . . . x . . . . x",
      snare = ". . . x . . . . . x . .",
      hat = "x . x x . x x . x x . x",
    },
  },
  order = { "call", "dance" }, loop = 2,
}

return songs
