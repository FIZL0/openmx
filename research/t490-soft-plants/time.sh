#!/bin/bash
# T84: ms a frame of the software renderer at T56's centre-e pose on Glamis (nat03), the far
# bushes in view, for one openmx binary. Same pose and flags as
# journal/2026-12-11-T56-glamis-solid-plant-edges/shoot.sh's sw-default, plus --timings and more
# frames, so the session line averages a few hundred frames.
#
#   bash time.sh BINARY MODS OUT NAME [RUNS] [FRAMES]
#
# BINARY: the openmx to time (before B157 or after). MODS: the mods folder holding
# tracks/mxvatv_nat03. OUT: where NAME-N.log and NAME-N.png go. Prints each run's
# "session ms a frame: ... all X" line. Run it from a folder with the disc dump set up
# (kit.toml), as the openmx shell needs.
B=$1
M=$2
D=$3
NAME=$4
RUNS=${5:-3}
FRAMES=${6:-300}
P=2880,459.7345,2880,-90,-8,85
mkdir -p "$D"
for n in $(seq 1 "$RUNS"); do
  timeout 900 "$B" --mods "$M" --track mxvatv_nat03 --headless --no-sound \
    --frames "$FRAMES" --size 640x480 --overlay none --graphics original --renderer software \
    --timings --shot "$D/$NAME-$n.png" --shot-pose "$P" > "$D/$NAME-$n.log" 2>&1
  echo "$NAME run $n exit $?: $(grep '^session' "$D/$NAME-$n.log")"
done
