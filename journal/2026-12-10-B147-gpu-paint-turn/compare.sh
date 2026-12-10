#!/bin/bash
# B147: research/t34/compare.py on both T34 poses (shared context, context/t34/{early,late}).
# usage: journal/2026-12-10-B147-gpu-paint-turn/compare.sh PROBE.txt   (from the repo root)
probe=$1
for pose in early late; do
  d=$HOME/repos/openmx/context/t34/$pose
  j=$(ls "$d"/*.passes.json)
  echo "== $pose"
  python3 -I research/t34/compare.py "$d" "$j" "$probe"
done
