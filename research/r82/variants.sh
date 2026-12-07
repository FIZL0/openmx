#!/bin/bash
# R82: shoot the port with one of B101's / B101a's fixes switched off at a time, and measure each.
# Needs a release build with the temporary switches in switches.patch applied (never committed as code).
#
# usage (from the repo root): bash research/r82/variants.sh OUTDIR
out="$1"
# the research/b87/pose.py pose on sx24's start line, as B93 recorded it
pose=214.013,96.459,162.244,69.879,-18.339,85.000
for v in NONE R82_NOFOG R82_REPAINT R82_NODEPTH R82_NODISC; do
  env "$v=1" timeout 600 target/release/openmx --track sx24 --race --racers 1 --headless --frames 12 \
    --shot "$out/$v.png" --shot-frame 5 --shot-pose "$pose" --size 960x720 --overlay none >"$out/$v.log" 2>&1
  echo "== $v"
  bash research/b93/measure.sh "$out/$v.png" | grep -E '^(crowd_up_c|up_y|rows)'
done
