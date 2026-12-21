# T66: SX04, the port shot again today

Result: done. Today's port shots match today's original on SX04 at the 14 ft detail map repeat, on both renderers. The detail map scores are T60's to the third decimal, so the port's detail map has not changed. The old 0.25x (56 ft) rule scores about 0 everywhere.

## What I did

- Built openmx in release from this worktree. Main is at `6cb34979d`, after V167 (0.30.0).
- Ran T51's `shoot.sh` (`journal/2026-12-10-T51-sx04-and-software-renderer`) for `sx04` with `--renderer gpu` and with `--renderer software`.
  - ORIG is `sx04-2026-12-11`, today's original from T60.
  - Mods are `~/repos/openmx-mods/out/mods`, the 10-29 import.
- All 11 poses shot on the first try on both renderers.
- The shots (and their pairs and logs) are kept in `~/repos/openmx-mods/out/accuracy/sx04-port-2026-12-11/gpu` and `/sw`. They are not in git (`out/` is ignored).
- They were written at 12:53 today by the binary built here, and `compare.sh` was given those folders, so no old shot was scored.
- Ran T51's `compare.sh` against today's original.

## Why reshoot

Since T51's shots on 12-10, these commits changed what the port draws:

- B147 changed the GPU ground shader. It turns each paint layer by the curve table's entry; the detail map is not a paint layer, so its scores were not expected to move, and they did not.
- B148, B149, B150, B153, B155, F118 and F119 changed crowd, plant and light drawing.

## GPU renderer

| pose | RMSE | no shift | best (shift) | old 0.25x rule |
|---|---|---|---|---|
| centre-n | 0.058 | 0.749 | 0.749 (0) | -0.006 |
| centre-e | 0.041 | 0.669 | 0.725 (1 px left) | -0.005 |
| centre-s | 0.065 | 0.924 | 0.924 (0) | 0.008 |
| centre-w | 0.050 | 0.821 | 0.863 (1 px left) | -0.053 |
| overview | 0.045 | 0.843 | 0.843 (0) | -0.007 |
| ridge | 0.050 | 0.865 | 0.868 (1 px left) | -0.011 |
| lm-crowd01_sx04 | 0.053 | 0.852 | 0.852 (0) | -0.003 |
| lm-thqsxgate | 0.078 | 0.801 | 0.801 (0) | -0.004 |
| lm-leaderlight1 | 0.034 | 0.600 | 0.600 (1 px left, 1 px up; ties no shift) | -0.001 |
| start | 0.049 | 0.800 | 0.800 (0) | -0.002 |
| live | 0.044 | 0.872 | 0.872 (0) | -0.013 |

## Software renderer

| pose | RMSE | best (1 px left, 1 px up) |
|---|---|---|
| centre-n | 0.074 | 0.544 |
| centre-e | 0.060 | 0.465 |
| centre-s | 0.085 | 0.826 |
| centre-w | 0.076 | 0.602 |
| overview | 0.077 | 0.583 |
| ridge | 0.068 | 0.802 |
| lm-crowd01_sx04 | 0.066 | 0.736 |
| lm-thqsxgate | 0.098 | 0.550 |
| start | 0.062 | 0.791 |
| live | 0.055 | 0.822 |
| lm-leaderlight1 | - | no ground drawn (known software ground reach, as T51) |

- Shifted 12 px or more: the mean is about 0 on every pose, on both renderers.
- The old 0.25x and 4x scales score about 0.

## Reading

- The detail map correlations equal T60's to 3 places on GPU (T60: centre-n 0.749, centre-s 0.924, ridge 0.868, start 0.800, live 0.872, the same as here) and on software (T60: centre-s 0.826, ridge 0.802, live 0.822). T60 used T51's port shots. Unchanged.
- The ground patches hold no crowd, plants or lights, which is why the whole-picture RMSE moved and the patch scores did not.
- Whole-picture RMSE on GPU dropped against T60. Examples: centre-e 0.064 to 0.041, centre-s 0.073 to 0.065, lm-thqsxgate 0.094 to 0.078. The cause is the crowd, plant and light fixes, not the ground.
- Software crowd in the stands is no longer blown-out white. B148 fixed it.
- The big screen above the stands is still blank white in the port, on both renderers. This is R95, still open.

## Pictures

- `sx04-today-original-vs-gpu.jpg`: centre-s on top, ridge below. Today's original on the left, the GPU port on the right.
- `sx04-centre-s-original-gpu-software.jpg`: centre-s. Original, GPU, then software.

## Not verified

- This task did not shoot the original again. The original used is T60's shots from earlier today.
- The port used the 10-29 mod import, as T42, T46 and T51. It was not re-imported.
- R95 (blank big screen) was not looked into.
