#!/usr/bin/env bash
# Writes every script of Cablecar Otter anew (tools/port/scripts/cablecar-otter/): the pilots' runs with their seeds,
# and the three written by hand (cablecar-otter.scripts.mjs). The same commands give the same files.
#   ORIGINALS=<checkout of the games> tools/port/games/cablecar-otter.sh
set -euo pipefail
port="$(cd "$(dirname "$0")/.." && pwd)"
out="$port/scripts/cablecar-otter"
mkdir -p "$out"
pilot() { "$port/node.sh" autopilot.mjs cablecar-otter "$@"; }
pilot --seed 11 --steps 4000 --until 'playing peak 2' --more 200 --name peak-1 --shots 0,60,150,218,330,450,550,634 --out "$out/peak-1.json"
pilot --seed 7 --steps 4000 --start '{"peak":2}' --until 'playing peak 3' --more 200 --name peak-2 --shots 0,200,420,600,763 --out "$out/peak-2.json"
pilot --seed 10 --steps 4000 --start '{"peak":3}' --until 'playing peak 4' --more 200 --name peak-3 --shots 0,250,500,700,901 --out "$out/peak-3.json"
pilot --seed 9 --steps 4000 --start '{"peak":4}' --until 'victory peak 4' --more 420 --name peak-4 --shots 0,300,600,800,964,1009 --out "$out/peak-4.json"
pilot --seed 19 --steps 7200 --name long --frames 60 --shots 2600,3163,5000,6240 --out "$out/long.json"
pilot --seed 16 --steps 560 --name cover --shots 240,360,400,520 --out "$out/cover.json"
"$port/node.sh" games/cablecar-otter.scripts.mjs "$out"
