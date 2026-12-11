#!/bin/bash
# T62: the port's half of a flare pair, R92's shoot.sh for any track. Run from the worktree root:
#   bash journal/2026-12-11-T62-flare-gain-check/shoot.sh OUT TRACK < POSES   (lines: name x,y,z,yaw,pitch,fov)
#   M=<mods folder with NumberOfSunFlares=0 in the toy> ... for the "without" half.
D=$1; T=$2; shift 2
M=${M:-/home/rycs/repos/openmx-mods/out/mods}
mkdir -p "$D"
while read -r name pose; do
  timeout 300 target/release/openmx --mods "$M" --track "$T" --headless --no-sound \
    --frames 2 --size 640x480 --overlay none --graphics original --renderer gpu "$@" \
    --shot "$D/$name.openmx.png" --shot-pose "$pose" > "$D/$name.log" 2>&1 || echo "$name failed"
  echo "$name done"
done
