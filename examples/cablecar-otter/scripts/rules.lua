-- The rules of Cablecar Otter: an otter crosses four mountains over cableways whose two cabins hang on one rope,
-- so that snow thrown on one lifts the other. This file knows nothing of keys, pictures or sound: it takes what the
-- player wants in each step (rules.step), keeps the whole state in one table (rules.new) and notes the sounds that
-- are due in state.sfx. The same seed and the same inputs give the same run, number for number.
local exact = require("exact")
local juice = require("juice")

local sin, cos, exp, atan2, hypot, round = exact.sin, exact.cos, exact.exp, exact.atan2, exact.hypot, exact.round
local floor, abs, min, max, huge = math.floor, math.abs, math.min, math.max, math.huge

local R = {}

local SCREEN_W, SCREEN_H = 384, 216
local MAX_PEAKS, MAX_HEARTS, MAX_SNOWBALLS = 4, 3, 3
local OTTER_WEIGHT = 0.45       -- what the otter weighs on a cabin, in snow loads
local SNOWBALL_WEIGHT = 1.15    -- what one snowball adds to a cabin
local SNOWBALL_GRAVITY = 380
local GRAVITY = 520
local RUN_SPEED = 112
local JUMP_VEL = -212
local GRAPPLE_RADIUS = 54       -- how near a cabin's hook must be to catch it in the air
local CABLE_GRAB_RADIUS = 22    -- how near the rope must be to clamp onto it

R.MAX_PEAKS, R.MAX_HEARTS, R.MAX_SNOWBALLS = MAX_PEAKS, MAX_HEARTS, MAX_SNOWBALLS
R.OTTER_WEIGHT, R.SNOWBALL_WEIGHT, R.GRAPPLE_RADIUS = OTTER_WEIGHT, SNOWBALL_WEIGHT, GRAPPLE_RADIUS
R.PEAK_NAMES = { "COBALT VALLEY", "SPRUCE GORGE", "CRYSTAL SPAN", "SUMMIT EXPRESS" }

-- what a step is given when nobody presses anything
local NO_INPUT = {}

local function clamp(v, lo, hi)
  if v < lo then return lo end
  if v > hi then return hi end
  return v
end

local function next_id(st)
  local id = st.next_id
  st.next_id = id + 1
  return id
end

