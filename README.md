# pixelart.studio Engine

The harness for pixel art. You say what you want to play, your own coding AI writes the game in Lua over MCP, and the Engine
runs it, shows both of you what it looks like, and packs it for Linux, Windows and the web. No model is built in, and the
desktop app needs no account.

![The first page of the Engine: three games and "New game"](docs/engine.webp)

Try it without building anything: the [online editor](https://pixelart.studio/app) runs in the browser with a free account, a
[packed version](https://pixelart.studio/engine/download) is on the site, and so are
[games made with it](https://pixelart.studio/games). The Engine is young: things change, and some do not work yet.

## Build and start it

You need a current stable Rust (the dependencies ask for 1.95 at least), a C compiler (for Lua), and on Linux the headers
of ALSA and pkg-config:

    sudo apt install build-essential pkg-config libasound2-dev        # Debian, Ubuntu
    sudo dnf install gcc pkgconf-pkg-config alsa-lib-devel            # Fedora

Then, in a checkout of this repository:

    cargo run --release -p pxs-editor                                 # the app
    cargo run --release -p pxs-player -- examples/cablecar-otter      # one of our games, without the app

- **Linux** (x86_64 and ARM64) is where we build and use it. `scripts/build-linux.sh` makes a package.
- **Windows** (x86_64) we build on Linux with mingw-w64: `scripts/build-windows.sh`.
- **macOS**: `scripts/build-macos.sh` is written for a Mac with Xcode's command line tools, but it has not been run on one
  yet. Tell us how it goes.

## Connect your AI

Open the app, start a game and press **Connect your AI**. For the Claude app the Engine opens an installer, for Cursor a
link; for Claude Code and Codex it shows a line to copy. Any other MCP client can start the Engine's program with
`--mcp` as a local server. It reaches the game that is open in the app, on your computer only.

## Guides

- [docs/lua.md](docs/lua.md): everything a game can use, for you and for your AI
- [docs/decks.md](docs/decks.md): the slides that say what a game is
- [docs/preview.md](docs/preview.md): the moving picture on a game's title page
- [ARCHITECTURE.md](ARCHITECTURE.md): how the Engine is built
- [plugins/README.md](plugins/README.md): plugins that take an export somewhere, and how to write one

## Take part

People who make games with the Engine meet on [Discord](https://discord.gg/UP9WZbE7bY) and on
[Reddit](https://www.reddit.com/r/aipixelartstudio). If you want to build a game with others, all at the same time and each
with their own AI, look at [Team Up](https://pixelart.studio/team-up).

Issues and pull requests are welcome; [CONTRIBUTING.md](CONTRIBUTING.md) is short. For something that should not be public,
such as a security hole, write to support@pixelart.studio.

## Licence

Everything here that is ours is free, under [The Unlicense](LICENSE): use it, copy it, change it, pass it on, sell it. The
parts of others keep their own licences; [THIRD-PARTY.md](THIRD-PARTY.md) names them.
