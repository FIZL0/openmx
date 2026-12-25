#!/bin/bash
# T105: one pose on Vulkan and again on OpenGL ES, which is what a browser's WebGL2 is made from.
# usage, from the worktree root:
#   ./kit display bash journal/2026-12-25-T105-triage-by-hand-list/gl_look.sh MODS OUT NAME TRACK POSE [more openmx options]
M=$1
D=$2
name=$3
track=$4
pose=$5
shift 5
mkdir -p "$D"
for api in vulkan gl; do
  WGPU_BACKEND=$api timeout 600 target/release/openmx --mods "$M" --track "$track" --headless --no-sound \
    --frames 12 --shot-frame 10 --size 640x480 --overlay none --graphics original --renderer gpu \
    --shot "$D/$name-$api.png" --shot-pose "$pose" "$@" \
    < /dev/null > "$D/$name-$api.log" 2>&1 && echo "$name $api done" || echo "$name $api failed"
done
