#!/bin/bash
# T60: press Down N times on the Free Ride track list, 1.3 s apart (presses drop while a preview loads).
#   bash downs.sh N
K=$(dirname "$0")/k.sh
for i in $(seq 1 "$1"); do
  bash "$K" pad send "press down 80" >/dev/null 2>&1
  sleep 1.3
done
