-- Steam upload (stub): writes app_build.vdf for SteamPipe and runs steamcmd with it.
-- Not done yet: several depots, launch options, the Steamworks SDK inside the game (achievements, overlay).
local s = plugin.settings
local e = plugin.export

local app, depot = s.app_id or "", s.depot_id or ""
if not app:match("^%d+$") or not depot:match("^%d+$") then
  error("Set the Steam App ID and Depot ID (numbers)")
end

local vdf = string.format([["AppBuild"
{
	"AppID" "%s"
	"Desc" "%s %s (%s)"
	"ContentRoot" "%s"
	"BuildOutput" "steam-output"
	"SetLive" "%s"
	"Depots"
	{
		"%s"
		{
			"FileMapping"
			{
				"LocalPath" "*"
				"DepotPath" "."
				"recursive" "1"
			}
		}
	}
}
]], app, e.name, e.version, e.target, e.dir, s.branch or "", depot)

plugin.write("steam/app_build.vdf", vdf)
plugin.log("Wrote steam/app_build.vdf")

if (s.steam_user or "") == "" then
  error("Set the Steam build account (log in with steamcmd once yourself, so it keeps the login)")
end
local code, out = plugin.exec("steamcmd", {"+login", s.steam_user, "+run_app_build", e.dir .. "/steam/app_build.vdf", "+quit"})
plugin.log(out)
if code ~= 0 then
  error("steamcmd stopped with " .. tostring(code))
end
