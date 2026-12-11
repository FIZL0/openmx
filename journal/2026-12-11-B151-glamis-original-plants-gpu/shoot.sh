#!/bin/bash
# B151: centre-e on Glamis (nat03) with --plants original --foliage original, GPU and software,
# beside the GPU default. Same pose and flags as T56's shoot.sh.
# Run from the worktree root: bash journal/2026-12-11-B151-glamis-original-plants-gpu/shoot.sh OUT [extra flags...]
D=$1
shift
M=/home/rycs/repos/openmx-mods/out/mods
P=2880,459.7345,2880,-90,-8,85
mkdir -p "$D"
shot() {
  name=$1
  shift
  timeout 600 target/release/openmx --mods "$M" --track mxvatv_nat03 --headless --no-sound \
    --frames 2 --size 640x480 --overlay none --graphics original "$@" \
    --shot "$D/$name.png" --shot-pose "$P" > "$D/$name.log" 2>&1 && echo "$name done" || echo "$name failed"
}
shot gpu-orig --renderer gpu --plants original --foliage original "$@"
shot gpu-default --renderer gpu "$@"
shot sw-orig --renderer software --plants original --foliage original "$@"
