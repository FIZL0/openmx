#!/bin/bash
# B137: the free09 road shot, on the road's centre line facing up it, at 1600x720 (render scale 1).
# usage: research/b137/shot.sh <out.png> [size]   (from the repo root, after a release build)
DISPLAY=${DISPLAY:-:0} timeout 300 ./target/release/openmx --headless --track free09 \
  --mods "${MODS:-$HOME/repos/openmx/mods}" --size "${2:-1600x720}" --trace-at 4462,4060,352 \
  --frames 40 --shot "$1" 2>&1 | grep -i "render scale\|panic\|error:"
