-- Sine, cosine, arc tangent, the exponential and the length of a vector, written out in plain arithmetic.
--
-- The rules of the game are worked out with these and never with math.sin and its like: those come from the
-- machine's own C library, and the libraries of Linux, Windows, macOS and the browser differ in the last bit of
-- their answers. Additions, multiplications, divisions and square roots are the same everywhere, so a run of the
-- game is the same numbers on every machine, step for step. The series are the classic ones (fdlibm's): good to the
-- last bit or the one before it.
local floor, sqrt, abs = math.floor, math.sqrt, math.abs

local M = {}

M.PI = 3.141592653589793

-- pi/2 in two parts (the first has 33 bits, so a whole multiple of it is exact), and 2/pi
local PIO2_1, PIO2_1T, INVPIO2 = 1.57079632673412561417e+00, 6.07710050650619224932e-11, 6.36619772367581382433e-01
local S1, S2, S3 = -1.66666666666666324348e-01, 8.33333333332248946124e-03, -1.98412698298579493134e-04
local S4, S5, S6 = 2.75573137070700676789e-06, -2.50507602534068634195e-08, 1.58969099521155010221e-10
local C1, C2, C3 = 4.16666666666666019037e-02, -1.38888888888741095749e-03, 2.48015872894767294178e-05
local C4, C5, C6 = -2.75573143513906633035e-07, 2.08757232129817482790e-09, -1.13596475577881948265e-11

-- sine and cosine of x + y for |x| up to pi/4 (y is the small rest of x)
local function ksin(x, y)
  local z = x * x
  local w = z * z
  local r = S2 + z * (S3 + z * S4) + z * w * (S5 + z * S6)
  local v = z * x
  return x - ((z * (0.5 * y - v * r) - y) - v * S1)
end

local function kcos(x, y)
  local z = x * x
  local w = z * z
  local r = z * (C1 + z * (C2 + z * C3)) + w * w * (C4 + z * (C5 + z * C6))
  local hz = 0.5 * z
  w = 1.0 - hz
  return w + (((1.0 - w) - hz) + (z * r - x * y))
end

-- x as a quarter turn count and what is left over, in two parts
local function quarter(x)
  local n = floor(x * INVPIO2 + 0.5) + 0.0
  local r = x - n * PIO2_1
  local w = n * PIO2_1T
  local y0 = r - w
  return n % 4, y0, (r - y0) - w
end

function M.sin(x)
  local q, y0, y1 = quarter(x)
  if q == 0 then return ksin(y0, y1) end
  if q == 1 then return kcos(y0, y1) end
  if q == 2 then return -ksin(y0, y1) end
  return -kcos(y0, y1)
end

function M.cos(x)
  local q, y0, y1 = quarter(x)
  if q == 0 then return kcos(y0, y1) end
  if q == 1 then return -ksin(y0, y1) end
  if q == 2 then return -kcos(y0, y1) end
  return ksin(y0, y1)
end

local AT = {
  3.33333333333329318027e-01, -1.99999999998764832476e-01, 1.42857142725034663711e-01, -1.11111104054623557880e-01,
  9.09088713343650656196e-02, -7.69187620504482999495e-02, 6.66107313738753120669e-02, -5.83357013379057348645e-02,
  4.97687799461593236017e-02, -3.65315727442169155270e-02, 1.62858201153657823623e-02,
}
local ATAN_HI = { 4.63647609000806093515e-01, 7.85398163397448278999e-01, 9.82793723247329054082e-01, 1.57079632679489655800e+00 }
local ATAN_LO = { 2.26987774529616870924e-17, 3.06161699786838301793e-17, 1.39033110312309984516e-17, 6.12323399573676603587e-17 }

-- the arc tangent of a number that is not negative
local function atan_pos(x)
  local id = 0
  if x < 0.4375 then
    if x < 1.862645149230957e-09 then return x end
  elseif x < 0.6875 then
    id, x = 1, (2.0 * x - 1.0) / (2.0 + x)
  elseif x < 1.1875 then
    id, x = 2, (x - 1.0) / (x + 1.0)
  elseif x < 2.4375 then
    id, x = 3, (x - 1.5) / (1.0 + 1.5 * x)
  else
    id, x = 4, -1.0 / x
  end
  local z = x * x
  local w = z * z
  local s1 = z * (AT[1] + w * (AT[3] + w * (AT[5] + w * (AT[7] + w * (AT[9] + w * AT[11])))))
  local s2 = w * (AT[2] + w * (AT[4] + w * (AT[6] + w * (AT[8] + w * AT[10]))))
  if id == 0 then return x - x * (s1 + s2) end
  return ATAN_HI[id] - ((x * (s1 + s2) - ATAN_LO[id]) - x)
end

local PI_LO = 1.2246467991473531772e-16

-- the angle of the point (x, y), -pi to pi
function M.atan2(y, x)
  if y == 0 then
    if x >= 0 then return 0.0 end
    return M.PI
  end
  if x == 0 then
    if y < 0 then return -M.PI / 2 end
    return M.PI / 2
  end
  local z = atan_pos(abs(y / x))
  if x > 0 then
    if y > 0 then return z end
    return -z
  end
  if y > 0 then return M.PI - (z - PI_LO) end
  return (z - PI_LO) - M.PI
end

local LN2_HI, LN2_LO, INVLN2 = 6.93147180369123816490e-01, 1.90821492927058770002e-10, 1.44269504088896338700e+00
local P1, P2, P3 = 1.66666666666666019037e-01, -2.77777777770155933842e-03, 6.61375632143793436117e-05
local P4, P5 = -1.65339022054652515390e-06, 4.13813679705723846039e-08

-- e to the x, for x between -700 and 700
function M.exp(x)
  local k, hi, lo = 0, x, 0.0
  if abs(x) > 0.34657359027997264 then
    if x < 0 then k = -floor(-x * INVLN2 + 0.5) else k = floor(x * INVLN2 + 0.5) end
    hi = x - k * LN2_HI
    lo = k * LN2_LO
    x = hi - lo
  end
  local t = x * x
  local c = x - t * (P1 + t * (P2 + t * (P3 + t * (P4 + t * P5))))
  if k == 0 then return 1.0 - ((x * c) / (c - 2.0) - x) end
  local y = 1.0 - ((lo - (x * c) / (2.0 - c)) - hi)
  while k > 0 do y, k = y * 2.0, k - 1 end
  while k < 0 do y, k = y * 0.5, k + 1 end
  return y
end

-- the length of the vector (a, b): both are scaled by the larger before they are squared, so nothing overflows
function M.hypot(a, b)
  a, b = abs(a), abs(b)
  local most = a
  if b > most then most = b end
  if most == 0 then return 0.0 end
  local na, nb = a / most, b / most
  return sqrt(na * na + nb * nb) * most
end

-- the nearest whole number, a half going up (-2.5 becomes -2)
function M.round(x)
  local f = floor(x)
  if x - f >= 0.5 then return f + 1 end
  return f
end

return M
