#!/usr/bin/env bash
# Linux builds of the editor and the player, into dist/.
#   scripts/build-linux.sh            the machine's own architecture
#   scripts/build-linux.sh x86_64     cross, with cargo-zigbuild (zig as linker and C compiler, glibc 2.31)
#   scripts/build-linux.sh aarch64
set -euo pipefail
cd "$(dirname "$0")/.."
# (no path of the computer that builds goes into what is handed out)
REMAP="--remap-path-prefix=$HOME=/build"
export RUSTFLAGS="${RUSTFLAGS:-} $REMAP"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
ARCH=${1:-$(uname -m)}
TRIPLE="$ARCH-unknown-linux-gnu"
KEY="linux-$ARCH"
if [ "$ARCH" = "$(uname -m)" ]; then
  cargo build --release -p pxs-editor -p pxs-player
  OUT=target/release
else
  command -v cargo-zigbuild >/dev/null || { echo "cargo install cargo-zigbuild (and zig)"; exit 1; }
  # (the player plays sounds through ALSA: the cross build links against an x86_64 libasound, e.g. from Ubuntu 20.04 (glibc 2.31, like the build): libasound2 and libasound2-dev unpacked into ALSA_SYSROOT
  # (a newer libasound wants a newer glibc than the build allows))
  [ -n "${ALSA_SYSROOT:-}" ] || { echo "set ALSA_SYSROOT to an unpacked x86_64 alsa-lib(-devel)"; exit 1; }
  export PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG_SYSROOT_DIR="$ALSA_SYSROOT" PKG_CONFIG_LIBDIR="$ALSA_SYSROOT/usr/lib/x86_64-linux-gnu/pkgconfig"
  cargo zigbuild --release --target "$TRIPLE.2.31" -p pxs-player
  cargo zigbuild --release --target "$TRIPLE.2.31" -p pxs-editor --no-default-features --features keychain,audio
  OUT=target/$TRIPLE/release
fi
scripts/check-secrets.sh "$OUT/pixelart-studio-engine" "$OUT/pxs-player"
NAME="pixelart-studio-engine-$VERSION-$KEY"
STAGE=dist/stage/$NAME
rm -rf "$STAGE" && mkdir -p "$STAGE/players/$KEY" dist/players/$KEY
cp "$OUT/pixelart-studio-engine" "$STAGE/"
cp "$OUT/pxs-player" "$STAGE/players/$KEY/"
cp "$OUT/pxs-player" "dist/players/$KEY/"
# (players for other platforms go along when they were built before: the editor exports to every platform it has a player for)
for other in dist/players/*; do [ -d "$other" ] && cp -r "$other" "$STAGE/players/"; done
# (one of our own games goes along, to open with "Open a file")
RUSTFLAGS="$REMAP" cargo run -q --release -p pxs-port --example pack -- cablecar-otter "$STAGE/Cablecar Otter.pxge"
cp THIRD-PARTY.md "$STAGE/"
# (the licences of the typefaces that are built in)
mkdir -p "$STAGE/LICENSES" && cp crates/pxs-editor/assets/*.txt "$STAGE/LICENSES/"
# (the menu entry, its icon and the kind of file a save file is: ./install.sh puts them in place; the icon is drawn
# by the editor itself)
cp packaging/linux/studio.pixelart.engine.desktop packaging/linux/studio.pixelart.engine.xml packaging/linux/install.sh "$STAGE/"
if [ "$ARCH" = "$(uname -m)" ]; then
  "$OUT/pixelart-studio-engine" --write-icon "$STAGE/studio.pixelart.engine.png"
else
  target/release/pixelart-studio-engine --write-icon "$STAGE/studio.pixelart.engine.png" 2>/dev/null || cargo run -q --release -p pxs-editor -- --write-icon "$STAGE/studio.pixelart.engine.png"
fi
tar -C dist/stage -czf "dist/$NAME.tar.gz" "$NAME"
echo "dist/$NAME.tar.gz"
