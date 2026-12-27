-- Villager in a wide hat at work, running and jumping
-- Shows: a person of 14 x 16 pixels from the side, with a wide golden hat, a face in its shadow, a cream shirt and
--   blue dungarees with a leather belt, a pair of steel tongs in the hand. Seven pictures: standing, two steps of a
--   run, a jump, a fall, a throw with the arm up, a strike downwards.
-- How: ASCII art, one letter a colour, and a dark outline round it from gfx.draw. The hat is a third of the height
--   and three golds, lit at one spot near the top: by it one knows the person on any ground. The body hardly changes
--   from picture to picture; what tells the movement is where the feet stand (under the body, far apart, drawn up)
--   and where the tool points (up while running, high behind for the throw, down to the ground for the strike). The
--   run is run1 and run2 in turn, one step every 12 pixels of way. The feet end in row 14 standing, in row 12 and 13
--   of the run: to keep them on the ground draw run1 two pixels lower and run2 one. With a hoe, a broom or a lantern
--   for the tongs it is a farmer; with a straw hat and a short jacket, one who works in a rice field.
-- Subjects: character, tool, cloth
-- Techniques: ascii art, animation frames, run cycle, key poses, outline, silhouette, walking person
-- Parameters: workman(x, y, frame, opts): the top left corner; frame "idle", "run1", "run2", "jump", "fall", "throw"
--   or "strike", any other is "idle"; opts is passed on to gfx.draw (flip, scale, alpha, outline = false).
-- From: Rivet Sprint, https://pixelart.studio/games/rivet-sprint

local colours = {
  c = "#8a4e1c", -- capDark
  g = "#e6a439", -- capGold
  y = "#ffe07d", -- capLit
  k = "#1a0c0c", -- ink
  s = "#f0b282", -- skin
  h = "#c7ab89", -- shirtShade
  w = "#f5e3c6", -- shirt
  m = "#9fb5cc", -- tongSteel
  i = "#f2faff", -- tongGlint
  b = "#37537d", -- denimMid
  t = "#455263", -- tongDark
  l = "#658abf", -- denimLight
  r = "#6e3b16", -- brassDark
  d = "#1f2f4a", -- denimDark
}

local frames = {
  idle = {
    "....cggyc.....",
    "...cgggggc....",
    "..ccgggggcc...",
    "...ksksks.....",
    "...ssssss.....",
    "....hwwh...mi.",
    "...wwbbww.tm..",
    "..wwlbblltm...",
    "..whbbbbhmt...",
    "...rbrrbr.....",
    "...dbbbbd.....",
    "...db..bd.....",
    "...dd..dd.....",
    "...dr..rd.....",
    "...kk..kk.....",
    "..............",
  },
  run1 = {
    ".....cggyc....",
    "....cgggggc...",
    "...ccgggggcc..",
    "....ksksks....",
    "....ssssss.mi.",
    "...hwwwh..tm..",
    "..wwlbbwwtm...",
    "..whbbbbhmt...",
    "....rbrrbr....",
    "...dbbbbd.....",
    "..db....bd....",
    ".dd......dd...",
    ".kr......rk...",
    "..............",
    "..............",
    "..............",
  },
  run2 = {
    "..............",
    "....cggyc.....",
    "...cgggggc....",
    "..ccgggggcc...",
    "...ksksks.....",
    "...ssssss..mi.",
    "...hwwwh..tm..",
    "..wwlbbwhtm...",
    "...hbbbbhmt...",
    "...rbrrbr.....",
    "...dbbbbd.....",
    "....dbbd......",
    "...dr..rd.....",
    "...kk..kk.....",
    "..............",
    "..............",
  },
  jump = {
    "..........mimi",
    "....cggyc..mt.",
    "...cgggggc.tm.",
    "..ccgggggctm..",
    "...kskskswm...",
    "...sssssww....",
    "..wwlbbww.....",
    "..whbbbbh.....",
    "...rbrrbr.....",
    "..ddbbbbdd....",
    "..dk....kd....",
    "..kk....kk....",
    "..............",
    "..............",
    "..............",
    "..............",
  },
  fall = {
    "....cggyc.....",
    "...cgggggc....",
    "..ccgggggcc...",
    "...ksksks.....",
    "...ssssss.....",
    "..wwhwwhww....",
    ".ww.lbbll.tm..",
    "....bbbb..tmi.",
    "...rbrrbr..im.",
    "...dbbbbd.....",
    "..db....bd....",
    "..dr....rd....",
    "..kk....kk....",
    "..............",
    "..............",
    "..............",
  },
  throw = {
    "....cggyc.....",
    "...cgggggc....",
    "..ccgggggcc...",
    "...ksksks..im.",
    "...ssssss.tmi.",
    "...hwwwhwtm...",
    "..wwlbbwwt....",
    "..whbbbbh.....",
    "...rbrrbr.....",
    "..dbbbbd......",
    "..db..bd......",
    ".dr....rd.....",
    ".kk....kk.....",
    "..............",
    "..............",
    "..............",
  },
  strike = {
    "....cggyc.....",
    "...cgggggc....",
    "..ccgggggcc...",
    "...ksksks.....",
    "...ssssss.....",
    "..wwhwwhww....",
    "..wwlbbllww...",
    "...hbbbbh.tm..",
    "...rbrrbr..tm.",
    "..ddbbbbdd.imi",
    "..dk....kd.m.m",
    "..kk....kk....",
    "..............",
    "..............",
    "..............",
    "..............",
  },
}

-- the game draws it with a 1 px outline in this colour
local outline = "#1a0c0c" -- ink

local function workman(x, y, frame, opts)
  local look = { outline = outline } -- opts.outline = false leaves it off
  for k, v in pairs(opts or {}) do look[k] = v end
  gfx.draw(gfx.art(frames[frame] or frames.idle, colours), x, y, look)
end

return workman
