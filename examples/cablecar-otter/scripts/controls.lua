-- What the player's hands mean to the rules. A and D or the arrows run, pump the swing and drive a cabin; W, S or up
-- and down reel the swing in and let go; Space, Z, J or Enter jump and clamp; X, K or Shift throw. With the pointer a
-- click is a jump, a click on a cabin or an icicle a throw at it, and the right button a throw at where it points.
-- On a touch screen the pad runs, button A jumps (it is Space) and button B throws.
local exact = require("exact")
local hypot = exact.hypot
local floor = math.floor

local JUMP = { "key:space", "key:z", "key:j", "key:enter" }
local THROW = { "key:x", "key:k", "key:shift", "touch:b" }

local M = {}

local function any(test, names)
  for i = 1, #names do
    if test(names[i]) then return true end
  end
  return false
end

-- The pointer's place in whole screen pixels.
function M.pointer()
  local x, y = input.mouse()
  x, y = floor(x), floor(y)
  if x < 0 then x = 0 elseif x > game.width - 1 then x = game.width - 1 end
  if y < 0 then y = 0 elseif y > game.height - 1 then y = game.height - 1 end
  return x, y
end

-- A click within 26 pixels of a cabin or 22 of an icicle is a throw at it.
local function on_target(st, px, py)
  local wx = px + st.cam_x
  for _, g in ipairs(st.gondolas) do
    if hypot(g.x - wx, g.y - py) <= 26 then return true end
  end
  for _, ic in ipairs(st.icicles) do
    if not ic.shattered and hypot(ic.x - wx, ic.y + 7 - py) <= 22 then return true end
  end
  return false
end

-- What the rules are given for this step. `pointer` false: the pointer's buttons do not count (a card lies over
-- the picture and took the click).
function M.read(st, pointer)
  local px, py = M.pointer()
  local click = pointer and input.pressed("mouse:left")
  local right = pointer and input.pressed("mouse:right")
  local held = pointer and input.down("mouse:left")
  local playing = st.status == "playing"
  local jump = any(input.pressed, JUMP)
  local target = playing and click and on_target(st, px, py)
  return {
    left = input.down("left"), right = input.down("right"), up = input.down("up"), down = input.down("down"),
    jump_pressed = jump or (playing and click and not target),
    jump_held = any(input.down, JUMP) or (held and not target),
    throw_pressed = any(input.pressed, THROW),
    continue_pressed = jump or click,
    pointer_throw = playing and (right or target),
    pointer_x = px, pointer_y = py,
  }
end

return M
