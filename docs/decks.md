# Slides: Art Direction, Core Mechanic, Story

The three pages of a game are presentations. The maker's agent writes what the game is and shapes the slides; the maker
looks, says "Fits" or "Not yet", marks a place, and talks to the agent. Nobody fills in a field. This is the format, for
whoever shows the slides (the desktop Engine in egui, a page of pixelart.studio in the browser) and for whoever writes
them (an agent over the Engine's local MCP or over the server's).

A slide is data. Everything that turns the data into a picture and into placed words is one crate, `crates/pxs-deck`:
no egui, no window, no network. The desktop Engine calls it from Rust, a web page through `crates/pxs-web` (below). Who
shows a slide draws the picture it is given and sets the words it is given into its own type; it decides nothing else.

## The files

All of them lie among the game's own files, so the cloud save and a save file carry them.

| File | What | Who writes it |
|---|---|---|
| `game.json` | `palette` (name → `#rrggbb`), `light` (`day`, `dusk`, `night`), `idea` (the idea card) | the agent |
| `design/art.json` | look, mood, view, outline, light, never, order of the palette, references | the agent |
| `design/mechanic.json` | loop, controls, win, lose | the agent |
| `data/story.json` | characters, quests, dialogues; the game's Lua reads it too | the agent |
| `design/deck.json` | order, other words, slides left out, slides of the agent's own | the agent |
| `design/<slide>.lua` | the picture of the slide of that name, drawn in Lua with the game's own scripts | the agent |
| `design/fits.json` | what the maker said to each slide | the page, on the maker's click |
| `design/files.json` | which scripts belong together (`crates/pxs-editor/src/scriptmap.rs`); on no slide, but on the page Scripts | the agent, `design` part `files` |

Without `deck.json` there is a deck all the same: the facts make one by themselves. Everything under `design/` stays out
of an export and out of a posted game; `data/story.json` goes along, because the game plays it.

Every file is read as a stranger's: a value that is too long is cut, a field nobody knows is left out, markup (`<`, `>`),
control characters and the signs that turn the direction of a text are taken out, a file larger than 512 KB is not read.
Whoever shows a text shows it as text. An **id** is 1 to 40 characters of `a-z`, `0-9` and `-`, a letter first.

### The facts (as they are)

