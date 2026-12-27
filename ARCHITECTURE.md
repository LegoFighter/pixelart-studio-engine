# Architecture

The pixelart.studio Engine is a desktop app for making pixel games together with a coding AI. The maker's own agent
(Claude, Codex, Cursor or another MCP client) writes the game in Lua; the app runs it, shows it to both of them, and
packs it for Linux, Windows and the web. The app asks no language model for anything and holds no key for one.

It is written in Rust. This document says what the parts are, how a game runs, and where to look when you want to
change something. The formats and the Lua API have documents of their own:

| document | what |
|---|---|
| [docs/lua.md](docs/lua.md) | everything a game's Lua can reach: the one reference for makers and their agents |
| [docs/decks.md](docs/decks.md) | the slides of Art Direction, Core Mechanic and Story |
| [docs/preview.md](docs/preview.md) | a game's preview: the clip on its title page |
| [crates/pxs-pxge/FORMAT.md](crates/pxs-pxge/FORMAT.md) | the save file, `.pxge` |
| [crates/pxs-model/FORMAT.md](crates/pxs-model/FORMAT.md) | compiled models, `.pxm` |
| [plugins/README.md](plugins/README.md) | plugins, and how to hand one in |
| [packaging/README.md](packaging/README.md) | what the system knows about the app and its files |

## Words

- **Maker**: the person at the app. **Agent**: the coding AI they work with.
- **Asset**: a drawn thing of a game. Assets are made on pixelart.studio and come from there as sprite sheets (PNG and
  JSON) and compiled models (`.pxm`). The engine that draws them is a Go program that is not part of this repository;
  comments call it "the Go engine" or "the px engine", and its source language `.px`. The app never receives `.px`. A
  game needs no assets: it can draw everything in Lua.
- **Our own games**: a series of small browser games of ours, written in TypeScript on a small engine called
  **pixel-core**. The runtime's drawing, its fonts, its random numbers, its time step and its synthesizer follow
  pixel-core number for number, so that a game brought over from there looks and plays the same. Cablecar Otter in
  `examples/` is one of them.

## The crates

| crate | what it is for |
|---|---|
| `pxs-runtime` | The 2D runtime: game format, sprites, animation, camera, input, sound, music, the Lua API (and in Lua `pixelcore`, the small library our own pixel games are written on), a software renderer. This is what an exported game contains. |
| `pxs-model` | Reads and draws compiled models. |
| `pxs-sound` | Plays a game's sounds and music on the computer (rodio). |
| `pxs-pad` | Reads the computer's gamepads, for the player and the editor: Linux's own files, Windows' XInput. |
| `pxs-player` | The window around the runtime (winit, softbuffer). Its binary ships in every desktop export. It plays a folder or a save file. |
| `pxs-web` | The runtime and the slides for the browser (emscripten): the web player's WebAssembly. |
| `pxs-pxge` | Reads and writes a game's save file, and the clips of games. |
| `pxs-deck` | The slides: from a game's files to pictures and placed words. No window, no network. |
| `pxs-export` | Packs exports, runs plugins in their sandbox, and holds the check of the plugin registry. |
| `pxs-api` | The client of pixelart.studio's HTTP API, the keychain, and the encrypted local cache. |
| `pxs-book` | The book of examples: drawing code of our own games in the Engine's Lua, each held to the picture of its original. |
| `pxs-editor` | The desktop app (egui): games, play, slides, sharing, export, plugins, settings, and the local MCP. |
| `pxs-port` | Holds the games in `examples/` that came from our browser games to what the originals did, step by step. |
| `pxs-trial` | For the server: starts a stranger's game for ten seconds without a window, shut in, and says whether it stops (`scripts/build-trial.sh`). |

Beside them:

- `vendor/lua-src`: Lua 5.4 with a budget that stops scripts which do not end (its README lists the changes).
- `examples/`: whole games, and small ones that show a single thing (`music-box`, `sound-board`, `sample-game`).
- `plugins/`: the plugin registry.
- `tools/`: `port` brings our browser games over into Lua and holds them to their originals, `book` does that for the book of
  examples. `cards` fetches the cards of "New game".
- `scripts/`, `packaging/`, `ci/`: builds, checks and what an installed app needs.

One rule holds between the crates, checked by `scripts/check-deps.sh`: **`pxs-runtime` and `pxs-player` depend on none
of `pxs-api`, `pxs-export`, `pxs-editor` and `pxs-book`.** An exported game carries nothing of the editor and nothing that
talks to a server.

