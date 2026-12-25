-- What lies over the game: the banner that names a peak, the panel between two peaks, the two endings, and the
-- card of controls. All of it in screen pixels, over the HUD, untouched by the shake.
local floor = math.floor

local W = 384
local MID = W / 2
local TITLE = { align = "center", shadow = "ink" }
local TINY_MIDDLE = { font = "tiny", align = "center" }
local TINY = { font = "tiny" }
local PANEL = "#142638"

local M = {}

-- whether the card of controls is open
M.open = false

-- The overlay that belongs to the state of the game, if any.
function M.draw(st, rules)
  if st.status == "playing" and st.banner_timer > 0 then
    local label = string.format("PEAK %d: %s", st.peak, rules.PEAK_NAMES[st.peak] or "ALPINE RUN")
    local w = gfx.measure(label) + 18
    gfx.panel(floor((W - w) / 2), 24, w, 17, PANEL .. "e0", "goldBright", "steelBright")
    gfx.text(MID, 29, label, "snowPure", TITLE)
  elseif st.status == "peak_clear" then
    gfx.panel(96, 68, 192, 46, PANEL .. "ec", "goldBright", "snowCream")
    gfx.text(MID, 77, string.format("PEAK %d EVACUATED!", st.peak), "goldBright", TITLE)
    gfx.text(MID, 92, string.format("SKIERS SAVED: %d/%d", st.peak_saved, st.peak_skiers), "tealBright", TITLE)
    gfx.text(MID, 104, "NEXT CABLEWAY LOADING...", "snowLight", TINY_MIDDLE)
  elseif st.status == "victory" then
    gfx.panel(74, 48, 236, 114, PANEL .. "f2", "goldBright", "snowPure")
    gfx.text(MID, 58, "SUMMIT EVACUATION COMPLETE!", "goldBright", TITLE)
    gfx.text(MID, 78, string.format("SCORE %d", st.score), "snowPure", TITLE)
    gfx.text(MID, 91, string.format("BEST  %d", st.best), "goldPale", TITLE)
    gfx.text(MID, 107, string.format("SKIERS EVACUATED: %d", st.rescued_total), "tealBright", TITLE)
    gfx.text(MID, 123, string.format("COUNTERWEIGHT SHIFTS: %d  HOISTS: %d", st.shifts, st.catapults), "iceBright", TINY_MIDDLE)
    if floor(st.time * 3) % 2 == 0 then gfx.text(MID, 142, "PRESS SPACE OR R TO PLAY AGAIN", "goldBright", TITLE) end
  elseif st.status == "gameover" then
    gfx.panel(82, 52, 220, 108, PANEL .. "f2", "redBright", "redHot")
    gfx.text(MID, 63, "BURIED BY AVALANCHE!", "redHot", TITLE)
    gfx.text(MID, 82, string.format("SCORE %d", st.score), "snowPure", TITLE)
    gfx.text(MID, 95, string.format("BEST  %d", st.best), "goldPale", TITLE)
    gfx.text(MID, 111, string.format("PEAK %d/%d \u{b7} SAVED %d", st.peak, rules.MAX_PEAKS, st.rescued_total), "tealBright", TITLE)
    if floor(st.time * 3) % 2 == 0 then gfx.text(MID, 138, "PRESS SPACE OR R TO RETRY", "goldBright", TITLE) end
  end
end

-- ---- the card of controls (H or ?)

local CARD_X, CARD_Y, CARD_W, CARD_H = 26, 38, 332, 136
local PLAY_W, PLAY_H = 44, 15
local PLAY_X, PLAY_Y = CARD_X + CARD_W - PLAY_W - 10, CARD_Y + CARD_H - PLAY_H - 8

local ROWS = {
  { keys = { "A / D", "ARROWS" }, label = "RUN, PUMP SWING AND DRIVE GONDOLA" },
  { keys = { "SPACE", "Z", "CLICK" }, label = "JUMP, CLAMP CABLE AND GONDOLA SWING" },
  { keys = { "X", "SHIFT", "RIGHT-CLICK" }, label = "HURL HEAVY SNOWBALL (COUNTERWEIGHT!)" },
  { keys = { "R" }, label = "RESTART RUN" },
  { keys = { "M" }, label = "SOUND ON AND OFF" },
}

function M.help()
  gfx.rect(0, 0, W, 216, "#060910b8")
  gfx.panel(CARD_X, CARD_Y, CARD_W, CARD_H, "#121829", "#080b12", "slateLight")
  gfx.text(CARD_X + 10, CARD_Y + 9, "CABLECAR OTTER \u{b7} CONTROLS", "goldBright", { shadow = "ink" })
  for i, row in ipairs(ROWS) do
    local y = CARD_Y + 12 + i * 17
    local x = CARD_X + 10
    for _, key in ipairs(row.keys) do
      local w = gfx.measure(key, TINY) + 6
      gfx.panel(x, y - 2, w, 11, "slateDeep", "steelDark", false)
      gfx.text(x + 3, y + 1, key, "snowCream", TINY)
      x = x + w + 3
    end
    gfx.text(CARD_X + 106, y, row.label, "snowLight")
  end
  gfx.text(CARD_X + 10, PLAY_Y + 4, "ANY KEY OR CLICK TO PLAY \u{b7} ? FOR CONTROLS", "steelMid")
  gfx.panel(PLAY_X, PLAY_Y, PLAY_W, PLAY_H, "redMid", "ink", "redHot")
  gfx.text(PLAY_X + PLAY_W / 2, PLAY_Y + 4, "PLAY", "snowPure", TITLE)
end

-- Whether a press at (x, y) closes the open card: anywhere beside it, or on its PLAY button.
function M.help_closes_at(x, y)
  local inside = x >= CARD_X and x < CARD_X + CARD_W and y >= CARD_Y and y < CARD_Y + CARD_H
  local on_play = x >= PLAY_X and x < PLAY_X + PLAY_W and y >= PLAY_Y and y < PLAY_Y + PLAY_H
  return on_play or not inside
end

return M
