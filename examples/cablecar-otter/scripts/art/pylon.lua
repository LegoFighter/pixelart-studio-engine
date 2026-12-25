-- Pylon
-- Shows: a steel lattice pylon of a cableway, from its top down past the screen's lower edge: two legs that
--   spread towards the ground, cross-bracing, a crossarm with a cap of snow and a wheel on top whose spokes turn.
--   The middle pylon of a span is wider, with a red wheel and two small lamps that show which side is heavier.
-- How: the tower is drawn row by row: the legs stand 3 pixels from the middle at the top and up to 12 at the
--   bottom, each leg three pixels (ink outside, then two steels, lighter on the right); between them two pixels
--   move from side to side over every 12 rows and so draw the diagonals, and every twelfth row is a rung. The
--   wheel is three circles; its spokes are four lines from the hub at the wheel's angle plus quarter turns.
-- Subjects: building, machine, metal
-- Techniques: row by row, taper, lattice, circle, rotating lines, lit side
-- Parameters: pylon(sx, top_y, angle, centre, balance): the pylon's middle and its top on the screen; the
--   wheel's angle in radians; centre true for the middle pylon; balance above 0.12 lights its left lamp cyan,
--   below -0.12 the right one.
-- From: Cablecar Otter, https://pixelart.studio/games/cablecar-otter

local pal = {
  ink = "#0c1724",
  slateDeep = "#142638",
  slateMid = "#233f5c",
  steelDark = "#4b6782",
  steelMid = "#7697b5",
  steelBright = "#bcd6eb",
  snowPure = "#ffffff",
  iceCyan = "#35d4f2",
  redBright = "#f0323c",
  goldBright = "#ffd447",
}

local SCREEN_W, SCREEN_H = 384, 216 -- the screen this is laid out for

local function round(v)
  return math.floor(v + 0.5)
end

local function pylon(sx, top_y, angle, centre, balance)
  if sx < -26 or sx > SCREEN_W + 26 then return end
  local cx, top = round(sx), round(top_y)

  -- the tower, row by row down to below the screen
  local height = math.max(24, SCREEN_H + 4 - top)
  local spread = centre and 9 or 7
  for dy = 0, height - 1 do
    local y = top + dy
    local half = 3 + math.floor(dy / height * spread)
    gfx.pixel(cx - half - 1, y, pal.ink)
    gfx.pixel(cx - half, y, pal.steelMid)
    gfx.pixel(cx - half + 1, y, pal.steelDark)
    gfx.pixel(cx + half - 1, y, pal.steelDark)
    gfx.pixel(cx + half, y, pal.steelBright)
    gfx.pixel(cx + half + 1, y, pal.ink)

    -- the bracing: two pixels that cross from leg to leg over 12 rows, and a rung where they start again
    local rung = dy % 12
    local diag = round((rung / 11 * 2 - 1) * (half - 1))
    gfx.pixel(cx + diag, y, pal.steelDark)
    gfx.pixel(cx - diag, y, pal.steelMid)
    if rung == 0 and dy > 2 then
      gfx.rect(cx - half + 1, y, half * 2 - 1, 1, pal.slateMid)
    end
  end

  -- the crossarm with snow on it
  local arm = centre and 13 or 9
  gfx.rect(cx - arm - 1, top - 2, arm * 2 + 3, 5, pal.ink)
  gfx.rect(cx - arm, top - 1, arm * 2 + 1, 3, pal.steelMid)
  gfx.rect(cx - arm, top - 1, arm * 2 + 1, 1, pal.snowPure)

  -- the wheel: rim, tyre, dark inside, four spokes, a brass hub
  local r = centre and 8 or 6
  local wy = top - 2
  gfx.circle(cx, wy, r + 1, pal.ink)
  gfx.circle(cx, wy, r, centre and pal.redBright or pal.steelMid)
  gfx.circle(cx, wy, r - 2, pal.slateDeep)
  for i = 0, 3 do
    local a = angle + i * math.pi / 2
    gfx.line(cx, wy, round(cx + math.cos(a) * (r - 1)), round(wy + math.sin(a) * (r - 1)), centre and pal.goldBright or pal.steelBright)
  end
  gfx.circle(cx, wy, 2, pal.goldBright)
  gfx.pixel(cx, wy, pal.ink)

  -- the middle pylon's lamps: the heavier side turns cyan
  if centre then
    gfx.rect(cx - 11, top - 1, 3, 2, balance > 0.12 and pal.iceCyan or pal.goldBright)
    gfx.rect(cx + 9, top - 1, 3, 2, balance < -0.12 and pal.iceCyan or pal.goldBright)
  end
end

return pylon
