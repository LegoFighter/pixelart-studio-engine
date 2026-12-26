# Contributing

- **Build**: see the [README](README.md). Start with `cargo run --release -p pxs-editor`.
- **Test**: `cargo test --workspace` before you open a pull request. It needs no network, no window and no account. The
  same runs by itself for every pull request on Linux (`.github/workflows/checks.yml`), with the web player built anew. Windows
  and macOS nobody checks: say so if you ran it there.
- **Style**: write like the code around you. There is no `rustfmt.toml`, and the code is not in rustfmt's default form (its
  lines are longer): do not run `cargo fmt` over whole files. `cargo clippy` is welcome as a hint; it is no gate.
- **Small pull requests** with one change each, and a sentence on why. For something large, open an issue first.
- **Lua API**: `docs/lua.md` changes together with the runtime; a test holds the two to each other. After a change to
  `pxs-runtime`, `pxs-deck` or `pxs-web`, the web player has to be built again (`crates/pxs-web/build-web.sh`), or say that it is not.
- **Your own work only**: no copies of existing games, and none of their art, sound, names or code.
- **Plugins** have their own page: [plugins/CONTRIBUTING.md](plugins/CONTRIBUTING.md).
- What you hand in comes under [The Unlicense](LICENSE), like the rest.
