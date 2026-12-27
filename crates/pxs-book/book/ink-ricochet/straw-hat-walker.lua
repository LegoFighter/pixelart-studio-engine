-- Villager in a straw hat and kimono, walking, seen from above
-- Shows: a person of 12 x 14 pixels as a game seen from above at a slant shows people: a wide cone of a straw hat
--   that hides half the face, a pale face with two dark eyes, an indigo kimono with a red sash, short legs that stand
--   or take two steps, a soft shadow on the ground, and a long brush held like a staff that points wherever one aims.
-- How: from above the hat is the person: it takes four of the thirteen rows and is wider than the shoulders, its brim
--   one bright line, its top darker; the body under it is short, and the legs are only three rows. Walking changes
--   nothing but those last rows: two frames, one leg long and one short, then the other way round, eight a second;
--   the upper body is the same in all three. Facing left is the same picture flipped. The shadow is a see-through
--   rect under the feet, not part of the art. What the hands hold is drawn over the person as a line from a little
--   behind the middle to the front, by the cosine and sine of the angle, so it turns freely. A plain blue-grey kimono
--   under such a hat is a villager of old Japan; other hats and two other blues make the neighbours.
-- Subjects: character, cloth, tool
-- Techniques: ascii art, walk cycle, animation frames, flip, drop shadow, aimed line, top-down person, japanese
--   clothes
-- Parameters: straw_hat_walker(x, y, aim, walk_time, moving, hurt, wash, faces_left): the middle of the body; aim,
--   the angle of the brush in radians (0 right, positive down); walk_time, the seconds walked, picks the step; moving
--   false stands; hurt above 0 (seconds left) makes the person blink; wash above 0 turns the brush's tip from ink to
--   jade.
-- From: Ink Ricochet, https://pixelart.studio/games/ink-ricochet

local pal = {
  wood2 = "#965c40",
  wood3 = "#c98e63",
  paper3 = "#f9f2e3",
  ink0 = "#110e1a",
  ink1 = "#1e192c",
  indigo1 = "#313f66",
  indigo2 = "#5c729e",
  seal1 = "#ad2024",
  seal2 = "#e03630",
  gold2 = "#f5c54e",
  jade2 = "#6ee0c8",
  jade3 = "#d4fff4",
}

local colours = {
  k = pal.ink0,
  d = pal.ink1,
  i = pal.indigo1,
  l = pal.indigo2,
  p = pal.paper3,
  r = pal.seal2,
  s = pal.seal1,
  w = pal.wood2,
  h = pal.wood3,
  g = pal.gold2,
}

local stand = {
  "....kggk....",
  "..kkwwwwkk..",
  ".kwwhhhhwwk.",
  "kggggggggggk",
  ".kddppppddk.",
  "..kpkkpppk..",
  "..kiippiik..",
  ".klllrrlllk.",
  ".kllissillk.",
  "..kiiiiiik..",
  "..kiddddik..",
  "...kdkkdk...",
  "...kk..kk...",
  "............",
}

local steps = {
  {
    "....kggk....",
    "..kkwwwwkk..",
    ".kwwhhhhwwk.",
    "kggggggggggk",
    ".kddppppddk.",
    "..kpkkpppk..",
    "..kiippiik..",
    ".klllrrlllk.",
    ".kllissillk.",
    "..kiiiiiik..",
    "..kddiidkk..",
    "..kk....dk..",
    "........kk..",
    "............",
  },
  {
    "....kggk....",
    "..kkwwwwkk..",
    ".kwwhhhhwwk.",
    "kggggggggggk",
    ".kddppppddk.",
    "..kpkkpppk..",
    "..kiippiik..",
    ".klllrrlllk.",
    ".kllissillk.",
    "..kiiiiiik..",
    "..kkdiiddk..",
    "..kd....kk..",
    "..kk........",
    "............",
  },
}

local function round(v)
  return math.floor(v + 0.5)
end

local function straw_hat_walker(x, y, aim, walk_time, moving, hurt, wash, faces_left)
  if hurt > 0 and math.floor(hurt * 18) % 2 == 0 then return end

  local left = round(x - 4)
  gfx.rect(left, round(y + 4), round(x + 5) - left, 3, pal.ink0 .. "40") -- the shadow, a quarter of the ink

  local rows = moving and steps[math.floor(walk_time * 8) % 2 + 1] or stand
  gfx.draw(gfx.art(rows, colours), round(x - 6), round(y - 8), { flip = faces_left })

  -- the brush: its end behind the body, the shaft, the wet tip
  local c, s = math.cos(aim), math.sin(aim)
  local bx, by = round(x - c * 3), round(y - s * 3)
  gfx.line(bx, by, round(x + c * 9), round(y + s * 9), pal.wood2)
  gfx.pixel(bx, by, pal.gold2)
  local tx, ty = x + c * 10.5, y + s * 10.5
  gfx.circle(tx, ty, 1.5, wash > 0 and pal.jade2 or pal.ink0)
  gfx.pixel(round(tx), round(ty), wash > 0 and pal.jade3 or pal.seal2)
end

return straw_hat_walker
