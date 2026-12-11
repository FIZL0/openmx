#!/bin/bash
# T56: the port's centre-e on Glamis (nat03) with each plant setting, to look for solid plant edges.
# Run from the worktree root: bash journal/2026-12-11-T56-glamis-solid-plant-edges/shoot.sh OUT
# Writes OUT/NAME.png and OUT/NAME.log per variant. Same flags as T46/T51's shoot.sh.
D=$1
M=/home/rycs/repos/openmx-mods/out/mods
P=2880,459.7345,2880,-90,-8,85
mkdir -p "$D"
shot() {
  name=$1
  shift
  DISPLAY=:0 timeout 600 target/release/openmx --mods "$M" --track mxvatv_nat03 --headless --no-sound \
    --frames 2 --size 640x480 --overlay none --graphics original "$@" \
    --shot "$D/$name.png" --shot-pose "$P" > "$D/$name.log" 2>&1 && echo "$name done" || echo "$name failed"
}
shot gpu-default --renderer gpu
shot gpu-orig --renderer gpu --plants original --foliage original
shot gpu-orig-nofilter --renderer gpu --plants original --foliage original --texture-filtering off --textures original
shot sw-default --renderer software
shot sw-orig --renderer software --plants original --foliage original
