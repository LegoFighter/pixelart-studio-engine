#!/usr/bin/env bash
# The plugin registry's check (plugins/README.md says what it wants):
#   scripts/check-plugins.sh              every plugin, the registry's own files and its index
#   scripts/check-plugins.sh <id> …       these plugins: a read of the folder, then one run against a made-up export
#   scripts/check-plugins.sh --index      writes plugins/index.json from the folders (commit it with the plugin)
# It needs no network. `cargo test --workspace` runs the same check over all of plugins/.
set -euo pipefail
cd "$(dirname "$0")/.."
if [ "${1:-}" = "--index" ]; then
  exec cargo run -q --offline -p pxs-export --example registry -- index
fi
exec cargo run -q --offline -p pxs-export --example registry -- check "$@"
