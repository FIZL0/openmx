#!/bin/bash
# T46: openmx's half of all 11 Glamis pairs, against T42's shots of the original (2026-12-10).
# Poses come from the accuracy harness's index (the --shot-pose column). Run from the worktree root:
#   bash journal/2026-12-10-T46-glamis-all-poses/shoot.sh OUT MODS
# MODS holds tracks/mxvatv_nat03. Writes OUT/NAME.openmx.png and OUT/NAME.pair.png
# (today's original left, openmx right, both 640x480).
D=$1
M=$2
I=/home/rycs/repos/openmx-mods/out/accuracy/nat03/index.md
O=/home/rycs/repos/openmx-mods/out/accuracy/nat03-2026-12-10
grep '^| ' "$I" | tail -n +2 | while IFS='|' read -r _ name pose _; do
  name=$(echo $name)
  pose=$(echo $pose | tr -d '`')
  DISPLAY=:0 timeout 300 target/release/openmx --mods "$M" --track mxvatv_nat03 --headless --no-sound \
    --frames 2 --size 640x480 --overlay none --graphics original --renderer gpu \
    --shot "$D/$name.openmx.png" --shot-pose "$pose" > "$D/$name.log" 2>&1 || echo "$name failed"
  magick \( "$O/$name.original.png" -resize 640x480! \) "$D/$name.openmx.png" +append "$D/$name.pair.png"
  echo "$name done"
done
