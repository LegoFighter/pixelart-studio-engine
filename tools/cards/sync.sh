#!/usr/bin/env bash
# Brings the cards of "New game" over from the site: one deck, kept there. The site's repository is not public; without
# it, change crates/pxs-editor/data/cards.json and the catalogs by hand.
#
#   tools/cards/sync.sh [-check] <checkout of pixelart.studio>
#
# The deck is internal/cards/deck.go of that repository, its translations are in internal/i18n/lang/*.json. Written are crates/pxs-editor/data/cards.json (the cards with their ids, mechanics and
# how) and the cards' words in those catalogs of the app whose language the site has them in. -check writes nothing
# and says what differs (exit 1).
set -euo pipefail
here="$(cd "$(dirname "$0")/../.." && pwd)"
check=0
if [ "${1:-}" = "-check" ]; then
  check=1
  shift
fi
site="${1:?name the checkout of pixelart.studio}"
if [ ! -f "$site/internal/cards/deck.go" ]; then
  echo "no deck at $site/internal/cards/deck.go: name the checkout that has it" >&2
  exit 2
fi
exec python3 -I "$here/tools/cards/sync.py" "$here" "$site" "$check"
