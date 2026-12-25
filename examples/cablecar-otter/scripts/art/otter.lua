-- Otter
-- Shows: a small chestnut otter in a red and gold scarf, 18 x 16, facing right or left: two run frames, a leap,
--   hanging from a brass clamp, and throwing a snowball; behind it the scarf flutters as a striped ribbon, with a
--   small tag clipped to it for everyone it carries.
-- How: the body is ASCII art, one frame a pose, flipped to face left. The scarf is not part of the art: the game
--   keeps a short trail of points that follow the otter (each point is pulled towards the one before it), and
--   the ribbon is drawn along it, piece by piece from the far end, each piece three lines: ink above and below,
--   red or gold in turn between them. So the scarf swings by itself when the otter turns, jumps or stops.
-- Subjects: creature, character, cloth
-- Techniques: ascii art, pose frames, flip, trail, line, striped ribbon
-- Parameters: otter(sx, sy, facing, pose, frame, scarf, cam_x, blink, tags): the otter's middle on the screen;
--   facing 1 (right) or -1; pose "run", "jump", "clamp" or "throw"; frame a whole number that picks the run
--   frame; scarf a list of points { x = , y = } in world pixels, the one at the neck first; cam_x the camera's x
--   (taken off the scarf's points); blink true draws nothing (the flicker after a hit); tags 0 to 4.
-- From: Cablecar Otter, https://pixelart.studio/games/cablecar-otter

local pal = {
  ink = "#0c1724",
  snowPure = "#ffffff",
  goldMid = "#de8c1d",
  goldBright = "#ffd447",
  furDark = "#381e12",
  furMid = "#6e3e22",
  furLight = "#a3653d",
  furBelly = "#e8c8a2",
  scarfRed = "#ff2e4c",
  scarfGold = "#ffd84d",
  tealBright = "#1cd9be",
  amberBright = "#ff9524",
}

local colours = {
  k = pal.ink,
  d = pal.furDark,
  m = pal.furMid,
  l = pal.furLight,
  c = pal.furBelly,
  r = pal.scarfRed,
  y = pal.scarfGold,
  g = pal.goldBright,
  b = pal.goldMid,
  w = pal.snowPure,
}

-- the two frames of the run: a long stride, then the same a row lower with the legs together
local run = {
  {
    ".......kk..kk.....",
    "......klmkkmlk....",
    ".....klllmmllmk...",
    ".....kllmkclwck...",
    ".....kllkccckck...",
    "....krrryyrrck....",
    "..kkrryyrrrryk....",
    ".kmmkrrrymmllk....",
    "kmmllkmmmllcck....",
    "kdmllkmmlllcck....",
    ".kddkkmmllmmk.....",
    "..kk.kddmmddk.....",
    ".....kdk..kdk.....",
    "....kdk....kdk....",
    "....kk......kk....",
    "..................",
  },
  {
    "..................",
    ".......kk..kk.....",
    "......klmkkmlk....",
    ".....klllmmllmk...",
    ".....kllmkclwck...",
    ".....kllkccckck...",
    "....krrryyrrck....",
    ".kkkrryyrrrryk....",
    "kmmllkmmmllcck....",
    "kdmllkmmlllcck....",
    ".kddkkmmllmmk.....",
    "..kk..kddmmk......",
    "......kdkkdk......",
    ".....kdk..kdk.....",
    ".....kk....kk.....",
    "..................",
  },
}

-- the poses that are one frame each
local poses = {
  jump = { -- stretched forward, paws out
    "........kk..kk....",
    ".......klmkkmlk...",
    "......klllmmllmk..",
    "......kllmkclwck..",
    "......kllkccckck..",
    ".....krrryyrrckk..",
    "...kkrryyrrrrkdk..",
    ".kmmkrrrymmllkkk..",
    "kmmllkmmlllcck....",
    "kdmllkmmllmmk.....",
    ".kddkkddmmddk.....",
    "..kk.kdk..kdk.....",
    "....kdk....kk.....",
    "....kk............",
    "..................",
    "..................",
  },
  clamp = { -- paws up at the brass clamp
    ".......kggk.......",
    "......kgbbgk......",
    "......kdkkdk......",
    "......klmkkmlk....",
    ".....klllmmllmk...",
    ".....kllmkclwck...",
    ".....kllkccckck...",
    "....krrryyrrck....",
    "...krryyrrrryk....",
    "..kmmkmmlllcck....",
    ".kmmllkmmllcck....",
    ".kdmllkmmllmmk....",
    "..kddkkddmmk......",
    "...kk..kdkkdk.....",
    ".......kk..kk.....",
    "..................",
  },
  throw = { -- a paw flung forward
    ".......kk..kk.....",
    "......klmkkmlk....",
    ".....klllmmllmk...",
    ".....kllmkclwck...",
    ".....kllkccckck...",
    "....krrryyrrckkk..",
    "..kkrryyrrrrkllwk.",
    ".kmmkrrrymmllkkwk.",
    "kmmllkmmlllcck.kk.",
    "kdmllkmmlllcck....",
    ".kddkkmmllmmk.....",
    "..kk.kddmmddk.....",
    ".....kdk..kdk.....",
    ".....kk....kk.....",
    "..................",
    "..................",
  },
}

local function round(v)
  return math.floor(v + 0.5)
end

-- a line between two points that may lie between pixels
local function line(ax, ay, bx, by, c)
  gfx.line(round(ax), round(ay), round(bx), round(by), c)
end

local function otter(sx, sy, facing, pose, frame, scarf, cam_x, blink, tags)
  if blink then return end

  -- the scarf, from its far end to the neck: ink above and below, a stripe between
  for i = #scarf, 2, -1 do
    local a, b = scarf[i - 1], scarf[i]
    local x0, y0, x1, y1 = a.x - cam_x, a.y, b.x - cam_x, b.y
    line(x0, y0 + 1, x1, y1 + 1, pal.ink)
    line(x0, y0 - 1, x1, y1 - 1, pal.ink)
    line(x0, y0, x1, y1, i % 2 == 1 and pal.scarfRed or pal.scarfGold)
  end

  -- a tag for everyone carried, on every second point of the scarf from the third on
  for k = 0, math.min(4, tags) - 1 do
    local p = scarf[math.min(#scarf, 3 + k * 2)]
    if p then
      local x, y = round(p.x - cam_x), round(p.y) + 3
      gfx.rect(x - 1, y, 3, 3, pal.ink)
      gfx.pixel(x, y + 1, k % 2 == 0 and pal.tealBright or pal.amberBright)
    end
  end

  -- any other pose is the run, its two frames in turn
  local rows = poses[pose] or (frame % 2 == 0 and run[1] or run[2])
  gfx.draw(gfx.art(rows, colours), round(sx) - 9, round(sy) - 10, { flip = facing < 0 })
end

return otter
