-- Townspeople in coats, walking, seen from the side
-- Shows: four people of 12 x 18 pixels as they walk through a town at night: one with red hair under a red cap, one
--   with a dark hat, one with a fair fringe and a scarf that blows out behind, one with a wide brown hat and a beard.
--   Each stands, takes two steps and sits; each wears a coat in red, blue, green or gold; the wet street mirrors the
--   coat. They can carry a bag, a parcel or a key.
-- How: at this size a person is known by the outline, so each has another one: the hat's brim, the scarf that stands
--   out behind, the coat that widens or falls straight. The face is three rows of skin with one or two dark pixels
--   for eyes. The coat is three tones, light on the left, middle, dark on the right, and only these three letters
--   change with the colour asked for: 4 people and 4 coats make 16 villagers. A walk is two frames, legs apart and
--   legs together, in both the coat one row shorter than in standing, so the person bobs; sitting is the same coat,
--   shorter again. A dark outline of one pixel keeps them readable on every ground. The mirror image is six
--   see-through rows of the coat's middle tone under the feet, fading, pushed sideways by a sine. For a village of
--   long ago keep hats and faces and make the coat a kimono: a wide belt in another colour, no buttons, wider
--   sleeves.
-- Subjects: character, cloth, prop
-- Techniques: ascii art, walk cycle, poses, palette swap, outline, flip, reflection, silhouette, person, villager
-- Parameters: passer_by(who, coat, x, feet_y, pose, faces_left, opts): who "vera", "otto", "iris" or "max"; coat
--   "red", "blue", "green" or "gold"; x the middle and feet_y the ground; pose "idle", "walkA", "walkB" or "sit";
--   faces_left mirrors it; opts may hold alpha (0 to 1), carrying ("satchel", "parcel" or "key"), reflection (false:
--   a dry street), highlighted (true: a dashed ring on the ground, for a chosen person) and clipBehindLocker (true:
--   only the upper twelve rows, for somebody behind a wall or a counter).
-- From: Paper Alibi, https://pixelart.studio/games/paper-alibi

local pal = {
  ink = "#090c17",
  slate0 = "#172030",
  slate2 = "#3b4e6e",
  brassLight = "#e8be5a",
  amber = "#ffb84d",
  cream = "#ffebb0",
  wood1 = "#331c13",
  paper1 = "#cfb88e",
  paper2 = "#ebe0c3",
  red0 = "#7f1620",
  red1 = "#d9323a",
  red2 = "#ff7a7a",
  blue0 = "#18367a",
  blue1 = "#3572e6",
  blue2 = "#85b8ff",
  green0 = "#135937",
  green1 = "#2cb86e",
  green2 = "#7df2b2",
  gold0 = "#825810",
  gold1 = "#e0a628",
  gold2 = "#ffe078",
  skin = "#f0c299",
  hairDark = "#1f1614",
  hairBrown = "#573726",
  leatherLight = "#ad6838",
}

-- dark, middle, light
local COATS = {
  red = { pal.red0, pal.red1, pal.red2 },
  blue = { pal.blue0, pal.blue1, pal.blue2 },
  green = { pal.green0, pal.green1, pal.green2 },
  gold = { pal.gold0, pal.gold1, pal.gold2 },
}

