#!/usr/bin/env bash
# The runtime and the player that go into every export depend on no other crate of this repo: not on the editor's
# crates, and not on the book of examples the editor carries.
set -euo pipefail
cd "$(dirname "$0")/.."
for c in pxs-runtime pxs-player; do
  # (asked first and looked through after: a cargo that fails must not look like a crate without dependencies)
  tree=$("${CARGO:-cargo}" tree --locked -p "$c" --prefix none -e normal) || { echo "check-deps: cargo tree failed for $c"; exit 1; }
  grep -q "^$c " <<<"$tree" || { echo "check-deps: cargo tree said nothing about $c"; exit 1; }
  if grep -E '^pxs-(api|export|editor|book) ' <<<"$tree"; then
    echo "check-deps: $c depends on a crate it must not"; exit 1
  fi
done
echo "check-deps: the runtime and the player stand alone"
