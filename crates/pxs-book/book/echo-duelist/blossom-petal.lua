-- Falling blossom petals in the wind
-- Shows: pink blossom petals drifting through the air at night: near ones of four or five pixels in three pinks that
--   turn as they fall, and far ones of two pixels.
-- How: one call draws one petal; a flurry is a list of about 26 of them. A petal is no sprite that is rotated but
--   three small pictures, chosen by how far it is turned: tilted right, tilted left, seen from the front, each pale
--   pink where the light falls and dark pink at the lower edge. Its fall makes the wind: every petal has its own
--   phase that grows by 2.8 a second, x moves by -19 + sin(phase) * 9 pixels a second, y by 17, spin is sin(phase *
--   1.4); a petal that leaves the screen at the bottom or the side comes in again at the other end. Every third one
--   is large and is drawn last, in front of the people; the small ones behind them: that gives depth. A gust adds
--   speed that dies away again. The same with white and pale pink is cherry blossom, with yellow and red it is leaves
--   in autumn.
-- Subjects: plant, tree, weather, effect
-- Techniques: pixel, turned frames, particles, sine drift, wrap round, two depths, falling leaves
-- Parameters: blossom_petal(x, y, spin, large): where it is; spin from -1 to 1, how it is turned; large true for one
--   near the viewer, false for a far one.
-- From: Echo Duelist, https://pixelart.studio/games/echo-duelist

local colours = {
  a = "#b8376c", -- plum1
  b = "#f06da2", -- plum2
  c = "#ffc2dd", -- plum3
}

local small_flat = { "bc" }
local small_edge = { "b", "c" }

local tilted_right = {
  "ccb",
  ".ba",
}
local tilted_left = {
  "bc",
  "cb",
  ".a",
}
local from_the_front = { -- one pixel further left than the others
  ".cb",
  "bc.",
}

local function blossom_petal(x, y, spin, large)
  x, y = math.floor(x + 0.5), math.floor(y + 0.5)
  if not large then
    gfx.draw(gfx.art(spin > 0 and small_flat or small_edge, colours), x, y)
  elseif spin > 0.25 then
    gfx.draw(gfx.art(tilted_right, colours), x, y)
  elseif spin < -0.25 then
    gfx.draw(gfx.art(tilted_left, colours), x, y)
  else
    gfx.draw(gfx.art(from_the_front, colours), x - 1, y)
  end
end

return blossom_petal