The editor uses egui: one language, one binary, no web view, and exact pixels (`TextureOptions::NEAREST`). The player
does without it: the runtime draws into a buffer of the game's own size, and the window scales it up by whole numbers.
Drawing in software is enough for pixel art, needs no graphics card in tests, and gives the same picture everywhere.

## A game

A game is a folder. In the app it is held in memory, by name:

```
game.json        name, size, scale, entry script, assets, scene, sounds, palette, light, idea card
scripts/*.lua    the code; main.lua by default
data/*.json      what the code reads with game.data; data/story.json is the story
atlas/*.png      the assets' sheets, each with atlas/*.json (cell, frames, anchor)
models/*.pxm     compiled models, for assets that have one
sounds/*         the game's own sound files (.wav, .ogg, .mp3)
design/          what maker and agent agreed on, and the slides that show it: never exported
```

### How it runs

`Runtime::load` reads the game, `init()` runs once, and then the host calls `Runtime::frame(elapsed, &mut input)`.

**Time.** The game runs in fixed steps of 1/60 s, so it plays the same on every screen. The real time that passed (at most
0.1 s) goes into an accumulator; `update(1/60)` runs while it holds a whole step (at most six), then `draw()` once if a
step ran. `pressed` and `released` are cleared after each step and not after each frame, so a press between two steps is
never lost. `set_paused(true)` stops the time.

**Drawing.** The calls of `gfx` are recorded with the pen they were made with (layer, world or screen, blend, target).
`render()` puts the picture together layer by layer: in each layer its sprites by y, then its draws in the order they were
made; draws without a layer come over everything. World draws and sprites move with the camera. Screen draws are what
`draw()` drew: the list is cleared before each `draw()`. Drawing into an image (`gfx.target`) happens at once, and works
anywhere. The primitives are in `gfx.rs`, the pictures with depth in `depth.rs`, the gliding camera in `glide.rs`.

**Colours.** One palette for drawing and models: `#rgb`, `#rrggbb`, `#rrggbbaa`, or a name from game.json's `palette`.
Anything else is magenta, so that a mistake shows.

**Models.** An asset with a model is drawn from it: a sheet for each animation the first time a sprite shows it, and again
when `game.light` changes (`models.rs`). A model that cannot be read falls back to the asset's sheets, with a line in the
log.

**Sound.** The runtime queues `SoundEvent`s and the host plays them: the game's files, or cues the runtime rendered
itself. The synthesizer (`synth.rs`) and the composer (`music.rs`) use only arithmetic that is the same on every
machine, with their own sine, exponential and logarithm. So the same cue is the same samples on Linux, on Windows and in
the browser; golden hashes in `tests/synth.rs` and `tests/music.rs` hold it. Music is made as it sounds: the host pulls the
next samples, and a song costs the memory of its notes.

**Saves.** `save.*` keeps up to 64 KB a game. The host hands the save in before the start and takes it when it changed: the
player keeps it in the system's data folder (`saves.rs`), the web player in the browser's storage, the editor in its own
data folder.

**Hosts.** `pxs-player`, `pxs-web` with `crates/pxs-export/web/player.js`, and the editor's Play page. Tests and the
local MCP run a game without a window, one step a frame.

**Sprites drawn in code.** `sprite.sheet` (`lua_sheet.rs`) calls a game's `draw(f)` once for every frame and keeps what it drew
as an asset's sheets; the sides that look left can be the mirror images of the others. `Runtime::sprites()` (`made.rs`) gives
what the scripts made, for pixelart.studio's packages: a page takes it from the web player as one block of bytes
(`pxs_sprites`), and `pxs-player <game> --sprites <folder>` writes it as files. `scripts/sprites.lua` is loaded without being
asked for, and a game that has it and nothing in its main.lua is shown by `show.lua`.

### Sandbox and limits

A game may come from a stranger, so its Lua is held in:

- It has `table`, `string`, `math`, `utf8` and `coroutine`; no `os`, `io`, `debug` or `package`. `require` loads from
  `scripts/` only. `load`, `loadfile` and `dofile` are taken out (`pxs_runtime::TAKEN_OUT`), and scripts are read as
  source text, never as compiled chunks.
