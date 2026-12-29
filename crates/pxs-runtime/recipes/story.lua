-- recipes.story: plays data/story.json, which the Engine's Story page and the maker's agent write: who is in the
-- game, its quests, its dialogues. A dialogue opens at the bottom of the screen, its lines come letter by letter in the
-- font for reading, answers are chosen with up and down, or with a click or a finger on one; an answer can lead on, open
-- a quest or finish one. Which quests are open and done is kept in the game's save under "story". Its colours are the
-- HUD's (recipes.hud).
--
--   local story = require("recipes.story")
--   function update(dt)
--     if story.update(dt) then return end                    -- true while somebody talks: the game waits
--     if near and input.pressed("action") then story.with("runa") end   -- what she has to say now
--   end
--   function draw() story.draw() end                         -- last
--
-- story.talk(id)          opens a dialogue; false when there is none, or its condition does not hold
-- story.with(character)   opens the last dialogue in the story that this character has now; false when there is none
-- story.update(dt)        true while a dialogue is open; "action" or a click on the box goes on, "back" skips to the end
--                         of a line
-- story.draw(opts)        opts {y (its top), h (it grows where the text needs more), speed = 40 letters a second}
-- story.state(quest)      "new", "open" or "done"
-- story.open(quest)       opens it: true, or false while something before it is not done or it is no longer new
-- story.finish(quest)     marks it done: true when it was not yet
-- story.quests(state)     the quests in that state, in the story's order (all of them without one)
-- story.character(id), story.quest(id), story.dialogue(id)   as they stand in the file
-- story.reset()           a new game: every quest is new again
local hud = require("recipes.hud")

local S = { on = nil }
local BOOK = { font = "book" }
local touched = false   -- fingers play this game: the answers stand further apart
local data = game.data("story") or {}

local function find(list, id)
  for _, v in ipairs(data[list] or {}) do
    if v.id == id then return v end
  end
end

function S.character(id) return find("characters", id) end
function S.quest(id) return find("quests", id) end
function S.dialogue(id) return find("dialogues", id) end

function S.state(id) return save.get("story", {})[id] or "new" end

local function keep(id, state)
  local all = save.get("story", {})
  all[id] = state
  save.set("story", all)
end

function S.open(id)
  local q = S.quest(id)
  if not q or S.state(id) ~= "new" then return false end
  for _, before in ipairs(q.after or {}) do
    if S.quest(before) and S.state(before) ~= "done" then return false end
  end
  keep(id, "open")
  return true
end

function S.finish(id)
  if not S.quest(id) or S.state(id) == "done" then return false end
  keep(id, "done")
  return true
end

