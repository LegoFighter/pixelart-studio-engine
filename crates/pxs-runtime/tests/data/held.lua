-- Sounds held, for tests/hold.rs and crates/pxs-web/check-held.mjs: SCENE says which.
local scenes = {
  -- one sound that swells and wanders
  wind = function(n)
    if n == 1 then
      w = sound.hold({ { wave = "noise", filter = { freq = 600, q = 0.8 }, vol = 0.05 }, { wave = "sine", freq = 90, vol = 0.02 } }, { side = -0.3, over = 0.5 })
    end
    w:set({ volume = 1 + math.floor(n / 7) % 4 / 4, filter = 400 + n * 9, side = n / 60 - 1, over = 0.2 })
  end,
  -- every wave, its pitch up and down
  engine = function(n)
    if n == 1 then
      e = sound.hold({ { wave = "sawtooth", freq = 55 }, { wave = "square", freq = 27.5, vol = 0.05, filter = 300 }, { wave = "triangle", freq = 110 }, { wave = "sine", freq = 55 } })
    end
    if n % 20 == 0 then e:set({ pitch = 0.5 + n % 60 / 20, filter = { freq = 200 + n, q = 0.5 + n / 60 } }) end
  end,
  -- more than there may be, begun and ended all the time
  crowd = function(n)
    all = all or {}
    if n % 5 == 0 then
      if #all == 8 then table.remove(all, 1):stop(0.4) end
      all[#all + 1] = sound.hold({ { wave = "sine", freq = 200 + n * 7 }, { wave = "noise", filter = 1000 + n * 20 } }, { side = n % 3 - 1, volume = 0.6 })
    end
    if n == 110 then sound.hold() end
  end,
}
local n = 0
function update()
  n = n + 1
  scenes[SCENE](n)
end
