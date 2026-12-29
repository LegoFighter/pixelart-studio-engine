#!/usr/bin/env python3
"""Packs the Chinese characters (also the kanji of Japanese) and the Korean letters of a pixel font for the runtime.

    python3 -I tools/letters/pack.py <folder with fusion-pixel-10px-proportional-*.bdf> <folder with the 8px ones>

The font is Fusion Pixel by TakWolf (https://github.com/TakWolf/fusion-pixel-font, the release's "10px-proportional-bdf"
and "8px-proportional-bdf"), under the SIL Open Font License 1.1: crates/pxs-runtime/src/han-LICENSE.txt goes with it.
Writes crates/pxs-runtime/src/han.bin:

    u16        how many characters the list has
    a byte     for each: how much its number is larger than the one before (0xff: 255 and more to come), from 0x3000
    12 bytes   for each: nine rows of ten pixels, the top row first, in the low 90 bits
    12 bytes   for each of the 11172 Korean syllables from U+AC00 on, the same

A character that Simplified Chinese has takes its shape there, another one that of Traditional Chinese, else of Japanese. Where
the 10 px font lacks one of the 6763 of GB 2312 (818 rare ones) the one of 8 px stands in.
"""
import glob, os, sys


def load(folder, lang):
    """number → its lit pixels; the row under the line is 0, over it -1"""
    out, name = {}, glob.glob(os.path.join(folder, f"*-proportional-{lang}.bdf"))[0]
    rows = None
    for line in open(name, encoding="utf-8"):
        key, _, rest = line.strip().partition(" ")
        if key == "ENCODING":
            code = int(rest)
        elif key == "BBX":
            w, h, left, low = map(int, rest.split())
        elif key == "BITMAP":
            rows = []
        elif key == "ENDCHAR":
            out[code] = {(left + x, y - low - h) for y, r in enumerate(rows) for x in range(w) if int(r or "0", 16) >> (len(r) * 4 - 1 - x) & 1}
            rows = None
        elif rows is not None:
            rows.append(line.strip())
    return out


def pixels(dots):
    bits = 0
    for x, y in dots:
        if not (0 <= x < 10 and -8 <= y <= 0):
            raise SystemExit(f"a pixel at {x}, {y} is out of the cell")
        bits |= 1 << (89 - (y + 8) * 10 - x)
    return bits.to_bytes(12, "big")


ten, eight = sys.argv[1:3]
hans, hant, ja, ko = (load(ten, lang) for lang in ("zh_hans", "zh_hant", "ja", "ko"))
small = load(eight, "zh_hans")
simplified = {ord(c) for a in range(0xB0, 0xF8) for b in range(0xA1, 0xFF) for c in bytes([a, b]).decode("gb2312", "ignore")}
wanted = {c for font in (hans, hant, ja) for c in font if 0x4E00 <= c <= 0x9FFF} | simplified | {ord(c) for c in "々〆〇"} | set(range(0x3131, 0x3164))
listed, deltas, shapes, at = 0, bytearray(), bytearray(), 0x3000
for c in sorted(wanted):
    order = (hans, hant, ja, ko) if c in simplified else (hant, ja, hans, ko)
    shape = next((f[c] for f in order if f.get(c)), None) or small.get(c)
    if not shape:
        print("no shape:", chr(c))
        continue
    step, at = c - at, c
    while step >= 0xFF:
        deltas.append(0xFF)
        step -= 0xFF
    deltas.append(step)
    shapes += pixels(shape)
    listed += 1
korean = b"".join(pixels(ko[c]) for c in range(0xAC00, 0xD7A4))
to = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../crates/pxs-runtime/src/han.bin")
with open(to, "wb") as f:
    f.write(listed.to_bytes(2, "little") + deltas + shapes + korean)
print(listed, "characters and 11172 syllables,", os.path.getsize(to), "bytes")
