#!/bin/bash
# T35: openmx's half of the Glamis pairs, from the poses openmx-mods' accuracy harness shot the
# original at (out/accuracy/nat03, 2026-10-22). Run from the worktree root:
#   bash journal/2026-12-10-T35-glamis-side-by-side/shoot.sh OUT MODS
# MODS holds tracks/mxvatv_nat03 (import-mxvatv --map nat03). Writes OUT/NAME.openmx.png and
# OUT/NAME.pair.png (original left, openmx right).
D=$1
M=$2
O=/home/rycs/repos/openmx-mods/out/accuracy/nat03
grep '^| ' "$O/index.md" | tail -n +2 | while IFS='|' read -r _ name pose _; do
  name=$(echo $name)
  pose=$(echo $pose | tr -d '`')
  DISPLAY=:0 timeout 300 target/release/openmx --mods "$M" --track mxvatv_nat03 --headless --no-sound \
    --frames 2 --size 640x480 --overlay none --graphics original --renderer gpu \
    --shot "$D/$name.openmx.png" --shot-pose "$pose" > "$D/$name.log" 2>&1 || echo "$name failed"
  magick \( "$O/$name.original.png" -resize 640x480! \) "$D/$name.openmx.png" +append "$D/$name.pair.png"
  echo "$name done"
done
