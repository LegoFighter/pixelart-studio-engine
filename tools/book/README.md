# The book of examples: how it is made

The engine carries a book of drawing examples (`crates/pxs-book`): small pieces of Lua that draw one thing each, the
way our own pixel games draw it. A user's coding agent looks them up over the app's MCP (`examples`,
`example`) and builds from them. Most examples come from one of our own small games, were ported to the engine's
Lua by hand and are held to their original's picture by `cargo test -p pxs-book`. The others show how our seven large
games are painted ("Examples in the manner of the large games").

This folder is the tool that cuts a game into examples and photographs the originals. It needs a checkout of the
games' TypeScript, which is not public, and Node 22 (no packages, no network, no model). The tests need neither: what
the tool writes is checked in. So without that checkout you can change, add and check examples ("Porting an example",
"The check"), but not photograph an original anew.

## Cutting a game

    ORIGINALS=/path/to/the/checkout tools/book/book.sh <slug> [<slug> ...] [-- --scaffold --seconds 40]

It only reads the checkout. For every game it

1. reads `packages/px-<slug>/art.ts`: its palettes, its lists of sprite rows, its functions, and what each of them
   needs of the file (`scan.mjs`, a tokenizer, no compiler);
2. runs the game without a browser (`browser.mjs`, `stubs/`): first the cover's staged play (`cover.ts`), then the
   mounted game for `--seconds` of play under a seeded autopilot, with a seeded clock and seeded dice, so two runs
   record the same; while it runs, every call of a drawing function of `art.ts` made by the game itself is recorded
   with its arguments, and every sprite the game draws by itself with its palette and outline;
3. decides the examples: a function that takes the surface and was called by the game is an example; a function only
   other functions call, a helper without a surface and rows only a function draws are folded into the example that
   uses them; rows the game draws by itself are a sprite example, frames of one thing together (`SPR_X_A`, `SPR_X_B`);
   whatever was never called, or draws nothing alone, is listed as open, never dropped;
4. picks the call to photograph: of up to 48 different calls the one that lies whole on the surface, then shows the
   most colours, then the most pixels, then came first; and up to three further calls the port is held to as well:
   the best of every other kind of call (calls that differ in a flag, a word, a colour or an option, not only in
   numbers), then the latest and the earliest of the rest;
5. photographs it: the call alone on a surface filled with the game's backdrop colour, twice (it must draw the same
   both times), and once more on an empty surface to find the pixels it touches; the picture is the box of those
   pixels;
6. writes, into `crates/pxs-book/book/<slug>/`: `<name>.png` (the original's picture), `<name>.2.png` and so on
   (the pictures of the further calls), `<name>.json` (the arguments of each, where each picture lies on the
   surface, what the function needs, which primitives it used and what in them the engine draws differently),
   `contents.json` (examples, folded, open); into `tools/book/cuts/<slug>/`
   (not checked in): `<name>.ts`, the function with only what it needs, for whoever ports it; and with `--scaffold`
   the start of a `<name>.lua` where there is none (header to fill, colours, rows; a sprite example is whole).

`games/<slug>.json` holds the choices a person made for a game: `background` (the colour the pictures are taken on),
`names` (function → example name), `sprites` (example → its rows constants, or frame name → constant), `calls`
(function → `{ "pick": [n] }` or `{ "args": [[...]] }` where the run's choice shows too little, or the function is
never called in the run; `"also": [[...]]` gives further calls by hand, after the run's own where it has some: for
what no run shows, such as a time below zero or a bumper just hit), `skip`, `seconds`.

What the tool cannot reach: drawing functions that live in a game's `game.ts` and take the game itself (the night
field of Lightning Herder, most HUDs). They are not in `art.ts`, so they are not cut.

## Porting an example

The Lua is written by hand from the cut. It is a reference a model copies and changes, so it reads like a page of the
guide (`docs/lua.md`), not like a translation.

- One file, self-contained: its own colours (only those it uses, under the names the game gave them), its own rows,
  its own helpers. No `require`, no palette of a game.
- The header, in this order, each part one or more comment lines (a continuation is indented by three spaces):
  a title; `Shows:` what one sees; `How:` the technique that carries it, so it can be done again for another thing;
  `Subjects:` words from `pxs_book::SUBJECTS` only; `Techniques:` free words (`glow`, `dither`, `ascii art`,
  `parallax`, …); `Parameters:` the function's call and what each argument means; `From:` the game's title and
  address, as the scaffold wrote it.
- It ends with `return <function>`. The function takes the original's arguments without the surface, under names
  that say what they are. A sprite example is `fn(x, y[, frame], opts)` and hands `opts` to `gfx.draw`; called
  plainly it draws its picture: an outline the game draws it with is its default (`opts.outline = false` takes it
  off), and a frame it does not have is its first.
- The engine's own means before a loop of pixels: `gfx.art` for rows, `gfx.gradient`, `gfx.dither`, `gfx.glow`,
  `gfx.ring`, `gfx.panel`, `gfx.blend("add")` and `gfx.blend("multiply")`, a see-through colour as `"#rrggbbaa"`,
  `gfx.hash`, `math.rng`. What the original paints pixel by pixel over a large area goes into a `gfx.canvas` once
  and is drawn from there.
