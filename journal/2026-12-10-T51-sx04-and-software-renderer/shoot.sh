#!/bin/bash
# T51: openmx's half of the pairs for one track and one renderer, against the accuracy harness's
# shots of the original. Run from the worktree root:
#   bash journal/2026-12-10-T51-sx04-and-software-renderer/shoot.sh TRACK RENDERER ORIG OUT MODS
# TRACK is sx04 or nat03; RENDERER gpu or software; ORIG the folder of NAME.original.png (Glamis:
# T42's nat03-2026-12-10, shot at the same poses); the poses come from the --shot-pose column of
# the harness's out/accuracy/TRACK/index.md; MODS holds tracks/mxvatv_TRACK. A failed shot says
# "NAME failed" and its pair is not made.
# Writes OUT/NAME.openmx.png and OUT/NAME.pair.png (original left, openmx right, both 640x480).
T=$1
R=$2
O=$3
D=$4
M=$5
I=/home/rycs/repos/openmx-mods/out/accuracy/$T/index.md
mkdir -p "$D"
grep '^| ' "$I" | tail -n +2 | while IFS='|' read -r _ name pose _; do
  name=$(echo $name)
  pose=$(echo $pose | tr -d '`')
  DISPLAY=:0 timeout 600 target/release/openmx --mods "$M" --track "mxvatv_$T" --headless --no-sound \
    --frames 2 --size 640x480 --overlay none --graphics original --renderer "$R" \
    --shot "$D/$name.openmx.png" --shot-pose "$pose" > "$D/$name.log" 2>&1 || { echo "$name failed"; continue; }
  magick \( "$O/$name.original.png" -resize 640x480! \) "$D/$name.openmx.png" +append "$D/$name.pair.png"
  echo "$name done"
done
