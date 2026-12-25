#!/usr/bin/env bash
# Runs a tool of this folder under Node 22 with the hooks that let an original load without a page:
#   ORIGINALS=<checkout of the games> tools/port/node.sh original.mjs <script.json> <out folder>
#   ORIGINALS=<checkout of the games> tools/port/node.sh autopilot.mjs cablecar-otter --seed 3 --steps 4000
# The checkout is only read. No package and no network are needed.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
: "${ORIGINALS:?ORIGINALS is not set: the checkout of the games}"
tool="$1"; shift
exec node --experimental-transform-types --no-warnings --import "$here/register.mjs" "$here/$tool" "$@"
