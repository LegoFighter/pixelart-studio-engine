#!/usr/bin/env bash
# Builds pxs-trial, which the server asks whether a saved game runs, for the server's Linux: one file that needs nothing.
#   scripts/build-trial.sh <commit of the web player on the site> [x86_64|aarch64]     → dist/trial/pxs-trial-<arch>
# The site takes its word only while both are the same Engine (web/games/player/player.json, "commit"), so this one refuses
# to be built from another runtime than that commit's.
set -euo pipefail
cd "$(dirname "$0")/.."
ENGINE=$(git rev-parse "$1^{commit}") ARCH=${2:-x86_64}
git diff --quiet "$ENGINE" -- crates/pxs-runtime crates/pxs-model vendor || { echo "the runtime here is not the one of $1: build and copy the web player first"; exit 1; }
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/build" PXS_ENGINE=$ENGINE
nice cargo zigbuild --offline -j "${JOBS:-4}" --release -p pxs-trial --target "$ARCH-unknown-linux-musl"
mkdir -p dist/trial && cp "target/$ARCH-unknown-linux-musl/release/pxs-trial" "dist/trial/pxs-trial-$ARCH"
grep -q "$HOME" "dist/trial/pxs-trial-$ARCH" && { echo "it names this computer"; exit 1; }
ls -la "dist/trial/pxs-trial-$ARCH"
