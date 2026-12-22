#!/bin/sh
# T77: the draw rows of other Glamis textures in both T77 dumps (the side-find table in README.md).
# Run from the worktree: sh journal/2026-12-22-T77-bellstretch-test-row/sidefinds.sh > journal/2026-12-22-T77-bellstretch-test-row/sidefinds.out.txt
TEX=/home/rycs/repos/openmx-mods/out/mods/tracks/mxvatv_nat03/Tex
for dump in glamis-bell-billboard glamis-bellstretch; do
  for tex in BellBanner BellNat BaleBell Nat03eco; do
    echo "== $dump $tex"
    python3 -I journal/2026-12-22-T77-bellstretch-test-row/run_plants.py "/home/rycs/repos/openmx/context/mxvatv-ps2/t77/$dump.gs*" "$TEX/$tex.pst" | sed -n '1p;/every draw/,/plant vertex/p'
  done
done
