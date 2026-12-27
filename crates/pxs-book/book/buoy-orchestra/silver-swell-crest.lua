-- Rolling swell seen from above
-- Shows: one long wave crossing dark water from left to right, seen from above: a ragged white line of foam in
--   front, a pale cyan and a teal slope behind it, then a dark trough. The line of the crest bends like a bow,
--   further ahead in some rows than in others, and ripples as it runs.
-- How: the crest is a function: for every screen row one x. The rows of the grid each push it ahead by their own
--   number, and between two rows it goes over by smoothstep, so it bends without corners; a sine of y and time adds
--   a small ripple. Then each screen row is drawn alone, from the back to the front, as see-through bars that
--   overlap: trough, slope, pale slope, and three nearly solid pixels as the foam lip. Since every bar hangs on the
--   same x, the whole wave bends together. A second, faster sine lets single pixels of froth jump ahead of the lip.
--   Being see-through, it lies over any water.
-- Subjects: water, effect
-- Techniques: wave front, scanlines, smoothstep, alpha, layered bars, sine ripple, froth, additive light
-- Parameters: silver_swell_crest(beat, shift, grid_x, grid_y, cell_w, cell_h, rows, time, master): beat is how
--   many cells the wave has run (fractions move it smoothly), shift a list with one number a row, in cells: how far
--   the wave is ahead there (all 0: a straight front); the grid's top left corner, the size of a cell and the number
--   of rows give the place and the height; time in seconds; master: true for the great wave, false for a faint one.
-- From: Buoy Orchestra, https://pixelart.studio/games/buoy-orchestra

local pal = {
  swellShadow = "#0a1d30",
  swellTeal = "#4d95ba",
  swellCyan = "#8cd8f0",
  swellSilver = "#d4f2ff",
  swellWhite = "#ffffff",
  bioBright = "#9cfcff",
}

local SCREEN_W = 384 -- the wave ends 8 pixels before the screen's right edge

-- the two waves: how wide the trough and the slope are, how much of each colour is laid over (hex, or a fraction)
local GREAT = {
  ripple = 1.8,
  trough = 14, trough_colour = pal.swellShadow .. "8f", -- 0.56
  slope = 11, slope_colour = pal.swellTeal .. "85", -- 0.52
  near_colour = pal.swellCyan .. "cc", -- 0.8
  lip = pal.swellWhite, before = 0.92, at = 0.98, after = 0.82,
}
local FAINT = {
  ripple = 1.1,
  trough = 9, trough_colour = pal.swellShadow .. "57", -- 0.34
  slope = 6, slope_colour = pal.swellTeal .. "4d", -- 0.3
  near_colour = pal.swellCyan .. "7a", -- 0.48
  lip = pal.swellSilver, before = 0.65, at = 0.78, after = 0.45,
}

local function round(v)
  return math.floor(v + 0.5)
end

local function clamp(v, lo, hi)
  return math.max(lo, math.min(hi, v))
end

-- a bar 1 pixel high whose ends may lie between pixels
local function bar(x, y, w, c)
  gfx.rect(round(x), y, round(x + w) - round(x), 1, c)
end

local function silver_swell_crest(beat, shift, grid_x, grid_y, cell_w, cell_h, rows, time, master)
  local wave = master and GREAT or FAINT
  local first, last = grid_x - 4, SCREEN_W - 8 -- foam only between these

  -- the crest's x in the screen row y
  local function crest(y)
    local at = (y - grid_y) / cell_h - 0.5 -- 0 in the middle of the first row, 1 in the middle of the second
    local r0 = clamp(math.floor(at), 0, rows - 1)
    local r1 = clamp(r0 + 1, 0, rows - 1)
    local t = clamp(at - r0, 0, 1)
    local ahead = shift[r0 + 1] + (shift[r1 + 1] - shift[r0 + 1]) * (t * t * (3 - 2 * t))
    return grid_x + (beat + ahead + 0.5) * cell_w + math.sin(y * 0.22 + time * 5.2) * wave.ripple
  end

  for row = 0, rows * cell_h - 1 do
    local y = grid_y + row
    local x = crest(y)
    y = round(y)
    if x >= first - 16 and x <= last + 16 then
      bar(x - wave.trough - 3, y, wave.trough, wave.trough_colour)
      bar(x - wave.slope, y, wave.slope, wave.slope_colour)
      bar(x - 5, y, 6, wave.near_colour)

      local lip = round(x)
      if lip >= first and lip <= last then
        gfx.pixel(lip - 1, y, pal.swellSilver, wave.before)
        gfx.pixel(lip, y, wave.lip, wave.at)
        gfx.pixel(lip + 1, y, pal.swellSilver, wave.after)
        -- froth: single pixels ahead of the lip, where a fast sine is high
        local froth = math.sin((grid_y + row) * 0.55 + time * 9.5)
        if master and froth > 0.45 then
          gfx.pixel(lip + 2, y, pal.swellWhite, 0.9)
          local pen = gfx.blend("add")
          gfx.pixel(lip, y, pal.bioBright, 0.45)
          gfx.blend(pen)
          if froth > 0.82 then gfx.pixel(lip + 4, y, pal.swellSilver, 0.65) end
        elseif not master and froth > 0.65 then
          gfx.pixel(lip + 2, y, pal.swellCyan, 0.55)
        end
      end
    end
  end
end

return silver_swell_crest