-- The letters: h hat or hair, H its light, s skin, e eyes, f scarf or collar, b belt and boots, g brass;
-- d, c, l the coat, dark to light. Colours: h, H, f, b of each person.
local PEOPLE = {
  vera = {
    own = { h = pal.red0, H = pal.red1, f = pal.cream, b = pal.hairDark },
    idle = {
      "....hhhh....",
      "...hHHHHh...",
      "...hhhhhh...",
      "...hssss....",
      "...hsesh....",
      "....lcl.....",
      "...lcccc....",
      "..dlccccl...",
      "..dlccccl...",
      "..dlcccdl...",
      "...bbbbbg...",
      "...dccccd...",
      "..dlcccccd..",
      "..dccccccd..",
      "..dccccccd..",
      "....b..b....",
      "....b..b....",
      "...bb..bb...",
    },
    walkA = {
      "....hhhh....",
      "...hHHHHh...",
      "...hhhhhh...",
      "...hssss....",
      "...hsesh....",
      "....lcl.....",
      "...lcccc....",
      "..dlccccl...",
      "..dlccccl...",
      "...bbbbbg...",
      "...dccccd...",
      "..dlcccccd..",
      "..dccccccd..",
      "..dccccccd..",
      "...b....b...",
      "..bb....b...",
      "..b.....bb..",
      "............",
    },
    walkB = {
      "....hhhh....",
      "...hHHHHh...",
      "...hhhhhh...",
      "...hssss....",
      "...hsesh....",
      "....lcl.....",
      "...lcccc....",
      "..dlccccl...",
      "..dlccccl...",
      "...bbbbbg...",
      "...dccccd...",
      "..dlcccccd..",
      "..dccccccd..",
      "..dccccccd..",
      "....b..b....",
      "....b..b....",
      "...bb.bb....",
      "............",
    },
    sit = {
      "............",
      "....hhhh....",
      "...hHHHHh...",
      "...hhhhhh...",
      "...hssss....",
      "...hsesh....",
      "....lcl.....",
      "...lcccc....",
      "..dlccccl...",
      "...bbbbbg...",
      "...dccccdd..",
      "..dlcccccd..",
      "..dccccccd..",
      "....b..b....",
      "...bb..bb...",
      "............",
      "............",
      "............",
    },
  },
  otto = {
    own = { h = pal.slate0, H = pal.slate2, f = pal.paper2, b = pal.ink },
    idle = {
      "....hhhh....",
      "...hHHHHh...",
      "..hhhhhhhh..",
      "....ssss....",
      "....sese....",
      "...lffffl...",
      "..dlccccld..",
      "..dlccccld..",
      "..dlccgcld..",
      "..dlccccld..",
      "..dlccgcld..",
      "..dlcccccd..",
      "..dccccccd..",
      "...dd..dd...",
      "...bb..bb...",
      "...bb..bb...",
      "..bbb..bbb..",
      "............",
    },
    walkA = {
      "....hhhh....",
      "...hHHHHh...",
      "..hhhhhhhh..",
      "....ssss....",
      "....sese....",
      "...lffffl...",
      "..dlccccld..",
      "..dlccccld..",
      "..dlccgcld..",
      "..dlccccld..",
      "..dlcccccd..",
      "..dccccccd..",
      "...dd..dd...",
      "..bb....bb..",
      "..b......b..",
      ".bb......bb.",
      "............",
      "............",
    },
    walkB = {
      "....hhhh....",
      "...hHHHHh...",
      "..hhhhhhhh..",
      "....ssss....",
      "....sese....",
      "...lffffl...",
      "..dlccccld..",
      "..dlccccld..",
      "..dlccgcld..",
      "..dlccccld..",
      "..dlcccccd..",
      "..dccccccd..",
      "....dddd....",
      "....b..b....",
      "...bb..bb...",
      "...bb..bb...",
      "............",
      "............",
    },
    sit = {
      "............",
      "....hhhh....",
      "...hHHHHh...",
      "..hhhhhhhh..",
      "....ssss....",
      "....sese....",
      "...lffffl...",
      "..dlccccld..",
      "..dlccgcld..",
      "..dlcccccd..",
      "..dccccccdd.",
      "....bb..bb..",
      "....bb..bb..",
      "...bbb..bbb.",
      "............",
      "............",
      "............",
      "............",
    },
  },
  iris = {
    own = { h = pal.hairDark, H = pal.brassLight, f = pal.cream, b = pal.hairDark },
    idle = {
      "...hhhhhh...",
      "..hHHHHHHh..",
      "..hssssssh..",
      "..hssesssh..",
      "..hssssssh..",
      "..ffffffff..",
      ".ffdlcccl...",
      "ff.dlcccl...",
      "...dlcccl...",
      "...dlcccd...",
      "...dccccd...",
      "..dlcccccd..",
      "..dccccccd..",
      "..dccccccd..",
      "....b..b....",
      "....b..b....",
      "...bb..bb...",
      "............",
    },
    walkA = {
      "...hhhhhh...",
      "..hHHHHHHh..",
      "..hssssssh..",
      "..hssesssh..",
      "..hssssssh..",
      "..ffffffff..",
      "ff.dlcccl...",
      "f..dlcccl...",
      "...dlcccl...",
      "...dccccd...",
      "..dlcccccd..",
      "..dccccccd..",
      "..dccccccd..",
      "...b....b...",
      "..bb....b...",
      "..b.....bb..",
      "............",
      "............",
    },
    walkB = {
      "...hhhhhh...",
      "..hHHHHHHh..",
      "..hssssssh..",
      "..hssesssh..",
      "..hssssssh..",
      "..ffffffff..",
      ".ffdlcccl...",
      "...dlcccl...",
      "...dlcccl...",
      "...dccccd...",
      "..dlcccccd..",
      "..dccccccd..",
      "..dccccccd..",
      "....b..b....",
      "....b..b....",
      "...bb.bb....",
      "............",
      "............",
    },
    sit = {
      "............",
      "...hhhhhh...",
      "..hHHHHHHh..",
      "..hssssssh..",
      "..hssesssh..",
      "..ffffffff..",
      ".ffdlcccl...",
      "...dlcccl...",
      "...dccccd...",
      "..dlcccccd..",
      "..dccccccdd.",
      "....b..b....",
      "...bb..bb...",
      "............",
      "............",
      "............",
      "............",
      "............",
    },
  },
  max = {
    own = { h = pal.hairBrown, H = pal.leatherLight, f = pal.paper2, b = pal.hairBrown },
    idle = {
      "..hhhhhh....",
      ".hHHHHHHhh..",
      "...hhhhhh...",
      "...ssssss...",
      "...sesees...",
      "...sbbbb....",
      "..lccccccd..",
      "..dlcccccd..",
      "..dlcccccd..",
      "..dlcccccd..",
      "..dbbbbbgd..",
      "..dlcccccd..",
      "..dccccccd..",
      "..dccccccd..",
      "...bb..bb...",
      "...bb..bb...",
      "..bbb..bbb..",
      "............",
    },
    walkA = {
      "..hhhhhh....",
      ".hHHHHHHhh..",
      "...hhhhhh...",
      "...ssssss...",
      "...sesees...",
      "...sbbbb....",
      "..lccccccd..",
      "..dlcccccd..",
      "..dlcccccd..",
      "..dbbbbbgd..",
      "..dlcccccd..",
      "..dccccccd..",
      "...bb..bb...",
      "..bb....bb..",
      "..b......b..",
      ".bb......bb.",
      "............",
      "............",
    },
    walkB = {
      "..hhhhhh....",
      ".hHHHHHHhh..",
      "...hhhhhh...",
      "...ssssss...",
      "...sesees...",
      "...sbbbb....",
      "..lccccccd..",
      "..dlcccccd..",
      "..dlcccccd..",
      "..dbbbbbgd..",
      "..dlcccccd..",
      "..dccccccd..",
      "....bbbb....",
      "....b..b....",
      "...bb..bb...",
      "...bb..bb...",
      "............",
      "............",
    },
    sit = {
      "............",
      "..hhhhhh....",
      ".hHHHHHHhh..",
      "...hhhhhh...",
      "...ssssss...",
      "...sesees...",
      "...sbbbb....",
      "..lccccccd..",
      "..dlcccccd..",
      "..dbbbbbgd..",
      "..dccccccdd.",
      "....bb..bb..",
      "....bb..bb..",
      "...bbb..bbb.",
      "............",
      "............",
      "............",
      "............",
    },
  },
}

