-- Music Box: four tunes for four moods of a game, with their patterns running and a switch for every channel.
-- An example of pixelart.studio Engine. It has no sound file: the tunes are written in songs.lua and played by the
-- Engine (see "Music" in the Lua reference).

local songs = require("songs")
for name, song in pairs(songs) do music.define(name, song) end

local TUNES = {
  { song = "title", name = "LANTERNS", rows = { "lead", "arp", "pad", "bass", "kick", "snare", "hat" } },
  { song = "calm", name = "SLOW RIVER", rows = { "bell", "pad", "bass", "pulse", "drum", "tick" } },
  { song = "danger", name = "UNDER THE ICE", rows = { "lead", "arp", "stab", "bass", "kick", "snare", "hat" } },
  { song = "victory", name = "HOME WITH THE LIGHT", rows = { "lead", "strum", "bass", "kick", "snare", "hat" } },
}
local TENSE = { "pulse", "drum", "tick" }     -- the channels that make the calm tune tense
local KEYS = { "q", "w", "e", "r", "t", "y", "u" }
local VOLUMES = { 1, 0.75, 0.5, 0.25, 0 }

local X0, Y0, ROW, NAMES_W = 7, 70, 16, 74     -- the grid
local BARS = 4                                 -- how many bars of a pattern it shows at once

local tune = 1          -- the tune asked for last
local at_bar = true     -- the next one waits for the bar line
local tense = false
local cursor = 1        -- the row the cursor is on
local held = false      -- the mouse button, the step before
local lines = {}        -- what each line of each pattern holds, read once

