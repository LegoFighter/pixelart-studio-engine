# A game's preview: a clip of it, moving

What one sees of a game before one plays it: three to five cuts of two to four seconds, in a loop, without sound, and
under them the keys, going down in the moment the clip presses them. The Engine shows it on a game's title page; a page
on the web can show the same. Three things make it up: what the game's card says, the clip's bytes, and how it is played.

| | where |
|---|---|
| the run and its cuts, read and played | `crates/pxs-runtime/src/preview.rs` |
| the clip's bytes: written, checked, unpacked | `crates/pxs-pxge/src/clip.rs` |
| the loop and the change between cuts, without a window | `crates/pxs-pxge/src/show.rs` |
| the Engine's player and the key caps (egui) | `crates/pxs-editor/src/clip.rs` |
| where the Engine takes a game's clip from | `crates/pxs-editor/src/preview.rs` |

## `card.preview` in game.json

One run from the game's first step, and the parts of it that are shown. A step is 1/60 s.

```json
"preview": {
  "keys":  [ { "key": "right", "from": 60, "to": 700 }, { "key": "mouse:left", "from": 240, "to": 250 } ],
  "mouse": [ [0, 192, 108], [240, 300, 90] ],
  "cuts":  [ { "from": 90, "to": 240 }, { "from": 520, "to": 670 } ]
}
```

| field | shape | limits |
|---|---|---|
| `cuts` | list of `{from, to}` | needed; 1 to 5; `to - from` 60 to 240; 900 in all; in order, none over another |
| `keys` | list of `{key, from, to}` | may be missing; at most 400; `to` after `from`; `from` before the end of the last cut |
| `keys[].key` | text | one of `a`–`z`, `0`–`9`, `, . - + # / ; '`, or `left right up down space enter escape backspace tab shift ctrl alt delete`, or `mouse:left mouse:right mouse:middle touch:a touch:b` |
| `mouse` | list of `[step, x, y]` | may be missing, but not when a `mouse:` button is held; at most 400; steps going up; x, y inside the game's picture; straight lines between two places |

Every number is whole; every step is 0 to 3600. No other field may stand anywhere in it. `null` is the same as none.
`Preview::read` says what does not hold, by the name of the part. The run is the same every time: `math.random` starts
with 0, nothing is loaded from a save.

## The clip

The pictures themselves, with the keys held in each. A page needs neither the game nor its Lua for it. Bytes, little endian:

| | |
|---|---|
| u8 | layout: `1` |
| u16, u16 | width and height, at most 1024 each and 524,288 pixels together |
| u8 | `every`: steps from one picture to the next, 1 (60 pictures a second) or 2 (30) |
| u16, 3 × n | the number of colours (1 to 4096), then red, green, blue of each |
| u8, then each | the number of keys (at most 16); each a u8 length (1 to 16) and its name as in `card.preview` |
| u8, then each | the number of cuts (1 to 5); each a u16 number of pictures and a u32 length of its packed bytes |
| … | the cuts' packed bytes, one after the other, nothing behind them |

A cut has at most 240 steps, all of them 900, a clip 3 MiB. (Measured, 384 by 216, 60 pictures a second, 7 to 8.6 seconds:
585, 737 and 920 kB.)

A cut's bytes are one stream of yes and no under an adaptive binary range coder. For each picture: what is held (a bit a
key), where the mouse is, and up to 7 ways the picture moved; then every pixel, row by row, told by the picture before
along the way of its neighbours. The code is the definition (`Pictures::go`, one path for reading and writing). To play
a clip elsewhere, compile it: `pxs-pxge` has no window and no file of its own to open, and builds for the web as the
web player does. Playing takes about 0.8 ms a picture at 384 by 216 (the Engine, optimised), and room for two pictures.

A stranger's clip: `Clip::read` checks all of the head before anything is made of it. Bytes in a cut that do not hold
end that cut with an error; show the still picture then. (More: `crates/pxs-pxge/FORMAT.md`.)

## Playing it

`show::Loop` does all of this; `go()` is one picture on, `paint()` the picture as it stands, `held()` the keys.

- **Time.** One picture every `every` × 1/60 s, by the clock and not by the screen. After a stall it goes on where it
  was; it does not race.
- **The loop.** Cut after cut, the last into the first; one cut alone into itself.
- **The change.** Never a hard cut, never a fade. The next cut begins while the last 30 steps of the one before still run
  (no more than half of either), and the pixels turn one by one, both pictures moving: with `t` from 0 to 1 over those
  steps and `e = t·t·(3 − 2t)`, the pixel at x, y of a picture `w` wide shows the new one when

  ```
  (x / w + (bayer[y % 8][x % 8] + 0.5) / 64) / 2  <  e · 1.004
  ```

  `bayer` is the usual 8 by 8 table (0 32 8 40 2 34 10 42 / 48 16 56 24 50 18 58 26 / …, in `show.rs`): a wave from left
  to right, half of the picture wide, dithered. The keys change over at half of it. The game's still picture gives way to
  the clip in the same manner, and so may one slide to another.
- **Size.** Whole multiples of the clip's pixels, in the pixels of the screen, smoothing off (`image-rendering: pixelated`).
- **Pause.** A small button at the bottom right. Paused is paused for every clip of the session. Where the system asks
  for less motion, begin paused.

## The key caps

Under the clip, at whole pixels: a cap is 17 by 18, dark while it is up, gold and 3 pixels lower while it is held. Arrows
lie as on a keyboard, `space` is wide, `mouse:` and `touch:` are a drawn mouse and a drawn finger. Under each group stands
the word from the controls of `design/mechanic.json` (`{"key": "Arrow keys or WASD", "does": "run"}`) whose `key` means
it: `meant` in the Engine's `clip.rs` reads those words, in English and in German. Keep their room free before the clip is there.