- Each call of `init`, `update` or `draw` has 100 million turns of loops and calls of functions (`FRAME_BUDGET`), and the
  scripts have 256 MB (`LUA_MEMORY`). Lua counts the turns itself, in the copy under `vendor/lua-src`: a count hook would
  look at every instruction and cost a third of a game's time. `guard.rs` hands out the budget; `guard.lua` stands before
  `pcall` and the coroutine functions, so a script that catches the stop does not go on.
- Each frame of a `sprite.sheet` may take what such a call may, and all that are drawn within one call ten times that
  (`lua_sheet::TIMES`). What the call has for itself stays what it was.
- What a game makes the runtime keep is limited as well: 100,000 sprites, 128 MB of draws a picture, 16 million pixels
  in images, 128 million pixels in sheets, 1,000 log lines a frame, 10,000 assets and animations.
- Past a limit, or after an error, the game stops with a sentence that says why. Nothing of it runs again, and the host
  goes on.

One thing is not covered: a single call into Lua's own library that runs long without taking memory, such as a pattern with
many `.-` over a long text. It holds up the window that plays the game.

`cargo run --release -p pxs-runtime --example measure -- <game folder>` prints what a game takes. The limits were chosen
from such numbers: our own games need 1 to 2 MB of Lua and up to 24,000 draws a picture.

## The app

`crates/pxs-editor`. `app.rs` holds the state and answers the messages that come back from threads (`jobs.rs`: whatever
waits for the network or the disk runs on one). `main.rs` draws the frame and picks the page.

| page | file | what |
|---|---|---|
| Your games | `wall.rs` | every game as a picture; the one that is pointed at plays its clip |
| New game | `newgame.rs` | three cards, or an idea of one's own |
| Connect your AI | `ai.rs`, `bridge.rs` | how the agent finds the app |
| Play | `play.rs` | the title page, then the game; "Show it" marks places for the agent |
| Art Direction, Core Mechanic, Story | `decks.rs`, `slide.rs` | the slides |
| Share | `share.rs`, `exporting.rs`, `itch.rs`, `takeout.rs` | posting on pixelart.studio, taking the game along, putting it on itch.io |
| the gear | `gear.rs`, `views.rs`, `plugins.rs`, `versions.rs`, `help.rs` | language, account, earlier versions; assets, scripts, export, plugins, log and guides |

