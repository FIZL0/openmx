#!/bin/bash
# R82: research/b93/measure.sh over the kept B93 shots (original and the older port states) and a new
# port shot, then the vertical offset of each port shot against the original. Prints numbers only.
# Works on copies in OUTDIR, so nothing is written beside the shared shots.
#
# usage (from the repo root): bash research/r82/compare.sh OUTDIR NEW_PORT_SHOT.png
out="$1"
new="$2"
for f in "$HOME"/repos/openmx/context/shots/b93/*.png; do
  n=$(basename "$f" .png)
  case "$n" in
    original | port-b93 | port-b94.blend) magick "$f" "$out/$n.png" ;;
  esac
done
cp "$new" "$out/port-now.png"
for n in original port-b94.blend port-b93 port-now; do
  echo "== $n"
  bash research/b93/measure.sh "$out/$n.png"
done
python3 -B research/r82/shift.py "$out"
