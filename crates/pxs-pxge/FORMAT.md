# A game's save file (`.pxge`), version 2

Written and read by `pxs_pxge::write` and `pxs_pxge::read` (this crate). The two change together, and so does this
document.

A save file is one game as the Engine has it, in one file its maker keeps: `game.json`, the scripts, the game's data
and sounds, the assets the game uses as the app holds them (sheets with their JSON, compiled models), a small picture,
a few seconds of the game as it is played, and a header that says what it is. The Engine opens it again on any machine. It is the Engine's own format and no
secret: nothing in it is encrypted or hidden, and this document is all there is to know.

A save file **never** holds `.px` source (no name ends in `.px`, and the Engine never has any), a key, a token, a
session, a mail address, or a path of the machine it was written on. The writer is given a game and nothing else.

All numbers are little endian. A **text** is a u16 length and that many bytes of UTF-8.

## Container

| bytes | |
|---|---|
| 8 | magic `50 58 47 45 0D 0A 1A 0A` (`PXGE`, CR LF, SUB, LF: as PNG does, so a transfer as text shows at once) |
| 4 | u32 format version: `2` |
| … | the header |
| … | the clip (not in version 1) |
| … | the directory |
| … | the files' bytes |
| 32 | the seal: SHA-256 over every byte before it |

Magic, version and seal stay where they are in every later version. A reader checks the seal first and the version
second, so a damaged file is never taken for a newer one. Version 1 is this format without the clip: its
directory follows the header at once. It is still read; version 2 is written. A version above the reader's own is refused with "This file
was saved with a newer Engine"; version `0` is damage.

## Header

In this order, not packed (a file browser reads it from the file's start; `HEAD_MOST` bytes always hold it):

| | | at most |
|---|---|---|
| text | the version of the Engine that saved the file (`0.1.0-alpha`), printable ASCII | 40 bytes |
| text | the game's name | 200 bytes |
| text | the number of the game's project on pixelart.studio, empty for none; letters, digits, `-`, `_` | 64 bytes |
| text | the maker's name as the Engine showed it, empty for none | 120 bytes |
| i64 | when the game's file was first made, seconds since 1970-01-01 UTC | year 9999 |
| i64 | when it was saved last | year 9999 |
| 32 bytes | the fingerprint (below) | |
| u32, bytes | the picture: its length, then a PNG; length 0 for none | 1 MiB, 1024 × 1024 pixels |

No text holds a control character or a mark that turns text around (U+200B–200F, U+202A–202E, U+2066–2069, U+FEFF).
A maker's name with an `@` in it is not written, and not handed on when a file has one: it could be a mail address.
The maker's name is what the Engine was told; it proves nothing about who made the game.

The picture is the game as it looks, for a file browser and for the Engine's list of files. Only its PNG signature
and the width and height its `IHDR` names are checked here; who shows it decodes it.

## The clip

A game out of a file that somebody else may have written runs none of its Lua before its owner pressed Play, not for a
preview either. So a save file carries its preview as data: a few cuts of the game as it is played, with the keys held in
each picture. It is a u32 length and that many bytes, length 0 for none. It is no part of the game: the fingerprint does
not cover it, and a game is the same with another clip or with none.

What the bytes are, how a clip is played and how the change from cut to cut looks stands in `docs/preview.md`: a clip is
played outside of the Engine as well. Its reader is `src/clip.rs`. What counts here is what a stranger's clip can do:

- `read` checks the clip's own head with everything it claims, before anything is made of it: at most 3 MiB, 1024 pixels
  wide and high, 524,288 pixels, 4096 colours, 16 keys with names of at most 16 bytes of printable ASCII, 5 cuts, 4 seconds
  a cut and 15 seconds in all; every cut's bytes within the clip, and none left over. A file whose clip does not hold is
  refused (`Damaged`, `TooLarge`).
- It is never unpacked. Its pictures are made one after the other while it is played, each out of the one before it, in
  room for two pictures of the size the head names. Every pixel takes the same few steps whatever the bytes say, so a
  small clip can neither fill the memory nor stand still: it plays as long as its head says, and no longer.
- Bytes inside a cut that do not hold show when they are played: the cut ends with an error, and whoever plays it shows
  the game's picture instead. A clip made with intent can show wrong pictures; it can do nothing else.

A clip of eight seconds of a game of 384 by 216 pixels, 60 pictures a second, takes 0.6 to 0.9 MB (the Engine's three
demo games); the limit leaves room for pictures three times that size.

## Directory and files

| bytes | |
|---|---|
| 4 | u32 number of files, at most 4096 |
| per file | u16 length of the name, the name; u8 packing (`0` stored, `1` raw DEFLATE, RFC 1951); u32 length of the file; u32 length of its bytes as they stand in this save file |

Then the bytes of every file in the directory's order, one after the other, with nothing between them and nothing
after the last but the seal. There are no offsets, so no two entries can share bytes.

The files stand in the order of their names, byte by byte; no name is there twice. There is no entry but a file: no
folder, no link, no permissions, no times.

A **name** is the file's place in the game's folder, as the cloud save names it and stricter:

- 1 to 200 bytes of `a`–`z`, `0`–`9`, `_`, `-`, `.`, and `/` between folders (so no upper case, no space, no
  backslash, no colon, nothing outside ASCII);
- no part empty, beginning or ending with a dot: no `..`, no `.`, no leading or trailing `/`, no hidden file;
- no part that is a device's name on some system (`con`, `prn`, `aux`, `nul`, `com1`–`com9`, `lpt1`–`lpt9`, with or
  without an ending);
