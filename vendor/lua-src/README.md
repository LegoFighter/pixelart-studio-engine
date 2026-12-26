# Lua 5.4.9, with a budget

The crate `lua-src` 551.1.1 (https://github.com/mlua-rs/lua-src-rs, MIT, `LICENSE`) with the one Lua the Engine uses:
Lua 5.4.9 (© 1994–2026 Lua.org, PUC-Rio, MIT; the licence stands at the end of `lua-5.4.9/lua.h`). The workspace's
`Cargo.toml` puts it in the place of the crate from crates.io (`[patch.crates-io]`).

**Why a copy.** A game's script may not run for ever. Lua's own means, a count hook, makes the interpreter look at every
single instruction, however large the count is (`luaG_traceexec`), and cost 35 to 60 percent of a game's time. This
copy counts only where a program can go round. What does not end passes one of those places again and again.

**What we changed** (each place is marked `ENGINE`):

- `lua.h`, `lapi.c`: `lua_setbudget`, `lua_getbudget`, `lua_atspent`. `lua.h` says what they do.
- `lua.h`, `lapi.c`, beside the budget: `lua_whereabouts` (the place a script is at as a number, so the runtime looks
  each place up once), `lua_listnumbers` (many numbers of a list at once, for `gfx.many` and its kind),
  `lua_swapnumber` (one number of a list for another, for `pixelcore.all`) and `lua_protoof` (the code of a function, by which `pixelcore.all` knows it again).
- `lstate.h`, `lstate.c`: the budget and the function to call when it is spent, in the state all coroutines share. A new
  state has more than can be spent, so a Lua nobody gives a budget runs as ever. `lua_newthread` takes 100.
- `lgc.c`: a new object takes 1 (making tables and texts is what costs time in a small loop that makes them).
- `lvm.c`: `spend`, at jumps back (`goto`, `while`, `repeat`, also behind a condition), at the turns of `for` loops, and
  where a Lua function starts, whoever calls it: Lua, a metamethod, a library function or the host. 1 each, and 1 more
  for every 16 instructions gone back over or of the function.
- `ldo.c`, `ldo.h`: `luaD_spent` stops the script with an error that goes past the message handlers. Calls of C functions
  take 1 and are never stopped themselves, since the host calls them, too.
- `lstate.c`: the seed of the string hashes is a constant (`luai_makeseed`), so `pairs` has one order for one table.
- `src/lib.rs`: a change in `lua-5.4.9` is built (`rerun-if-changed`). `Cargo.toml` is written anew, without the tests.
- Left out: the other versions of Lua.

**A newer Lua.** Take the new crate's `src/lib.rs` and its folder of Lua 5.4, carry the places marked `ENGINE` over, and
run `cargo test -p pxs-runtime --test limits`. To see the changes: `diff -r` against the crate in cargo's registry. If
mlua asks for another version than this one, cargo takes the crate from crates.io and says that the patch is not used;
the Engine then does not link, because `lua_setbudget` is missing.
