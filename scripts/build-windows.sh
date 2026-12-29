#!/usr/bin/env bash
# The package for Windows x86-64. What is handed out is built on Windows (scripts/build-windows.ps1) and packed here:
#   EXES=<folder with both programs> scripts/build-windows.sh
# Without EXES both are cross-compiled with mingw-w64 (Fedora: dnf install mingw64-gcc mingw64-winpthreads-static).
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
OUT=${EXES:-target/$T/release}
[ -n "${EXES:-}" ] || cargo build --release --target $T -p pxs-player -p pxs-editor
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
mkdir -p "$STAGE/LICENSES" && cp crates/pxs-editor/assets/*.txt crates/pxs-runtime/src/han-LICENSE.txt "$STAGE/LICENSES/"
# (the C runtime is linked in statically, mingw's as well as Microsoft's: the .exe needs no DLLs next to it)
(cd dist/stage && rm -f "../$NAME.zip" && python3 -c "import shutil,sys; shutil.make_archive(sys.argv[1], 'zip', '.', sys.argv[2])" "../$NAME" "$NAME")
echo "dist/$NAME.zip"
