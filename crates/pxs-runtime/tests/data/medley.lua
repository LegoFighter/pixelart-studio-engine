-- Everything a game says of its music, in one run of 720 steps: the test `the_same_music_as_ever` (tests/music.rs) and
-- crates/pxs-web/check-music.mjs both play it, 735 samples a step, and hold the samples against one checksum.
for name, song in pairs(require("songs")) do music.define(name, song) end
local step = 0
function update()
  step = step + 1
  if step == 1 then music.play("calm"); music.channel({ "pulse", "drum", "tick" }, 0) end
  if step == 90 then music.channel({ "pulse", "drum" }, 1, { fade = 0.5 }) end
  if step == 170 then music.play("danger", { at = "bar", fade = 0.3 }) end
  if step == 300 then music.channel("lead", 0.3) end
  if step == 400 then music.volume(0.5) end
  if step == 480 then music.play("victory") end
  if step == 560 then music.play("title", 1) end
  if step == 660 then music.stop({ fade = 0.7 }) end
end