function S.quests(state)
  local out = {}
  for _, q in ipairs(data.quests or {}) do
    if not state or S.state(q.id) == state then out[#out + 1] = q end
  end
  return out
end

function S.reset() save.clear("story"); S.on = nil end

local function holds(d)
  local w = d.when
  return not w or not w.quest or S.state(w.quest) == (w.is or "done")
end

local function room() return game.width - 32 end

local function wrapped(text, w) return gfx.wrap((tostring(text or ""):gsub("%s+", " ")), w, BOOK) end

-- How far apart rows stand: 11, and 16 where one has Thai, Arabic or Hindi with signs over and under the letters.
local function apart_in(rows)
  local text = table.concat(rows, " ")
  return select(2, gfx.measure(text .. "\n", BOOK)) - select(2, gfx.measure(text, BOOK))
end

local function say(d)
  S.on = { d = d, line = 1, shown = 0, pick = 1 }
  return true
end

function S.talk(id)
  local d = S.dialogue(id)
  return d ~= nil and holds(d) and #(d.lines or {}) > 0 and say(d)
end

function S.with(who)
  local list = data.dialogues or {}
  for i = #list, 1, -1 do
    if list[i].who == who and holds(list[i]) and #(list[i].lines or {}) > 0 then return say(list[i]) end
  end
  return false
end

-- Whether a row is read from the right, as Hebrew and Arabic are: then it begins there.
local function turned(rows) return (rows[1] or ""):find("^[^%a]*[\xD6-\xDB]") ~= nil end
local RIGHT = { font = "book", align = "right" }
local function row_at(x, y, row, colour, from_right)
  if from_right then hud.text(game.width - x, y, row, colour, RIGHT) else hud.text(x, y, row, colour, BOOK) end
end

-- The first n bytes of a row, and never half a letter: ä is two bytes.
local function begun(row, n)
  n = math.max(0, math.min(n, #row))
  while n > 0 and (row:byte(n + 1) or 0) & 0xC0 == 0x80 do n = n - 1 end
  return row:sub(1, n)
end

-- Where the mouse or a finger is: the number of an answer, 0 for the rest of the box, nil beside it (as last drawn).
local function under(on, x, y)
  local b = on.box
  if not b or x < 6 or x >= game.width - 6 or y < b.y - 8 or y >= b.y + b.h then return nil end
  for i, a in ipairs(b.answers) do
    if y >= a.y and y < a.y + a.h then return i end
  end
  return 0
end

function S.update(dt)
  touched = touched or #input.touches() > 0
  local on = S.on
  if not on then return false end
  local lines, answers = on.d.lines, on.d.answers or {}
  local text = table.concat(wrapped(lines[on.line].text, room()), " ")
  local whole, last = on.shown >= #text, on.line == #lines
  on.shown = on.shown + dt * (S.speed or 40)
  local mx, my = input.mouse()
  local at = under(on, mx, my)
  local click = input.pressed("mouse:left") and at
  if on.mx and (on.mx ~= mx or on.my ~= my) or click then on.pick = at and at > 0 and at or on.pick end
  on.mx, on.my = mx, my
  if whole and last and #answers > 0 then
    if input.pressed("down") then on.pick = on.pick % #answers + 1 end
    if input.pressed("up") then on.pick = (on.pick - 2) % #answers + 1 end
  end
  if input.pressed("back") and not whole then on.shown = #text end
  if input.pressed("action") or click then
    if not whole then
      on.shown = #text
    elseif not last then
      on.line, on.shown = on.line + 1, 0
    elseif click ~= 0 or #answers == 0 then   -- (beside the answers a click chooses none)
      local a = answers[on.pick]
      S.on = nil
      if a then
        if a.opens then S.open(a.opens) end
        if a.finishes then S.finish(a.finishes) end
        if a.to then S.talk(a.to) end
      end
    end
  end
  return true
end

function S.draw(opts)
  local on = S.on
  if not on then return end
  opts = opts or {}
  S.speed = opts.speed or S.speed
  local line, answers = on.d.lines[on.line], on.d.answers or {}
  local rows = wrapped(line.text, room())
  local whole = on.shown >= #table.concat(rows, " ")
  local choose = whole and on.line == #on.d.lines and #answers > 0
  local said, n = {}, #rows   -- (the answers' rows, and how many there are with those of the line)
  local step, more = apart_in(rows), choose and 18 or 14
  for i, a in ipairs(choose and answers or {}) do
    said[i] = wrapped(a.text, room() - 10)
    step = math.max(step, apart_in(said[i]))
    n = n + #said[i]
  end
  -- (rows are 11 apart, and 10 where the game's own box has no room for that)
  if step == 11 and more + n * 11 > (opts.h or game.height - (opts.y or 14)) then step = 10 end
  local h = math.max(opts.h or 46, more + n * step)
  local apart = 0   -- a thumb wants 24 pixels for an answer, if the screen has them
  if touched and choose then
    apart = math.max(0, math.min(24 - step, (game.height - 24 - more - n * step) // #answers))
    h = math.max(h, more + n * step + #answers * apart)
  end
  local y = math.max(0, opts.y and math.min(opts.y, game.height - h) or game.height - h - 6)
  on.box = { y = y, h = h, answers = {} }
  hud.panel(6, y, game.width - 12, h)
  local who = S.character(line.by or on.d.who)
  if who and who.name then
    local name = tostring(who.name)
    local w = gfx.measure(name)
    local x = turned(rows) and game.width - w - 20 or 10
    hud.panel(x, y - 8, w + 10, 13)
    hud.text(x + 5, y - 5, name, hud.gold)
  end
  local left, ty = math.floor(on.shown), y + 10
  local from_right = turned(rows)
  for _, row in ipairs(rows) do
    row_at(16, ty, begun(row, left), nil, from_right)
    left, ty = left - #row - 1, ty + step
  end
  if choose then
    ty = ty + 2
    for i, rows in ipairs(said) do
      local tall = #rows * step + apart
      on.box.answers[i] = { y = ty, h = tall }
      if apart > 4 then hud.panel(12, ty, game.width - 24, tall - 2, i == on.pick and hud.gold, false) end
      local at = ty + 2 + apart // 2
      local from_right = turned(rows)
      if i == on.pick then
        if from_right then hud.text(game.width - 16, at, "<", hud.gold, { align = "right" }) else hud.text(16, at, ">", hud.gold) end
      end
      for _, row in ipairs(rows) do
        row_at(26, at, row, i == on.pick and hud.bright or hud.dim, from_right)
        at = at + step
      end
      ty = ty + tall
    end
  elseif whole and math.floor(game.time * 2) % 2 == 0 then
    hud.text(game.width - 20, y + h - 11, ">", hud.gold)
  end
end

return S
