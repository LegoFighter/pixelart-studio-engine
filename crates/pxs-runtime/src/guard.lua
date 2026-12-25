-- What stops a script stops it for good. The engine runs this before a game's own scripts and hands it `stopped(e)`,
-- which gives the reason when the script was stopped (e: what a protected call caught). Lua's own functions that catch
-- an error hand the reason on instead of letting the script go on; for everything else they are what they were.
local stopped = ...
local pcall, xpcall, setmetatable, rawget, type, error = pcall, xpcall, setmetatable, rawget, type, error
local create, resume, close, status = coroutine.create, coroutine.resume, coroutine.close, coroutine.status

local function back(ok, ...)
  if not ok then
    local why = stopped((...))
    if why then error(why, 0) end
  end
  return ok, ...
end

function _G.pcall(f, ...) return back(pcall(f, ...)) end

function _G.xpcall(f, handler, ...)
  if type(handler) ~= "function" then error("bad argument #2 to 'xpcall' (function expected, got " .. type(handler) .. ")", 2) end
  -- (a handler that gave something else for the error would hide that the memory is full)
  return back(xpcall(f, function(e)
    if stopped(e) then return e end
    return handler(e)
  end, ...))
end

-- A finalizer runs whenever the collector finds its table, in the middle of anything, and Lua drops its errors.
function _G.setmetatable(t, mt)
  if type(mt) == "table" and rawget(mt, "__gc") ~= nil then
    error("setmetatable: a game's tables have no __gc; the engine frees what nothing holds any more", 2)
  end
  return setmetatable(t, mt)
end

function coroutine.resume(co, ...) return back(resume(co, ...)) end

function coroutine.close(co) return back(close(co)) end

local function on(co, ok, ...)
  if ok then return ... end
  local e = (...)
  if status(co) == "dead" then
    local closed, why = close(co)
    if not closed then e = why end
  end
  error(stopped(e) or e, 2)
end

function coroutine.wrap(f)
  local co = create(f)
  return function(...) return on(co, resume(co, ...)) end
end
