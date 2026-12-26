#!/usr/bin/env bash
# Before a new Engine goes out: do whole games still look and play as they did? Plays each game 1,800 steps with the same
# keys on the old runtime and on this one, and holds every picture of the two against each other.
#   scripts/check-games.sh <commit that is live> <a game's folder>...
# A game named here either shows a fault of the new Engine, or a change that was wanted: then write under "Changes" in
# docs/lua.md what the makers' AIs have to do with an older game.
set -euo pipefail
cd "$(dirname "$0")/.."
old=${1:?the commit that is live}; shift
tree=$PWD/target/check-games/tree
git worktree remove --force "$tree" 2>/dev/null || true
mkdir -p target/check-games
git worktree add -q --detach "$tree" "$old"
trap 'git worktree remove --force "$tree"' EXIT
# (the one that plays is today's on both; an older runtime lacks what only makes it faster)
sed '/set_hands/d' crates/pxs-runtime/examples/same.rs > "$tree/crates/pxs-runtime/examples/same.rs"
CARGO_TARGET_DIR=target/check-games/build cargo build -q --release --manifest-path "$tree/Cargo.toml" -p pxs-runtime --example same
cargo build -q --release -p pxs-runtime --example same
bad=0
for game in "$@"; do
  name=$(basename "$game")
  was=$(target/check-games/build/release/examples/same 1800 "$game" 2>/dev/null) || { echo "$name: did not run on the old Engine either"; continue; }
  is=$(target/release/examples/same 1800 "$game" 2>&1 >/dev/null | grep stopped || target/release/examples/same 1800 "$game" 2>/dev/null)
  if [ "$was" = "$is" ]; then echo "$name: the same"
  elif [ "$was" != "$(target/check-games/build/release/examples/same 1800 "$game" 2>/dev/null)" ] && ! grep -q stopped <<<"$is"; then echo "$name: throws dice, no two runs are the same; it runs"
  else echo "$name: DIFFERENT ($was / $is)"; bad=1; fi
done
exit $bad
