#!/usr/bin/env bash
# Runs the original of a game under every script of tools/port/scripts/<game>/ and writes the traces its port is held
# to (tools/port/traces/<game>/: one .json a script, and the pictures of the steps a script lists as shots):
#   ORIGINALS=<checkout of the games> tools/port/traces.sh cablecar-otter [<script> ...]
# The same scripts give the same files. The checkout is only read.
# With OUT=<folder> the traces go there instead, and what stands in MORE is handed on to original.mjs: so
#   OUT=/tmp/every MORE="--every 1" tools/port/traces.sh cablecar-otter      writes traces with every picture, and
#   OUT=/tmp/native MORE="--native" tools/port/traces.sh cablecar-otter      traces with the browser's own sine
# for the two tests of crates/pxs-port that are not run by default (see tools/port/README.md).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
game="$1"; shift
out="${OUT:-$here/traces/$game}"
mkdir -p "$out"
if [ $# -eq 0 ]; then set -- $(cd "$here/scripts/$game" && ls *.json | sed 's/\.json$//'); fi
for name in "$@"; do
  rm -f "$out/$name".*.png
  # shellcheck disable=SC2086
  "$here/node.sh" original.mjs "$here/scripts/$game/$name.json" "$out" ${MORE:-}
done
