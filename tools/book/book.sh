#!/usr/bin/env bash
# Cuts the art.ts of one or more pixel games into examples and photographs each from the original:
#   ORIGINALS=<checkout of the games> tools/book/book.sh <slug> [<slug> ...] [-- --scaffold --seconds 40]
# Needs Node 22. Writes crates/pxs-book/book/<slug>/ (pictures, arguments, contents) and tools/book/cuts/<slug>/ (the
# source cut for porting, not kept in the repository); see tools/book/README.md.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
: "${ORIGINALS:?ORIGINALS is not set: the checkout of the games}"
slugs=(); extra=()
for a in "$@"; do
  if [ "$a" = "--" ]; then shift; extra=("$@"); break; fi
  slugs+=("$a"); shift
done
for s in "${slugs[@]}"; do
  node --experimental-transform-types --no-warnings --import "$here/register.mjs" "$here/book.mjs" "$s" "${extra[@]}"
done
