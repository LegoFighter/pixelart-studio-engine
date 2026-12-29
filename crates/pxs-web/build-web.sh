#!/bin/bash
# Builds the web player (pxs-web, emscripten) and puts it where the Web export takes it from (crates/pxs-export/web/).
# Needs emsdk (~/emsdk) and `rustup target add wasm32-unknown-emscripten`.
set -euo pipefail
cd "$(dirname "$0")/../.."
source "${EMSDK:-$HOME/emsdk}/emsdk_env.sh" >/dev/null 2>&1
# (no path of the computer that builds goes into what is handed out, neither from Rust nor from Lua's C)
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/build"
export CFLAGS="${CFLAGS:-} -ffile-prefix-map=$HOME=/build"
# Two of them, which differ in nothing but the speed: one for every browser, and one that lays several pixels at once
# (glide.js, runtimeFile, says who gets which). The script beside them is the same for both.
T=${CARGO_TARGET_DIR:-target} web=crates/pxs-export/web
cargo build -p pxs-web --release --target wasm32-unknown-emscripten
RUSTFLAGS="$RUSTFLAGS -C target-feature=+simd128" CFLAGS="$CFLAGS -msimd128" \
  cargo build -p pxs-web --release --target wasm32-unknown-emscripten --target-dir "$T/simd"
cmp "$T"/{,simd/}wasm32-unknown-emscripten/release/pxs-web.js
cp "$T"/wasm32-unknown-emscripten/release/{pxs-web.js,pxs_web.wasm} $web/
cp "$T"/simd/wasm32-unknown-emscripten/release/pxs_web.wasm $web/pxs_web.simd.wasm
cp crates/pxs-runtime/src/han-LICENSE.txt $web/letters.txt # (of the letters in it that are not ours)
ls -la crates/pxs-export/web/
