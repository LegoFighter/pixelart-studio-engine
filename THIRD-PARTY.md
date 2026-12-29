# Third-party components

pixelart.studio Engine — Alpha contains these components of others. Their licences stay in force; everything
else in it is free, under The Unlicense.

- **Lua 5.4** (5.4.9) — © 1994–2026 Lua.org, PUC-Rio. MIT licence. Built into the runtime (and so into every exported
  game, which carries the notice in `LICENSES/lua.txt`). It is a **changed copy**, in `vendor/lua-src/lua-5.4.9`: we
  added a budget that stops a script which does not end, counted where code goes back and where functions are called.
  Each change is marked `ENGINE` in the source and listed in `vendor/lua-src/README.md`.
- **lua-src** 551.1.1 (builds Lua for mlua) — © 2020 Aleksandr Orlenko. MIT licence (`vendor/lua-src/LICENSE`). A changed
  copy too: Lua 5.4 alone, and a changed source is built anew.
- **mlua** — MIT licence.
- **Chinese characters, kanji and Korean letters** (in the fonts games write with) — from **Fusion Pixel Font**
  (2026.11.10), © 2022 TakWolf, with Reserved Font Name "Fusion Pixel", and what it is made of: Ark Pixel Font, Boutique
  Bitmap 9x9, Galmuri and others. SIL Open Font License 1.1 (`crates/pxs-runtime/src/han-LICENSE.txt`). Brought into a
  form of our own by `tools/letters/pack.py`; every exported game carries the licence in `LICENSES/letters.txt`. The
  other letters of these fonts (Latin, Greek, Cyrillic, Hebrew, Arabic, Devanagari, kana, Thai) are ours.
- **Inter** (the editor's typeface) — © The Inter Project Authors. SIL Open Font License 1.1 (`OFL-inter.txt`).
- **IBM Plex Mono** (code in the editor) — © IBM Corp., with Reserved Font Name "Plex". SIL Open Font License 1.1
  (`LICENSE-IBMPlex.txt`).
- **Nunito** (the words on the slides) — © The Nunito Project Authors. SIL Open Font License 1.1 (`OFL-nunito.txt`).
- **egui / eframe, winit, softbuffer** — MIT or Apache-2.0.
- **rfd** 0.18 (the system's file chooser for save files; built without its default features, with `xdg-portal`
  only) — MIT licence. It brought two crates that were not in the build before: **pollster** (MIT or Apache-2.0),
  and on macOS **objc2-uniform-type-identifiers** (Zlib, Apache-2.0 or MIT). Everything else it uses was there
  already (objc2 and its frameworks, block2, dispatch2, windows-sys, raw-window-handle, log, percent-encoding, libc).
  On Linux it links no system library: it asks the desktop's portal over D-Bus when the program runs (`libdbus-1`,
  loaded then if it is there), and calls `zenity` where there is no portal.
- **png, flate2, miniz_oxide, tar, zip, serde, serde_json, sha2, chacha20poly1305, getrandom, ureq, rustls, ring,
  keyring, cpal, webbrowser, rustix** and their dependencies — MIT, Apache-2.0, ISC, BSD or similar permissive licences;
  `cargo about` (or `cargo license`) lists each with its text before a release.
