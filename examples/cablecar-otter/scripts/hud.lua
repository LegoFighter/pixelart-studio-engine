-- The strip at the top: hearts, the pack of snowballs, skiers saved on this peak, how far the otter and the
-- avalanche are on the way to the chalet, the peak, the combo and the score. It does not move with the shake.
local exact = require("exact")
local heart = require("art.heart")

local round = exact.round
local max = math.max

local W = 384
local TINY = { font = "tiny" }
local SCORE = { align = "right", shadow = "ink" }
local BAR_X, BAR_Y, BAR_W = 132, 6, 104

local M = {}

local function share(v, of)
  local f = v / max(1, of)
  if f < 0 then return 0 end
  if f > 1 then return 1 end
  return f
end

function M.draw(st, rules)
  local o = st.otter
  gfx.rect(0, 0, W, 17, "#142638ec")
  gfx.rect(0, 17, W, 1, "steelMid")

  for i = 0, rules.MAX_HEARTS - 1 do
    heart(6 + i * 9, 5, i < o.hearts and "full" or "empty")
  end

  for i = 0, rules.MAX_SNOWBALLS - 1 do
    local cx, cy = 42 + i * 9, 8
    local ready = i < o.snowballs
    gfx.circle(cx, cy, 3, "ink")
    gfx.circle(cx, cy, 2, ready and "snowPure" or "slateMid")
    if ready then gfx.pixel(cx - 1, cy - 1, "iceBright") end
  end

  -- a small skier and "saved/waiting"
  gfx.rect(74, 4, 5, 2, "amberBright")
  gfx.rect(74, 6, 5, 5, "tealBright")
  gfx.frame(73, 3, 7, 9, "ink")
  gfx.pixel(76, 6, "furBelly")
  gfx.text(83, 6, string.format("%d/%d", st.peak_saved, st.peak_skiers), "tealBright", TINY)

  -- the way to the chalet: snow fills it from the left as the avalanche comes, the red mark is the otter
  gfx.rect(BAR_X - 1, BAR_Y - 1, BAR_W + 2, 7, "ink")
  gfx.rect(BAR_X, BAR_Y, BAR_W, 5, "slateDeep")
  local snow = round(share(st.avalanche_x, st.chalet_x) * BAR_W)
  if snow > 0 then
    gfx.rect(BAR_X, BAR_Y, snow, 5, "snowLight")
    gfx.rect(BAR_X + max(0, snow - 2), BAR_Y, 2, 5, "snowPure")
  end
  local mark = BAR_X + round(share(o.x, st.chalet_x) * (BAR_W - 3))
  gfx.rect(mark - 1, BAR_Y - 1, 4, 7, "ink")
  gfx.rect(mark, BAR_Y, 2, 5, "scarfRed")
  gfx.pixel(mark, BAR_Y + 1, "goldBright")
  gfx.rect(BAR_X + BAR_W - 3, BAR_Y - 1, 3, 7, "goldBright")

  gfx.text(250, 6, string.format("P%d", st.peak), "iceBright", TINY)
  if st.combo > 1 then gfx.text(270, 6, string.format("X%d", st.combo), "goldBright", TINY) end
  gfx.text(W - 6, 5, string.format("%06d", st.score), "snowPure", SCORE)
end

return M
