# T51: SX04 (multiplier 16) and the software renderer, against the original

Result: done. The port's detail map matches the original on SX04 on both renderers. It also matches on Glamis on the software renderer, wherever that renderer draws ground. The old rule (56 ft repeat) does not match anywhere. The 14 ft repeat does.

Follow-up filed: B148 (the software renderer's crowd in the SX04 stands is blown-out white and speckled).

## What I did

- Built openmx in release from this worktree (main with B124, T35, T42 and T46).
- The original: the accuracy harness's 2026-10-22 shots of SX04, in `~/repos/openmx-mods/out/accuracy/sx04`. That is 11 poses, from its `index.md`.
  - SX04.scn has `DetailMapTilingMultiplier=16`. Its scene.txt says the scene and the game agree.
  - Not shot again. T42 showed October's Glamis shots equal today's (RMSE about 0.02, correlation 0.99), so October's are good enough.
  - Glamis's original is T42's shots from today (`out/accuracy/nat03-2026-12-10`).
- `shoot.sh` shot the port. Same flags as T46: 640x480, `--overlay none --graphics original`, `--mods ~/repos/openmx-mods/out/mods` (the 10-29 import). The renderer was `--renderer gpu` or `--renderer software`.
  - Shots: SX04 GPU (11 poses), SX04 software, Glamis software. Glamis GPU was T46's.
- `compare.sh` gives each pose a whole-picture RMSE. It then runs `align.py` on a patch of bare ground.
  - `align.py` is T35's copy, with an optional old-rule scale. SX04's old rule is 0.25x (56 ft against 14 ft). Its inverse, 4x, is also checked. Glamis keeps 1.78x.
- Checked that the software path really ran. Software and GPU port shots differ (RMSE 0.116 on SX04 centre-s).

## Numbers

### SX04, GPU

`align.py`: normalised correlation of the high-passed patches.

| pose | RMSE | patch x y w h | no shift | best (shift) | shifted 12 px or more (mean) | old rule (0.25x) |
|---|---|---|---|---|---|---|
| centre-n | 0.068 | 40 260 400 200 | 0.759 | 0.759 (0) | 0.009 | -0.006 |
| centre-e | 0.064 | 40 330 400 130 | 0.675 | 0.730 (1 px) | -0.022 | -0.005 |
| centre-s | 0.072 | 160 340 300 120 | 0.926 | 0.926 (0) | -0.051 | 0.008 |
| centre-w | 0.068 | 40 390 400 70 | 0.816 | 0.860 (1 px) | -0.031 | -0.052 |
| overview | 0.050 | 40 330 400 130 | 0.845 | 0.845 (0) | 0.016 | -0.007 |
| ridge | 0.059 | 40 350 400 110 | 0.872 | 0.874 (1 px) | -0.028 | -0.011 |
| lm-crowd01_sx04 | 0.059 | 40 280 400 180 | 0.859 | 0.859 (0) | 0.002 | -0.003 |
| lm-thqsxgate | 0.095 | 40 300 400 160 | 0.806 | 0.806 (0) | -0.007 | -0.004 |
| lm-leaderlight1 | 0.078 | 100 330 340 130 | 0.604 | 0.604 (0) | 0.005 | -0.001 |
| start | 0.054 | 20 340 200 120 | 0.808 | 0.808 (0) | -0.002 | -0.002 |
| live | 0.050 | 20 340 200 120 | 0.879 | 0.879 (0) | 0.001 | -0.012 |

- The 4x scale is about 0 on every pose too.
- Every pose matches best at 0 or 1 px. Shifted away, or at the old rule's scale, it drops to about 0.

### SX04, software

Same patches. The best shift is 1 px left and 1 px up on every pose.

| pose | RMSE | no shift | best (1 px left, 1 px up) | shifted (mean) | old rule (0.25x) |
|---|---|---|---|---|---|
| centre-n | 0.158 | 0.411 | 0.560 | 0.005 | 0.007 |
| centre-e | 0.160 | 0.177 | 0.474 | -0.010 | -0.014 |
| centre-s | 0.138 | 0.680 | 0.827 | -0.051 | -0.013 |
| centre-w | 0.180 | 0.362 | 0.610 | -0.021 | -0.036 |
| overview | 0.134 | 0.477 | 0.586 | 0.010 | 0.002 |
| ridge | 0.141 | 0.526 | 0.801 | -0.025 | -0.020 |
| lm-crowd01_sx04 | 0.123 | 0.541 | 0.747 | 0.001 | 0.007 |
| lm-thqsxgate | 0.175 | 0.407 | 0.555 | -0.007 | 0.009 |
| start | 0.127 | 0.556 | 0.802 | -0.002 | -0.002 |
| live | 0.123 | 0.599 | 0.831 | 0.000 | -0.013 |
| lm-leaderlight1 | 0.233 | no ground drawn | | | |

- The software renderer samples without texture filtering, so its ground is grainier. That lowers its peak. See `sx04-ground-3x-original-gpu-software.jpg`.
- The 1 px: against the original, the software shots are steadily 1 px off (left and up), on both tracks. The GPU shots are 0 to 1 px left. Port software against port GPU on SX04 gave best at 0 px for centre-s and start, and 1 px for ridge. So the two renderers differ by under a pixel, which is how each rounds pixel centres, not the detail map's phase (a phase error would move the pattern by a fraction of its 14 ft repeat, many pixels near the camera). Not filed.

### Glamis, software

T46's patches. Best shift is 1 px left and 1 px up unless the row says otherwise.

| pose | RMSE | no shift | best | shifted (mean) | old rule (1.78x) |
|---|---|---|---|---|---|
| centre-n | 0.058 | 0.717 | 0.791 | -0.056 | -0.005 |
| centre-e | 0.064 | 0.524 | 0.711 | -0.008 | -0.003 |
| centre-s | 0.073 | 0.464 | 0.665 | -0.003 | -0.007 |
| centre-w | 0.065 | 0.443 | 0.857 | -0.005 | 0.004 |
| ridge | 0.054 | 0.729 | 0.867 | -0.015 | 0.002 |
| lm-bleacher_small | 0.056 | 0.480 | 0.851 | -0.011 | -0.014 |
| start | 0.087 | 0.613 | 0.778 | -0.029 | -0.003 |
| live | 0.087 | 0.679 | 0.787 (1 px up only) | -0.007 | 0.002 |
| lm-bleacher_long | 0.097 | 0.260 | 0.280 | -0.010 | -0.004 |
| overview | 0.072 | no ground drawn | | | |
| lm-billboard_fullbore_05 | 0.131 | no ground drawn | | | |

- lm-bleacher_long is half no-ground, so its low numbers are that patch's problem, not the pattern's.
- overview and lm-billboard_fullbore_05 draw no ground in the software renderer, so they have no score. (billboard's correlation is -0.02.)

### Reading

- GPU, SX04: matches at 0 to 1 px on all 11 poses. Shifted, or at the old rule's scale, it drops to about 0. So the 14 ft repeat and its phase match.
- Software, SX04: the same pattern. Best is always 1 px left and up. Shifted or at the old scale, about 0.
- Software, Glamis: the same pattern on every pose it draws ground for.
- Poses with no ground in the software renderer: SX04 lm-leaderlight1, Glamis overview, lm-billboard_fullbore_05, and half of lm-bleacher_long. The software renderer draws ground only within about 396 ft of the rider (`ground.rs` REACH). `--shot-pose` moves only the camera. This is by design and known. It is not a detail map finding.

## Other differences seen (not the detail map)

- Software renderer, SX04: the crowd in the stands is drawn blown-out white and speckled (`sx04-centre-s-original-gpu-software.jpg`: original, GPU, software). The GPU draws them like the original. Filed as B148.
- GPU, SX04: the big screen above the stands is blank white in the port. In the original it shows a picture. Filed as R95. The stands' lights look brighter. Geometry, track and bales match.

## Pictures

- `sx04-ten-poses-original-vs-gpu.jpg`: 10 poses, original left, GPU port right.
- `sx04-centre-s-original-gpu-software.jpg`: centre-s, original, GPU, software.
- `glamis-centre-w-original-vs-software.jpg`: Glamis centre-w, original left, software port right.
- `sx04-ground-3x-original-gpu-software.jpg`: a 3x crop of the ground: original, GPU, software.

## Files in this folder

- `shoot.sh`: `TRACK RENDERER ORIG OUT MODS`. Shoots one track with one renderer at every pose in the harness's `index.md`, and pairs each shot with the original (original left).
- `compare.sh`: `TRACK ORIG SHOTS WORK`. Whole-picture RMSE and `align.py` per pose.
- `align.py`: T35's patch alignment, with the optional old-rule scale.
- The four jpgs above.

## Not verified

- SX04's original was not shot again. October's shots were used, as T42 showed they hold.
- The port was shot from the 10-29 import, as in T42 and T46.
- The software renderer was not checked on poses beyond its ground reach. None are drawn there, by design.
- The 1 px software shift is not filed: the port's two renderers differ by under a pixel, see above.
- The SX04 original from October was not compared with a today's shot of SX04 itself, only by way of Glamis (T42).
