# Plugins for the pixelart.studio Engine

This folder is the registry of plugins. Every plugin the Engine's catalogue offers is a folder here. You can add
yours with a pull request.

People who use the Engine never see this folder. They open **Plugins** behind the gear of the app, pick a category and press
**Install**. This page is for you, who writes a plugin.

## What a plugin is

A plugin is a small Lua script that runs after an export. It takes the finished export somewhere: to a store, to a
server of the maker's own, into an installer, into a message to a team.

It runs in a sandbox:

- It sees the export it runs on: its folder, its archive, the platform, the game's name and version.
- It can write files, and only inside the export's folder.
- It can run programs, and only the ones its manifest names. A person sees those names before they install it.
- Those programs get only the environment variables its manifest names. A person sees those too.
- The sandbox ends there: a program that runs can do whatever the person can on their computer. The Engine says so
  before an install. That is why a plugin in this registry names only programs from a short list we have looked at
  ([MANIFEST.md](MANIFEST.md), *Reviewed programs*).
- It has no network of its own and opens no files of its own. What reaches the outside goes through a program it
  names.

## What a plugin is not

- It is not part of the game. Nothing of it goes into an export unless it writes a file there.
- It does not change the editor, and it does not run while the game runs.
- It is not a way to run a shell or a script of another language. See *What is refused*.
- It is not sold. Nothing in this registry costs anything.

## A small plugin, complete

A plugin is a folder with three files. The folder's name is the plugin's id.

`plugins/my-upload/manifest.json`:

```json
{
  "id": "my-upload",
  "name": "My upload",
  "version": "1.0.0",
  "about": "Uploads an export to your space on example.org with mytool. Install mytool first and set MYTOOL_KEY under Export.",
  "author": "Ann Example",
  "licence": "MIT",
  "homepage": "https://example.org/my-upload",
  "category": "hosting",
  "permissions": { "exec": ["mytool"], "env": ["MYTOOL_KEY"] },
  "settings": [
    { "key": "space", "label": "Your space on example.org", "required": true, "example": "ann/moon-garden" }
  ]
}
```

`plugins/my-upload/plugin.lua`:

```lua
-- My upload: copies the finished export to a space on example.org with mytool.
local e = plugin.export
local space = plugin.settings.space
if not space:match("^[%w_%-]+/[%w_%-]+$") then
  error("Set your space as user/name (it is " .. space .. ")")
end

plugin.log("Uploading " .. e.name .. " " .. e.version .. " (" .. e.target .. ") to " .. space)
local code = plugin.exec("mytool", { "push", e.dir, space })
if code ~= 0 then
  error("mytool stopped with " .. tostring(code))
end
plugin.write("upload.txt", "Uploaded to " .. space .. "\n")
plugin.log("Done.")
```

`plugins/my-upload/README.md`:

```markdown
# My upload

Uploads a finished export to your space on example.org with mytool.

## What it does

After an export it runs `mytool push <the export's folder> <your space>` and writes `upload.txt` into the export's
folder. The export goes to example.org, to the space you name, and nowhere else.

## What must be installed

- `mytool`, from https://example.org/mytool, on your PATH.

## Settings

| Setting | What to enter |
|---|---|
| Your space on example.org | your space as `user/name` |

## Programs and environment

