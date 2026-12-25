#!/usr/bin/env bash
# Windows x86-64 build by cross-compiling with mingw-w64 (Fedora: dnf install mingw64-gcc mingw64-winpthreads-static).
set -euo pipefail
cd "$(dirname "$0")/.."
# (no path of the computer that builds goes into what is handed out)
REMAP="--remap-path-prefix=$HOME=/build"
export RUSTFLAGS="${RUSTFLAGS:-} $REMAP"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
T=x86_64-pc-windows-gnu
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
export CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc
export AR_x86_64_pc_windows_gnu=x86_64-w64-mingw32-ar
export RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=+crt-static"
cargo build --release --target $T -p pxs-player -p pxs-editor
OUT=target/$T/release
scripts/check-secrets.sh "$OUT/pixelart-studio-engine.exe" "$OUT/pxs-player.exe"
NAME="pixelart-studio-engine-$VERSION-windows-x86_64"
STAGE=dist/stage/$NAME
rm -rf "$STAGE" && mkdir -p "$STAGE/players/windows-x86_64" dist/players/windows-x86_64
cp "$OUT/pixelart-studio-engine.exe" "$STAGE/"
cp "$OUT/pxs-player.exe" "$STAGE/players/windows-x86_64/"
cp "$OUT/pxs-player.exe" dist/players/windows-x86_64/
for other in dist/players/*; do [ -d "$other" ] && cp -r "$other" "$STAGE/players/"; done
# (one of our own games goes along, to open with "Open a file")
RUSTFLAGS="$REMAP" cargo run -q --release -p pxs-port --example pack -- cablecar-otter "$STAGE/Cablecar Otter.pxge"
cp THIRD-PARTY.md "$STAGE/"
mkdir -p "$STAGE/LICENSES" && cp crates/pxs-editor/assets/*.txt "$STAGE/LICENSES/"
# (mingw's runtime is linked in statically: the .exe needs no DLLs next to it)
(cd dist/stage && rm -f "../$NAME.zip" && python3 -c "import shutil,sys; shutil.make_archive(sys.argv[1], 'zip', '.', sys.argv[2])" "../$NAME" "$NAME")
echo "dist/$NAME.zip"
