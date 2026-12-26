#!/bin/bash
# Builds the web player (pxs-web, emscripten) and puts it where the Web export takes it from (crates/pxs-export/web/).
# Needs emsdk (~/emsdk) and `rustup target add wasm32-unknown-emscripten`.
set -euo pipefail
cd "$(dirname "$0")/../.."
source "${EMSDK:-$HOME/emsdk}/emsdk_env.sh" >/dev/null 2>&1
# (no path of the computer that builds goes into what is handed out, neither from Rust nor from Lua's C)
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/build"
export CFLAGS="${CFLAGS:-} -ffile-prefix-map=$HOME=/build"
cargo build -p pxs-web --release --target wasm32-unknown-emscripten
cp "${CARGO_TARGET_DIR:-target}"/wasm32-unknown-emscripten/release/pxs-web.js crates/pxs-export/web/pxs-web.js
cp "${CARGO_TARGET_DIR:-target}"/wasm32-unknown-emscripten/release/pxs_web.wasm crates/pxs-export/web/pxs_web.wasm
ls -la crates/pxs-export/web/
