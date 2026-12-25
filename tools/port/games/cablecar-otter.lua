-- The port's side of games/cablecar-otter.mjs: how the probe reaches the running game, and its whole state as one
-- row of numbers and words in the same order.
local rules = require("rules")
local screens = require("screens")

local MODES = { ground = 0, air = 1, roof = 2, swing = 3, cable = 4 }
local STATUS = { playing = 0, peak_clear = 1, victory = 2, gameover = 3 }

local M = {}
local st

-- the game makes its state with rules.new: that is where the probe gets hold of it
function M.attach()
  local new = rules.new
  rules.new = function(cfg)
    st = new(cfg)
    return st
  end
end

-- a script's own start: another seed, another peak
function M.start(at)
  if at.seed then st.seed = at.seed end
  rules.start_run(st, at.peak or 1)
end

-- a sound as the rules name one: the game plays it after its next step
function M.sound(kind, pitch)
  st.sfx[#st.sfx + 1] = { kind = kind, pitch = pitch }
end

-- draws the game's own picture: without the card of controls, which in the original belongs to the page
function M.bare(draw)
  local was = screens.open
  screens.open = false
  draw()
  screens.open = was
end

local function id(v)
  if v == nil then return -1 end
  return v
end

local function flag(v)
  return v and 1 or 0
end

local function rgba(colour)
  return tonumber(palette[colour]:sub(2), 16) * 256 + 255
end

function M.shake()
  return st.juice.shake_x, st.juice.shake_y
end

function M.state()
  local o, j = st.otter, st.juice
  local n, words = {}, {}
  local function push(...)
    for i = 1, select("#", ...) do n[#n + 1] = (select(i, ...)) end
  end
  push(st.seed, st.best, st.peak, STATUS[st.status], st.score, st.combo, st.combo_timer, st.time, st.lock_timer, st.banner_timer, st.clear_timer)
  push(st.rescued_total, st.carried, st.peak_skiers, st.peak_saved, st.shifts, st.catapults, st.icicles_shattered, st.swing_launches)
  push(st.level_length, st.chalet_x, st.chalet_y, st.avalanche_x, st.avalanche_speed, st.avalanche_warn, st.cam_x)
  push(id(st.aim_gondola), id(st.aim_icicle), id(st.grapple_gondola), st.next_id)
  push(j.trauma, j.hitstop, j.shake_x, j.shake_y, j.tick)
  push(o.x, o.y, o.vx, o.vy, o.facing, MODES[o.mode], id(o.gondola), id(o.span), o.swing_angle, o.swing_vel, o.rope)
  push(o.coyote, o.jump_buffer, o.invuln, o.throw_anim, o.throw_cooldown, o.snowballs, o.regen, o.hearts, o.run_cycle, id(o.regrab_id), o.regrab_timer)
  for _, p in ipairs(o.scarf) do push(p.x, p.y) end
  push(#st.ridges, #st.spans, #st.gondolas, #st.skiers, #st.bells, #st.icicles, #st.snowballs, #j.particles, #j.popups)
  for _, r in ipairs(st.ridges) do push(r.id, r.x, r.y, r.w, flag(r.deck), r.seed) end
  for _, s in ipairs(st.spans) do push(s.id, s.x0, s.x1, s.mid_x, s.top0, s.top1, s.mid_top, s.balance, s.balance_vel, s.travel, s.pulley, s.a.id, s.b.id) end
  for _, c in ipairs(st.gondolas) do
    push(c.id, c.span, c.side == "A" and 1 or 2, c.t, c.dir, c.min_x, c.max_x, c.base_y, c.x, c.y, c.cable_y, c.vx, c.vy, c.snow, c.snow_hold, c.sway, c.sway_vel, c.hit_flash)
  end
  for _, s in ipairs(st.skiers) do push(s.id, s.x, s.y, flag(s.rescued), s.bob) end
  for _, b in ipairs(st.bells) do push(b.id, b.x, b.y, flag(b.collected), b.bob) end
  for _, i in ipairs(st.icicles) do push(i.id, i.x, i.y, flag(i.shattered)) end
  for _, s in ipairs(st.snowballs) do push(s.id, s.x, s.y, s.vx, s.vy, s.life) end
  for _, p in ipairs(j.particles) do push(p.x, p.y, p.vx, p.vy, p.life, p.max_life, p.size, p.gravity, rgba(p.colour)) end
  for _, p in ipairs(j.popups) do
    push(p.x, p.y, p.vy, p.life, rgba(p.colour))
    words[#words + 1] = p.text
  end
  -- what the page around the original keeps: the best score, the open card, the muted sound
  push(save.get("best", 0), flag(screens.open), flag(sound.mute()))
  return n, words
end

return M
