-- recipes.grid: drawing on the pixel grid itself, so that a figure is clean seen from near: a pixel belongs to a shape or it does
-- not, its colour is a step of a short row of colours, and none stands alone by accident.
--
--   local grid = require("recipes.grid")
--   local HAIR, SKIN = grid.ramp("#e8772e"), grid.ramp("#f2b48a")   -- a dark line first, then from the shade to the light
--   local c = grid.canvas(16, 16)
--   c:fill(c:oval(8, 8, 6, 6), SKIN)                       -- a shape, lit as one body from the upper left
--   c:fill(c:oval(8, 5, 6.5, 4), HAIR)
--   c:tidy()                                               -- single pixels are taken in by what lies round them
--   c:put(5, 8, { "e..e", "e..e" }, { e = "#2a1a5c" })     -- then by hand what makes the face: eyes, a mouth, a button
--   c:draw(0, 0)                                           -- in draw(f) of sprite.sheet, or c:art() for sprite.art
local G = { light = { -0.52, -0.66, 0.54 } }   -- where the light comes from: x to the right, y down, z towards us
local Mask, Canvas = {}, {}
Mask.__index, Canvas.__index = Mask, Canvas
local abs, sqrt, floor, max, min, sin, cos, rad = math.abs, math.sqrt, math.floor, math.max, math.min, math.sin, math.cos, math.rad

-- ---------------------------------------------------------------- rows of colours
local function part(c, k) return tonumber(c:sub(k, k + 1), 16) end
local function mix(a, b, t)
  local s = "#"
  for k = 2, 6, 2 do s = s .. ("%02x"):format(floor(part(a, k) + (part(b, k) - part(a, k)) * t + 0.5)) end
  return s
end
-- From one colour five steps (a dark line, two shades, the colour itself, its light; the shades cooler, the light warmer), or a
-- list mixed by hand, the darkest first.
function G.ramp(c)
  if type(c) == "table" then c.n = #c return c end
  return G.ramp { mix(c, "#1a1030", 0.8), mix(c, "#2c1c5c", 0.46), mix(c, "#44307c", 0.22), c:sub(1, 7), mix(c, "#fff0c4", 0.36) }
end
local single = {}
local function ramp(r)
  if type(r) == "table" then r.n = r.n or #r return r end
  single[r] = single[r] or { r, n = 1 }
  return single[r]
end

-- ---------------------------------------------------------------- shapes
local function mask(w, h) return setmetatable({ w = w, h = h }, Mask) end
local function join(a, b, f)
  local m = mask(a.w, a.h)
  for i = 1, a.w * a.h do if f(a[i], b[i]) then m[i] = true end end
  return m
