-- recipes.screens: the frames around a game (our own pixel games, Glass Parry's overlays): a panel with a
-- 1 px border and a light line under its top, centred words with a shadow, small lines in the tiny font, a prompt that
-- blinks twice a second, a dimmed screen under an end panel, a whole end card in one call, and a lock so a button
-- still held from playing does not skip the result. Its colours are the game's palette's when it names them (hudBg,
-- hudBorder, hudHi, hudShadow, like recipes.hud), else Glass Parry's.
--
--   local ui = require("recipes.screens")
--   ui.card("SKIFF SHATTERED", { "DEFEATED BY THE CRUISER", "SCORE 1200   BEST 4000" },
--           { colour = "#e83b59", prompt = "PRESS Z TO RETRY" })      -- a dimmed screen, a panel, a title, lines
--   ui.panel(x, y, w, h)                       -- fill, border and highlight have defaults
--   ui.center(y, "TOTAL SPACE", "#ffd75e", 2)   -- size 2: the title, with its shadow
--   ui.line(y, "ALL 3 BOSSES SHATTERED", "#54d8ff")  -- a small line in the tiny font
--   ui.prompt(y, "PRESS Z TO START")
--   ui.dim(0.58)                                -- under an end panel
--   ui.bar(x, y, w, h, frac, "#ff4f6a", nil, { 0.66, 0.33 })  -- a health bar with marks
--   if ui.ready(stateT, 1.2) and input.pressed("action") then ... end
--
-- ui.card(title, lines, opts): opts {colour (the border and the title, gold), size = 1 (the title's; 2 a title
-- screen), light (the line under the top), dim = 0.58 (false: none), prompt, promptColour, blink = true, y (its top;
-- centred when left out), w (at least)}. lines are strings, or {text, colour}; one too long for the screen goes on in the
-- next. The panel grows round what it holds.
local S = {}

local function pal(name, d) return palette[name] or d end
S.ink = pal("hudBg", "#0d0c24")
S.edge = pal("hudBorder", "#3a3673")
S.light = pal("hudHi", "#6d68ba")
S.shadow = pal("hudShadow", "#14091a")
S.gold = pal("hudGold", "#ffd452")

-- (everything here is drawn in screen pixels over the game, wherever the game's pen stands: the pen is put back after)
local function onScreen(f, ...)
  local wl, ww = gfx.layer(), gfx.world(false)
  local a, b = f(...)
  gfx.layer(wl); gfx.world(ww)
  return a, b
end

-- pixel-core's panel (gfx.panel) in this recipe's colours, a little see-through: the light line sits under the top
-- border, 2 px in (light = false: none)
function S.panel(x, y, w, h, fill, edge, light)
  if light == nil then light = S.light end
  onScreen(gfx.panel, x, y, w, h, fill or (gfx.mix(S.ink, S.ink, 0) .. "ee"), edge or S.edge, light)
end

-- how wide gfx.text draws it (the 5 x 7 font: 6 px a character; size 2 twice that)
function S.width(text, size) return (gfx.measure(tostring(text), size or 1)) end

function S.center(y, text, color, size)
  onScreen(gfx.text, math.floor(game.width / 2), y, text, color or "#ffffff", { size = size or 1, align = "center", shadow = S.shadow })
end

function S.line(y, text, color)
  onScreen(gfx.text, math.floor(game.width / 2), y, text, color or "#dff8ff", { align = "center", font = "tiny" })
end

function S.prompt(y, text, color)
  if math.floor(game.time * 2) % 2 == 0 then S.center(y, text, color or "#4effb8") end
end

function S.dim(a)
  onScreen(gfx.rect, 0, 0, game.width, game.height, pal("sky0", "#070717") .. string.format("%02x", math.floor((a or 0.58) * 255)))
end

function S.bar(x, y, w, h, frac, color, back, marks, markColor)
  onScreen(function()
    gfx.rect(x - 1, y - 1, w + 2, h + 2, S.shadow)
    gfx.rect(x, y, w, h, back or "#2b1429")
    local fw = math.floor(w * math.max(0, math.min(1, frac)) + 0.5)
    if fw > 0 then
      gfx.rect(x, y, fw, h, color or "#ff4f6a")
      if h > 2 then gfx.rect(x, y, fw, 1, "#f4feff") end
    end
    for _, m in ipairs(marks or {}) do
      gfx.rect(x + math.floor(w * m), y - 2, 1, h + 4, markColor or S.gold)
    end
  end)
end

function S.card(title, lines, o)
  o = o or {}
  local rows = {}
  for _, l in ipairs(lines or {}) do
    local t, c = l, nil
    if type(l) == "table" then t, c = l[1], l[2] end
    local wide = gfx.measure(t, { font = "tiny" }) > game.width - 12
    for _, row in ipairs(wide and gfx.wrap(t, game.width - 24, { font = "tiny" }) or { t }) do rows[#rows + 1] = { row, c } end
  end
  lines = rows
  local colour, size = o.colour or o.color or S.gold, o.size or 1
  local tw = gfx.measure(title, size)
  local w = math.max(o.w or 0, tw + 40)
  for _, l in ipairs(lines) do w = math.max(w, gfx.measure(l[1], { font = "tiny" }) + 24) end
  if o.prompt then w = math.max(w, gfx.measure(o.prompt, 1) + 24) end
  w = math.min(game.width - 8, w + w % 2)
  local h = 10 + 7 * size + 8 + #lines * 12 + (o.prompt and 16 or 0) + 6
  local x, y = math.floor((game.width - w) / 2), o.y or math.floor((game.height - h) / 2)
  if o.dim ~= false then S.dim(o.dim or 0.58) end
  S.panel(x, y, w, h, nil, colour, o.light or "#f4feff")
  S.center(y + 10, title, colour, size)
  local ly = y + 10 + 7 * size + 8
  for _, l in ipairs(lines) do
    S.line(ly, l[1], l[2])
    ly = ly + 12
  end
  if o.prompt then
    if o.blink == false then S.center(ly + 4, o.prompt, o.promptColour or "#4effb8") else S.prompt(ly + 4, o.prompt, o.promptColour) end
  end
  return x, y, w, h
end

-- true once `t` seconds in a state are past `lock` (1.2 s after an end, 0.45 s after a title)
function S.ready(t, lock) return t >= (lock or 1.2) end

return S
