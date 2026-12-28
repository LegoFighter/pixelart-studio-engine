-- What a game shows that has scripts/sprites.lua and nothing in its main.lua yet: its sprites side by side, each at work,
-- as large as they all fit. The engine runs this after sprites.lua and hands it `made()`, the list of what the scripts made:
-- name, w, h, ax, ay, dirs and anims (name, frames, once) of each.
local made = ...

local W, H = game.width, game.height
local GROUND, SHADE, PANEL, EDGE = "#0e1018", "#0a0b11", "#1a1d2a", "#262a3b"
local NAME, ANIM, HINT = "#f2efe6", "#ffb86b", "#6f7590"
local BOOK = { font = "book" }
local PAD, GAP, WORDS, FOOT = 6, 8, 25, 18 -- round a sprite, between two, under each for its name, the last line
local HOLD = 2.4                           -- how long an animation is shown before the next, while nobody has pressed

local TEXTS = {
  en = { "turn", "next animation", "next page", "No sprites yet" },
  de = { "drehen", "nächste Animation", "nächste Seite", "Noch keine Sprites" },
  fr = { "tourner", "animation suivante", "page suivante", "Pas encore de sprites" },
  es = { "girar", "siguiente animación", "página siguiente", "Aún no hay sprites" },
  it = { "gira", "animazione successiva", "pagina successiva", "Ancora nessuno sprite" },
  pt = { "girar", "próxima animação", "próxima página", "Ainda sem sprites" },
  nl = { "draaien", "volgende animatie", "volgende pagina", "Nog geen sprites" },
  pl = { "obróć", "następna animacja", "następna strona", "Brak sprite'ów" },
  sv = { "vrid", "nästa animation", "nästa sida", "Inga sprites än" },
  ru = { "повернуть", "следующая анимация", "следующая страница", "Спрайтов пока нет" },
  uk = { "повернути", "наступна анімація", "наступна сторінка", "Спрайтів ще немає" },
}

local own = init -- (sprites.lua may make them in an init of its own)
local list, pages, page, nth, since, turn, step, hands_on

local function cut(text, most)
  if gfx.measure(text, BOOK) <= most then return text end
  while text ~= "" and gfx.measure(text .. "..", BOOK) > most do text = text:sub(1, (utf8.offset(text, -1) or 1) - 1) end
  return text .. ".."
end

