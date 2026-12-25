-- recipes.combo: hits in a row are worth more (our own pixel games: Station Under Fire, a 2 s window, at most x5; Glass
-- Parry and Comet Skimmer: 4.6 s, up to x8). A hit within the window adds to the chain, one more step every `every`
-- hits; a hurt breaks it.
--
--   local combo = require("recipes.combo")
--   local c = combo.new{ window = 2, most = 5, every = 4 }
--   local points = combo.hit(c, 10)   -- 10 times the multiplier
--   combo.update(c, dt); combo.break_(c)
local C = {}

function C.new(o)
  o = o or {}
  return { n = 0, mult = 1, t = 0, window = o.window or 2, most = o.most or 5, every = o.every or 4, best = 0 }
end

function C.hit(c, points)
  c.n = c.n + 1
  c.t = c.window
  c.mult = math.min(c.most, 1 + math.floor(c.n / c.every))
  c.best = math.max(c.best, c.n)
  return (points or 0) * c.mult
end

function C.update(c, dt)
  if c.t > 0 then
    c.t = c.t - dt
    if c.t <= 0 then c.n, c.mult = 0, 1 end
  end
end

function C.break_(c) c.n, c.mult, c.t = 0, 1, 0 end

-- the pitch of a hit's sound rising with the chain (our own pixel games: 0.95 + chain * 0.055, at most 1.5)
function C.pitch(c) return 0.95 + math.min(c.n, 10) * 0.055 end

return C
