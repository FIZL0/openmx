# T46: Glamis, all 11 poses paired with the port

Result: done. The port's ground pattern (the detail map) lines up with today's original on all 11 poses, not just centre-s and centre-w.

## What I did

- Built openmx in release from this worktree (main with B124, T35 and T42).
- `shoot.sh` shot the port at all 11 poses of the accuracy harness's `out/accuracy/nat03/index.md`.
  - The way T35 did it: GPU renderer, 640x480, `--overlay none --graphics original`, `--mods ~/repos/openmx-mods/out/mods` (the 10-29 import of nat03, as in T42).
  - Each pair puts T42's original from today (`out/accuracy/nat03-2026-12-10`) on the left.
- `compare.sh` gives each pose a whole-picture RMSE and runs T35's `align.py` on a patch of bare ground.
  - The patch is clear of the HUD, the plants and the rider, and at least 12 px from every edge.
  - A first run put four patches flush with the bottom edge; `align.py` crashed when it shifted them out of the picture. Shrunk by 10 px, fine.
- Picture: `nine-poses-original-vs-port.jpg`, the 9 poses not paired before (original left, port right).

## Numbers

align.py: normalised correlation of the high-passed patches. "Old rule" is the port's patch scaled 1.78x, the pattern the bug before B124 drew.

| pose | RMSE | patch x y w h | no shift | best (shift) | shifted 12 px or more (mean) | old rule (1.78x) |
|---|---|---|---|---|---|---|
| centre-n | 0.056 | 170 260 290 200 | 0.820 | 0.829 (1 px) | -0.062 | -0.003 |
| centre-e | 0.058 | 170 300 220 130 | 0.747 | 0.764 (1 px) | -0.009 | -0.003 |
| centre-s | 0.069 | 160 150 320 140 | 0.818 | 0.866 (1 px) | -0.012 | 0.002 |
| centre-w | 0.062 | 160 150 320 140 | 0.842 | 0.938 (1 px) | -0.006 | 0.007 |
| overview | 0.039 | 170 300 190 70 | 0.658 | 0.667 (1 px) | 0.005 | 0.026 |
| ridge | 0.051 | 170 360 290 100 | 0.896 | 0.896 (0) | -0.023 | 0.011 |
| lm-bleacher_small | 0.050 | 170 320 290 140 | 0.832 | 0.907 (1 px) | -0.014 | -0.016 |
| lm-bleacher_long | 0.051 | 170 310 290 150 | 0.908 | 0.908 (0) | -0.041 | 0.017 |
| lm-billboard_fullbore_05 | 0.062 | 170 330 290 130 | 0.804 | 0.855 (1 px) | -0.014 | 0.005 |
| start | 0.084 | 20 240 180 70 | 0.895 | 0.895 (0) | -0.051 | 0.002 |
| live | 0.085 | 20 240 180 70 | 0.848 | 0.851 (1 px) | -0.010 | 0.042 |

- Every pose matches best at 0 or 1 px. Shifted away, or at the old rule's density, it drops to about 0. So the repeat (48 ft) and its phase match everywhere.
- centre-s and centre-w give T42's numbers again.
- overview is the lowest: far ground under thick fog, so little fine pattern is left. It still has no match anywhere but 0 to 1 px.
- start and live: the patch sits above the compass, left of the rider. Their RMSE is the highest because the rider is not posed (another spot, another outfit), as in T35.

## Other differences seen (not the detail map)

Filed as R91:

- start and live: the port draws a bright sun flare in the sky. The original shows none, either in October's shots or today's. So it is not just a different moment, as T35 guessed.
- Plants are brighter and have speckled, dithered edges in the port. The original's are darker and solid. centre-e, ridge and lm-billboard_fullbore_05 show it best.
- Geometry, objects, banners and the horizon match on every pose.

## Not verified

- The port was shot from the 10-29 import of nat03, not a fresh import, as in T42. Its multiplier is what matters, and centre-s and centre-w give T35's fresh-import numbers.
- Multiplier 16 (SX04) and the CPU renderer: still not compared, as in T35 and T42. This task was only about Glamis's other poses.
