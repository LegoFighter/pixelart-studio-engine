-- itch.io upload: pushes the finished export with butler (https://itch.io/docs/butler/).
-- plugin.settings.target  "user/game" on itch.io
-- plugin.settings.channel the channel; "{target}" becomes the export's target (linux-x86_64, windows-x86_64, ...)
local s = plugin.settings
local e = plugin.export

local target = s.target or ""
if not target:match("^[%w_%-]+/[%w_%-]+$") then
  error("Set the itch.io project as user/game (it is " .. target .. ")")
end

local channel = s.channel
if channel == nil or channel == "" or channel == "{target}" then
  channel = e.target
end
channel = channel:gsub("{target}", e.target)

plugin.log("Uploading " .. e.name .. " " .. e.version .. " to " .. target .. ":" .. channel)
local code, out = plugin.exec("butler", {"push", e.dir, target .. ":" .. channel, "--userversion", e.version})
plugin.log(out)
if code ~= 0 then
  error("butler stopped with " .. tostring(code))
end
plugin.log("Done: https://" .. target:match("^([^/]+)") .. ".itch.io/" .. target:match("/(.+)$"))
