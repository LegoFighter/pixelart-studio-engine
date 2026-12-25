# Compiled side-view models (`.pxm`), versions 1 and 2

Written by the engine behind pixelart.studio (a Go program that is not part of this repository; "the Go engine" below),
read by `pxs_model::Model::read`. The two must change together.

A compiled model carries what drawing needs and nothing of the `.px` source: no statement text, no expression
strings, no comments, no def names. Ops and attribute keys are numbers, expressions a stack code over `t`, material
names 64-bit hashes. Everything a project may override when it draws (time, season, outline, ramps, ground, lights,
project palette) stays data: the reader builds the palette and resolves materials at render time, exactly as the Go
engine does late.

## Container

| bytes | |
|---|---|
| 4 | magic `PXSM` |
| uvarint | format version: `2` when the model uses `sky`, `stars` or `halo`, else `1` |
| rest | the body, raw DEFLATE (RFC 1951, no zlib header) |

The writer gives the lowest version that holds the model, so a model written before version 2 is the same file byte
for byte, and a reader of version 1 still reads every model that does not use what version 2 added. Version 2 is
version 1 with the ops 24–26 and the fields 23–25, 38, 52 and 82.

## Primitives

- **uvarint**: unsigned LEB128 (Go's `binary.AppendUvarint`). **varint**: zigzag, then uvarint (`binary.AppendVarint`).
- **f64**: 8 bytes, IEEE 754 little endian. **rgb**: 3 bytes.
- **string**: uvarint length, UTF-8 bytes. **list of X**: uvarint count, then the X.
- **expr**: one tag byte
  - `0` absent or unparsable: the reader uses the default the op gives;
  - `1` constant: f64 follows (a plain number is taken as is, even NaN, as Go's `evalExpr` does);
  - `2` code: uvarint length, then that many bytes of stack code. The result is the top of the stack; NaN or ±Inf
    at the end means the default.

  Stack ops: `0` push f64 (8 bytes follow), `1` push t, `2` add, `3` sub, `4` mul, `5` div (a/b, or a when
  |b| ≤ 1e-9), `6` neg, `7` sin, `8` cos, `9` abs, `10` frac (a − floor a), `11` floor, `12` min, `13` max.
  Binary ops pop b then a. What does not depend on t is folded at compile time.
- **fx value** (numbers of the effect ops): tag byte `0` absent, `1` one expr, `2` a span: two exprs `a`, `b`,
  read as `a + (b − a)·ease(curve, u)` at the point `u` of the block's life.
- **sym**: uvarint index into the symbol table.

## Body

In this order:

1. uvarint `scene` (1: kind scene or world: never cropped), uvarint `outline` (0 lit, 1 selout, 2 ink, 3 material,
   4 none), uvarint outline ink (0: none, else sym + 1), uvarint `ramps` (0 unset, 1 cozy or any other, 2 lit,
   3 hsv), uvarint `ground` (0 none, 1 grass or any other name, 2 stone, 3 dirt, 4 asphalt, 5 space, 6 nebula,
   7 deep_sea, 8 underwater), uvarint `time` (0 day, 1 dusk, 2 night), uvarint `season` (0 summer, 1 spring,
   2 autumn, 3 winter), uvarint `lights` (0 unset, 1 false, 2 true).
2. uvarint canvas w, h; varint origin x, y; uvarint frames, fps; varint seed.
3. Three lists of string indices: anims, once, loop.
4. The string table (list of string): animation names and the slugs of `use`.
5. The symbol table (list): u64 LE FNV-1a hash of the lowercased, trimmed name; flag byte (bit 0: a material
   defined under this name glows, bit 1: `#rrggbb` name, bit 2: has a master swatch, bit 3: has a nearest swatch);
   then rgb of the hex name if bit 1, rgb of the master swatch if bit 2, uvarint index of the nearest swatch's
   symbol if bit 3. (Master and nearest are the Go palette's `MasterColors` and `Nearest`, resolved at compile time;
   whether the name is defined, aliased or overridden is decided at render time.)
6. The model's palette (list): sym name, then a byte `0` + rgb (a colour) or `1` + sym (another name).
7. The def table (list of node lists): the bodies of top-level `def`s; `place` refers to them by index.
8. The scene: a node list.

A **node** is uvarint op, uvarint field count, then the fields: uvarint key, then a value whose type the key gives.

## Ops

`1` rect/box, `2` round, `3` ellipse/circle, `4` tri/triangle, `5` poly/polygon, `6` line, `7` arch, `8` platform,
`9` hero, `10` parallax, `11` light/glow, `12` particles/smoke, `13` layer, `14` when, `15` place, `16` use,
`17` group, `18` burst, `19` ring, `20` flash, `21` trail, `22` shards, `23` ball; version 2: `24` sky, `25` stars,
`26` halo (an effect op: its numbers are fx values). A `def`, a `place` of an unknown def and a `use` or `place` without
arguments are left out.

## Fields

| key | value | |
|---|---|---|
| 1 | list of expr | positional arguments (the name argument of place/use is an absent expr) |
| 2 | node list | children (when, group) |
| 3 | list of string index | the animations of `when` (lowercased) |
| 4 | uvarint | def index (place) |
| 5 | string index | slug (use) |
| 10–22 | expr | x, y, w, h, r, rx, ry, scale, speed, phase, layer, span, count |
| 23–25 | expr | twinkle, cross, glow (stars; version 2) |
| 30–37 | sym | mat, trim, top_mat, skin, hair, cloth, cloth2, boot (always written, with the op's default) |
| 38 | sym | accent (stars, always written; version 2) |
| 40 | uvarint | tex: 0 plain, 1 brick, 2 stone, 3 wood/planks, 4 metal, 5 grass, 6 glass |
| 41, 42, 43 | — | bevel=false, flip=true, facing=left |
| 44 | uvarint | pose: 0 idle, 1 walk, 2 run, 3 jump, 4 attack (absent: from the animation) |
| 45 | uvarint | weapon: 1 sword, 2 staff, 3 gun |
| 46 | uvarint | hat: 1 helmet, 2 hood, 3 cap |
| 47 | uvarint | parallax kind: 0 hills/trees, 1 stars, 2 nebula, 3 planets, 4 asteroids, 5 deep_sea/reef, 6 mountains, 7 city, 8 clouds |
| 48 | varint | seed |
| 49 | uvarint | light anim: 0 steady, 1 flicker, 2 pulse |
| 50 | string index | anim of `use` |
| 51 | list of (expr, expr) | `pts=` of poly |
| 52 | list of sym | `stops=` of sky, top first (always written, with the default stops; version 2) |
| 60 | list of fx value | positional arguments of an effect |
| 61–77 | fx value | x, y, x2, y2, n, speed, spread, dir, gravity, size, r, w, squash, power, erode, rise, spin |
| 78 | expr, expr | `at=` window of an effect's life |
| 79 | uvarint | curve: 0 out, 1 in, 2 inout, 3 pulse, 4 linear |
| 80 | sym | core |
| 81 | — | shape=streak |
| 82 | fx value | rim (halo; version 2) |

An expression field (10–25) is written whenever the attribute is present, even if it does not parse: `layer=` that
is present but not a number draws on the base layer, which differs from no `layer=` at all.

## Rendering

`Model::render` is `side.Eval`: the same order of passes (scene, outline, ground, sky, colour, halos, flip, crop) and
the same arithmetic, with Go's `math.Sin`, `Cos`, `Exp`, `Pow`, `Hypot` ported (`src/gomath.rs`) because the platform's libm
rounds some inputs differently. The reference is Go without fused multiply-add (amd64, or arm64 built with
`-gcflags=all=-d=fmahash=n`); Go on arm64 with its default fusing and assembly `Exp` differs from that reference
in a handful of pixels of the space backdrop.
