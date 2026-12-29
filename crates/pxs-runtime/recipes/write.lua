-- recipes.write: a field for a name or a word. On a computer it is typed: large and small letters, signs, Backspace
-- takes one away, Enter is done. Where somebody taps, letters stand under it, large enough for a thumb, with a key that
-- deletes and one that is done; a pad or a gamepad moves a mark over them. Its colours are the HUD's (recipes.hud).
--
--   local write = require("recipes.write")
--   write.open({ title = "What is your name?", text = hero.name }, function(name) hero.name = name end)
--   function update(dt)
--     if write.update(dt) then return end                    -- true while somebody writes: the game waits
--   end
--   function draw() write.draw() end                         -- last
--
-- write.open(opts, done)  opens it; done(text) is called when the player is done. opts, all of them may be left out:
--     title       what is asked for, above the field
--     text        what stands in it to begin with
--     most, least how many letters it takes (12), and how many it wants (1; 0: it may stay empty)
--     signs       the letters and signs it takes, in capitals (small ones are the same): "ABCDEF0123". Without them all
--                 that is typed, and write.letters() with a space to tap
--     capitals    true: all that is written becomes a capital
--     words       {done = "OK", delete, space}: the words on the three keys below the letters
--     colours     {bg, border, hi, bright, shadow, gold} instead of the HUD's
--     y           the top of the field
-- write.update(dt)        true while it is open; call it in every step, so it knows whether somebody taps
-- write.draw()
-- write.close()           puts it away without calling done
-- write.letters()         A to Z, what the player's language has beyond them (the letters of Russian, Ukrainian, Greek,
--                         Hebrew or Arabic instead, where that is it), - and '
local hud = require("recipes.hud")

local S = {}
local BOOK = { font = "book" }
local on                 -- what is open
local tapped = false     -- the letters are shown: a finger, a click or a pad was there after the last typed letter
local fingers = {}       -- those that were on the picture in the last step

-- the alphabet of a language that has one of its own, what others have beyond A to Z, and which small letter belongs to
-- which capital
local OWN = { ru = "АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ", uk = "АБВГҐДЕЄЖЗИІЇЙКЛМНОПРСТУФХЦЧШЩЬЮЯ",
  el = "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩ", he = "אבגדהוזחטיכךלמםנןסעפףצץקרשת", ar = "ابتثجحخدذرزسشصضطظعغفقكلمنهوىيةءآأإؤئ" }
local MORE = {
  de = "ÄÖÜẞ", fr = "ÀÂÇÈÉÊËÎÏÔŒÙÛ", es = "ÁÉÍÑÓÚÜ", pt = "ÀÁÂÃÇÉÊÍÓÔÕÚ", it = "ÀÈÉÌÒÙ", pl = "ĄĆĘŁŃÓŚŹŻ",
  cs = "ÁČĎÉĚÍŇÓŘŠŤÚŮÝŽ", sk = "ÁÄČĎÉÍĽŇÓÔŠŤÚÝŽ", hu = "ÁÉÍÓÖŐÚÜŰ", ro = "ÂĂÎȘȚ", tr = "ÇĞİÖŞÜ", vi = "ĂÂĐÊÔƠƯ",
  sv = "ÅÄÖ", fi = "ÅÄÖ", da = "ÆØÅ", no = "ÆØÅ", nb = "ÆØÅ", nn = "ÆØÅ", is = "ÁÆÐÉÍÓÖÞÚÝ", hr = "ČĆĐŠŽ", sl = "ČŠŽ",
}
local PAIRS = "ÀàÁáÂâÃãÄäÅåÆæÇçÈèÉéÊêËëÌìÍíÎîÏïÐðÑñÒòÓóÔôÕõÖöØøÙùÚúÛûÜüÝýÞþŸÿĂăĄąĆćČčĎďĐđĘęĚěĞğĽľŁłŃńŇňŐőŒœŘřŚśŞşŠšŤť"
  .. "ŮůŰűŹźŻżŽžƠơƯưȘșȚțẞß"
  .. "АаБбВвГгҐґДдЕеЁёЄєЖжЗзИиІіЇїЙйКкЛлМмНнОоПпРрСсТтУуФфХхЦцЧчШшЩщЪъЫыЬьЭэЮюЯя"
  .. "ΑαΒβΓγΔδΕεΖζΗηΘθΙιΚκΛλΜμΝνΞξΟοΠπΡρΣσΤτΥυΦφΧχΨψΩωΆάΈέΉήΊίΌόΎύΏώΪϊΫϋ"
local SMALL, LARGE = {}, {}
local function pair(text)
  local large
  for _, c in utf8.codes(text) do
    c = utf8.char(c)
    if large then SMALL[large], LARGE[c], large = c, large, nil else large = c end
  end
end
pair(PAIRS)
if game.language == "tr" then SMALL["I"], LARGE["ı"], SMALL["İ"], LARGE["i"] = "ı", "I", "i", "İ" end