-- what a person can carry: its rows, its colours, how far it hangs to the left and right, how high
local THINGS = {
  satchel = {
    rows = {
      "..bb..",
      ".b..b.",
      "bbbbbb",
      "bLggLb",
      "bLLLLb",
      "bbbbbb",
    },
    colours = { b = pal.wood1, L = pal.leatherLight, g = pal.brassLight },
    left = -9, right = 4, up = 8,
  },
  parcel = {
    rows = {
      "pppppp",
      "ppRRpp",
      "pRRRRp",
      "ppRRpp",
      "pppppp",
    },
    colours = { p = pal.paper1, R = pal.red1 },
    left = -8, right = 3, up = 10,
  },
  key = {
    rows = {
      ".gg...",
      "g..g..",
      ".gg...",
      "..g...",
      "..gg..",
      "..g...",
      "..gg..",
    },
    colours = { g = pal.brassLight },
    left = -7, right = 3, up = 10,
  },
}

local function round(v)
  return math.floor(v + 0.5)
end

local function see_through(colour, alpha)
  return string.format("%s%02x", colour, round(alpha * 255))
end

local function passer_by(who, coat, x, feet_y, pose, faces_left, opts)
  opts = opts or {}
  local person, tones = PEOPLE[who], COATS[coat]
  local alpha = opts.alpha or 1

  if opts.reflection ~= false and alpha > 0.7 then
    for dy = 0, 5 do
      local wobble = math.sin((feet_y + dy) * 0.9 + x * 0.2) * 0.8
      gfx.rect(round(x - 3 + wobble), round(feet_y + dy), 6, 1, see_through(tones[2], 0.24 - dy * 0.036))
    end
  end
  if opts.highlighted then
    gfx.ring(x, feet_y - 1, 8, pal.amber, { dash = 2 })
    gfx.rect(round(x - 6), round(feet_y - 2), 12, 3, see_through(pal.amber, 0.25))
  end

  local rows = person[pose]
  if opts.clipBehindLocker then rows = table.move(rows, 1, 12, 1, {}) end
  local colours = { s = pal.skin, e = pal.ink, g = pal.brassLight, d = tones[1], c = tones[2], l = tones[3] }
  for letter, c in pairs(person.own) do colours[letter] = c end
  local look = { outline = pal.ink, flip = faces_left, alpha = alpha }
  gfx.draw(gfx.art(rows, colours), round(x - 6), round(feet_y - 18), look)

  local thing = THINGS[opts.carrying]
  if thing then
    local hx = x + (faces_left and thing.left or thing.right)
    gfx.draw(gfx.art(thing.rows, thing.colours), round(hx), round(feet_y - thing.up), { outline = pal.ink })
  end
end

return passer_by
