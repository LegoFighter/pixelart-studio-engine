-- recipes.popups: numbers and words that rise where something happened (our own pixel games: pixel-core, juice.ts, and
-- Glass Parry's addPopup): they climb 22 px a second for 0.85 s in the tiny font with a dark shadow, never past the
-- screen's edge, and stack instead of overlapping.
--
--   local pop = require("recipes.popups")
--   pop.add(x, y, "+120", "#ffd75e")                          -- world position
--   pop.add(x, y, "PHASE 2!", "#ff5c8a", { big = true })      -- the 5 x 7 font: the words that matter
--   pop.add(x, y, "COMBO X" .. n, "#ffd452", { replace = "COMBO" })  -- counts up in place instead of stacking
--   pop.update(dt) in update, pop.draw() in draw
local U = {}
local list = {}

function U.add(x, y, text, color, o)
  o = o or {}
  text = tostring(text)
  local W, H = game.width, game.height
  local ox, oy = camera.x - W / 2, camera.y - H / 2
  local font = not o.big and "tiny" or nil
  local m = math.max(34, math.floor(gfx.measure(text, { font = font }) / 2) + 2) -- (a long word stays on the screen too)
  local sx = math.max(m, math.min(W - m, x - ox))
  local sy = math.max(32, math.min(H - 28, y - oy))
  if o.replace then
    for _, p in ipairs(list) do
      if p.text:sub(1, #o.replace) == o.replace and math.abs(p.x - sx) < 64 then
        p.text, p.c, p.x, p.y, p.t, p.font = text, color or p.c, sx, sy, 0.85, font
        return
      end
    end
  end
  for _, p in ipairs(list) do
    if math.abs(p.x - sx) < 52 and math.abs(p.y - sy) < 10 then sy = math.min(sy, p.y - 10) end
  end
  if #list >= 24 then table.remove(list, 1) end
  list[#list + 1] = { x = sx, y = sy, text = text, c = color or "#ffffff", t = 0.85, font = font }
end

function U.update(dt)
  for i = #list, 1, -1 do
    local p = list[i]
    p.t = p.t - dt
    p.y = p.y - 22 * dt
    if p.t <= 0 then table.remove(list, i) end
  end
end

function U.draw()
  local was = gfx.world(false) -- (screen positions, worked out when they were added)
  for _, p in ipairs(list) do
    gfx.text(math.floor(p.x + 0.5), math.floor(p.y + 0.5), p.text, p.c, { align = "center", shadow = "#080a12dc", font = p.font })
  end
  gfx.world(was)
end

function U.clear() list = {} end

return U
