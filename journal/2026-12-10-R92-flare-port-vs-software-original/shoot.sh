#!/bin/bash
# R92: the port's half of the flare pairs. Run from the worktree root:
#   bash journal/2026-12-10-R92-flare-port-vs-software-original/shoot.sh OUT [EXTRA openmx args]
# Originals (software renderer, 2026-12-10) are in ~/repos/openmx-mods/out/accuracy/nat03-r92-sw.
D=$1; shift
O=/home/rycs/repos/openmx-mods/out/accuracy/nat03-r92-sw
M=${M:-/home/rycs/repos/openmx-mods/out/mods}
while read -r name pose; do
  DISPLAY=:0 timeout 300 target/release/openmx --mods "$M" --track mxvatv_nat03 --headless --no-sound \
    --frames 2 --size 640x480 --overlay none --graphics original --renderer gpu "$@" \
    --shot "$D/$name.openmx.png" --shot-pose "$pose" > "$D/$name.log" 2>&1 || echo "$name failed"
  magick \( "$O/$name.original.png" -resize 640x480! \) "$D/$name.openmx.png" +append "$D/$name.pair.png"
  echo "$name done"
done <<'POSES'
start 2884.3198,490.81,2729.14,-126.40877,-12,85
live 2883.5154,487.09488,2728.043,-125.325325,-9.534143,85
sun-edge 2884.3198,490.81,2729.14,-150,-12,85
sun-low 2884.3198,490.81,2729.14,-126.40877,-2,85
POSES
