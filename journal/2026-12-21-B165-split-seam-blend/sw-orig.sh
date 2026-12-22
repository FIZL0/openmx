#!/bin/bash
# B165: B162's sw-orig shot (software, --plants original --foliage original). Run from the worktree
# root under ./kit display, with the split as more flags:
#   bash journal/2026-12-21-B165-split-seam-blend/sw-orig.sh OUT.png --players 2 [--split h]
O=$1
shift
M=/home/rycs/repos/openmx-mods/out/mods
P=2880,459.7345,2880,-90,-8,85
DISPLAY=:0 timeout 600 target/release/openmx --mods "$M" --track mxvatv_nat03 --headless --no-sound \
  --frames 2 --size 640x480 --overlay none --graphics original --renderer software --plants original --foliage original "$@" \
  --shot "$O" --shot-pose "$P" > "$O.log" 2>&1 && echo done || echo failed
