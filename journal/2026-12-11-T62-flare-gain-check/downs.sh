#!/bin/bash
# T62: press Down N times on the Free Ride track list, S seconds apart (T60's downs.sh with the gap as an
# argument: on the software renderer the previews load slower and 1.3 s drops presses).
#   bash downs.sh N S
K=/home/rycs/runs/openmx/s1/journal/2026-12-11-T60-sx04-original-reshot/k.sh
for i in $(seq 1 "$1"); do
  bash "$K" pad send "press down 80" >/dev/null 2>&1
  sleep "$2"
done
