-- Jet of steam
-- Shows: a copper nozzle in a wall that blows steam up, down, left or right. Off: one faint wisp. Warning: a few
--   hissing puffs and a dotted line as far as the jet will reach. On: a roaring column of steam that gets wider
--   away from the nozzle, dark grey outside, pale blue inside, white specks in its core.
-- How: discs along a line, in two passes. First a dark disc every five pixels, all of them, then a pale one with a
--   still paler one inside every four pixels: so the dark ones melt into one outline and the light ones into one
--   body, and nowhere a single disc shows. A disc's radius grows with its distance and swells by a sine of
--   (distance - time * 26): the swelling runs outwards along the jet, which is all of the movement. Taller and
--   slower, in greys, this is a column of smoke; in orange and yellow it is a flame-thrower.
-- Subjects: smoke, machine, effect
-- Techniques: layered circles, two passes, travelling sine, telegraph, dotted line, looping puffs
-- Parameters: steam_jet(x, y, dx, dy, length, state, by_valve, time): the nozzle's middle; the direction (one of
--   dx, dy is 1 or -1, the other 0); how far it reaches, in pixels; state "off", "warn" or "on"; by_valve true
--   gives the nozzle a green lip instead of an orange one (a valve can shut it); time in seconds.
-- From: Gear Parasite, https://pixelart.studio/games/gear-parasite

local pal = {
  void = "#120c0b",
  copper1 = "#8a482a",
  bronze3 = "#e3bc72",
  ember2 = "#eb5a2a",
  ember3 = "#ffa94d",
  jade2 = "#42c79d",
  steam0 = "#637278",
  steam1 = "#9fb3b8",
  steam2 = "#d8eae7",
  steam3 = "#f5fffd",
}

local function round(v)
  return math.floor(v + 0.5)
end

local function steam_jet(x, y, dx, dy, length, state, by_valve, time)
  local nx, ny = round(x), round(y)
  local across = math.abs(dx) > math.abs(dy)

  -- the nozzle: a collar on the wall and its lip on the side it blows to
  local lip = by_valve and pal.jade2 or pal.ember2
  if across then
    gfx.panel(nx - 4, ny - 5, 9, 11, pal.copper1, pal.void, pal.bronze3)
    gfx.rect(nx + (dx > 0 and 3 or -5), ny - 3, 2, 7, lip)
  else
    gfx.panel(nx - 5, ny - 4, 11, 9, pal.copper1, pal.void, pal.bronze3)
    gfx.rect(nx - 3, ny + (dy > 0 and 3 or -5), 7, 2, lip)
  end

  if state == "off" then
    local d = 6 + time * 14 % 7
    gfx.pixel(round(nx + dx * d), round(ny + dy * d), pal.steam1, 0.45)
    return
  end

  if state == "warn" then
    -- dots as far as it will reach, and three puffs that shake
    local dot = math.floor(time * 16) % 2 == 0 and pal.ember3 or pal.steam1
    for d = 8, math.ceil(length) - 1, 7 do
      gfx.pixel(round(nx + dx * d), round(ny + dy * d), dot)
    end
    for i = 0, 2 do
      local d = 6 + (time * 48 + i * 9) % 18
      local shake = math.sin(time * 22 + i) * 2
      local px = nx + dx * d + (across and 0 or shake)
      local py = ny + dy * d + (across and shake or 0)
      gfx.circle(px, py, 2, pal.steam1)
      gfx.pixel(round(px), round(py), pal.steam3)
    end
    return
  end

  -- on. First the dark outline, the whole length of it
  for d = 6, length, 5 do
    local r = 3.6 + d / length * 2 + math.sin(d * 0.24 - time * 26) * 1.1
    gfx.circle(nx + dx * d, ny + dy * d, r + 0.8, pal.steam0)
  end
  -- then the light body with its core
  for d = 5, length, 4 do
    local px, py = nx + dx * d, ny + dy * d
    local r = 2.6 + d / length * 1.4 + math.cos(d * 0.31 - time * 30) * 0.8
    gfx.circle(px, py, r, pal.steam1)
    gfx.circle(px, py, math.max(1.2, r - 1.3), pal.steam2)
    if d % 8 < 4 then gfx.pixel(round(px), round(py), pal.steam3) end
  end
end

return steam_jet