- pixel-core rounds a position to the nearest pixel, `gfx` rounds down: where the original hands on fractions, the
  port rounds them itself (`math.floor(v + 0.5)`), and a rect from `round(x)` to `round(x + w)`. Not the centre of
  `gfx.circle`, `gfx.ring` and `gfx.glow`: both measure from the centre as it is given, so it goes on unrounded.
- pixel-core's `blendPx(x, y, c, alpha)` and `addPx(x, y, c, strength)` are `gfx.pixel(x, y, c, alpha)`, the
  second under `gfx.blend("add")`: the fraction is used as it is. A colour's own alpha (`"#rrggbbaa"`) has 255
  steps there as here.
- JavaScript's `%` takes the remainder towards zero, Lua's towards minus infinity: where the left side can be
  below zero (a time, a camera) and the original does not add the divisor back, the port takes `math.fmod`.
- ASCII only, English, plain; no path, no file name of the old sources.

A whole game is later assembled from its examples, so each of them is a part that fits:

- One name everywhere: `<name>.lua` returns the function `<name>` (with `_` for `-`).
- One palette a game: a colour's name (the game's own, `oakMid`, `ink`) means the same colour in every example of
  the game; a colour the original mixes on the spot gets one plain name wherever it recurs.
- Parameters, no globals: position, camera, time, seed and state come in as arguments; an example defines no global
  and reads nothing of a game.
- The pen as it was: whoever changes `gfx.blend`, `gfx.target`, `gfx.layer` or `gfx.world` puts back what was there.
- The whole function, not the photographed call: every argument of the original, with its defaults; what is built
  once (a canvas) is right on every later call and for other arguments.

## Examples in the manner of the large games

Talewake, Lychmoor, Noonless, Underspan, Heart of the Light, Under the Door and Candlemas Ice are large games whose
pictures are for the most part not drawn by code. Their examples are therefore not ports: each is written for the book,
a small function that paints one thing the way its game looks, at that game's pixel size. There is no TypeScript, no cut
and no photograph; the example's picture is its own, drawn by the Engine and approved by a person who has held it
beside the game. Everything under "Porting an example" about the form holds for them too, and besides:

- `How:` begins with the look it belongs to, by the look's name ("the look Storybook of Talewake"), so a search for the
  look finds it (`a_look_finds_its_examples` in `src/lib.rs`).
- Generic things: a villager, a walker, a house. No person and no place that is a game's own.
- What is painted pixel by pixel goes into a canvas once. What depends on a camera is painted in strips or tiles that keep
  their place, never anew for every step.
- An example that looks poorer than its game is left out: it would be copied.

To add one: write `<name>.lua` and a `<name>.json` with `"original": "engine"`, `"calls"` (all calls go into the one
picture), `"surface"` and `"background"`; name it in the game's `contents.json` (`"original": "engine"` there too); then

    BOOK_APPROVE=<game>/<name> cargo test -p pxs-book --test check approve

writes `<name>.png` and its place into the `.json`. Look at the picture, enlarged, beside the game's own; change the Lua
and approve again until it stands up to it. From then on the check holds the example to that picture like every other.

## The check

`cargo test -p pxs-book` draws every example with the runtime, headless, with the recorded arguments on the recorded
backdrop colour, and compares the whole surface with the original's picture, pixel by pixel. Pixel for pixel the same
is the rule. Where an example does not draw what the original drew (the bench's lamp, which the original works out
for every pixel of the screen in every frame and the example keeps in two pictures), `book/<slug>/differences.json`
states the difference:

    { "<name>": { "pixels": 46743, "distance": 1, "primitives": ["picture: 256 levels a channel"], "why": "…" } }

An example that is exact has no entry; a game without differences has `{}`.

The numbers are what the check measures (pixels that differ, the largest difference of one channel) and must be
exactly that: an example that gets worse fails, one that gets better fails until the entry is corrected. A further
call that differs is stated in the entry's `"also": [{ "pixels": …, "distance": … }, …]`, in the calls' order. A wrong
example fails too: the test changes each colour and silences each kind of draw in turn and expects the check to see it.

The check also draws every example on a later frame (the same picture), looks at the pen and the globals after every
call, and holds a game's examples to one palette (`one_palette_a_game`).

For porting: `BOOK_REPORT=<file>` writes the measured table, `BOOK_DUMP=<folder>` the engine's and the original's
whole surface of every example that does not hold, `BOOK_SHEETS=<folder>` a contact sheet a game, and
`BOOK_COST=<file>` (with `cargo test --release -p pxs-book --test check cost`) what a frame costs in the runtime's
renderer: each example on the top layer and on a layer under it (a draw on the top layer also notes where in the
scripts it was made, which a thing of the world does not pay), and the primitives, many a frame
(`BOOK_COST_OF=primitives`: only those, for comparing two builds of the runtime).