local function small(c) return SMALL[c] or c:lower() end
local function large(c) return LARGE[c] or c:upper() end

function S.letters()
  local own = OWN[game.language]
  return (own or "ABCDEFGHIJKLMNOPQRSTUVWXYZ" .. (MORE[game.language] or "")) .. "-'"
end

-- the keys to tap: as large as there is room for under the field, at most 28 pixels
local function lay(o)
  local signs, takes = {}, nil
  if o.signs then takes = {} end
  for _, c in utf8.codes(o.signs or S.letters()) do
    c = utf8.char(c)
    if takes then takes[small(c)] = true end
    if c ~= " " then signs[#signs + 1] = c end
  end
  o.takes = takes
  o.rows = o.title and gfx.wrap(o.title, game.width - 32, BOOK) or {}
  o.step = 11   -- (a title in Thai, Arabic or Hindi needs more: signs stand over and under the letters)
  for _, row in ipairs(o.rows) do o.step = math.max(o.step, select(2, gfx.measure(row .. "\n", BOOK)) - 7) end
  o.h = #o.rows * o.step + 34
  local W, room = game.width - 4, game.height - (o.y or 2) - o.h - 6
  local size, cols, lines = 28, 1, 1
  while true do
    cols = math.max(1, math.min(#signs, W // (size + 1)))
    lines = math.ceil(#signs / cols)
    if (lines + 1) * (size + 1) <= room or size <= 9 then break end
    size = size - 1
  end
  local step = size + 1
  local x, y = (game.width - cols * step) // 2, game.height - 2 - (lines + 1) * step
  o.y = o.y or math.max(2, (y - o.h) // 2)
  o.keys = {}
  for i, c in ipairs(signs) do
    local row, col = (i - 1) // cols, (i - 1) % cols
    local short = row == lines - 1 and (lines * cols - #signs) * step // 2 or 0
    o.keys[i] = { sign = c, x = x + col * step + short, y = y + row * step, w = size, h = size }
  end
  local below = not takes or takes[" "] and true
  below = below and { "delete", "space", "done" } or { "delete", "done" }
  local w = math.max(cols * step, math.min(W, 150)) // #below
  for i, what in ipairs(below) do
    o.keys[#o.keys + 1] = { what = what, x = (game.width - w * #below) // 2 + (i - 1) * w, y = y + lines * step, w = w - 1, h = size }
  end
end

function S.open(opts, done)
  local o = {}
  for k, v in pairs(opts or {}) do o[k] = v end
  o.text, o.most, o.done, o.at, o.held = tostring(o.text or ""), o.most or 12, done, game.time, 0
  lay(o)
  on = o
end

function S.close() on = nil end

-- the letter as it would be written now: a name begins large and goes on small
local function written(c)
  local begins = on.text == "" or on.text:find("[ '-]$")
  return (on.capitals or begins) and large(c) or small(c)
end

local function add(c)
  if on.capitals then c = large(c) end
  -- (what the font draws: the letters of every language in Latin letters, those of Russian, Ukrainian and Greek, and signs;
  -- then Hebrew, Arabic, Hindi, Thai, kana, Chinese and Korean)
  local n = utf8.codepoint(c)
  local known = n < 0x7F or n >= 0xC0 and n < 0x180 or n >= 0x1EA0 and n < 0x1EFA or SMALL[c] or LARGE[c] or c == "ς"
    or n >= 0x5D0 and n <= 0x5EA or n >= 0x621 and n <= 0x669 or ("پچژکگی"):find(c, 1, true) or n >= 0x901 and n <= 0x96F
    or n >= 0xE01 and n <= 0xE5B or n >= 0x3041 and n <= 0x30FC or n >= 0x4E00 and n <= 0x9FFF or n >= 0xAC00 and n <= 0xD7A3
    or ("‘’“”„«»–—…¿¡€£§°"):find(c, 1, true)
  if on.takes then known = on.takes[small(c)] end
  if c == " " and (on.text == "" or on.text:sub(-1) == " ") then known = false end
  if known and utf8.len(on.text) < on.most then on.text = on.text .. c end
end

local function delete() on.text = on.text:sub(1, (utf8.offset(on.text, -1) or 1) - 1) end

local function done()
  local text, call = on.text:gsub(" $", ""), on.done
  if utf8.len(text) < (on.least or 1) then on.no = game.time return end
  on = nil
  if call then call(text) end
end

local function press(k)
  k.lit = game.time
  if k.sign then add(written(k.sign)) elseif k.what == "space" then add(" ") elseif k.what == "delete" then delete() else done() end
end

local function key_at(x, y)
  for _, k in ipairs(on.keys) do
    if x >= k.x and x <= k.x + k.w and y >= k.y and y <= k.y + k.h then return k end
  end
end

-- the nearest key that way
local function beside(k, dx, dy)
  local best, far = k, math.huge
  for _, o in ipairs(on.keys) do
    local x, y = o.x + o.w / 2 - k.x - k.w / 2, o.y - k.y
    local d = math.abs(x) + math.abs(y) * 99
    if (dy == 0 and y == 0 and x * dx > 0 or y * dy > 0) and d < far then best, far = o, d end
  end
  return best
end

function S.update(dt)
  -- where something came down in this step: fingers, or a click
  local taps, now, shown = {}, {}, tapped
  for _, f in ipairs(input.touches()) do
    now[f.id], tapped = true, true
    if not fingers[f.id] then taps[#taps + 1] = f end
  end
  fingers = now
  if not on then return false end
  if on.at == game.time then return true end   -- (opened in this very step: its key is not for the field)
  if #taps == 0 and input.pressed("mouse:left") then
    local x, y = input.mouse()
    taps[1], tapped = { x = x, y = y }, true
  end
  for _, t in ipairs(shown and taps or {}) do
    local k = key_at(t.x, t.y)
    on.mark = nil
    if k then press(k) end
    if not on then return true end
  end
  local typed = input.typed()
  if typed ~= "" then
    tapped, on.mark = false, nil
    for _, c in utf8.codes(typed) do add(utf8.char(c)) end
  elseif input.pressed("key:enter") then
    done()
    return true
  elseif input.pressed("back") then
    delete()
  else
    -- (a key that writes nothing: the arrows, a pad, a gamepad)
    local dx = (input.pressed("right") and 1 or 0) - (input.pressed("left") and 1 or 0)
    local dy = (input.pressed("down") and 1 or 0) - (input.pressed("up") and 1 or 0)
    if dx ~= 0 or dy ~= 0 or input.pressed("action") then
      tapped = true
      if not on.mark then on.mark = on.keys[1]
      elseif input.pressed("action") then press(on.mark)
      else on.mark = beside(on.mark, dx, dy) end
      if not on then return true end
    end
  end
  -- Backspace, or a finger on its key, goes on after a while
  local x, y, down = input.mouse()
  local k = shown and down and key_at(x, y)
  on.held = (input.down("key:backspace") or k and k.what == "delete") and on.held + dt or 0
  if on.held > 0.5 then on.held = on.held - 0.07 delete() end
  return true
end

local function picture()
  local function colour(name) return on.colours and on.colours[name] or hud[name] end
  local function words(text, x, y, w, h, c)   -- in the middle of a box, twice the size where it fits
    local o = { font = "book", align = "center", shadow = colour("shadow"), size = h >= 18 and gfx.measure(text, { font = "book", size = 2 }) <= w - 4 and 2 or 1 }
    gfx.text(x + w // 2, y + (h - 7 * o.size) // 2, text, c, o)
    return o.size
  end
  local w = 168
  for _, row in ipairs(on.rows) do w = math.max(w, gfx.measure(row, BOOK) + 20) end
  w = math.min(w, game.width - 8)
  local x, y = (game.width - w) // 2, on.y
  local back = gfx.mix(colour("bg"), colour("bg"), 0) .. "ee"   -- (a name of the palette too)
  gfx.panel(x, y, w, on.h, back, colour("border"), colour("hi"))
  for i, row in ipairs(on.rows) do
    gfx.text(game.width // 2, y + 7 + (i - 1) * on.step + (on.step - 11), row, colour("bright"), { font = "book", align = "center", shadow = colour("shadow") })
  end
  y = y + #on.rows * on.step + 7
  local text = on.text
  while gfx.measure(text, BOOK) > w - 24 do text = text:sub(utf8.offset(text, 2)) end   -- (its end is where one writes)
  local size = words(text, x + 8, y, w - 20, 18, colour("bright"))
  local no = on.no and game.time - on.no < 0.3
  gfx.rect(x + 8, y + 21, w - 16, 1, no and "#e83b59" or colour("gold"))
  if math.floor(game.time * 2) % 2 == 0 and utf8.len(on.text) < on.most then
    local wide = gfx.measure(text, { font = "book", size = size })
    gfx.rect(x + 8 + (w - 20) // 2 - wide // 2 + wide + size, y + 1, size, 16, colour("gold"))
  end
  if not tapped then return end
  local names = on.words or {}
  for _, k in ipairs(on.keys) do
    local lit = k == on.mark or k.lit and game.time - k.lit < 0.12
    local text = k.sign and written(k.sign) or names[k.what] or ({ delete = "←", space = "␣", done = "OK" })[k.what]
    gfx.panel(k.x, k.y, k.w, k.h, back, lit and colour("gold") or colour("border"), colour("hi"))
    words(text, k.x, k.y, k.w, k.h, lit and colour("gold") or k.what == "done" and colour("gold") or colour("bright"))
  end
end

-- (all of it in screen pixels over the game, and the pen is put back)
function S.draw()
  if not on then return end
  local wl, ww, wb = gfx.layer(), gfx.world(false), gfx.blend("normal")
  picture()
  gfx.layer(wl); gfx.world(ww); gfx.blend(wb)
end

return S
