# tools/port: holding a port to its original

A port is one of our own pixel games brought over into the Engine as a whole game (`examples/<game>/`, Lua). It
must play as the original plays. This folder and the crate `pxs-port` prove that by machine: the original (its own
TypeScript, under Node) and the port (in the Engine's runtime) are run with the same script of inputs at the same
fixed steps, and the state after every step, the pictures and the sounds are compared.

The originals' TypeScript is not public. **The tests of `pxs-port` do not need it**, and no Node either: the scripts and
what the original did under them (the traces) are files of this repository. Whoever has the checkout names it with
`ORIGINALS`; it is only ever read, and nothing is written, installed or built there. Node 22 is all it takes (no
package, no network). What needs it is said below: `node.sh`, `traces.sh`, and the tools they call.

## Two ways a game came over

**By hand**, three of them (Cablecar Otter, Lightning Herder, Matchbox Rally): cut into files and written for the
Engine's own drawing. They are held to every number of the original's state; everything from "What is where" on is
about them.

**By machine**, the others: a converter turns a game's TypeScript into Lua on the library `pixelcore` (docs/lua.md),
and a check compares every picture and every voice. `convert/README.md` says how. (It is of use only beside the
originals, so it stays with them: a public copy of this repository has neither.)

## What is where

| | |
|---|---|
| `scripts/<game>/<name>.json` | A script: `steps`, the `events` before a step (`[step, "key", code, down, types?]`, `[step, "pointer", "move"\|"down"\|"up", x, y, button]`, `[step, "blur"]`), a picture compared every `frames` steps, the `shots` (steps whose pictures are kept as files), and optionally `start` (handed to the game's own start), `best` (a best score from before) and `sounds` (`[step, name, pitch]`: sounds asked of the game directly). |
| `traces/<game>/<name>.json` | What the original did under that script: a fingerprint of its state after every step, two fingerprints of every sampled picture, every voice its synthesizer was asked for, and where the game stood when. `<name>.<step>.png`: its pictures of the shots. |
| `traces/exact.json` | The fingerprint of the four functions of `exact.mjs` (see below). |
| `games/<game>.mjs` | The original's side of one game: how to reach the running game and its state. |
| `games/<game>.lua` | The port's side: the same state in the same order. |
| `games/<game>.pilot.mjs` | A player in code that writes scripts by playing (optional). |
| `games/<game>.differences.json` | The numbers the port's tests hold, and every known difference with its cause. |
| `original.mjs`, `autopilot.mjs`, `pilot.mjs`, `mounted.mjs`, `stubs/`, `hook.mjs` | The runner of the original. |
| `node.sh`, `traces.sh` | How they are called. |
| `web.mjs`, `web-page.mjs` | The Web export of a port under the same scripts, and its page in a browser. |
| `crates/pxs-port` | The runner of the port (`src/lib.rs`, `src/probe.lua`), its tools (`crates/pxs-port/examples/`) and the tests of each game (`crates/pxs-port/tests/`). |

## The commands

    export ORIGINALS=/path/to/the/checkout

    # try 30 seeds of the pilot and see how far each gets; then write one as a script
    tools/port/node.sh autopilot.mjs cablecar-otter --seed 1 --steps 6000 --tries 30 --until 'playing peak 2'
    tools/port/node.sh autopilot.mjs cablecar-otter --seed 11 --steps 4000 --until 'playing peak 2' --more 200 \
        --name peak-1 --shots 0,150,550 --out tools/port/scripts/cablecar-otter/peak-1.json

    # run the original under every script of a game (or the ones named) and write the traces
    tools/port/traces.sh cablecar-otter [peak-1 ...]

    # run the port under one script and compare: one line with the numbers, and what is wrong
    cargo run --offline -p pxs-port --example run -- cablecar-otter peak-1

    # where two runs part: every number of the state, a line a step, from both sides
    tools/port/node.sh original.mjs tools/port/scripts/cablecar-otter/peak-1.json /tmp/out --full /tmp/theirs.txt
    cargo run --offline -p pxs-port --example run -- cablecar-otter peak-1 --full /tmp/mine.txt

    # a contact sheet: the original above, the port below, for steps that are among a script's shots
    cargo run --offline -p pxs-port --example sheet -- cablecar-otter /tmp/sheet.png peak-1:0 peak-1:550

    cargo test --offline -p pxs-port

Three checks are not run by default, because they need files that are not kept or measure this machine:

    # every picture of every script, not one in thirty
    OUT=/tmp/every MORE="--every 1" tools/port/traces.sh cablecar-otter
    PORT_EVERY=/tmp/every cargo test --offline --release -p pxs-port -- --ignored every_picture

    # what the original does with the machine's own sine in place of the port's (see below)
    OUT=/tmp/native MORE="--native" tools/port/traces.sh cablecar-otter
    PORT_NATIVE=/tmp/native cargo test --offline --release -p pxs-port -- --ignored the_browsers_own_maths --nocapture

    # how long a frame takes
    cargo test --offline --release -p pxs-port -- --ignored what_a_frame_costs --nocapture

The Web export is held in two ways (export first: `cargo run --offline -p pxs-export --example export -- examples/<game>
web /tmp/web`, and unpack the archive it names):

    # the export's own WebAssembly under the scripts, in Node: the pictures against the original's, and with --cues
    # every cue against the desktop runtime's samples (written by `run ... --cues`)
    mkdir -p /tmp/cues; for s in buried controls cover long peak-1; do
      cargo run --offline -q -p pxs-port --example run -- cablecar-otter $s --cues /tmp/cues/$s.txt; done
    node tools/port/web.mjs /tmp/web/<game> cablecar-otter --cues /tmp/cues

    # the page itself in a headless Chromium on 127.0.0.1: it loads, shows the original's first picture, and plays
    # with the browser's keyboard, right button and touch
    node tools/port/web-page.mjs /tmp/web/<game> cablecar-otter

`web.mjs` cannot run a script that starts the game elsewhere or asks it for sounds from inside (`start`, `sounds`):
only the probe can do that. `web-page.mjs` takes the Chromium a Playwright installation left in
`~/.cache/ms-playwright`, or the one named with `--browser`; it installs nothing.

`original.mjs --film <file>` writes every picture of a run as raw pixels, and `run ... --film <file>` compares them
pixel by pixel (how many pixels differ, and whether inside or beside a shaken world).

## How the two sides are made comparable

**The state.** `games/<game>.mjs` lists every number of the game's state in a fixed order (and the words it shows);
`games/<game>.lua` lists the port's in the same order. Both sides hash the bits of the numbers (64-bit FNV-1a) after
every step; a trace holds 8 hex digits a step. A difference in the last bit of any number in any step shows.

**The steps.** The original's shell is replaced by one without a page (`stubs/shell.mjs`): the same keys, the same
pointer, the same fixed step of 1/60 s. The port is stepped by `Runtime::frame(STEP)`, one step a call.

**The maths.** The originals leave sine, cosine, arc tangent and the exponential to the browser, and browsers and
machines differ in the last bit of their answers. A port counts the four itself (`exact.lua` among the scripts of the game),
so a run is the same numbers everywhere; the original is given the same four while it steps (`exact.mjs`, the twin;
a test holds the two to one fingerprint). `--native` leaves the original its own, to measure what that changes.

**The pictures.** The original rounds where it draws and the Engine cuts off; a port rounds itself. A sampled
picture must have the original's fingerprint. Under a screen shake the original leaves a strip of the picture
before at the edge (it never clears); there the part the shaken world covers is compared, and the rest is counted.

**What a picture costs.** A draw in screen pixels on the top layer is the game's own screen (HUD, menus), and the
runtime notes for each where in the scripts it was asked for; that makes it several times as dear as a draw of the
world. A port draws its world under `gfx.world(true)` (or on a layer of its own) and keeps the top layer in screen
pixels for the HUD. Cablecar Otter's frames after a hit took 21 ms instead of 6 before it did.

**The sounds.** The original's synthesizer is run as it is, on an audio context that makes no sound; every voice it
is asked for is noted with its numbers. On the port's side each cue the runtime played is compared, sample for
sample, with those voices rendered by the Engine's synthesizer.

## Another game by hand

What a new game has to bring, and nothing in the shared files needs its name:

1. `games/<game>.mjs`: `slug`, `capture(root)` (get hold of the running game), `start(game, at)`, `state(game)`
   (`{ n: [numbers], words: [strings] }`), `shake(game)` (`[x, y]` the picture is moved by, or `[0, 0]`),
   `stands(game)` (where the game stands, in words: a trace notes each change, `--until` waits for it),
   `end(game)`, `sound(game, name, pitch)`.
2. `games/<game>.lua`: `attach()` (before the game loads: get hold of its state), `start(at)`, `state()` (the same
   numbers and words in the same order), `shake()`, `sound(name, pitch)`, `bare(draw)` (draw without what the
   original leaves to its page).
3. Scripts (`scripts/<game>/`), by a pilot (`games/<game>.pilot.mjs`: `habits(rnd)`, `pilot(game, rnd, habits)`,
   `outcome(game)`; `pilot.mjs` says what a pilot may want, the pointer included) or by hand, then `traces.sh`.
4. `games/<game>.differences.json` and `crates/pxs-port/tests/<game>.rs` (take `cablecar_otter.rs` as the pattern:
   the list of scripts at its top and the names of the sounds are the game's).
5. `games/<game>.page.mjs`, when `web-page.mjs` is to use other keys and gestures than Cablecar Otter's (a drag with the
   mouse, a finger on the picture): what each does and how many sounds the game must start by it.

`stubs/shell.mjs` knows the keys, the pointer and the step of the shell as far as Cablecar Otter uses them. A game
that asks more of the shell (the wheel, the pointer leaving the picture, touch) adds it there, as the shell does it.