end
function Mask.__add(a, b) return join(a, b, function(p, q) return p or q end) end
function Mask.__sub(a, b) return join(a, b, function(p, q) return p and not q end) end
function Mask.__mul(a, b) return join(a, b, function(p, q) return p and q end) end
function Mask:has(x, y) return x >= 0 and y >= 0 and x < self.w and y < self.h and self[y * self.w + x + 1] or false end
function Mask:set(x, y) if x >= 0 and y >= 0 and x < self.w and y < self.h then self[y * self.w + x + 1] = true end end
function Mask:each(f) for i = 1, self.w * self.h do if self[i] then f((i - 1) % self.w, (i - 1) // self.w, i) end end end
function Mask:where(f) local m = mask(self.w, self.h) self:each(function(x, y, i) if f(x, y) then m[i] = true end end) return m end
function Mask:move(dx, dy) local m = mask(self.w, self.h) self:each(function(x, y) m:set(x + dx, y + dy) end) return m end
function Mask:grow(n)
  local m = self
  for _ = 1, n or 1 do local o = m m = mask(o.w, o.h) o:each(function(x, y) m:set(x, y) m:set(x + 1, y) m:set(x - 1, y) m:set(x, y + 1) m:set(x, y - 1) end) end
  return m
end
function Mask:shrink(n)
  local m = self
  for _ = 1, n or 1 do local o = m m = o:where(function(x, y) return o:has(x + 1, y) and o:has(x - 1, y) and o:has(x, y + 1) and o:has(x, y - 1) end) end
  return m
end
-- its rim; its rim on one side only: dx, dy point out of the shape there
function Mask:edge() return self - self:shrink() end
function Mask:side(dx, dy) return self:where(function(x, y) return not self:has(x + dx, y + dy) end) end

-- a soft curve through points { x, y, half the width }; `true` in the third place makes a corner
local function curve(p, closed)
  local out, n = {}, #p
  local function at(i) if closed then return p[(i - 1) % n + 1] end return p[max(1, min(n, i))] end
  for i = 1, closed and n or n - 1 do
    local a, b, c, d = at(i - 1), at(i), at(i + 1), at(i + 2)
    if b[3] == true then a = b end
    if c[3] == true then d = c end
    local steps = max(4, floor(abs(c[1] - b[1]) + abs(c[2] - b[2])))
    for k = 0, steps - 1 do
      local t = k / steps
      local function m(j)
        local u, v = tonumber(b[j]) or 0, tonumber(c[j]) or 0
        local m0, m1 = (v - (tonumber(a[j]) or 0)) * 0.5, ((tonumber(d[j]) or 0) - u) * 0.5
        return (2 * t ^ 3 - 3 * t ^ 2 + 1) * u + (t ^ 3 - 2 * t ^ 2 + t) * m0 + (-2 * t ^ 3 + 3 * t ^ 2) * v + (t ^ 3 - t ^ 2) * m1
      end
      out[#out + 1] = { m(1), m(2), type(b[3]) == "number" and m(3) or nil }
    end
  end
  if not closed then out[#out + 1] = p[n] end
  return out
end

function G.canvas(w, h) return setmetatable({ w = w, h = h, ramp = {}, lv = {}, line = {} }, Canvas) end
function Canvas:none() return mask(self.w, self.h) end
function Canvas:painted() local m = self:none() for i = 1, self.w * self.h do if self.ramp[i] then m[i] = true end end return m end
-- where this row of colours lies
function Canvas:of(r) local m = self:none() for i = 1, self.w * self.h do if self.ramp[i] == ramp(r) then m[i] = true end end return m end
function Canvas:box(x, y, w, h) local m = self:none() for j = y, y + h - 1 do for i = x, x + w - 1 do m:set(i, j) end end return m end
function Canvas:poly(q)
  local m = self:none()
  for y = 0, self.h - 1 do
    local cy, xs = y + 0.5, {}
    for i = 1, #q do
      local a, b = q[i], q[i % #q + 1]
      if (a[2] <= cy) ~= (b[2] <= cy) then xs[#xs + 1] = a[1] + (cy - a[2]) / (b[2] - a[2]) * (b[1] - a[1]) end
    end
    table.sort(xs)
    for i = 1, #xs - 1, 2 do for x = max(0, floor(xs[i] + 0.5)), min(self.w - 1, floor(xs[i + 1] - 0.5)) do m[y * self.w + x + 1] = true end end
  end
  return m
end
-- a closed soft shape through its points
function Canvas:blob(p) return self:poly(curve(p, true)) end
function Canvas:oval(cx, cy, rx, ry, deg)
  local q, c, s = {}, cos(rad(deg or 0)), sin(rad(deg or 0))
  for i = 0, 71 do local a = rad(i * 5) local x, y = cos(a) * rx, sin(a) * (ry or rx) q[#q + 1] = { cx + c * x - s * y, cy + s * x + c * y } end
  return self:poly(q)
end
-- a strand of changing width: an arm, a leg, a lock of hair, a tail
function Canvas:strand(p)
  local m = self:none()
  for _, v in ipairs(curve(p)) do
    local r = tonumber(v[3]) or 0.5
    for y = floor(v[2] - r), floor(v[2] + r) do for x = floor(v[1] - r), floor(v[1] + r) do
      if (x + 0.5 - v[1]) ^ 2 + (y + 0.5 - v[2]) ^ 2 <= r * r then m:set(x, y) end
    end end
    m:set(floor(v[1]), floor(v[2]))
  end
  return m
end
-- a line one pixel wide, without doubled corners; `straight`: from point to point
function Canvas:stroke(p, straight)
  local q, t = straight and p or curve(p), {}
  local function step(x, y)
    x, y = floor(x), floor(y)
    local l = t[#t]
    if l and l[1] == x and l[2] == y then return end
    t[#t + 1] = { x, y }
    local a, b, c = t[#t - 2], t[#t - 1], t[#t]
    if a and abs(a[1] - c[1]) == 1 and abs(a[2] - c[2]) == 1 and abs(a[1] - b[1]) + abs(a[2] - b[2]) == 1 then table.remove(t, #t - 1) end
  end
  for i = 1, #q - 1 do
    local a, b = q[i], q[i + 1]
    local n = max(1, floor(max(abs(b[1] - a[1]), abs(b[2] - a[2])) * 4))
    for k = 0, n do step(a[1] + (b[1] - a[1]) * k / n, a[2] + (b[2] - a[2]) * k / n) end
  end
  local m = self:none()
  for _, v in ipairs(t) do m:set(v[1], v[2]) end
  return m
end
-- the pixels of a small drawing whose letters stand in `letters` (nil: all but the dot and the space)
function Canvas:drawn(x, y, rows, letters)
  local m = self:none()
  for j, row in ipairs(rows) do for i = 1, #row do
    local c = row:sub(i, i)
    if letters and letters:find(c, 1, true) or not letters and c ~= "." and c ~= " " then m:set(x + i - 1, y + j - 1) end
  end end
  return m
end

-- ---------------------------------------------------------------- light on a form: each gives a function of x, y
-- a round thing seen from the front: a head, a fruit
function G.egg(cx, cy, rx, ry)
  local L = G.light
  return function(x, y)
    local u, v = (x + 0.5 - cx) / rx, (y + 0.5 - cy) / (ry or rx)
    local d = u * u + v * v
    if d > 0.98 then local k = sqrt(0.98 / d) u, v, d = u * k, v * k, 0.98 end
    local nx, ny, nz = u / rx, v / (ry or rx), sqrt(1 - d) / max(rx, ry or rx) * 1.1
    return (nx * L[1] + ny * L[2] + nz * L[3]) / sqrt(nx * nx + ny * ny + nz * nz)
  end
end
-- what stands upright and is round from side to side: a leg, a coat, a tree
function G.pillar(cx, rx)
  local L = G.light
  return function(x) local u = max(-0.97, min(0.97, (x + 0.5 - cx) / rx)) return u * L[1] + sqrt(1 - u * u) * (L[3] + 0.12) end
end
-- any shape, puffed up: round at its rim, flat from r pixels inwards
function G.puff(m, r)
  local w, h, d, L = m.w, m.h, {}, G.light
  for i = 1, w * h do d[i] = m[i] and 99 or 0 end
  local function get(x, y) if x < 0 or y < 0 or x >= w or y >= h then return 0 end return d[y * w + x + 1] end
  local function pass(x, y, s) local i = y * w + x + 1 if d[i] > 0 then d[i] = min(d[i], get(x - s, y) + 1, get(x, y - s) + 1, get(x - s, y - s) + 1.41, get(x + s, y - s) + 1.41) end end
  for y = 0, h - 1 do for x = 0, w - 1 do pass(x, y, 1) end end
  for y = h - 1, 0, -1 do for x = w - 1, 0, -1 do pass(x, y, -1) end end
  local z = {}
  for i = 1, w * h do local q = min(d[i], r) z[i] = d[i] == 0 and 0 or sqrt(q * (2 * r - q)) end
  for _ = 1, 2 do                                -- (made smooth twice, or the light falls in stripes)
    local o = z
    z = {}
    for i = 1, w * h do
      if m[i] then
        local x, y, s, n = (i - 1) % w, (i - 1) // w, 0, 0
        for j = max(0, y - 1), min(h - 1, y + 1) do for k = max(0, x - 1), min(w - 1, x + 1) do s, n = s + o[j * w + k + 1], n + 1 end end
        z[i] = s / n
      else z[i] = 0 end
    end
  end
  return function(x, y)
    local function q(a, b) if a < 0 or b < 0 or a >= w or b >= h then return 0 end return z[b * w + a + 1] end
    local nx, ny = (q(x - 1, y) - q(x + 1, y)) * 0.5, (q(x, y - 1) - q(x, y + 1)) * 0.5
    return (nx * L[1] + ny * L[2] + L[3]) / sqrt(nx * nx + ny * ny + 1)
  end
end

-- ---------------------------------------------------------------- laying it on the grid
-- A shape in a row of colours. o: `level` (one step for all of it) or `form` (how light falls on it: grid.egg, grid.pillar; a
-- number: puffed up so far, default 4), `from`, `to` (the steps used, default from 2 to the lightest), `bias` (-1 to 1: darker,
-- lighter), `line`: the step of its outline (default 1; false: none), `soft`: the step of the outline where the light comes from,
-- `apart = true`: what lies round it already gets dark there, so that an arm shows before a body of the same colour.
function Canvas:fill(m, r, o)
  o, r = o or {}, ramp(r)
  local from, to = o.from or min(2, r.n), o.to or r.n
  if o.apart then (m:grow() - m):each(function(_, _, i) if self.ramp[i] and not self.line[i] then self.lv[i] = min(self.lv[i], 2) end end) end
  local form = not o.level and (type(o.form) == "function" and o.form or G.puff(m, o.form or 4))
  m:each(function(x, y, i)
    local k = o.level
    if form then k = max(from, min(to, from + floor((0.5 + form(x, y) * 0.5 + (o.bias or 0) - 0.18) / 0.8 * (to - from + 1)))) end
    self.ramp[i], self.lv[i], self.line[i] = r, max(1, min(r.n, k)), nil
  end)
  if o.line ~= false and r.n > 1 then
    m:edge():each(function(x, y, i)
      local lit = o.soft and (not m:has(x - 1, y) or not m:has(x, y - 1)) and m:has(x + 1, y) and m:has(x, y + 1)
      self.lv[i], self.line[i] = min(r.n, lit and o.soft or o.line or 1), true
    end)
  end
  return m
end
-- one step of a colour over a shape or a line; without a colour in the one that lies there
function Canvas:tint(m, level, r)
  r = r and ramp(r)
  m:each(function(_, _, i)
    if r then self.ramp[i] = r end
    if self.ramp[i] then self.lv[i], self.line[i] = max(1, min(self.ramp[i].n, level)), level <= 1 or nil end
  end)
  return m
end
-- so many steps darker (n below 0) or lighter: a shadow that falls, a cheek, a fold. Lines stay
function Canvas:shade(m, n)
  m:each(function(_, _, i) if self.ramp[i] and not self.line[i] then self.lv[i] = max(min(2, self.ramp[i].n), min(self.ramp[i].n, self.lv[i] + n)) end end)
  return m
end
-- A small drawing of letters. key: letter -> { a row of colours, step }, a colour, or a number: so many steps darker or lighter
function Canvas:put(x, y, rows, key)
  for j, row in ipairs(rows) do for i = 1, #row do
    local c, X, Y = key[row:sub(i, i)], x + i - 1, y + j - 1
    if c and X >= 0 and Y >= 0 and X < self.w and Y < self.h then
      local k = Y * self.w + X + 1
      if type(c) == "number" then if self.ramp[k] then self.lv[k] = max(1, min(self.ramp[k].n, self.lv[k] + c)) end
      elseif type(c) == "table" and type(c[1]) == "table" then self.ramp[k], self.lv[k], self.line[k] = ramp(c[1]), c[2] or 1, nil
      else self.ramp[k], self.lv[k], self.line[k] = ramp(c), 1, nil end
    end
  end end
end
-- one dark line round everything painted so far, in the darkest step of what it goes round. `soft`: the step where the light comes from
function Canvas:outline(soft)
  local all = self:painted()
  all:edge():each(function(x, y, i)
    local lit = soft and (not all:has(x - 1, y) or not all:has(x, y - 1)) and all:has(x + 1, y) and all:has(x, y + 1)
    self.lv[i], self.line[i] = min(self.ramp[i].n, lit and soft or 1), true
  end)
end
function Canvas:wipe(m) m:each(function(_, _, i) self.ramp[i], self.line[i] = nil, nil end) end
-- another canvas on this one; `flip`: seen from the other side (draw the light after it, not before: it stays at the upper left)
function Canvas:lay(c, dx, dy, flip)
  c:painted():each(function(x, y, i)
    local X, Y = (flip and c.w - 1 - x or x) + (dx or 0), y + (dy or 0)
    if X >= 0 and Y >= 0 and X < self.w and Y < self.h then
      local k = Y * self.w + X + 1
      self.ramp[k], self.lv[k], self.line[k] = c.ramp[i], c.lv[i], c.line[i]
    end
  end)
end

-- ---------------------------------------------------------------- clean
local function round(self, x, y, f)
  for j = -1, 1 do for k = -1, 1 do
    local X, Y = x + k, y + j
    if (j ~= 0 or k ~= 0) and X >= 0 and Y >= 0 and X < self.w and Y < self.h then f(Y * self.w + X + 1, j == 0 or k == 0) end
  end end
end
-- Pixels that stand alone among other steps of their row are taken in. Lines stay. Call it before what is set by hand.
function Canvas:tidy(m)
  for _ = 1, 2 do
    local new = {}
    (m or self:painted()):each(function(x, y, i)
      if not self.ramp[i] or self.line[i] then return end
      local same, count = 0, {}
      round(self, x, y, function(q, near)
        if self.ramp[q] ~= self.ramp[i] or self.line[q] then return end
        if self.lv[q] == self.lv[i] then same = same + (near and 2 or 1) end
        if near then count[self.lv[q]] = (count[self.lv[q]] or 0) + 1 end
      end)
      if same < 2 then
        local best, n = self.lv[i], 0
        for v = 1, self.ramp[i].n do if (count[v] or 0) > n then best, n = v, count[v] end end
        new[i] = best
      end
    end)
    for i, v in pairs(new) do self.lv[i] = v end
  end
end
-- How clean it is: of 100 pixels so many stand alone (none beside or across has their colour), and where. Below 8 is clean
function Canvas:alone()
  local n, list = 0, {}
  self:painted():each(function(x, y, i)
    n = n + 1
    local c, one = self.ramp[i][self.lv[i]], true
    round(self, x, y, function(q) if self.ramp[q] and self.ramp[q][self.lv[q]] == c then one = false end end)
    if one then list[#list + 1] = { x, y } end
  end)
  return n == 0 and 0 or 100 * #list / n, list
end

-- ---------------------------------------------------------------- what comes out
function Canvas:colour(x, y) local i = y * self.w + x + 1 return self.ramp[i] and self.ramp[i][self.lv[i]] end
function Canvas:draw(x, y) self:painted():each(function(i, j, k) gfx.pixel((x or 0) + i, (y or 0) + j, self.ramp[k][self.lv[k]]) end) end
-- rows of letters and their colours, as sprite.art and gfx.art take them. `colours`: the table of another frame, to go on with
local LETTERS = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789"
function Canvas:art(colours)
  local rows, of, n = {}, {}, 0
  colours = colours or {}
  for l, c in pairs(colours) do of[c], n = l, n + 1 end
  for y = 0, self.h - 1 do
    local t = {}
    for x = 0, self.w - 1 do
      local c = self:colour(x, y)
      if c and not of[c] then
        n = n + 1
        assert(n <= #LETTERS, "grid: more than 62 colours in one drawing: take fewer, shorter rows of colours")
        of[c] = LETTERS:sub(n, n)
        colours[of[c]] = c
      end
      t[#t + 1] = c and of[c] or "."
    end
    rows[#rows + 1] = table.concat(t)
  end
  return rows, colours
end
return G