-- Puts them side by side at a scale, in rows, and the rows on pages; how many pages that takes.
local function lay(scale)
  local rows, row = {}, nil
  for _, s in ipairs(list) do
    s.size = math.min(scale, (W - 2 * GAP - 2 * PAD) / s.w, (H - FOOT - 2 * GAP - WORDS - 2 * PAD) / s.h)
    if s.size < scale and scale > 1 then return math.huge end
    s.wide, s.high = math.ceil(math.max(s.w * s.size, s.words)) + 2 * PAD, math.ceil(s.h * s.size) + 2 * PAD
    if not row or row.wide + GAP + s.wide > W - 2 * GAP then
      row = { wide = -GAP, high = 0 }
      rows[#rows + 1] = row
    end
    row[#row + 1] = s
    row.wide, row.high = row.wide + GAP + s.wide, math.max(row.high, s.high)
  end
  local on, high = 1, -GAP
  local sheets = { { high = 0 } }
  for _, r in ipairs(rows) do
    if high + GAP + r.high + WORDS > H - FOOT - GAP and high > 0 then on, high = on + 1, -GAP end
    high = high + GAP + r.high + WORDS
    sheets[on] = sheets[on] or {}
    sheets[on].high = high
    table.insert(sheets[on], r)
  end
  for n, p in ipairs(sheets) do
    local y = (H - FOOT - p.high) // 2 + 2
    for _, r in ipairs(p) do
      local x = (W - r.wide) // 2
      for _, s in ipairs(r) do
        s.page, s.x, s.y, s.tall = n, x, y, r.high
        x = x + s.wide + GAP
      end
      y = y + r.high + WORDS + GAP
    end
  end
  return #sheets
end

-- Everybody goes on to their nth animation, from its beginning.
local function begin()
  since = 0
  for _, s in ipairs(list) do
    s.now = s.anims[(nth - 1) % #s.anims + 1]
    s.it.anim = ""
    s.it:play(s.now.name)
    s.word = cut(s.now.name, s.wide)
  end
end

function init()
  if own and #made() == 0 then own() end
  list = made()
  for _, s in ipairs(sprite.all()) do s:remove() end
  camera.x, camera.y, camera.zoom = W / 2, H / 2, 1
  local sides, most = 1, 0
  for _, s in ipairs(list) do
    s.title = cut(s.name, 90)
    s.words = gfx.measure(s.title, BOOK)
    sides, most = math.max(sides, s.dirs), math.max(most, #s.anims)
  end
  pages = 1
  for scale = 16, 1, -1 do
    pages = lay(scale)
    if pages == 1 then break end
  end
  for _, s in ipairs(list) do
    s.it = sprite.new(s.name, 0, 0)
    if s.size >= 1 then s.it.scale = s.size // 1 else s.it.sx, s.it.sy = s.size, s.size end
    s.it.x = s.x + (s.wide - s.w * s.size) // 2 + s.ax * s.size
    s.it.y = s.y + s.tall - PAD - s.h * s.size + s.ay * s.size
  end
  -- (two sides are right and left; the others begin with the one that looks at us)
  turn, step = sides == 2 and 90 or 0, 360 // sides
  page, nth = 1, 1
  hands_on = most < 2
  local say = TEXTS[game.language] or TEXTS.en
  local hints = {}
  if sides > 1 then hints[#hints + 1] = { input.name("left") .. " " .. input.name("right"), say[1] } end
  if most > 1 then hints[#hints + 1] = { input.name("action"), say[2] } end
  if pages > 1 then hints[#hints + 1] = { input.name("back"), say[3], pages = true } end
  hints.none = say[4]
  list.hints = hints
  if #list > 0 then begin() else print("scripts/sprites.lua makes no sprite yet: sprite.sheet(\"knight\", { … }) makes one (see “Sprites drawn in code” in the reference)") end
end

function update(dt)
  if #list == 0 then return end
  local side = (input.pressed("right") and 1 or 0) - (input.pressed("left") and 1 or 0)
  turn = (turn + side * step) % 360
  local on = (input.pressed("down") or input.pressed("action") or input.pressed("mouse:left")) and 1 or input.pressed("up") and -1 or 0
  if on ~= 0 then hands_on = true end
  if input.pressed("back") then page = page % pages + 1 end
  since = since + dt
  if not hands_on and since > HOLD then on = 1 end
  if on ~= 0 then
    nth = nth + on
    begin()
  end
  for _, s in ipairs(list) do
    s.it.visible = s.page == page
    s.it.angle = turn
    -- (what plays once is shown again after a rest on its last frame)
    if s.now.once and s.now.frames > 1 then
      s.rest = s.it.frame == s.now.frames - 1 and (s.rest or 0) + dt or 0
      if s.rest > 0.8 then
        s.it.anim = ""
        s.it.anim = s.now.name
      end
    end
  end
end

local function box(x, y, w, h, c)
  gfx.rect(x + 1, y, w - 2, h, c)
  gfx.rect(x, y + 1, w, h - 2, c)
end

function draw()
  gfx.layer(-100)
  gfx.gradient(0, 0, W, H, { GROUND, GROUND, SHADE })
  for _, s in ipairs(list) do
    if s.page == page then
      box(s.x, s.y, s.wide, s.tall, EDGE)
      box(s.x + 1, s.y + 1, s.wide - 2, s.tall - 2, PANEL)
    end
  end
  gfx.layer()
  local middle = { font = "book", align = "center" }
  for _, s in ipairs(list) do
    if s.page == page then
      gfx.text(s.x + s.wide // 2, s.y + s.tall + 3, s.title, NAME, middle)
      if #s.anims > 1 or s.now.name ~= "default" then gfx.text(s.x + s.wide // 2, s.y + s.tall + 14, s.word, ANIM, middle) end
    end
  end
  if #list == 0 then gfx.text(W // 2, H // 2 - 4, list.hints.none, HINT, middle) end
  -- the last line: what one can press, and on a narrow picture the keys alone
  local x, y, words = 0, H - 14, true
  local function line(put)
    local at = x
    for n, h in ipairs(list.hints) do
      if n > 1 then at = at + 14 end
      local key = gfx.measure(h[1], BOOK) + 6
      if put then
        box(at, y - 2, key, 11, EDGE)
        gfx.text(at + 3, y, h[1], NAME, BOOK)
      end
      at = at + key
      local what = (words and h[2] or "") .. (h.pages and (" %d/%d"):format(page, pages) or "")
      if what ~= "" then
        if put then gfx.text(at + 4, y, what, HINT, BOOK) end
        at = at + 4 + gfx.measure(what, BOOK)
      end
    end
    return at - x
  end
  if line() > W - 8 then words = false end
  x = (W - line()) // 2
  line(true)
end