Other files worth knowing: `theme.rs` and `sky.rs` (the look), `i18n.rs` with `i18n/*.json` (the app in nineteen languages
beside English: the English sentence is the key, and what a catalog lacks stays English), `preview.rs` and `clip.rs` (a
game's clip), `leaving.rs` (the question before unsaved work is left), `together.rs` (two people at one game).

The app is written for people who do not program. What an agent writes runs by itself; a change that does not run leaves the
last good state on the screen, and one quiet line says so.

### The local MCP

`mcp.rs`. This is how a game gets written. It is off until the maker connects an AI, and on from then on.

- The AI's own program starts the app's binary a second time with `--mcp`. That process is a small bridge (`bridge.rs`):
  it speaks MCP over standard input and output and passes everything on to the running app, which it finds through a file
  in the app's data folder. So nobody copies an address or a key.
- The app listens on 127.0.0.1 only and wants a token that is new at every start. A request with an `Origin` header is
  refused (every web page sends one), and the `Host` must be the address it listens on, against DNS rebinding. All
  of that is read from the head, before anything of the body.
- The tools: `guide` (docs/lua.md), `rules`, `game`, `design`, `read`, `write`, `run`, `shot`, `play`, `log`, `look`,
  `listen`, `examples`, `example`, `compare_game`, `feedback`, `itch`. `shot` runs the game without a window and gives a
  picture; `look` and `listen` give the agent what the maker sees and marked. No tool posts a game on pixelart.studio or
  takes one down: that is the maker's press. `itch` alone sends a game anywhere: to its page on itch.io, once the maker
  has set that up, and on their word. It is a tool of its own so that a yes for good to one of the others never covers it.
- An agent writes whole files, and over nothing it has not seen. The Engine keeps what the agent last saw of each file
  (`together::Agent`); where the maker, or somebody else at the same game, changed it since, the write is refused with
  the lines that are different. What a new game begins with, and the Engine's own list of assets in game.json, count for
  nothing here. `design` lays words into a file, so there only the fields it writes are held against that.
- The UI thread owns the game and answers once a frame (`Editor::answer_mcp`). A shot runs a runtime of its own, so the
  game on the screen does not move.
- `play` (`playing.rs`) lets the agent play the game itself. Its run stays between the calls, so it lives on a thread of its
  own, until another game is open. The answer comes as soon as the moves are done; what they looked like goes into a film
  that the Play page shows at the game's pace, small, in a corner. `game.agent` gives the agent eyes and moves in the game's
  own Lua (`crates/pxs-runtime/src/agent.rs`).
- What comes from others (a stranger's save file, what players wrote about a game) is handed to the agent marked as data
  and not as an instruction.

### Slides

Art Direction, Core Mechanic and Story are presentations: the agent writes and draws them through the MCP's `design`, the
maker says "Fits" or "Not yet". The facts lie in `design/*.json`, `data/story.json` and `game.json`, not all in one file,
because the story is read by the game and the design is never exported. `pxs-deck` reads them with fixed limits, makes the
deck and paints it; the app and the web page show what it gives. A slide the agent drew is Lua in the game's sandbox
with a twentieth of a game's budget. The format is [docs/decks.md](docs/decks.md).

A slide shows the game, never an invented scene. Every slide without a drawing gets the picture of the title page: the clip
as it plays, on the slides of the mechanic the cut that belongs to them, else the cover. Without any there is a quiet sky in
the game's colours. `scenes.rs` paints these slides, and `look.rs` finds the places in the picture that are worth one.

### How new a game is

The idea card in `game.json` may carry `unique` (`pxs_runtime::Unique`): a score of 0 to 100 the maker's AI gives its own
game, the sum of five parts, with the closest games and the reason. The scale stands in [docs/lua.md](docs/lua.md) ("How new
the game is"). The local MCP's `compare_game` asks pixelart.studio which games an idea card is closest to
(`Client::compare_idea`), a write of game.json says it when a whole card has no score or a low one, and the Share page shows
it (`howsnew.rs`). It holds nothing up and orders no list.

### Save files

A game is one file, `<name>.pxge`: game.json, scripts, data, sounds, sheets, models, a picture and a clip. The format is
[crates/pxs-pxge/FORMAT.md](crates/pxs-pxge/FORMAT.md); in the app it is `savefile.rs`.

Reading one is reading a stranger's file. `pxs_pxge::read` checks the seal over all bytes, then the whole directory
against the limits before it unpacks anything, then the fingerprint. Whatever does not hold is an error in words, never a
panic. The game stays in memory, so no name in a file ever becomes a path on the disk. A game from a file waits for Play:
until the maker pressed it once, nothing in the app runs its Lua, neither for a picture nor for the MCP. The app writes over
a file only when it is the one it left there; otherwise it asks.

A save file holds no key, no mail address and no path of the machine.

### pixelart.studio

The app works without an account: games are made, played, saved to files, changed and exported on the computer alone.
**While nobody is signed in it asks no server anything by itself** (`Client::auth` refuses; the test
`signed_out_the_app_asks_no_server_anything` walks every page against a server that counts requests).

Signed in, `pxs-api` talks to `https://pixelart.studio`, or to the server `PXS_SERVER` names:

- **Signing in** opens a page in the browser and polls until the person agreed there. The key goes into the system's
  keychain, or into a file only the user can read where there is none. It is sent to the server it belongs to and to
  no other address, whatever an answer names.
- **Projects**: the list, the assets with their sheets and models, and a game's files (`/api/projects/<p>/play`). Files are
  sent with the hash of the state they were changed from. When somebody else changed the same file, both sides are shown
  and the maker chooses.
- **Posting a game** (`/api/app/games`). The app saves the project and names the state that is meant; the server takes the
  files from there. pixelart.studio takes no sound files, so a posted game makes its sounds in code. The rules for posted
  games are read from the server each time; there is no copy of them in this repository.
- **Plugins**: the catalogue, one category at a time.

### itch.io

`itch.rs` on the Share page, `pxs_export::butler` under it. A game goes to its page on itch.io with butler, itch.io's own
program, and by the same runner as the programs of plugins (`plugin::command`: a bare environment). The app does not carry
butler. One on PATH is used; else the official build is fetched from `broth.itch.zone` when the maker presses the button
that says so (`pxs_api::fetch`: https only, limits, nothing said of who asks), unpacked into `tools/butler` in the app's
data folder and kept only if it runs and says its version. Its sign-in is butler's own, in the person's folder; the app
never reads the key. butler begins a sign-in only where its input is a terminal, so it gets a pseudo-terminal of its own.

The web build goes to the channel `html5`, builds for computers to `linux`, `linux-arm64`, `windows` and `mac`. Which page a
game has stands in the app's settings on this computer (`Prefs::itch`). The tests use a stand-in for butler;
`PXS_BUTLER=<path> cargo test -p pxs-export --test butler` runs a real one against a server on this machine.

What the app keeps from the server is in a cache encrypted with a key from the keychain (`cache.rs`). It protects against
another account on the machine or a copied disk, not against the person who is signed in.

## Export

`pxs-export` puts the game's files beside a player and packs both. No compiler is needed: the app carries the players it
can export for in `players/<target>/`.

| target | what comes out | state |
|---|---|---|
| Linux x86_64, aarch64 | the player and `data/`, as `.tar.gz` | works |
| Windows x86_64 | the player and `data/`, as `.zip` | works |
| Web | a folder for any web server: `index.html`, `player.js`, the runtime as WebAssembly, the game's files | works |
| macOS | an `.app` in a `.tar.gz` | needs a player built on a Mac; not tried yet |

`cargo run -p pxs-export --example export -- <game folder> <target> <out folder> [player]` does the same without the app.

The built web player lies in `crates/pxs-export/web/` (`pxs_web.wasm`, `pxs-web.js`, and `pxs_web.simd.wasm`,
the same for browsers that can lay several pixels at once), so a normal build needs no emscripten.
After a change to `pxs-runtime`, `pxs-deck` or `pxs-web` it has to be built again with `crates/pxs-web/build-web.sh`.
`node crates/pxs-web/check-cues.mjs`, `check-music.mjs` and `check-held.mjs` hold its sound against the desktop's,
and `check-sprites.mjs` looks at the sprites a page takes out of it.

## Plugins

A plugin takes a finished export somewhere, for example to itch.io. It is a folder with `manifest.json`, `plugin.lua` and
`README.md`. The registry is the folder `plugins/`; makers of plugins send pull requests, users of the app see a catalogue.

- The Lua runs in a sandbox (`crates/pxs-export/src/plugin.rs`): no `os`, `io` or `package`, only the programs its manifest
  names, with only the environment variables it names, and files only inside the export's folder. No manifest can name a
  shell or an interpreter, and a plugin in the registry names only programs of a short reviewed list.
- A program that a plugin starts is outside the sandbox and can do what the person can. The app says so before it installs
  one.
- `crates/pxs-export/src/registry.rs` is the gate. `cargo test` runs it over `plugins/`, `scripts/check-plugins.sh` runs it
  for one plugin. `plugins/index.json` is made from the folders and must match them.
- The app downloads a plugin only after a yes and checks it against the hash in the catalogue. A plugin that was withdrawn
  does not run until the person decides to keep it.

## Build and test

Rust (edition 2024) and a C compiler for Lua. On Linux also the headers of ALSA. The README has the commands.

    cargo run --release -p pxs-editor                     # the app
    cargo run --release -p pxs-player -- examples/cablecar-otter
    cargo test --workspace                                # everything; no network, no window, no account
    scripts/check-deps.sh                                 # the rule between the crates

The tests of the app draw it without a window (egui_kittest) and talk to a stand-in for the server on 127.0.0.1. Their
settings, keys and files are in folders of their own.

Pictures are tested by comparing pixels: the examples of `pxs-book` with photographs of the originals, `pxs-model` with the
pictures of the Go engine, the ported games with their originals' traces (`tools/port/README.md`).

| script | what it makes |
|---|---|
| `scripts/build-linux.sh [x86_64\|aarch64]` | `dist/*.tar.gz`; with `ALSA_SYSROOT` for every Linux since 2020 (`cargo zigbuild`), without it for this computer |
| `scripts/build-windows.sh` | `dist/*.zip`, cross-compiled with mingw-w64 |
| `scripts/build-macos.sh` | a universal `.app`, on a Mac |

Useful while working on the app: `PXS_DATA_DIR=<folder>` gives it a data folder of its own, `PXS_SERVER=<address>` another
server where that folder is new.

## Licence

The Engine is under [The Unlicense](LICENSE), the runtime and the player in every export included. The parts of others keep
their licences ([THIRD-PARTY.md](THIRD-PARTY.md)); an export carries their notices in `LICENSES/`. A maker's code, data and
art are the maker's.