- not ending in `.px`, and not `game/…` or `…/game/…` (the engine's own folder on the server);
- no file that is also a folder of another (`a.lua` beside `a.lua/b.lua`);
- of a kind a game has, by its ending:

| ending | what | largest |
|---|---|---|
| `.lua` | scripts | 512 KiB |
| `.json` | `game.json` (there must be one), sheet data, the game's own data (`data/story.json`) and rules, its design (`design/art.json`, `design/mechanic.json`) | 2 MiB |
| `.png` | sheets (`atlas/`), the maker's own pictures | 16 MiB |
| `.pxm` | compiled models (`models/`, see `crates/pxs-model/FORMAT.md`) | 4 MiB |
| `.wav` | sounds | 10 MiB |
| `.ogg`, `.mp3` | sounds and music | 25 MiB |

A `.png` is a PNG: it begins with PNG's signature and `IHDR`, and the width and height it names there are within the
limits below, for each picture and for all of them together. (A PNG of a few bytes can name a picture of gigabytes;
whoever shows it would have to make room for that. Nothing of a picture is unpacked to check this.)

Every name is therefore a relative path that stays inside the game's folder on every system. The Engine does not
unpack a save file onto a disk at all: an opened game is in memory, by name.

## Fingerprint and seal

The **fingerprint** is SHA-256 over the game's files in the directory's order, each as: u16 length of its name, the
name, u32 length of the file, its bytes (unpacked). It names the game's content: two saves of the same game at
different times have the same fingerprint, whatever the header says and however the bytes are packed.

The **seal** is SHA-256 over every byte of the save file before it. It says the file arrived whole. Neither is a
signature: whoever changes a file can work both out again. They catch damage, not intent; what guards against a file
made with intent are the limits and the rules for names.

## Limits

| | at most |
|---|---|
| the save file | 512 MiB |
| all files of the game together, unpacked | 512 MiB |
| files | 4096 |
| a name | 200 bytes |
| a file | by its kind, above |
| a picture among the files (`.png`), as its head says | 16384 pixels wide and high, 64 million pixels |
| all pictures among the files together | 256 million pixels |
| the picture in the header | 1 MiB, 1024 × 1024 pixels |
| the clip | 3 MiB; its own limits above |
| a packed file's length against its bytes here | 1032 to 1 (the most DEFLATE can do; a larger claim is a lie) |

## Reading

`read` takes the bytes of a file that may come from a stranger, and does these in order; the first that fails is the
answer, and nothing is unpacked before step 4:

1. the size against the limit; the magic (`NotASaveFile`; bytes that end inside the magic are a file cut off);
2. the seal, then the version (`Damaged`, `Newer`);
3. the header, the clip's head and the whole directory: every length against the bytes that are there, every name, the order, each
   file's length against its kind's limit, the sum against the limit, each packing's claim against the 1032 to 1, and
   that the files' bytes are exactly what is left (`Damaged`, `TooLarge`, `Name`);
4. each file is unpacked into at most the length it named, and must come to exactly that length; a `.png` must be
   a PNG whose named size is within the limits;
5. there is a `game.json`, and the fingerprint of what was unpacked is the header's.

`peek` reads the header and the picture from a file's start, without the seal: for a list or a thumbnail, and it says
nothing about the rest of the file.

## Writing

`write` checks a game by the same rules and limits before it makes a byte, so the Engine never writes a file it would
not read. `.png`, `.ogg` and `.mp3` are stored as they are; every other file is packed with DEFLATE (miniz_oxide,
level 6) when that makes it smaller. Nothing in the bytes depends on the machine or the moment: the same game with the
same two times gives the same bytes from the same Engine. (Another version of the packer may pack differently; the
fingerprint does not change with that, and a reader must not expect particular packed bytes.)

`write_file` puts the bytes into a new file beside the target, lets them reach the disk, and renames it over the
target: there is never half a save file, and a failed write leaves the file that was there.

## Tests

`tests/format.rs`: a round trip byte for byte; the same bytes for the same game and clock; every length a small file
can be cut to; every single changed byte (with the old seal, and with a new one that fits); names that lead out of the
game's folder, device names, kinds a game does not have; entries that are no files, doubled or out of order; bombs
(a tiny file with a huge claim, a claim past a kind's limit, bytes that unpack to more than they say, many files that
together pass the limit, a count the bytes cannot hold); pictures that name a huge size; clips that lie about their
size, their cuts, their keys or their length, and clips of any bytes at all; a newer version; other kinds of files; the
limits when writing; a mail address as the maker's name; writing a file whole or not at all.