local function emit(st, kind, pitch)
  st.sfx[#st.sfx + 1] = { kind = kind, pitch = pitch }
end

-- The speed a snowball needs to fly from (sx, sy) to (tx, ty): the further, the longer it may take.
local function throw_velocity(sx, sy, tx, ty)
  local dx, dy = tx - sx, ty - sy
  local t = clamp(hypot(dx, dy) / 260, 0.22, 0.62)
  return dx / t, (dy - 0.5 * SNOWBALL_GRAVITY * t * t) / t
end

-- ---- the run and its peaks

local step_counterweights, update_smart_targets

-- A new game. cfg: seed (2026), peak (1), best (the best score so far).
function R.new(cfg)
  cfg = cfg or {}
  local st = { juice = juice.new(), seed = cfg.seed or 2026, best = cfg.best or 0, sfx = {} }
  R.start_run(st, cfg.peak or 1)
  return st
end

-- A run from the start: no points, three hearts, the first peak (or another).
function R.start_run(st, peak)
  st.score, st.combo, st.combo_timer, st.time = 0, 1, 0, 0
  st.rescued_total, st.carried = 0, 0
  st.shifts, st.catapults, st.icicles_shattered, st.swing_launches = 0, 0, 0, 0
  st.status, st.lock_timer, st.clear_timer = "playing", 0, 0
  st.sfx = {}
  juice.clear(st.juice)
  R.load_peak(st, clamp(round(peak or 1), 1, MAX_PEAKS), MAX_HEARTS)
end

-- Builds a peak from the seed: a ledge to start on, then span after span (peak 1 has three, each later peak one
-- more), each a pair of cabins between three pylons and a ridge to land on, and the chalet's deck at the end.
-- Spans take turns: one climbs to a high cliff, the next crosses a gorge with an outcrop deep in the middle.
function R.load_peak(st, peak, hearts)
  st.peak = clamp(peak, 1, MAX_PEAKS)
  local rng = math.rng(st.seed + st.peak * 7919)
  st.next_id = 1
  st.ridges, st.spans, st.gondolas, st.skiers, st.bells, st.icicles, st.snowballs = {}, {}, {}, {}, {}, {}, {}
  st.span_by_id, st.gondola_by_id = {}, {}
  st.carried, st.peak_saved = 0, 0
  st.banner_timer, st.clear_timer = 1.65, 0
  st.status = "playing"
  st.avalanche_warn = 0

  local span_count = 2 + st.peak
  st.avalanche_speed = 30 + (st.peak - 1) * 5.5

  local start_y = 148
  st.ridges[1] = { id = next_id(st), x = -24, y = start_y, w = 122, deck = false, seed = 11 }

  local cursor_x, prev_y = 98, start_y
  for i = 0, span_count - 1 do
    local span_w = 204 + floor(rng:next() * 18)
    -- the left pylon stands on the right rim of the ridge before
    local x0 = cursor_x - 6
    local x1 = x0 + span_w
    local mid_x = round((x0 + x1) / 2)

    local climbs = i % 2 == 0
    local next_y
    if climbs then
      next_y = clamp(94 + floor(rng:next() * 10), 90, 106)
    else
      next_y = clamp(146 + floor(rng:next() * 12), 140, 160)
    end

    local top0 = clamp(prev_y - 72 - floor(rng:next() * 10), 46, 82)
    local top1 = clamp(next_y - 62 - floor(rng:next() * 8), 44, 82)
    local mid_top = clamp(round((top0 + top1) / 2) - 4, 44, 74)

    local base_a = clamp(round((prev_y + next_y) / 2) - 4, 108, 128)
    local base_b = clamp(round((prev_y + next_y) / 2) - 8, 102, 124)
    local travel = 34

    -- Snow already lies on cabin A, so the pair hangs out of balance from the start: before a climb A hangs a
    -- little low (snow on B lifts it), over a gorge B hangs high (snow on B sinks it to the outcrop).
    local snow_a, balance
    if climbs then
      snow_a = st.peak >= 2 and 0.85 or 0.45
      balance = snow_a * 0.56
    else
      snow_a = 0.9
      balance = 0.5
    end

    local span_id = next_id(st)
    local a_id = next_id(st)
    local b_id = next_id(st)

    local min_a, max_a = x0 + 22, mid_x - 18
    local min_b, max_b = mid_x + 18, x1 - 22
    local t_a = 0.28 + (i % 2) * 0.16
    local t_b = 0.36 + ((i + 1) % 2) * 0.2

    local cabin_a = {
      id = a_id, span = span_id, side = "A", t = t_a, dir = 1, min_x = min_a, max_x = max_a, base_y = base_a,
      x = min_a + (max_a - min_a) * t_a, y = base_a + balance * travel, cable_y = base_a + balance * travel - 16,
      vx = 0, vy = 0, snow = snow_a, snow_hold = snow_a > 0 and 99 or 0, sway = 0, sway_vel = 0, hit_flash = 0,
    }
    local cabin_b = {
      id = b_id, span = span_id, side = "B", t = t_b, dir = -1, min_x = min_b, max_x = max_b, base_y = base_b,
      x = min_b + (max_b - min_b) * t_b, y = base_b - balance * travel, cable_y = base_b - balance * travel - 16,
      vx = 0, vy = 0, snow = 0, snow_hold = 0, sway = 0, sway_vel = 0, hit_flash = 0,
    }
    local span = {
      id = span_id, x0 = x0, x1 = x1, mid_x = mid_x, top0 = top0, top1 = top1, mid_top = mid_top,
      -- the balance of the pair, -1 to 1: above 0 cabin A hangs low and B high, below 0 the other way
      balance = balance, balance_vel = 0, travel = travel, pulley = i * 0.8, a = cabin_a, b = cabin_b,
    }
    st.spans[#st.spans + 1] = span
    st.span_by_id[span_id] = span
    st.gondolas[#st.gondolas + 1] = cabin_a
    st.gondolas[#st.gondolas + 1] = cabin_b
    st.gondola_by_id[a_id], st.gondola_by_id[b_id] = cabin_a, cabin_b

    -- the ridge to land on, under the right pylon
    local landing_w = 74
    local landing_x = x1 - 10
    st.ridges[#st.ridges + 1] = { id = next_id(st), x = landing_x, y = next_y, w = landing_w, deck = false, seed = i * 37 + st.peak * 11 }

    if climbs then
      -- a skier waits on the high cliff, and two bells mark the way up
      st.skiers[#st.skiers + 1] = { id = next_id(st), x = landing_x + 34, y = next_y, rescued = false, bob = i * 1.3 }
      st.bells[#st.bells + 1] = { id = next_id(st), x = round((min_a + mid_x) / 2), y = base_a - 22, collected = false, bob = i * 1.1 }
      st.bells[#st.bells + 1] = { id = next_id(st), x = round((mid_x + max_b) / 2), y = next_y - 14, collected = false, bob = i * 1.1 + 0.9 }
    else
      -- an outcrop deep in the gorge with a skier on it: only a cabin weighed down, or a swing, gets there
      local outcrop_y = 176
      st.ridges[#st.ridges + 1] = { id = next_id(st), x = mid_x - 23, y = outcrop_y, w = 46, deck = false, seed = i * 19 + 5 }
      st.skiers[#st.skiers + 1] = { id = next_id(st), x = mid_x, y = outcrop_y, rescued = false, bob = i * 0.9 }
      -- one more on the ridge of a last span, and on every such ridge of the two highest peaks
      if i == span_count - 1 or st.peak >= 3 then
        st.skiers[#st.skiers + 1] = { id = next_id(st), x = landing_x + 38, y = next_y, rescued = false, bob = i * 1.7 + 0.5 }
      end
      st.bells[#st.bells + 1] = { id = next_id(st), x = round((x0 + mid_x) / 2), y = base_a - 14, collected = false, bob = i + 0.4 }
      st.bells[#st.bells + 1] = { id = next_id(st), x = round((mid_x + x1) / 2), y = base_b + 10, collected = false, bob = i + 1.2 }
    end

    -- an icicle hangs in the way (not on the very first span of the first peak)
    if st.peak >= 2 or i >= 1 then
      st.icicles[#st.icicles + 1] = { id = next_id(st), x = round(mid_x + (climbs and 42 or -40)), y = clamp(mid_top + 10, 48, 82), shattered = false }
    end

    cursor_x = landing_x + landing_w
    prev_y = next_y
  end

  -- the chalet's deck runs on from the last ridge
  local deck_x = cursor_x - 4
  local deck_y = clamp(prev_y, 118, 150)
  st.ridges[#st.ridges + 1] = { id = next_id(st), x = deck_x, y = deck_y, w = 148, deck = true, seed = 999 }
  st.chalet_x = deck_x + 64
  st.chalet_y = deck_y
  st.level_length = deck_x + 110
  st.peak_skiers = #st.skiers

  -- the otter on the first ledge, its scarf laid out behind it
  local sx, sy = 46, start_y - 6
  local scarf = {}
  for i = 0, 8 do scarf[i + 1] = { x = sx - i * 3, y = sy - 2 } end
  st.otter = {
    x = sx, y = sy, vx = 0, vy = 0, facing = 1,
    mode = "ground",       -- "ground", "air", "roof" (on a cabin), "swing" (under one) or "cable" (on the rope)
    gondola = nil,         -- the id of the cabin it rides or swings from
    span = nil,            -- the id of the span whose rope it slides on
    swing_angle = 0, swing_vel = 0, rope = 26,
    coyote = 0.11,         -- seconds a jump still counts after the ground is gone
    jump_buffer = 0,       -- seconds a press of jump is remembered
    invuln = 0, throw_anim = 0, throw_cooldown = 0,
    snowballs = MAX_SNOWBALLS, regen = 0,
    hearts = clamp(hearts, 1, MAX_HEARTS),
    run_cycle = 0,
    regrab_id = nil, regrab_timer = 0,  -- the cabin just left cannot be caught again at once
    scarf = scarf,
  }

  st.avalanche_x = -82
  st.cam_x = 0
  step_counterweights(st, 0.016, NO_INPUT)
  update_smart_targets(st)
end

-- How high the rope of a span hangs at world x: from pylon to cabin to pylon in straight runs, each with a little sag.
local function rope_run(ax, ay, bx, by, x)
  local t = clamp((x - ax) / max(1, bx - ax), 0, 1)
  return ay + (by - ay) * t + sin(t * exact.PI) * 2.5
end

function R.cable_y(span, wx)
  local a, b = span.a, span.b
  if wx <= a.x then return rope_run(span.x0, span.top0, a.x, a.cable_y, wx) end
  if wx <= span.mid_x then return rope_run(a.x, a.cable_y, span.mid_x, span.mid_top, wx) end
  if wx <= b.x then return rope_run(span.mid_x, span.mid_top, b.x, b.cable_y, wx) end
  return rope_run(b.x, b.cable_y, span.x1, span.top1, wx)
end
local cable_y = R.cable_y

-- ---- the cabins on their rope

-- A cabin glides to and fro along its half of the span and hangs as high as the balance says. With the otter on its
-- roof the player drives it: left and right at speed, otherwise slowly onward.
local function move_cabin(st, span, g, sign, ridden, inp, dt)
  local prev_x, prev_y = g.x, g.y
  local track = max(12, g.max_x - g.min_x)
  local speed = g.dir * (20 + st.peak * 2.5)
  if ridden and st.otter.mode == "roof" then
    local drive = (inp.right and 1 or 0) - (inp.left and 1 or 0)
    speed = drive ~= 0 and drive * 58 or 26
  end
  g.t = g.t + (speed / track) * dt
  if g.t >= 1 then
    g.t, g.dir = 1, -1
  elseif g.t <= 0 then
    g.t, g.dir = 0, 1
  end
  g.x = g.min_x + track * g.t
  g.y = g.base_y + sign * span.balance * span.travel
  g.cable_y = g.y - 16
  g.vx = dt > 0 and (g.x - prev_x) / dt or 0
  g.vy = dt > 0 and (g.y - prev_y) / dt or 0
end

-- The heart of the game: the two cabins of a span are each other's counterweight. What lies on A against what lies
-- on B (snow, and the otter) is where the balance wants to be; a spring pulls it there, so the lighter cabin rises.
step_counterweights = function(st, dt, inp)
  local o = st.otter
  local attached = (o.mode == "roof" or o.mode == "swing") and o.gondola or nil
  for _, span in ipairs(st.spans) do
    local a, b = span.a, span.b
    local on_a, on_b = attached == a.id, attached == b.id

    for n = 1, 2 do
      local g = n == 1 and a or b
      if g.hit_flash > 0 then g.hit_flash = max(0, g.hit_flash - dt) end
      -- snow stays a while after a hit and then melts away
      if g.snow > 0 then
        if g.snow_hold > 0 then
          g.snow_hold = max(0, g.snow_hold - dt)
        else
          g.snow = max(0, g.snow - dt * 0.14)
        end
      end
      -- the cabin swings on its hanger and comes to rest
      g.sway_vel = g.sway_vel + -g.sway * 26 * dt
      g.sway_vel = g.sway_vel * exp(-3.4 * dt)
      g.sway = g.sway + g.sway_vel * dt
    end

    local weight_a = a.snow + (on_a and OTTER_WEIGHT or 0)
    local weight_b = b.snow + (on_b and OTTER_WEIGHT or 0)
    local target = clamp((weight_a - weight_b) * 0.58, -1, 1)

    span.balance_vel = span.balance_vel + (target - span.balance) * 26 * dt
    span.balance_vel = span.balance_vel * exp(-4.4 * dt)
    span.balance = span.balance + span.balance_vel * dt
    if span.balance > 1 then
      span.balance = 1
      if span.balance_vel > 0 then span.balance_vel = span.balance_vel * -0.25 end
    elseif span.balance < -1 then
      span.balance = -1
      if span.balance_vel < 0 then span.balance_vel = span.balance_vel * -0.25 end
    end

    -- the wheel on the middle pylon turns with the rope
    span.pulley = span.pulley + (span.balance_vel * 3.4 + 0.55) * dt

    move_cabin(st, span, a, 1, on_a, inp, dt)
    move_cabin(st, span, b, -1, on_b, inp, dt)
  end
end

-- ---- what a throw aims at

local function nearest_icicle_ahead(st, ox, oy, range)
  local best, best_dist = nil, huge
  for _, ic in ipairs(st.icicles) do
    if not ic.shattered then
      local dx = ic.x - ox
      if dx >= 16 and dx <= range then
        local dist = hypot(dx, ic.y - oy)
        if dist < best_dist then best, best_dist = ic, dist end
      end
    end
  end
  return best
end

local function nearest_gondola(st, ox, oy, dir, range, except)
  local best, best_dist = nil, huge
  for _, g in ipairs(st.gondolas) do
    if g.id ~= except then
      local dx = (g.x - ox) * dir
      if dx >= 8 and dx <= range then
        local dist = hypot(g.x - ox, g.y - oy)
        if dist < best_dist then best, best_dist = g, dist end
      end
    end
  end
  return best
end

-- The cabin or the icicle a throw without a pointer goes to. From a cabin it is the cabin's partner (that is the
-- throw that moves the otter's own cabin); from B with right held, what lies ahead. Otherwise an icicle in front,
-- then the nearest cabin on the side faced or held, then one behind. Returns a cabin, or nil and an icicle.
local function smart_target(st, prefer_left, prefer_right)
  local o = st.otter
  if o.gondola ~= nil and (o.mode == "roof" or o.mode == "swing") then
    local cur = st.gondola_by_id[o.gondola]
    local span = cur and st.span_by_id[cur.span]
    if cur and span then
      if cur.side == "B" and prefer_right then
        local icicle = nearest_icicle_ahead(st, o.x, o.y, 190)
        if icicle then return nil, icicle end
        local ahead = nearest_gondola(st, o.x, o.y, 1, 215, cur.id)
        if ahead then return ahead, nil end
      end
      return cur.side == "A" and span.b or span.a, nil
    end
  end

  if not prefer_left then
    local icicle = nearest_icicle_ahead(st, o.x, o.y, 165)
    if icicle then return nil, icicle end
  end

  local dir = prefer_left and -1 or prefer_right and 1 or o.facing
  local g = nearest_gondola(st, o.x, o.y, dir, 235, o.gondola)
  if g then return g, nil end
  return nearest_gondola(st, o.x, o.y, -dir, 180, o.gondola), nil
end

-- What the picture marks: the target of a throw now, and the cabin a press of jump would catch in the air.
update_smart_targets = function(st)
  local o = st.otter
  local g, icicle = smart_target(st, false, false)
  st.aim_gondola = g and g.id or nil
  st.aim_icicle = icicle and icicle.id or nil

  st.grapple_gondola = nil
  if o.mode == "air" then
    local best = GRAPPLE_RADIUS
    for _, c in ipairs(st.gondolas) do
      if o.regrab_id ~= c.id then
        local d = hypot(o.x - c.x, o.y - (c.y + 6))
        if d < best then
          best = d
          st.grapple_gondola = c.id
        end
      end
    end
  end
end

-- ---- points and hurt

local function award(st, base, wx, wy, label, colour)
  st.score = st.score + round(base * st.combo)
  if st.score > st.best then st.best = st.score end
  juice.popup(st.juice, wx, wy, label, colour)
end

local function bump_combo(st)
  st.combo = min(8, st.combo + 1)
  st.combo_timer = 4.2
end

-- A heart is lost. With none left the run is over. Otherwise the otter is thrown clear and cannot be hurt for a
-- moment: out of a chasm onto the nearest safe ridge, by the avalanche forward (and the avalanche falls back), by
-- an icicle backwards.
local function hurt(st, chasm, avalanche)
  local o = st.otter
  o.hearts = max(0, o.hearts - 1)
  st.combo, st.combo_timer = 1, 0
  juice.shake(st.juice, 0.55)
  juice.freeze(st.juice, 4)

  if o.hearts <= 0 then
    st.status = "gameover"
    st.lock_timer = 0.5
    if st.score > st.best then st.best = st.score end
    juice.burst(st.juice, o.x, o.y, 20, "snowPure", { speed = 92, gravity = 120, life = 0.55, size = 2 })
    emit(st, "gameover", 1.0)
    return
  end

  o.invuln = 1.65
  o.mode = "air"
  o.gondola, o.span = nil, nil
  emit(st, "hurt", avalanche and 0.85 or 1.0)

  if chasm then
    local safe_x = max(o.x, st.avalanche_x + 74)
    local best, best_dist = st.ridges[1], huge
    for _, r in ipairs(st.ridges) do
      local cx = r.x + r.w * 0.5
      local d = abs(cx - safe_x)
      if cx >= st.avalanche_x + 35 and d < best_dist then best, best_dist = r, d end
    end
    o.x = best.x + min(26, best.w * 0.5)
    o.y = best.y - 26
    o.vx, o.vy = 40, -120
    juice.burst(st.juice, o.x, o.y, 14, "iceBright", { speed = 70, gravity = 75, life = 0.4, size = 2 })
    juice.popup(st.juice, o.x, o.y - 12, "RESCUE LIFT!", "iceBright")
  elseif avalanche then
    o.vx, o.vy = 185, -175
    st.avalanche_x = min(st.avalanche_x, o.x - 86)
    juice.burst(st.juice, o.x, o.y, 18, "snowPure", { speed = 95, gravity = 110, life = 0.48, size = 2 })
    juice.popup(st.juice, o.x, o.y - 14, "POWDER BLAST!", "snowPure")
  else
    o.vx, o.vy = -o.facing * 70, -135
  end
end

-- ---- the otter

-- In the air, a press of jump catches what is near: a cabin's hook first (onto its roof from above, into a swing
-- from below), else the rope of the span it is over. True when something was caught.
local function grapple_or_clamp(st)
  local o = st.otter
  local best, best_dist = nil, GRAPPLE_RADIUS
  for _, g in ipairs(st.gondolas) do
    if o.regrab_id ~= g.id then
      local dist = hypot(o.x - g.x, o.y - (g.y + 6))
      if dist < best_dist then best, best_dist = g, dist end
    end
  end

  if best then
    if o.y < best.y - 4 then
      o.mode = "roof"
      o.gondola = best.id
      o.x = best.x
      o.y = best.y - 14
    else
      o.mode = "swing"
      o.gondola = best.id
      local dx = o.x - best.x
      local dy = max(10, o.y - (best.y + 8))
      o.rope = clamp(hypot(dx, dy), 18, 30)
      o.swing_angle = clamp(atan2(dx, dy), -1.1, 1.1)
      -- the speed it came with becomes the speed of the swing
      o.swing_vel = clamp(o.vx / max(18, o.rope) + 1.8 * o.facing, -6.2, 6.2)
    end
    best.sway_vel = best.sway_vel + o.facing * 2.8
    juice.burst(st.juice, best.x, best.y + 8, 8, "goldBright", { speed = 55, gravity = 65, life = 0.28, size = 2 })
    emit(st, "clamp", 1.08)
    return true
  end

  for _, span in ipairs(st.spans) do
    if o.x >= span.x0 + 8 and o.x <= span.x1 - 8 then
      local cy = cable_y(span, o.x)
      if abs(o.y - (cy + 8)) <= CABLE_GRAB_RADIUS then
        o.mode = "cable"
        o.span = span.id
        o.gondola = nil
        o.y = cy + 10
        o.vy = 0
        juice.burst(st.juice, o.x, cy, 8, "goldPale", { speed = 52, gravity = 70, life = 0.25, size = 2 })
        emit(st, "clamp", 1.24)
        return true
      end
    end
  end
  return false
end

-- A snowball leaves the otter's paw. With the pointer it flies to where the pointer is (and snaps to a cabin or an
-- icicle near it); without, to the smart target, led a little when that moves; with no target, straight ahead.
local function throw_snowball(st, inp)
  local o = st.otter
  if o.snowballs <= 0 or o.throw_cooldown > 0 then return false end

  local sx, sy = o.x + o.facing * 6, o.y - 4
  local vx, vy = o.facing * 220, -150

  if inp.pointer_throw and inp.pointer_x ~= nil and inp.pointer_y ~= nil then
    local wx, wy = inp.pointer_x + st.cam_x, inp.pointer_y
    local tx, ty = wx, wy
    local snapped = false
    for _, g in ipairs(st.gondolas) do
      if hypot(g.x - wx, g.y - wy) < 28 then
        tx, ty = g.x + g.vx * 0.25, g.y - 4
        snapped = true
        break
      end
    end
    if not snapped then
      for _, ic in ipairs(st.icicles) do
        if not ic.shattered and hypot(ic.x - wx, ic.y + 6 - wy) < 24 then
          tx, ty = ic.x, ic.y + 6
          break
        end
      end
    end
    o.facing = tx >= o.x and 1 or -1
    vx, vy = throw_velocity(sx, sy, tx, ty)
  else
    local g, icicle = smart_target(st, inp.left and not inp.right, inp.right and not inp.left)
    if g then
      local lead = clamp(hypot(g.x - sx, g.y - sy) / 270, 0.2, 0.55)
      local tx = clamp(g.x + g.vx * lead * 0.65, g.min_x, g.max_x)
      o.facing = tx >= o.x and 1 or -1
      vx, vy = throw_velocity(sx, sy, tx, g.y - 5)
    elseif icicle then
      o.facing = icicle.x >= o.x and 1 or -1
      vx, vy = throw_velocity(sx, sy, icicle.x, icicle.y + 6)
    else
      local dir = (inp.left and not inp.right) and -1 or (inp.right and not inp.left) and 1 or o.facing
      vx = dir * 230
      vy = inp.up and -225 or inp.down and -85 or -155
    end
  end

  st.snowballs[#st.snowballs + 1] = { id = next_id(st), x = sx, y = sy, vx = vx, vy = vy, life = 1.5 }
  o.snowballs = max(0, o.snowballs - 1)
  o.throw_cooldown = 0.26
  o.throw_anim = 0.18
  juice.burst(st.juice, sx, sy, 5, "snowPure", { speed = 46, gravity = 75, life = 0.22, size = 2 })
  emit(st, "throw", 1.0 + (MAX_SNOWBALLS - o.snowballs) * 0.06)
  return true
end

-- On a cabin's roof: carried along, snowballs full. Down with jump drops into a swing under it; jump leaps off,
-- and from a cabin that is surging upward the leap is a catapult.
local function otter_on_roof(st, o, g, inp)
  o.x = g.x
  o.y = g.y - 14
  o.vx, o.vy = g.vx, g.vy
  o.coyote = 0.12
  if o.snowballs < MAX_SNOWBALLS then o.snowballs = MAX_SNOWBALLS end

  if inp.down and inp.jump_pressed then
    o.mode = "swing"
    o.swing_angle = 0.25 * o.facing
    o.swing_vel = 3.2 * o.facing
    o.rope = 24
    o.jump_buffer = 0
    emit(st, "clamp", 0.92)
    return
  end

  if o.jump_buffer > 0 then
    local catapult = g.vy < -22
    o.mode = "air"
    o.gondola = nil
    o.regrab_id, o.regrab_timer = g.id, 0.22
    o.jump_buffer = 0
    o.coyote = 0

    local dir = (inp.right and 1 or 0) - (inp.left and 1 or 0)
    if catapult then
      o.vy = JUMP_VEL * 1.32 + min(0, g.vy * 0.35)
      o.vx = g.vx + (dir ~= 0 and dir * 95 or o.facing * 52)
      st.catapults = st.catapults + 1
      award(st, 150, o.x, o.y - 12, "HOIST!", "goldBright")
      juice.burst(st.juice, o.x, o.y + 4, 14, "goldBright", { speed = 78, gravity = 90, life = 0.45, size = 2 })
      juice.burst(st.juice, o.x, o.y + 4, 10, "snowPure", { speed = 62, gravity = 70, life = 0.4, size = 2 })
      juice.shake(st.juice, 0.24)
      emit(st, "catapult", 1.08)
    else
      o.vy = JUMP_VEL + min(0, g.vy * 0.4)
      o.vx = g.vx + dir * 78
      juice.burst(st.juice, o.x, o.y + 4, 6, "snowPure", { speed = 44, gravity = 80, life = 0.3, size = 2 })
      emit(st, "jump", 1.04)
    end
    g.sway_vel = g.sway_vel + o.facing * 2.2
  end
end

-- Hanging under a cabin: a pendulum the player pumps with left and right. Up reels in onto the roof, jump lets go
-- with the swing's speed, down drops once the rope is all out.
local function otter_on_swing(st, o, g, inp, dt)
  local anchor_x = g.x + sin(g.sway) * 4
  local anchor_y = g.y + 8
  local pump = (inp.right and 1 or 0) - (inp.left and 1 or 0)

  local acc = -15.5 * sin(o.swing_angle) + pump * 11.5
  o.swing_vel = o.swing_vel + acc * dt
  o.swing_vel = o.swing_vel * exp(-1.15 * dt)
  o.swing_angle = clamp(o.swing_angle + o.swing_vel * dt, -1.25, 1.25)

  -- the cabin feels the swing
  g.sway_vel = g.sway_vel + o.swing_vel * 0.35 * dt

  o.x = anchor_x + sin(o.swing_angle) * o.rope
  o.y = anchor_y + cos(o.swing_angle) * o.rope
  o.vx = g.vx + cos(o.swing_angle) * o.swing_vel * o.rope
  o.vy = g.vy - sin(o.swing_angle) * o.swing_vel * o.rope

  if inp.up and abs(o.swing_angle) < 0.75 then
    o.rope = o.rope - 75 * dt
    if o.rope <= 14 then
      o.mode = "roof"
      o.y = g.y - 14
      emit(st, "clamp", 1.18)
      return
    end
  else
    o.rope = min(28, o.rope + 22 * dt)
  end

  if o.jump_buffer > 0 then
    local catapult = g.vy < -20
    o.mode = "air"
    o.gondola = nil
    o.regrab_id, o.regrab_timer = g.id, 0.24
    o.jump_buffer = 0

    local dir = pump ~= 0 and pump or (o.swing_vel >= -0.3 and 1 or -1)
    local boost = min(115, abs(o.swing_vel) * 32)
    o.vx = g.vx + dir * (105 + boost)
    o.vy = (catapult and JUMP_VEL * 1.24 or JUMP_VEL * 1.06) - boost * 0.28
    st.swing_launches = st.swing_launches + 1
    if catapult then
      st.catapults = st.catapults + 1
      award(st, 150, o.x, o.y - 12, "HOIST!", "goldBright")
      emit(st, "catapult", 1.12)
    else
      emit(st, "swing_launch", 1.05)
    end
    juice.burst(st.juice, o.x, o.y, 10, "goldPale", { speed = 68, gravity = 70, life = 0.36, size = 2 })
    return
  end

  if inp.down and o.rope >= 27 then
    o.mode = "air"
    o.gondola = nil
    o.regrab_id, o.regrab_timer = g.id, 0.25
  end
end

-- Clamped onto the rope: it slides, fast with right held, back with left. It slides onto the roof of a cabin it
-- meets and flies off the end of the span; down lets go, jump leaps off.
local function otter_on_cable(st, o, span, inp, dt)
  local steer = (inp.right and 1 or 0) - (inp.left and 1 or 0)
  o.vx = steer > 0 and 148 or steer < 0 and -78 or 96
  o.x = o.x + o.vx * dt
  local cy = cable_y(span, o.x)
  o.vy = (cy + 10 - o.y) / max(0.016, dt)
  o.y = cy + 10

  -- sparks fly from the clamp
  if floor(st.time * 30) % 2 == 0 then
    juice.burst(st.juice, o.x - o.facing * 2, cy, 1, "goldBright", {
      speed = 32, gravity = 90, life = 0.2, size = 1, angle = o.facing > 0 and exact.PI or 0, spread = 0.7,
    })
  end

  for _, g in ipairs(st.gondolas) do
    if g.span == span.id and abs(g.x - o.x) < 12 then
      o.mode = "roof"
      o.gondola = g.id
      o.span = nil
      emit(st, "clamp", 1.15)
      return
    end
  end

  if o.x < span.x0 + 4 or o.x > span.x1 - 4 then
    o.mode = "air"
    o.span = nil
    o.vy = -85
    return
  end

  if inp.down then
    o.mode = "air"
    o.span = nil
    o.vy = 28
    return
  end

  if o.jump_buffer > 0 then
    o.mode = "air"
    o.span = nil
    o.jump_buffer = 0
    o.vy = JUMP_VEL * 0.96
    emit(st, "jump", 1.08)
    juice.burst(st.juice, o.x, cy, 6, "goldPale", { speed = 46, gravity = 75, life = 0.26, size = 2 })
  end
end

local function step_otter(st, dt, inp)
  local o = st.otter
  if o.invuln > 0 then o.invuln = max(0, o.invuln - dt) end
  if o.throw_anim > 0 then o.throw_anim = max(0, o.throw_anim - dt) end
  if o.throw_cooldown > 0 then o.throw_cooldown = max(0, o.throw_cooldown - dt) end
  if o.regrab_timer > 0 then
    o.regrab_timer = max(0, o.regrab_timer - dt)
    if o.regrab_timer <= 0 then o.regrab_id = nil end
  end

  -- a snowball grows back every 0.85 s (ground, a roof and a rescue fill the pack at once)
  if o.snowballs < MAX_SNOWBALLS then
    o.regen = o.regen + dt
    if o.regen >= 0.85 then
      o.regen = 0
      o.snowballs = o.snowballs + 1
    end
  else
    o.regen = 0
  end

  if inp.right and not inp.left then
    o.facing = 1
  elseif inp.left and not inp.right then
    o.facing = -1
  end

  if inp.jump_pressed then
    o.jump_buffer = 0.13
  elseif o.jump_buffer > 0 then
    o.jump_buffer = max(0, o.jump_buffer - dt)
  end

  if (inp.throw_pressed or inp.pointer_throw) and o.throw_cooldown <= 0 and o.snowballs > 0 then
    throw_snowball(st, inp)
  end

  if o.mode == "roof" then
    local g = o.gondola ~= nil and st.gondola_by_id[o.gondola] or nil
    if g then return otter_on_roof(st, o, g, inp) end
    o.mode = "air"
  end
  if o.mode == "swing" then
    local g = o.gondola ~= nil and st.gondola_by_id[o.gondola] or nil
    if g then return otter_on_swing(st, o, g, inp, dt) end
    o.mode = "air"
  end
  if o.mode == "cable" then
    local span = o.span ~= nil and st.span_by_id[o.span] or nil
    if span then return otter_on_cable(st, o, span, inp, dt) end
    o.mode = "air"
  end

  -- on the ground and in the air: run, fall, jump
  local dir = (inp.right and 1 or 0) - (inp.left and 1 or 0)
  local accel = o.mode == "ground" and 960 or 540
  local target = dir * RUN_SPEED
  if dir ~= 0 then
    if o.vx < target then
      o.vx = min(target, o.vx + accel * dt)
    elseif o.vx > target then
      o.vx = max(target, o.vx - accel * dt)
    end
  else
    local friction = o.mode == "ground" and 820 or 140
    if abs(o.vx) <= friction * dt then
      o.vx = 0
    else
      o.vx = o.vx - (o.vx > 0 and 1 or -1) * friction * dt
    end
  end

  if o.mode == "ground" then
    o.coyote = 0.11
    if o.snowballs < MAX_SNOWBALLS then o.snowballs = MAX_SNOWBALLS end
    if abs(o.vx) > 15 then o.run_cycle = o.run_cycle + dt * 11 end
  else
    o.coyote = max(0, o.coyote - dt)
    -- letting go of jump early cuts the rise short
    local gravity = (not inp.jump_held and o.vy < -50) and GRAVITY * 1.65 or GRAVITY
    o.vy = min(290, o.vy + gravity * dt)
  end

  if o.jump_buffer > 0 then
    if o.coyote > 0 then
      o.mode = "air"
      o.vy = JUMP_VEL
      o.coyote = 0
      o.jump_buffer = 0
      juice.burst(st.juice, o.x, o.y + 6, 7, "snowPure", { speed = 42, gravity = 85, life = 0.28, size = 2 })
      emit(st, "jump", 1.0)
    elseif grapple_or_clamp(st) then
      o.jump_buffer = 0
      return
    end
  end

  local prev_y = o.y
  o.x = o.x + o.vx * dt
  o.y = o.y + o.vy * dt

  if o.x < 10 then
    o.x = 10
    if o.vx < 0 then o.vx = 0 end
  end
  if o.x > st.level_length + 46 then
    o.x = st.level_length + 46
    if o.vx > 0 then o.vx = 0 end
  end

  -- falling onto a cabin's roof
  if o.vy >= -10 then
    for _, g in ipairs(st.gondolas) do
      if o.regrab_id ~= g.id then
        local roof_y = g.y - 14
        if abs(o.x - g.x) <= 16 and prev_y <= roof_y + 8 and o.y >= roof_y - 4 then
          o.mode = "roof"
          o.gondola = g.id
          o.x, o.y = g.x, roof_y
          o.vx, o.vy = g.vx, g.vy
          g.sway_vel = g.sway_vel + o.facing * 2.1
          juice.burst(st.juice, g.x, roof_y + 6, 6, "snowPure", { speed = 38, gravity = 75, life = 0.26, size = 2 })
          emit(st, "clamp", 1.0)
          return
        end
      end
    end
  end

  -- landing on a ridge
  local grounded = false
  for _, r in ipairs(st.ridges) do
    if o.x >= r.x - 4 and o.x <= r.x + r.w + 4 then
      local surface = r.y - 6
      if o.vy >= 0 and prev_y <= surface + 7 and o.y >= surface - 2 then
        if o.mode ~= "ground" and o.vy > 75 then
          juice.burst(st.juice, o.x, r.y, 7, "snowPure", { speed = 44, gravity = 85, life = 0.28, size = 2 })
          emit(st, "land", 1.0)
        end
        o.y = surface
        o.vy = 0
        o.mode = "ground"
        grounded = true
        break
      end
    end
  end
  if not grounded and o.mode == "ground" then o.mode = "air" end

  -- a fall into the chasm costs a heart and never ends the way
  if o.y > SCREEN_H + 14 then hurt(st, true, false) end
end

-- ---- snowballs

-- A snowball on a cabin: snow that stays for 3.4 s, a kick to the pair's balance (on A it sinks A and lifts B, on
-- B the other way), and 75 points.
function R.snow_on_gondola(st, g, impact_vx)
  g.snow = min(3.4, g.snow + SNOWBALL_WEIGHT)
  g.snow_hold = 3.4
  g.hit_flash = 0.14
  g.sway_vel = g.sway_vel + (impact_vx >= 0 and 1 or -1) * 4.2

  local span = st.span_by_id[g.span]
  if span then
    span.balance_vel = clamp(span.balance_vel + (g.side == "A" and 2.8 or -2.8), -6.5, 6.5)
    st.shifts = st.shifts + 1
    juice.burst(st.juice, span.mid_x, span.mid_top - 2, 10, "goldBright", { speed = 64, gravity = 95, life = 0.32, size = 1 })
  end

  juice.burst(st.juice, g.x, g.y - 8, 16, "snowPure", { speed = 78, gravity = 105, life = 0.42, size = 2 })
  juice.burst(st.juice, g.x, g.y - 8, 8, "iceBright", { speed = 62, gravity = 80, life = 0.36, size = 2 })
  juice.shake(st.juice, 0.22)
  juice.freeze(st.juice, 2)
  award(st, 75, g.x, g.y - 16, "+75 WEIGHT", "iceBright")
  emit(st, "snow_hit", 1.0)
  emit(st, "pulley_shift", g.side == "A" and 0.96 or 1.1)
end

local function step_snowballs(st, dt)
  local balls = st.snowballs
  for i = #balls, 1, -1 do
    local sb = balls[i]
    sb.life = sb.life - dt
    sb.vy = sb.vy + SNOWBALL_GRAVITY * dt
    sb.x = sb.x + sb.vx * dt
    sb.y = sb.y + sb.vy * dt

    -- powder trails behind it
    if floor(st.time * 40 + (i - 1)) % 2 == 0 then
      juice.burst(st.juice, sb.x, sb.y, 1, "snowCream", { speed = 14, gravity = 25, life = 0.18, size = 1 })
    end

    local hit = false
    for _, g in ipairs(st.gondolas) do
      if abs(sb.x - g.x) <= 17 and abs(sb.y - (g.y - 2)) <= 16 then
        R.snow_on_gondola(st, g, sb.vx)
        hit = true
        break
      end
    end

    if not hit then
      for _, ic in ipairs(st.icicles) do
        if not ic.shattered and abs(sb.x - ic.x) <= 11 and sb.y >= ic.y - 4 and sb.y <= ic.y + 18 then
          ic.shattered = true
          st.icicles_shattered = st.icicles_shattered + 1
          award(st, 200, ic.x, ic.y + 4, "+200 ICE!", "iceBright")
          juice.burst(st.juice, ic.x, ic.y + 8, 16, "iceBright", { speed = 88, gravity = 140, life = 0.45, size = 2 })
          juice.burst(st.juice, ic.x, ic.y + 8, 10, "snowPure", { speed = 68, gravity = 110, life = 0.35, size = 2 })
          juice.shake(st.juice, 0.26)
          juice.freeze(st.juice, 2)
          emit(st, "shatter", 1.06)
          hit = true
          break
        end
      end
    end

    if not hit then
      for _, r in ipairs(st.ridges) do
        if sb.x >= r.x and sb.x <= r.x + r.w and sb.y >= r.y - 2 then
          juice.burst(st.juice, sb.x, r.y - 1, 9, "snowPure", { speed = 52, gravity = 110, life = 0.3, size = 2 })
          emit(st, "snow_hit", 0.85)
          hit = true
          break
        end
      end
    end

    if hit or sb.life <= 0 or sb.y > SCREEN_H + 24 then table.remove(balls, i) end
  end
end

-- ---- skiers, bells and icicles in the way

local function step_interactions(st)
  local o = st.otter

  -- a skier reached is carried along: points times the combo, a full pack, and the avalanche falls back
  for _, sk in ipairs(st.skiers) do
    if not sk.rescued and hypot(o.x - sk.x, o.y - (sk.y - 8)) <= 20 then
      sk.rescued = true
      st.carried = st.carried + 1
      st.rescued_total = st.rescued_total + 1
      st.peak_saved = st.peak_saved + 1
      o.snowballs = MAX_SNOWBALLS
      bump_combo(st)
      st.avalanche_x = st.avalanche_x - 48
      award(st, 500, sk.x, sk.y - 16, string.format("+%d SAVED!", 500 * st.combo), "goldBright")
      juice.burst(st.juice, sk.x, sk.y - 8, 16, "tealBright", { speed = 82, gravity = 80, life = 0.48, size = 2 })
      juice.burst(st.juice, sk.x, sk.y - 8, 12, "goldBright", { speed = 68, gravity = 65, life = 0.45, size = 2 })
      juice.freeze(st.juice, 3)
      juice.shake(st.juice, 0.24)
      emit(st, "rescue", 1.0 + min(0.4, (st.combo - 1) * 0.08))
    end
  end

  for _, b in ipairs(st.bells) do
    if not b.collected and hypot(o.x - b.x, o.y - b.y) <= 15 then
      b.collected = true
      if o.snowballs < MAX_SNOWBALLS then o.snowballs = o.snowballs + 1 end
      bump_combo(st)
      award(st, 100, b.x, b.y - 8, string.format("+%d", 100 * st.combo), "goldPale")
      juice.burst(st.juice, b.x, b.y, 8, "goldBright", { speed = 55, gravity = 60, life = 0.34, size = 2 })
      emit(st, "bell", 1.0 + min(0.45, st.combo * 0.06))
    end
  end

  -- an icicle touched breaks and hurts
  if o.invuln <= 0 then
    for _, ic in ipairs(st.icicles) do
      if not ic.shattered and abs(o.x - ic.x) <= 9 and o.y >= ic.y - 2 and o.y <= ic.y + 17 then
        ic.shattered = true
        juice.burst(st.juice, ic.x, ic.y + 8, 14, "iceBright", { speed = 80, gravity = 130, life = 0.4, size = 2 })
        emit(st, "shatter", 0.82)
        hurt(st, false, false)
        break
      end
    end
  end
end

-- ---- the avalanche and the chalet

-- The avalanche rolls on from the left, faster when the otter is far ahead and slower when it is close. Reaching
-- the chalet ends the peak: a bonus for every skier brought along and for the peak, then the next peak or victory.
local function step_avalanche_and_goal(st, dt)
  local o = st.otter
  local gap = o.x - st.avalanche_x
  local speed = st.avalanche_speed
  if gap > 250 then
    speed = speed * 1.48
  elseif gap < 68 then
    speed = speed * 0.84
  end
  st.avalanche_x = st.avalanche_x + speed * dt

  if st.avalanche_warn > 0 then st.avalanche_warn = st.avalanche_warn - dt end
  if gap < 96 and st.avalanche_warn <= 0 then
    st.avalanche_warn = 2.6
    emit(st, "avalanche_warn", 0.95)
  end

  if st.avalanche_x >= o.x - 8 and o.invuln <= 0 then
    hurt(st, false, true)
    if st.status == "gameover" then return end
  end

  if o.x >= st.chalet_x - 8 then
    local bonus = st.carried * 350 + st.peak * 500
    st.score = st.score + bonus
    if st.score > st.best then st.best = st.score end
    juice.burst(st.juice, st.chalet_x + 20, st.chalet_y - 24, 24, "goldBright", { speed = 96, gravity = 95, life = 0.65, size = 2 })
    juice.burst(st.juice, st.chalet_x + 20, st.chalet_y - 24, 18, "snowPure", { speed = 82, gravity = 85, life = 0.55, size = 2 })
    juice.popup(st.juice, st.chalet_x + 16, st.chalet_y - 38, string.format("+%d EVAC!", bonus), "goldBright")
    juice.shake(st.juice, 0.32)

    if st.peak >= MAX_PEAKS then
      st.status = "victory"
      st.lock_timer = 0.55
      emit(st, "victory", 1.0)
    else
      st.status = "peak_clear"
      st.clear_timer = 1.55
      emit(st, "peak_clear", 1.0)
    end
  end
end

-- The scarf: nine points, each kept three pixels from the one before, blown back by the wind and the otter's speed.
local function update_scarf(st, dt)
  local o = st.otter
  local scarf = o.scarf
  scarf[1].x = o.x - o.facing * 3
  scarf[1].y = o.y - 2
  local wind = -o.facing * 42 - o.vx * 0.14
  for i = 2, #scarf do
    local prev, cur = scarf[i - 1], scarf[i]
    cur.x = cur.x + wind * dt
    cur.y = cur.y + (-14 + sin(st.time * 14 + (i - 1) * 0.85) * 24) * dt
    local dx, dy = cur.x - prev.x, cur.y - prev.y
    local d = hypot(dx, dy)
    if d == 0 then d = 0.001 end
    cur.x = prev.x + (dx / d) * 3.0
    cur.y = prev.y + (dy / d) * 3.0
  end
end

-- ---- one step

-- One step of dt seconds (the game runs 60 a second). inp says what the player wants now: left, right, up, down
-- (held), jump_pressed, jump_held, throw_pressed, continue_pressed, and for a throw with the pointer pointer_throw
-- with pointer_x and pointer_y in screen pixels.
function R.step(st, dt, inp)
  dt = clamp(dt, 0, 0.05)
  st.time = st.time + dt
  if st.lock_timer > 0 then st.lock_timer = max(0, st.lock_timer - dt) end
  if st.banner_timer > 0 then st.banner_timer = max(0, st.banner_timer - dt) end

  -- over, one way or the other: a press starts again (after a moment, so a press meant for the game does not)
  if st.status == "victory" or st.status == "gameover" then
    juice.step(st.juice, dt)
    if st.lock_timer <= 0 and (inp.continue_pressed or inp.jump_pressed) then R.start_run(st, 1) end
    return
  end

  -- a peak is cleared: a moment to look, then the next one, with a heart back
  if st.status == "peak_clear" then
    juice.step(st.juice, dt)
    st.clear_timer = st.clear_timer - dt
    update_scarf(st, dt)
    if st.clear_timer <= 0 then R.load_peak(st, st.peak + 1, min(MAX_HEARTS, st.otter.hearts + 1)) end
    return
  end

  -- during a freeze only the sparks move
  if juice.step(st.juice, dt) then return end

  if st.combo_timer > 0 then
    st.combo_timer = st.combo_timer - dt
    if st.combo_timer <= 0 then
      st.combo_timer = 0
      st.combo = 1
    end
  end

  step_counterweights(st, dt, inp)
  step_otter(st, dt, inp)
  step_snowballs(st, dt)
  step_interactions(st)
  step_avalanche_and_goal(st, dt)

  -- the camera looks ahead of the otter and follows softly
  local target = clamp(st.otter.x - 122, 0, max(0, st.level_length - SCREEN_W + 70))
  st.cam_x = st.cam_x + (target - st.cam_x) * min(1, dt * 7.5)
  update_scarf(st, dt)
  update_smart_targets(st)
end

-- What tests and the picture ask of the rules.
R.smart_target = smart_target
R.grapple_or_clamp = grapple_or_clamp
R.throw_snowball = throw_snowball

return R