-- A line of notes as a list of { step, length, height }; a drum has the height 0.
local HEIGHT = { C = 0, D = 2, E = 4, F = 5, G = 7, A = 9, B = 11 }
local function read(line)
  local notes, step, sounding = {}, 0, {}
  for word in line:gsub("|", " "):gmatch("%S+") do
    local what, n = word:match("^(.-):(%d+)$")
    what, n = what or word, tonumber(n) or 1
    if what == "-" then
      for _, note in ipairs(sounding) do note.length = note.length + n end
    else
      sounding = {}
      for letter, bend, octave in what:gmatch("([A-G])([#b]?)(%d)") do
        local height = octave * 12 + HEIGHT[letter] + (bend == "#" and 1 or bend == "b" and -1 or 0)
        sounding[#sounding + 1] = { step = step, length = n, height = height }
      end
      if what == "x" then sounding[1] = { step = step, length = 1, height = 0 } end
      for _, note in ipairs(sounding) do notes[#notes + 1] = note end
    end
    step = step + n
  end
  return notes, step
end

-- What a channel plays in a pattern: its notes, how many steps its line has, its lowest and its highest note.
local function line_of(song, pattern, channel)
  local text = songs[song].patterns[pattern][channel]
  if not text then return nil end
  local key = song .. pattern .. channel
  if not lines[key] then
    local notes, steps = read(text)
    local low, high = 999, 0
    for _, n in ipairs(notes) do low, high = math.min(low, n.height), math.max(high, n.height) end
    lines[key] = { notes = notes, steps = steps, low = low, high = high }
  end
  return lines[key]
end

local function play(i)
  tune = i
  cursor = math.min(cursor, #TUNES[i].rows)
  music.play(TUNES[i].song, { at = at_bar and "bar" or "now" })
  -- (said in the same step, so the calm tune starts without the three from its first note)
  if TUNES[i].song == "calm" then music.channel(TENSE, tense and 1 or 0) end
end

local function toggle(i)
  local name = TUNES[tune].rows[i]
  if not name or not music.channel(name) then return end
  cursor = i
  music.channel(name, music.channel(name) > 0 and 0 or 1, { fade = 0.1 })
end

-- A direction, but not by its letter: W is a channel here.
local function arrow(name, letter)
  return input.pressed(name) and not input.pressed("key:" .. letter)
end

function init()
  play(1)
end

function update(dt)
  for i = 1, #TUNES do
    if input.pressed("key:" .. i) then play(i) end
  end
  for i, key in ipairs(KEYS) do
    if input.pressed("key:" .. key) then toggle(i) end
  end
  if arrow("left", "a") then play((tune - 2) % #TUNES + 1) end
  if arrow("right", "d") then play(tune % #TUNES + 1) end
  if arrow("up", "w") then cursor = (cursor - 2) % #TUNES[tune].rows + 1 end
  if arrow("down", "s") then cursor = cursor % #TUNES[tune].rows + 1 end
  if input.pressed("action") then toggle(cursor) end

  if input.pressed("key:n") and TUNES[tune].song == "calm" then
    tense = not tense
    music.channel(TENSE, tense and 1 or 0, { fade = 1.5 })
  end
  if input.pressed("key:b") then at_bar = not at_bar end
  if input.pressed("key:0") then
    if music.now() then music.stop({ fade = 0.8 }) else play(tune) end
  end
  if input.pressed("key:v") then
    for i, v in ipairs(VOLUMES) do
      if math.abs(v - music.volume()) < 0.01 then
        music.volume(VOLUMES[i % #VOLUMES + 1])          -- the Engine keeps it with the save by itself
        break
      end
    end
  end
  if input.pressed("key:m") then sound.mute(not sound.mute()) end
  if input.pressed("back") then sound.sfx("powerup") end -- X, or the second button of a touch screen

  -- a click or a tap on a tune or on a channel's name
  local mx, my, down = input.mouse()
  if down and not held then
    if my >= 26 and my < 46 and mx >= X0 and mx < X0 + 4 * 93 then play((mx - X0) // 93 + 1) end
    if my >= Y0 and mx < X0 + NAMES_W then toggle((my - Y0) // ROW + 1) end
  end
  held = down
end

function draw()
  local now = music.now()
  gfx.text(X0, 6, "MUSIC BOX", "text", { size = 2, shadow = "edge" })
  gfx.text(384 - X0, 6, now and TUNES[tune].name or "SILENCE", "lit", { align = "right" })
  for i, t in ipairs(TUNES) do
    local x, on = X0 + (i - 1) * 93, now and now.song == t.song
    gfx.rect(x, 26, 90, 20, on and "lit" or "panel")
    gfx.frame(x, 26, 90, 20, i == tune and "cursor" or "edge")
    gfx.text(x + 6, 33, i .. " " .. t.song, on and "dark" or "text")
  end

  -- the tune that sounds: its order, and four bars of its pattern with the step that is heard
  local t = TUNES[tune]
  if now then
    for _, one in ipairs(TUNES) do
      if one.song == now.song then t = one end
    end
    local song = songs[now.song]
    local x = X0
    for place, name in ipairs(song.order) do
      x = x + gfx.text(x, 54, name, place == now.place and "lit" or "hint") + 8
    end
    gfx.text(384 - X0, 54, "BAR " .. now.bar .. "  BEAT " .. now.beat, "dim", { align = "right" })
    local bar = song.steps * (song.beats or 4)
    local shown = bar * BARS
    local cell = (384 - 2 * X0 - NAMES_W) // shown
    local left, first = X0 + NAMES_W, (now.step - 1) // shown * shown
    for i, name in ipairs(t.rows) do
      local y = Y0 + (i - 1) * ROW
      local loud = t == TUNES[tune] and music.channel(name) or 1
      gfx.rect(left, y, shown * cell, ROW - 2, "panel")
      for b = 1, BARS - 1 do gfx.rect(left + b * bar * cell, y, 1, ROW - 2, "edge") end
      local line = line_of(now.song, now.pattern, name)
      if line then
        for round = 0, shown // line.steps do
          for _, n in ipairs(line.notes) do
            local step = n.step + (line.steps < shown and round * line.steps or 0) - (line.steps < shown and 0 or first)
            if step >= 0 and step < shown then
              local up = line.high > line.low and (n.height - line.low) / (line.high - line.low) or 0.4
              local here = now.step - 1 - first
              local sounds = loud > 0 and here >= step and here < step + n.length
              gfx.rect(left + step * cell, y + ROW - 5 - math.floor(up * (ROW - 6)), math.min(n.length, shown - step) * cell - 1, 2, sounds and "text" or loud > 0 and "note" .. i or "line")
            end
          end
        end
      end
    end
    gfx.rect(left + (now.step - 1 - first) * cell, Y0 - 2, 1, #t.rows * ROW + 2, "lit")
  end
  for i, name in ipairs(t.rows) do
    local y = Y0 + (i - 1) * ROW
    local loud = t == TUNES[tune] and music.channel(name) or 1
    if i == cursor then gfx.frame(X0, y - 1, NAMES_W - 4, ROW, "cursor") end
    gfx.text(X0 + 4, y + 3, KEYS[i], "hint")
    gfx.text(X0 + 16, y + 3, name, loud > 0 and "text" or "edge")
    gfx.rect(X0 + 54, y + 5, 12, 4, "line")
    gfx.rect(X0 + 54, y + 5, math.floor(12 * loud), 4, "note" .. i)
  end

  local y = 188
  local x = X0 + gfx.text(X0, y, "V MUSIC ", "hint")
  x = x + gfx.text(x, y, string.format("%d%%", math.floor(music.volume() * 100 + 0.5)), "lit") + 12
  x = x + gfx.text(x, y, "B CHANGES ", "hint")
  x = x + gfx.text(x, y, at_bar and "AT THE BAR" or "AT ONCE", "lit") + 12
  if TUNES[tune].song == "calm" then
    x = x + gfx.text(x, y, "N ", "hint")
    gfx.text(x, y, tense and "TENSE" or "CALM", "lit")
  end
  gfx.text(X0, y + 14, "0 STOP  X AN EFFECT  M " .. (sound.mute() and "SOUND OFF" or "SOUND ON"), "hint")
  gfx.text(384 - X0, y + 14, "ARROWS + SPACE", "hint", { align = "right" })
end
