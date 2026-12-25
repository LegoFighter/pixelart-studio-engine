-- recipes.story: plays data/story.json, which the Engine's Story page and the maker's agent write: who is in the
-- game, its quests, its dialogues. A dialogue opens at the bottom of the screen, its lines come letter by letter,
-- answers are chosen with up and down; an answer can lead on, open a quest or finish one. Which quests are open and
-- done is kept in the game's save under "story". Its colours are the HUD's (recipes.hud).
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
-- story.update(dt)        true while a dialogue is open; "action" goes on, "back" skips to the end of a line
-- story.draw(opts)        opts {y (its top), h, speed = 40 letters a second}
-- story.state(quest)      "new", "open" or "done"
-- story.open(quest)       opens it: true, or false while something before it is not done or it is no longer new
-- story.finish(quest)     marks it done: true when it was not yet
-- story.quests(state)     the quests in that state, in the story's order (all of them without one)
-- story.character(id), story.quest(id), story.dialogue(id)   as they stand in the file
-- story.reset()           a new game: every quest is new again
local hud = require("recipes.hud")

local S = { on = nil }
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

local function wrapped(text, w)
  local rows, row = {}, ""
  for word in tostring(text or ""):gmatch("%S+") do
    local longer = row == "" and word or row .. " " .. word
    if row ~= "" and gfx.measure(longer) > w then
      rows[#rows + 1], row = row, word
    else
      row = longer
    end
  end
  rows[#rows + 1] = row
  return rows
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

local function room() return game.width - 32 end

-- The first n bytes of a row, and never half a letter: ä is two bytes.
local function begun(row, n)
  n = math.max(0, math.min(n, #row))
  while n > 0 and (row:byte(n + 1) or 0) & 0xC0 == 0x80 do n = n - 1 end
  return row:sub(1, n)
end

function S.update(dt)
  local on = S.on
  if not on then return false end
  local lines, answers = on.d.lines, on.d.answers or {}
  local text = table.concat(wrapped(lines[on.line].text, room()), " ")
  local whole, last = on.shown >= #text, on.line == #lines
  on.shown = on.shown + dt * (S.speed or 40)
  if whole and last and #answers > 0 then
    if input.pressed("down") then on.pick = on.pick % #answers + 1 end
    if input.pressed("up") then on.pick = (on.pick - 2) % #answers + 1 end
  end
  if input.pressed("back") and not whole then on.shown = #text end
  if input.pressed("action") then
    if not whole then
      on.shown = #text
    elseif not last then
      on.line, on.shown = on.line + 1, 0
    else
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
  local h = opts.h or math.max(46, 14 + #rows * 10 + (choose and #answers * 10 + 4 or 0))
  local y = opts.y or game.height - h - 6
  hud.panel(6, y, game.width - 12, h)
  local who = S.character(line.by or on.d.who)
  if who and who.name then
    local name = tostring(who.name)
    local w = gfx.measure(name)
    hud.panel(10, y - 8, w + 10, 13)
    hud.text(15, y - 5, name, hud.gold)
  end
  local left, ty = math.floor(on.shown), y + 10
  for _, row in ipairs(rows) do
    hud.text(16, ty, begun(row, left))
    left, ty = left - #row - 1, ty + 10
  end
  if choose then
    for i, a in ipairs(answers) do
      local at = ty + 4 + (i - 1) * 10
      if i == on.pick then hud.text(16, at, ">", hud.gold) end
      hud.text(26, at, tostring(a.text or ""), i == on.pick and hud.bright or hud.dim)
    end
  elseif whole and math.floor(game.time * 2) % 2 == 0 then
    hud.text(game.width - 20, y + h - 11, ">", hud.gold)
  end
end

return S