It may run `mytool`. It is given `MYTOOL_KEY`, your key for example.org.
```

This example loads from its folder as it stands (a test of the Engine takes it from this page and runs it). To come
into the registry, `mytool` would have to be on the list of reviewed programs first. Every field of the manifest is
explained in [MANIFEST.md](MANIFEST.md).

## What your Lua has

It is Lua 5.4 with `string`, `table`, `math`, `utf8` and the plain functions (`pairs`, `ipairs`, `tostring`,
`tonumber`, `type`, `error`, `pcall`, `select`, `assert`). And one table, `plugin`:

| Name | What it is |
|---|---|
| `plugin.settings` | the values the person typed for your settings, by `key`, always text. A setting left empty has its `default`, or `""`. |
| `plugin.export` | the export you run on: `dir` (its folder), `archive` (the packed file), `target` (like `linux-x86_64`), `name` and `version` of the game |
| `plugin.exec(program, args)` | runs a program your manifest names, found on PATH, inside the export's folder. `args` is a list of texts. Returns the exit code and what the program printed. |
| `plugin.write(path, text)` | writes a file inside the export's folder. A path that leads out of it is an error. |
| `plugin.log(text)` | a line in the export's log, which the person sees |

Things to know:

- Each `plugin.exec` puts the program, its arguments and its output into the log. Never pass a key as an argument.
  Ask for it in `permissions.env`: the Engine keeps the value in the person's keychain and hands it to your program
  as an environment variable. Your Lua never sees it.
- Your programs get `PATH`, `HOME` and the temp folder's variables from the machine, the variables you name, and
  nothing else.
- A required setting that is empty stops the plugin before it starts, with the setting's label in the message.
- `error("…")` ends the plugin. Its message stands in the log, so write it for the person who exported.
- There is no `os`, `io`, `require`, `debug`, `load` or `dofile`, and no compiled Lua.
- Write `plugin.exec("mytool", …)` with the program's name as a plain text in quotes, right there. A reader must
  see which program runs.

## Try it before you send it

**In the Engine.** Open **Plugins** behind the gear and press **Load a plugin from a folder…**. Choose your folder. The Engine reads
it the way the registry's check does and lists what it finds. When nothing is left, it shows the same question
everybody gets before an install, and then your plugin is there under **Export**. Export a game and read the log.
After a change, press **Load again**. This works without an account and without a network. A plugin loaded this way
is marked as tested by nobody, and nothing updates it.

**In a checkout of this repository.** Put your folder into `plugins/` and run:

```
scripts/check-plugins.sh my-upload
```

It reads the folder, then runs your plugin once against a made-up export: every program you name is a stand-in that
prints one line and ends with 0, every setting has its `example`, every variable a made-up value. You see the log.
The script runs cargo with `--offline`, so build the Engine once before (or run `cargo fetch`).

## Send it

One pull request adds one folder:

1. Add `plugins/<your id>/` with the three files.
2. Run `scripts/check-plugins.sh <your id>` until it says there is nothing to fix.
3. Run `scripts/check-plugins.sh --index`. It writes `plugins/index.json` from the folders. Commit it with your
   folder. If another plugin was merged before yours, run it again: nobody writes that file by hand.
4. Run `cargo test --workspace`. This is the gate: a pull request that fails it is not merged.
5. Open the pull request. Say in two sentences what the plugin does and where an export goes.

Read [CONTRIBUTING.md](CONTRIBUTING.md) before your first one.

## What the check wants

Every finding is a sentence that says what to change. In short:

- The folder's name is the id, and the id is 2 to 40 characters of `a-z`, `0-9` and single dashes.
- The three files are there, as plain UTF-8 text with plain line ends, and nothing else is: no pictures, no
  programs, no archives, no folders. `README.md` up to 32 KiB, `manifest.json` up to 16 KiB, `plugin.lua` up to
  256 KiB.
- The manifest has `id`, `name`, `version`, `about`, `author`, `licence`, `category` and `permissions`. The version
  is `MAJOR.MINOR.PATCH`. The category is one of [CATEGORIES.json](CATEGORIES.json).
- No file holds a mail address. An author is a name to show; whoever wants to be reached gives a `homepage`.
- `permissions.exec` names programs alone: no path, no spaces, no arguments, no shell, no interpreter.
- In the registry, `permissions.exec` names only reviewed programs ([MANIFEST.md](MANIFEST.md) has the list and says how a
  new one gets onto it).
- `permissions.env` names each variable by itself: no `*`.
- The Lua reads as Lua 5.4 and uses only what a plugin has.
- The Lua runs exactly the programs the manifest names: none more, none fewer.
- The name, the id and the author do not say `pixelart` or `official`. Only the plugins in [OURS](OURS) are ours.
- The plugin gets through the made-up export without a Lua error.

## What reviewers look at

A person reads every plugin before it is merged. They look at what a check cannot see:

- Does the README say what the plugin does, which programs must be installed and where an export goes?
- Does the Lua do that, and nothing else?
- Is every program it runs on the list of reviewed ones, and used for what it is on the list for?
- Does it ask only for the variables that tool needs?
- Can anybody read the Lua? Short, plain code is merged sooner.
- For an update: did the version go up, and did what it may do grow?

We may ask for changes or say no. We say why.

## What is refused

- Shells, interpreters and launchers as programs (`sh`, `bash`, `cmd`, `powershell`, `python`, `node`, `lua`, `env`,
  `xargs` and the like). Through one of them a plugin could run anything. The one list is `SHELLS` in
  `crates/pxs-export/src/plugin.rs`.
- Any other program that is not on the list of reviewed ones ([MANIFEST.md](MANIFEST.md)).
- A plugin that downloads a program or a script and runs it.
- A plugin that sends a maker's files anywhere its README does not say.
- A clone of a plugin that is already here, under a new name. Send a pull request to that plugin instead.
- A plugin that says it is ours, or the platform's own, when it is not.
- Code that hides what it does: packed, generated to be unreadable, or built to get around the check.
- Adverts, tracking, and anything that asks a maker for money.

## Updates

An update is a pull request that changes your folder and raises `version`. The Engine tells everybody who has the
plugin that a newer version is there. It never installs one by itself. If the new version may run more programs or
gets more variables than the installed one, the Engine shows what is new and asks again before it installs.

## Withdrawal

A plugin that harms people, breaks its own README, or no longer works and is not fixed is withdrawn: its manifest
gets a line `"withdrawn": "<the reason, in a sentence>"`. From then on the catalogue does not offer it. Everybody who
has it installed is told so, with the reason, and it does not run for them until they decide to keep it or remove
it. You can ask for your own plugin to be withdrawn the same way. It comes back when the line is taken out again.

## The files of this folder

| File | What it is |
|---|---|
| `<id>/` | one plugin: `manifest.json`, `plugin.lua`, `README.md` |
| `CATEGORIES.json` | the categories of the catalogue. A new one is a pull request of its own. |
| `OURS` | the ids of the plugins written by pixelart.studio |
| `index.json` | made from the folders by `scripts/check-plugins.sh --index`: every plugin with the hash and size of each file. The server hands out exactly this. |
| `MANIFEST.md` | every field of a manifest |
| `CONTRIBUTING.md` | the rules for handing a plugin in |
