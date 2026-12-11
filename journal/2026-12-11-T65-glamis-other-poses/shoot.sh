#!/bin/bash
# T65: B151's check at every Glamis (nat03) accuracy pose but centre-e: GPU with
# --plants original --foliage original, beside GPU default and software original.
# Poses are T42's (~/repos/openmx-mods/out/accuracy/nat03-2026-12-10/poses.txt), as yaw/pitch.
# Run from the worktree root: ./kit display bash journal/2026-12-11-T65-glamis-other-poses/shoot.sh OUT [extra flags...]
D=$1
shift
M=/home/rycs/repos/openmx-mods/out/mods
mkdir -p "$D"
shot() {
  local out=$1 pose=$2
  shift 2
  timeout 600 target/release/openmx --mods "$M" --track mxvatv_nat03 --headless --no-sound \
    --frames 2 --size 640x480 --overlay none --graphics original "$@" \
    --shot "$D/$out.png" --shot-pose "$pose" > "$D/$out.log" 2>&1 && echo "$out done" || echo "$out failed"
}
while read -r name pose; do
  shot "$name.gpu-orig" "$pose" --renderer gpu --plants original --foliage original "$@"
  shot "$name.gpu-default" "$pose" --renderer gpu "$@"
  shot "$name.sw-orig" "$pose" --renderer software --plants original --foliage original "$@"
done <<'POSES'
start 2884.3198,490.81,2729.14,-126.409,-12.000,85
centre-n 2880.0,459.7345,2880.0,-180.000,-8.000,85
centre-s 2880.0,459.7345,2880.0,0.000,-8.000,85
centre-w 2880.0,459.7345,2880.0,90.000,-8.000,85
overview 1728.0001,609.7345,1728.0001,45.000,-25.000,85
ridge 2880.0,507.53064,2700.0,0.000,-10.000,85
lm-bleacher_small 3073.2793,497.71732,2969.7817,65.084,-7.595,85
lm-bleacher_long 3234.627,419.6209,2403.515,143.341,-7.595,85
lm-billboard_fullbore_05 3237.8608,439.6666,3242.099,44.663,-7.595,85
live 2883.5154,487.09488,2728.043,-125.325,-9.534,85
POSES