`design/art.json`: `look` (the id of the look chosen on pixelart.studio, for the AI; it stands on no slide), `mood` (300 characters), `view` (`side`, `top`, `angle`, `isometric`, or 60 characters of one's own),
`outline` (200), `light` (200), `never` (300), `order` (names of the palette, at most 64), `names` (at most 64 of
`{"colour": a name of the palette, "name": 40}`: what a person calls that colour), `references` (at most 5 of
`{"from": "library" | "example", "id": 80, "name": 80}`).

`design/mechanic.json`: `loop` (at most 5 steps of 120), `controls` (at most 12 of `{"key": 30, "does": 120}`), `win` (200),
`lose` (200).

`game.json` `idea`: `goal`, `action`, `resistance`, `twist`, `differs` (200 each), `like` (at most 5 names of 60).

`data/story.json`: `characters` (at most 40 of `{"id", "name": 60, "who": 300, "wants": 300, "talks": 200, "shown": 80}`),
`quests` (at most 60 of `{"id", "title": 80, "giver": id, "task": 300, "steps": 10 × 120, "reward": 120, "after": 10 × id}`),
`dialogues` (at most 200 of `{"id", "title": 80, "who": id, "when": {"quest": id, "is": "new" | "open" | "done"}, "lines":
40 × {"by": id, "text": 300}, "answers": 6 × {"text": 120, "to": id, "opens": id, "finishes": id}}`).

### Names for people

The maker does not program. No slide shows a name that is one for a script: no file name, id or key. A colour is called
what `names` says ("deep water", "Nebel", in the maker's language), else by its name in the palette where that is a word
("moss", "deep-water" as "deep water"), else (`fog0`, `hudBg`) nothing. A person, a quest or a dialogue without a name has none
on the slide. Keys as the games name them are said as people do: `mouse:left` is "Left mouse button". `for_a_program` in
`crates/pxs-deck/src/facts.rs` decides what is no name; `pxs_deck` and `spots` give only what may be shown.

### `design/deck.json`

```json
{
  "order": ["mood", "wake", "palette"],
  "slides": [
    { "id": "wake", "page": "mechanic", "title": "Every bell wakes something", "words": "", "at": "top" },
    { "id": "mood", "title": "Cold, wet, and one warm light" },
    { "id": "outline", "hide": true }
  ]
}
```

| Field | What | Limit |
|---|---|---|
| `order` | ids of slides in the order they come. One list for all three pages; each page takes its own out of it | 80 ids |
| `slides` | what differs from the deck the facts make | 40 |
| `slides[].id` | one of the Engine's slides (the table below): the entry changes that one. Any other id: a slide of the agent's own | id |
| `slides[].page` | `art`, `mechanic` or `story`: where an own slide belongs. Not needed for the Engine's | |
| `slides[].title` | large words. Left out: what the facts say | 200 characters |
| `slides[].words` | a smaller sentence under it | 300 characters |
| `slides[].at` | where the words stand: `top`, `bottom`, `left`, `right`, `middle` | |
| `slides[].hide` | `true`: the slide is not shown | |

A slide that `order` does not name follows the slide it follows by itself. So a fact written later still gets its slide.

### The Engine's slides

They are there as soon as their facts are. In this order:

| Page | id | Is there when | Title | Words |
|---|---|---|---|---|
| art | `mood` | `mood` is said | the mood | |
| | `palette` | the palette has a colour | "Eight colours" | |
| | `view` | `view` is said | "From the side", or the maker's own words | |
| | `light` | `light` is said in art.json, or game.json says `dusk` or `night` | the light | "Dusk" |
| | `outline` | `outline` is said | the outline | |
| | `never` | `never` is said | what never appears | |
| | `references` | there is a reference | "It should come close to these" | |
| mechanic | `goal` | `goal` or `action` is said | the goal | the action |
| | `loop` | there is a step | | the step that is on |
| | `controls` | there is a key | "How it is played" | |
| | `resistance` | is said | the resistance | |
| | `twist` | `twist` or `differs` is said | the twist | what differs |
| | `end` | `win` or `lose` is said | won and lost, side by side | |
| story | `cast`, `cast-2` … | there are characters, five to a slide | | |
| | `quests`, `quests-2` … | there are quests, five to a slide, none before one it waits for | | |
| | `talk-<dialogue>` | for each dialogue that has lines and that no answer leads to, at most 12 | the dialogue's title | |

What they show is the game: its own picture (its clip as it plays, else its cover or the last picture of it), laid by whole
pixels, moving a little, on each slide another way.

| id | How it shows the picture |
|---|---|
| `mood` | as it is |
| `palette` | only the colour that has its turn keeps its colour. Where the game names fewer than six, the main colours of the picture stand beside them, without a name, up to eight, and the title counts those too |
| `view` | all of it, then slowly along it: across, down or aslant, as the game is seen |
| `light` | goes to its brightest place; what lies in the dark dims |
| `outline` | four times as large (or more) where its lines stand; every few seconds all but the lines steps back |
| `never`, `references`, all of Story | far back in the dark |
| `goal`, `loop`, `resistance`, `twist`, `end` | another place of it each, and each step of the loop another; or, of a clip, another cut each. The resistance closes in from the edges, the twist brings the colours back, the end is bright where it is won and grey where it is lost |
| `controls` | dimmed behind the keys |

The places are looked for in the picture (much is drawn there, in the light, in the dark, in colour), so the same picture
always gives the same slide. In Story a person is seen where `shown` names an asset of the game; of another only the name
stands there. A game that has no picture yet has a quiet dithered sky in the colours of its palette behind the words.

A page without any of them has one slide, `empty-art`, `empty-mechanic` or `empty-story`, which says what will stand
there. No verdict is given to it, and `deck.json` cannot change it.

### `design/<slide>.lua`: a slide's picture

**A slide's picture shows this game: its own places, figures and things, drawn with the game's own scripts and pictures.
Never a scene that is not in the game.**

A file of a slide's name is its picture, of an own slide or in place of the Engine's. At most 48 KB each, at most 24. An
own slide without one shows its words over the game's picture, far back in the dark.

It is a script like `scripts/main.lua`, run by the same runtime (docs/lua.md): `init()`, `update(dt)` sixty times a second,
`draw()`.

- The picture is 320 × 180 (`game.width`, `game.height`), whatever size the game has. A window that is no whole multiple of
  that shows more round it: up to 80 pixels left and right and 45 above and below. What is drawn there is seen, so a sky
  runs from -80 to 400 and from -45 to 225, and what matters stays inside.
- `math.random` begins the same way every time: the slide a maker called fitting is the one they see tomorrow.
- It has the game's palette by name, its light, its pictures and models, `data/`, and `require` of the game's scripts and of
  the Engine's recipes.
- It has no sound, nothing it saves is kept, no key and no mouse reaches it.
- One call may take 5 million turns of loops and calls of functions (a game: 100 million). It has the memory a game has (256 MB). A drawing that
  stops with an error is replaced by the Engine's picture, and the agent is told why.
- It runs only while its slide is seen, and not while the maker holds the movement.
- **It is the game's Lua.** Where a game's Lua may not run yet (a game out of a file somebody else may have written, before its
  maker pressed Play), no drawing runs either, and the Engine's picture is shown.

### `design/fits.json`: "Fits" and "Not yet"

```json
{ "slides": [ { "id": "mood", "fits": true, "of": "6d1c0a92b1f4e377", "at": 1798070400 } ] }
```

| Field | What |
|---|---|
| `id` | the slide |
| `fits` | `true`: "Fits". `false`: "Not yet". No entry: nothing said |
| `of` | the slide's stamp at that moment (below). A word given to another stamp no longer counts: the slide changed, and waits for a new one |
| `at` | when, in whole seconds since 1970 |

At most 400 entries, one a slide. Only the page writes the file, on the maker's click; a click on the word that is on takes it
back (the entry goes). An agent's tool refuses to write it. With two people at one game the last word on a slide counts,
whoever said it: where both changed the file, keep of each slide the entry with the later `at` and ask nobody.

### The stamp

A number for what a maker sees on a slide. Whoever has the wasm reads it from `pxs_deck`; a server can make it without:
FNV-1a, 64 bit (start `cbf29ce484222325`, prime `100000001b3`), over these texts in UTF-8, each trimmed of white space at both
ends and followed by one zero byte, as 16 small hexadecimal digits:

1. the facts on the slide: `mood`: the mood. `palette`: name and value of each colour, in the page's order, and behind the value
   its `names` entry where it has one. `view`, `never`,
   `outline`: that sentence. `light`: the sentence, game.json's `light`. `references`: `from`, `id` of each. `goal`: goal, action.
   `resistance`: it. `twist`: twist, differs. `loop`: each step. `controls`: `key`, `does` of each. `end`: win, lose. `cast`: `id`,
   `name`, `who`, `wants`, `shown` of each person on that slide. `quests`: `id`, `title`, `task` of each quest on it. `talk-…`: `id`,
   `title`, `who` of the dialogue, `by`, `text` of each line, `text`, `to`, `opens`, `finishes` of each answer. An own slide: nothing.
2. `title`, `words`, `at` of its entry in `deck.json`, three empty texts without one.
3. the bytes of its drawing, where there is one, untrimmed and with no zero byte behind them.

What only looks different is no other slide: the language of the page, and a palette that changes under a slide which does not
show the palette itself.

## What an agent reads and writes: `design`, part `deck`

`design {"part": "deck"}` gives the three pages as the maker sees them, in order:

```json
{"art": [{"id": "mood", "title": "Cold, wet, and one warm light", "at": "bottom", "maker": "fits"}, {"id": "palette", "title": "Eight colours", "at": "top", "maker": "not yet"}],
 "mechanic": [{"id": "wake", "own": true, "drawn": true, "title": "Every bell wakes something", "at": "top"}],
 "story": [], "hidden": ["outline"]}
```

`maker`: `fits`, `not yet`, `changed since` (a word was said, and the slide is another now), or not there.

`design {"part": "deck", "with": {...}, "replace": false}` writes. `with` has the shape of `deck.json`; only what it names
changes, slides are found by their id. Three things more:

- `slides[].lua`: the slide's drawing, as text. It goes into `design/<id>.lua` and never into `deck.json`; `""` takes the drawing
  out. The tool runs it for a moment before it writes, and writes nothing when it stops with an error.
- `slides[].remove`: `true` takes the entry and its drawing out.
- `replace`: a slide the maker called fitting is changed only with `true`, which an agent sends when the maker asked for the change.
  The same call without it writes nothing and names the slides. What was not judged, or "Not yet", is changed without.

The facts are written with the parts `art`, `mechanic` and `story`, as before.

## Showing slides

`crates/pxs-deck` gives a page three things: the list of slides, for the slide that is open a picture at every moment, and the
words of that moment, each with its box. All places are in the slide's pixels: 0, 0 is the top left of the 320 × 180, x may be
less than 0 where more is shown. `s` is how many of the screen's pixels one of the slide's gets.

1. Take the largest 16:9 box there is, `W × H` in the screen's real pixels. `s = max(1, floor(min(W / 320, H / 180)))`,
   `w = floor(W / s)`, `h = floor(H / s)`, at most 480 × 270. (The desktop takes a smaller `s` for a slide without a drawing where
   the game's own picture then fits it better: 5 instead of 6 for a game 384 wide on 1920.)
2. Ask for the picture at `w × h`, show it `s` times as large, by whole pixels, never smoothed. The slide's 0, 0 is at
   `floor((w - 320) / 2)`, `floor((h - 180) / 2)` of it.
3. Set each text into its box, in the page's own type, over the picture.

A text (`spot`):

| Field | What |
|---|---|
| `role` | `label`, `title`, `words`: the slide's own. `name`, `note`: something in the picture. `line`: what is said just now. `answer`: to be pressed. `key`: the name of a key there is no drawn cap for; it lies on the empty cap in the picture. The caps themselves are painted in the picture and go down there, as on a game's title page. `picture`: an empty frame for a reference |
| `text` | plain text. A `picture` has the reference's name here |
| `x`, `y`, `w`, `h` | its box. Wrap to `w`; where it gets higher than `h`, set it smaller until it is not |
| `size` | the height of the type, in the slide's pixels (times `s`) |
| `align` | `left`, `center`, `right` |
| `up` | `true`: it stands on the box's lower edge and grows upwards |
| `strong` | bold |
| `colour` | `#rrggbb`, of the game's palette where it can be read. The picture is darkened under every text until it has a contrast of 4.5 to 1: no panel behind it is needed |
| `on` | it has its turn: a step of the loop, a colour that is shown, a key that goes down |
| `n` | which answer, which reference, which key, counted from 0 |
| `out` | only for what is said letter by letter: how many letters (Unicode characters) are there yet. Set the whole text and hide the rest, so that no line jumps |

When another slide opens, its picture dithers in over the old one by itself, in the first half second. The page takes the old words
away at once and lets the new ones in with it (a few pixels upwards, by whole pixels). Someone who asked for less motion gets
`seek` and one picture.

Dialogues play themselves by the rules of `recipes.story`; a press on an answer goes to `press`.

### The calls of the web player

In `pxs-web`, beside those that run a game; both can run at once, and they share the files given with `pxs_file` (a file given
again replaces the old one; `pxs_deck` reads them anew). Texts go in as `pointer, length` from `pxs_alloc`; JSON comes back as a
pointer, its length in `pxs_out_len()`, and stays until the next call.

| Call | What |
|---|---|
| `pxs_forget(path, len)` | takes a file out again |
| `pxs_deck(words, len)` → JSON | reads the files and gives `{"art": [slide], "mechanic": [...], "story": [...], "wrong": ["…"]}`. `words`: a JSON object from the Engine's English words to the page's language, or nothing. The words are in `pxs_deck::WORDS` |
| `pxs_slide(id, len)` → 0, 1, 2 | opens a slide. 1: its drawing stopped, the Engine's picture is shown, the reason is in the out buffer. 2: there is none of that name |
| `pxs_slide_run(elapsed, w, h)` → RGBA | `elapsed` seconds go by (a tenth at most). `w × h × 4` bytes, or null when nothing changed. 0 seconds hold the movement. A page may ask thirty times a second instead of sixty: it is the same slide |
| `pxs_slide_spots()` → JSON | the texts of this moment: `[spot]`. They change only when `pxs_slide_run` gave a picture |
| `pxs_slide_stopped()` → JSON | why the drawing of the open slide stopped, as a text, or null while it runs: for the agent |
| `pxs_slide_press(n)` | the answer `n` |
| `pxs_slide_seek(seconds)` | the slide as it is so long after it opened (it only goes on, never back); the next `pxs_slide_run` gives its picture |
| `pxs_slide_back(rgba, w, h)` | the game's own picture, for every slide: its cover, or its clip as it plays, given anew for every picture of it. It is kept for the slides opened after. Another one while a slide is open means that a clip plays: then all of the picture is shown and no part of it (in Rust `Player::cut` says which cut belongs to the slide). All of it lies in the middle, by whole pixels, as near to the slide's size as that comes; what is missing at the edges goes on from its last pixels and gets dark |

After a file changed: `pxs_file` (or `pxs_forget`), `pxs_deck` again, and `pxs_slide` again where the open slide has another stamp;
it comes in over what was there.

A slide in the list: `{"id", "page", "label", "title", "words", "at", "own": bool, "drawn": bool, "stamp", "maker": "fits" | "not yet" |
"changed since" | "", "says": "…"}`. `says` is all the text of the slide in one piece, for a screen reader.

## A whole example

A game about bells in a moor. `game.json` holds, among the rest:

```json
{ "light": "dusk",
  "palette": { "fog0": "#1a2230", "fog1": "#2b3a4d", "fog2": "#47607a", "peat": "#231d1c", "brass": "#d9a441", "ember": "#f07a3c", "bone": "#e9e2cf" },
  "idea": { "goal": "Get all three bells ringing before the fog reaches the village.", "twist": "Each bell drives the fog away, and wakes what slept in it." } }
```

`design/mechanic.json`:

```json
{ "loop": ["Listen where the bell is", "Cross the planks while the lamp lasts", "Ring it"], "win": "All three ring at once.", "lose": "The lamp goes out." }
```

`design/deck.json`:

```json
{ "order": ["goal", "ring", "loop"],
  "slides": [ { "id": "ring", "page": "mechanic", "title": "One stroke, and the fog gives way", "at": "top" }, { "id": "twist", "hide": true } ] }
```

`design/ring.lua` (`scripts/moor.lua` and `scripts/bell.lua` draw the moor and its bells in the game too):

```lua
local moor, bell = require("moor"), require("bell")
local back
function init()
  back = gfx.canvas(480, 270)                          -- the moor, once: 80 and 45 pixels past the slide's edges
  gfx.target(back)
  moor.draw(480, 270)
  gfx.target()
end

function draw()
  local t = game.time % 4                              -- four seconds, and again
  gfx.draw(back, -80, -45)
  gfx.ring(160, 80, 14 + t * 60, t < 2 and "brass" or "fog2", { dash = 6, phase = t * 20 })
  bell.draw(160, 66, math.sin(t * 6) * 6 * math.exp(-t))   -- it swings out
  gfx.glow(160, 84, 40, "ember", 0.3 * math.exp(-t))
end
```

The page Core Mechanic then shows `goal`, `ring`, `loop`, `end`, in this order. The maker clicks "Fits" on `loop`, and `design/fits.json`
is:

```json
{ "slides": [ { "id": "loop", "fits": true, "of": "<the stamp of loop>", "at": 1798070400 } ] }
```
