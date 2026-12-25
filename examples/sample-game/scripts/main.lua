-- Harvest Watch: bring in the supplies before night falls on the castle.
-- A sample game of pixelart.studio Engine — Alpha, on assets of the demo project "Castle Siege".

local speed = 70
local world = { w = 800, h = 480 }
local hero, supplies, crows = nil, {}, {}
local carried, total, left = 0, 0, 90
local done = false

-- the knight's sheet has a row per side: S, W, N, E
local SIDE = { down = 0, left = 1, up = 2, right = 3 }

local function scatter(asset, n)
  for _ = 1, n do
    local s = sprite.new(asset, math.random(60, world.w - 60), math.random(60, world.h - 40))
    table.insert(supplies, s)
    total = total + 1
  end
end

function init()
  math.randomseed(7)
  hero = sprite.find("hero")
  hero.layer = 1
  camera.follow(hero)
  scatter("hay-bale", 5)
  scatter("barrel", 5)
  for i = 1, 3 do
    local c = sprite.new("crow", 0, 0)
    c.layer = 2
    c:play("fly")
    crows[i] = { s = c, r = 70 + i * 40, a = i * 2.1, v = 0.6 + i * 0.15 }
  end
end

local function walk(dt)
  local dx, dy = 0, 0
  if input.down("left") then dx = dx - 1; hero.dir = SIDE.left end
  if input.down("right") then dx = dx + 1; hero.dir = SIDE.right end
  if input.down("up") then dy = dy - 1; hero.dir = SIDE.up end
  if input.down("down") then dy = dy + 1; hero.dir = SIDE.down end
  if dx ~= 0 or dy ~= 0 then
    local n = math.sqrt(dx * dx + dy * dy)
    hero.x = math.max(20, math.min(world.w - 20, hero.x + dx / n * speed * dt))
    hero.y = math.max(40, math.min(world.h - 10, hero.y + dy / n * speed * dt))
    hero:play("walk")
  else
    hero:stop()
  end
end

function update(dt)
  for _, c in ipairs(crows) do
    c.a = c.a + c.v * dt
    c.s.x = 400 + math.cos(c.a) * c.r
    c.s.y = 200 + math.sin(c.a) * c.r * 0.5
    c.s.dir = (math.sin(c.a) > 0) and 1 or 3
  end
  if done then
    if input.pressed("start") or input.pressed("action") then
      for _, s in ipairs(supplies) do s:remove() end
      supplies, carried, total, left, done = {}, 0, 0, 90, false
      scatter("hay-bale", 5)
      scatter("barrel", 5)
    end
    return
  end
  left = left - dt
  walk(dt)
  for i = #supplies, 1, -1 do
    if hero:overlaps(supplies[i]) then
      supplies[i]:remove()
      table.remove(supplies, i)
      carried = carried + 1
      sound.play("pickup")
      camera.shake(1, 0.15)
    end
  end
  if carried == total or left <= 0 then done = true end
end

function draw()
  gfx.rect(0, 0, game.width, 13, "#0f1119")
  gfx.text(4, 3, "SUPPLIES " .. carried .. "/" .. total, "#ffd75e")
  gfx.text(game.width - 4, 3, "TIME " .. math.max(0, math.ceil(left)), "#6cb6ff", { align = "right" })
  if done then
    local msg = carried == total and "ALL SUPPLIES IN!" or "NIGHT FELL..."
    local cx, cy = game.width / 2, game.height / 2
    gfx.panel(cx - 88, cy - 16, 176, 32, "#0f1119", "#3a4058", "#272c3f")
    gfx.text(cx, cy - 9, msg, "#ffd75e", { align = "center" })
    gfx.text(cx, cy + 3, "PRESS ENTER TO PLAY AGAIN", "#eceef5", { align = "center" })
  end
end
