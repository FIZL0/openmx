# T61: the original's paint on the other free-ride maps (free06, 07, 10, 11), after B123/B147

Result: on all four maps, every paint pass the original drew lines up with the port's turn at 0.00 ft (on free10, 0.00 ft between passes, beside a 0.67 ft error all passes share from the measuring points; see the table). This holds on the software path and on the disc-map shader (`splat_passes_wgsl`) that a world draws them with. The old exact turn (before B123/B147) is off by 3.22 to 4.51 ft at worst on the same frames, so the check tells the two apart.

## Answer

- All four maps match the original at 0.00 ft, both paths.
- The old exact turn was off by 3.22 to 4.51 ft at worst on the same frames.
- Free09 was checked in T34. T52 skipped the others, because the original's frames existed only for free09. This task fills that gap.
- free10's absolute figure carries a 0.67 ft point error. Its spread is the turn's part alone, and it matches.

## What was done

- New `research/t61/pose.py`.
  - Boots the original (MX Unleashed, PCSX2 kit copy 3) straight into each map.
  - Uses S133/R52's scripted boot pokes. No parked machine, no pad.
  - Rides 300 frames standing at the spawn, pauses, saves slot 44.
  - Takes a single-frame GS dump, then stops the copy.
  - Command: `KIT_PCSX2=3 ./kit pcsx2 with -- python3 -B research/t61/pose.py OUT Free06`. One map per run.
  - Output goes to `~/repos/openmx/context/t61/<Map>/` in the shared context. Not in git.
- Per map: `research/r87/extract.py`, then `research/b117/passes.py`, then the compare.
- New `research/t61/probe.rs`.
  - Prints each map's passes (free06, 07, 09, 10, 11) as the port holds them on disc.
  - Shows scale, Angle, the software turn (`Pass::turn`) and the disc-map shader's turn (read from the generated WGSL of `splat_passes_wgsl`).
  - Runs as a scratch unit test of the GPU module. Instructions are in its header. The scratch copy was removed after.
  - Output: `probe.txt` in this folder, one `PASSES <map> [...]` line a map. `compare.py` picks the line of the map its DIR is named after.
- New `research/t61/compare.py`.
  - T34's `compare.py`, made to work on any map.
  - If the camera's stored strip corners (+0x7d8) are all zero, as on free10, it measures at the strip's own four points. The points go back on the ground through the paint camera. `--own` forces this mode.
  - Prints the "spread between passes". A point that sits a little off moves every pass by the same feet. A wrong turn moves each pass by its own amount. So the spread is the turn's part alone.
- New `research/t61/exact.py`.
  - Rewrites a probe file with the exact sin/cos of Angle in the "gpu" column. This is the port before B147, used as the control.
  - Output: `compare-<map>-exact.txt`.
- Checked the installed world's tiles (`~/repos/openmx/mods/tracks/world_mxu_free/tiles/mxu_freeNN/tracks/freeNN/terrainscreenspacemesh.psm`). They hold the same UScale, VScale and Angle as the disc maps the probe read.

## Table: worst error, in feet

Now / old exact turn.

- free06: 7 passes. 0.00 / 3.38 (stored corners).
- free07: 6 passes. 0.00 / 4.51.
- free10: 6 passes. Own points: 0.67 for every pass alike. Spread between passes: 0.00 / 1.48 spread, 3.30 worst.
- free11: 8 passes. 0.00 / 3.22.

Spread between passes:

- Old exact turn: free06 1.31, free07 1.74, free10 1.48, free11 1.51.
- Now: 0.00 on all four.

Software and disc-map shader turns are equal on every pass of every map. See the probe files.

## Tried and failed

- Several maps in one `pose.py` run. The second `./kit pcsx2 start` found the stopped copy "already running" (same pid), and the run died with no PINE. Waiting for `/proc/<pid>` to go did not help. The process probably lingers as a child of the script. One map per run works.
- T34's `compare.py` read free10 at the stored corners. They were all zero, so the output was nonsense (thousands of feet). This is why the own-points mode exists.

## Not verified

- Not every pass is in each dump.
  - free06 lacks its first pass (scale 0.025, Angle 30).
  - free07 lacks its last pass (scale 0.025, Angle 45).
  - Not looked into. T34's late free09 dump also held fewer strips than passes.
  - The turn depends on Angle alone, and other passes of the same map at the same Angle (30 on free06, 45 on free07) were measured at 0.00 ft. So the two missing passes are covered for the turn, not measured.
- One pose per map: at the spawn, standing still.
- free10 is measured at the strip's own points, not the stored corners. Its absolute figure carries a shared 0.67 ft point error. The spread is the turn's figure.
- No picture of the port's world frame against the original on these maps.
  - The check compares texture mapping numbers from GS dumps. A turn error moves those numbers.
  - The software renderer draws world disc maps without paint (R96). A GPU picture per map would add nothing the numbers lack.
- The probe reads the paint from the disc's map files, not from the world's installed copies. Their psm values were compared and match.

## Where the dumps are

- `~/repos/openmx/context/t61/<Map>/` in the shared context: `state.p2s`, `dump.gs.zst`, and the extracted `eeMemory.bin` and related files.
- This folder: `probe.txt` and `compare-<map>.txt` / `compare-<map>-exact.txt`.
