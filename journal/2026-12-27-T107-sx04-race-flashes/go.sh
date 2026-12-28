#!/bin/bash
# T107: press each named button in turn (2.5 s apart), then save a small picture.  bash go.sh OUT.png cross down ...
# `kit shot` can copy a half-written file, so the picture is taken from the copy's own snaps folder.
K=$(dirname "$0")/k.sh; O=$1; shift
SN=/home/rycs/repos/ps2-decomp-kit-slots/pcsx2/s9/PCSX2/snaps
for b in "$@"; do bash "$K" pad send "press $b 100" >/dev/null 2>&1; sleep "${GAP:-2.5}"; done
bash "$K" shot "$O.full.png" >/dev/null 2>&1 || { sleep 1; bash "$K" shot "$O.full.png" >/dev/null 2>&1; }
sleep 1.5
F=$(ls -t "$SN"/*.png | head -1)
magick "$F" -resize 640x480 "$O"
