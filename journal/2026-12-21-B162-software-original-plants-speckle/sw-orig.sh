#!/bin/bash
# B162: T56's sw-orig shot alone (software, --plants original --foliage original), same flags as
# journal/2026-12-11-T56-glamis-solid-plant-edges/shoot.sh. Run from the worktree root under ./kit display:
#   bash journal/2026-12-21-B162-software-original-plants-speckle/sw-orig.sh OUT.png [more flags]
O=$1
shift
M=/home/rycs/repos/openmx-mods/out/mods
P=2880,459.7345,2880,-90,-8,85
DISPLAY=:0 timeout 600 target/release/openmx --mods "$M" --track mxvatv_nat03 --headless --no-sound \
  --frames 2 --size 640x480 --overlay none --graphics original --renderer software --plants original --foliage original "$@" \
  --shot "$O" --shot-pose "$P" > "$O.log" 2>&1 && echo done || echo failed
