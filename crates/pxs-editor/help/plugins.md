# Plugins

A plugin takes a finished export somewhere: it uploads it to itch.io, prepares a Steam build, puts it on a server of your own. It runs after an export, when you choose it there. To put your game on itch.io you need no plugin: **Share** does that.

## Getting a plugin

Open **Plugins** behind the gear. Sign in if you have not: the catalogue belongs to your account. What you have installed is listed there in any case and works without an account and without a network.

1. The catalogue shows its categories, each with one line and the number of plugins in it. Nothing else is loaded yet.
2. Open a category. You get that category's list, twenty plugins a page. Or type into **Search**: it looks through names and descriptions.
3. Press **Install** on a plugin. The engine asks before anything is installed.
4. Read the question and say **Yes, install**. Only now are the plugin's files downloaded. The engine checks them against the catalogue's entry and installs nothing that does not match.
5. Open **Export**, choose the plugin, fill in what it asks for, and export.

## What the question tells you

Before your yes you see:

- **who wrote it**: "by pixelart.studio" for our own plugins; for every other the author's name and the sentence that it comes from the community. We review those; we do not write them;
- **its licence**;
- **the programs it may run**, by name. A plugin can run no other program. Our catalogue takes only plugins whose programs we know;
- **the environment variables it is given**, by name: usually a key of yours for the platform. You type the value under **Export**. It stays in your keychain and is handed to the plugin's programs, never to its code.

A plugin's own code sees the folder of the export it runs on and can write only there. A program it starts is not held back like that: it can do whatever you can on your computer. Install a plugin only if you would run its programs yourself.

Some plugins need a program of the platform on your machine, for example `butler` for itch.io or `steamcmd` for Steam. The plugin's description says which. A `butler` you got under **Share** is found by the plugin too.

## Updates

**Check for updates** asks the catalogue about the plugins you have installed, and about nothing else. The engine also asks when it starts and when you open **Plugins**. A newer version is shown under **Installed** with **Update**; nothing is updated by itself.

If the newer version may run more programs or is given more variables than the one you have, the engine shows what is new and asks again.

## When a plugin is withdrawn

The catalogue can withdraw a plugin, for example when it stopped working or did something its description did not say. The engine then tells you, with the catalogue's reason, and the plugin does not run until you decide: **Remove it** or **Keep it**. If you keep it, it runs as before, and nobody looks after it any more.

## Consoles

Plugins for consoles are private: the platform holders give their SDKs only to registered developers. Once you have that access, write to us.

## Writing a plugin

A plugin is a folder with three files: a manifest, a Lua file and a description.

```lua
-- plugin.lua
local e = plugin.export          -- dir, archive, target, name, version
local where = plugin.settings.target
plugin.log("Uploading " .. e.name .. " " .. e.version)
local code = plugin.exec("mytool", { "push", e.dir, where })
if code ~= 0 then error("upload failed") end
```

What a plugin has:

- `plugin.settings`: the values the person entered;
- `plugin.export`: the export it runs on (`dir`, `archive`, `target`, `name`, `version`);
- `plugin.exec(program, args)`: runs a program, only those its manifest names, with only the environment variables its manifest names; returns the exit code and the output;
- `plugin.write(path, text)`: writes a file inside the export's folder;
- `plugin.log(text)`: a line in the export's log.

Nothing else: no other files, no network of its own, no shell.

To try yours, open **Plugins** and press **Load a plugin from a folder…**. The engine checks the folder, tells you what to change, and asks the same question as for any plugin. A plugin loaded this way is marked as tested by nobody and is never updated. It works without an account.

How to hand a plugin in so that it appears in the catalogue is written in the engine's source, in `plugins/README.md`.
