#!/bin/bash
# R106: T104's shoot.sh without --plants original, so the players' default smooth plants are shot.
# Extra arguments go to the game: `--foliage original` is T104's shot, none is the players' default.
# usage, from the worktree root: ./kit display bash journal/2026-12-25-R106-glamis-smooth-plant-light/shoot.sh MODS OUT [ARGS...]
M=$1
D=$2
shift 2
mkdir -p "$D"
while read -r name pose; do
  timeout 600 target/release/openmx --mods "$M" --track mxvatv_nat03 --headless --no-sound \
    --frames 12 --shot-frame 10 --size 640x480 --overlay none --graphics original --renderer gpu \
    "$@" --shot "$D/$name.png" --shot-pose "$pose" \
    < /dev/null > "$D/$name.log" 2>&1 && echo "$name done" || echo "$name failed"
done <<'POSES'
start 2884.3198,490.81,2729.14,-126.409,-12.000,85
centre-s 2880.0,459.7345,2880.0,0.000,-8.000,85
centre-w 2880.0,459.7345,2880.0,90.000,-8.000,85
ridge 2880.0,507.53064,2700.0,0.000,-10.000,85
lm-bleacher_small 3073.2793,497.71732,2969.7817,65.084,-7.595,85
lm-bleacher_long 3234.627,419.6209,2403.515,143.341,-7.595,85
lm-billboard_fullbore_05 3237.8608,439.6666,3242.099,44.663,-7.595,85
POSES
