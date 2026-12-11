# T60: SX04, the original shot again in PCSX2 today

Result: done. Today's shots match October's on all 11 poses. T51's verdict stands against today's original: the port's 14 ft detail map repeat and phase match the original on SX04. The old 56 ft rule does not.

## What I did

- Booted MX vs. ATV Unleashed in kit copy 9 (PCSX2 v2.9.192), with `WAYLAND_DISPLAY=wayland-1`. Ran it with `k.sh` in this folder (T42's setup).
- Loaded state slot 5: T42's unlocked Free Ride track list, cursor on St. Paul FMX.
- `downs.sh 47` pressed Down 47 times, 1.3 s apart. The cursor landed on San Diego (UI place 48) on the first try. No presses were dropped.
- Pressed Cross, then Cross again (Start Event). Waited 40 s for the load.
- `kit pine save 8`, then `kit state ram 8`, then `accuracy pose`. The ride camera's viewport was at `0xebb370` this time (October: `0x1039b90`).
- Shot all 11 poses with `accuracy shoot --viewport 0xebb370`, using `poses.txt` copied from `out/accuracy/sx04`. All 11 shots worked on the first try.
  - Output: `~/repos/openmx-mods/out/accuracy/sx04-2026-12-11/` (not in git; `out/` is ignored).
  - Each shot is 593x445 (the window's size). October's are 1284x963. Both are compared at 640x480.
- Stopped the copy afterwards.

## Snags

- None new. T42's slot 5 state and its workaround worked as written.
- `kit shot` did not fail this time.

## Today against October

`october.sh OUT` resizes October's shots to 640x480 and names them `NAME.openmx.png`. That lets T51's `compare.sh` score today's shots against them.

| pose | RMSE | correlation, no shift (best) | shifted 12 px or more (mean) |
|---|---|---|---|
| centre-n | 0.004 | 0.919 | 0.009 |
| centre-e | 0.006 | 0.925 | -0.021 |
| centre-s | 0.007 | 0.989 | -0.059 |
| centre-w | 0.008 | 0.959 | -0.028 |
| overview | 0.005 | 0.993 | 0.016 |
| ridge | 0.007 | 0.994 | -0.032 |
| lm-crowd01_sx04 | 0.008 | 0.973 | 0.004 |
| lm-thqsxgate | 0.013 | 0.966 | -0.005 |
| lm-leaderlight1 | 0.007 | 0.970 | 0.000 |
| start | 0.006 | 0.954 | -0.004 |
| live | 0.006 | 0.942 | 0.003 |

- The best shift is 0 px on every pose.
- These are closer than Glamis in T42 (RMSE about 0.02).
- Picture: `sx04-october-vs-today.jpg` in this folder. centre-s is on top and ridge below. October is on the left, today on the right.

## Today's original against the port

Compared with T51's port shots from 2026-12-10. Those were taken from main with B124, T35, T42 and T46, using the 10-29 import of the mod.

GPU renderer:

| pose | RMSE | no shift | best (shift) | old 0.25x rule |
|---|---|---|---|---|
| centre-n | 0.068 | 0.749 | 0.749 (0) | -0.006 |
| centre-e | 0.064 | 0.669 | 0.725 (1 px) | -0.005 |
| centre-s | 0.073 | 0.924 | 0.924 (0) | 0.008 |
| centre-w | 0.068 | 0.821 | 0.863 (1 px) | -0.053 |
| overview | 0.050 | 0.843 | 0.843 (0) | -0.007 |
| ridge | 0.058 | 0.865 | 0.868 (1 px) | -0.011 |
| lm-crowd01_sx04 | 0.059 | 0.852 | 0.852 (0) | -0.003 |
| lm-thqsxgate | 0.094 | 0.801 | 0.801 (0) | -0.004 |
| lm-leaderlight1 | 0.077 | 0.600 | 0.600 (1 px left, 1 px up; ties no shift to 3 places) | -0.001 |
| start | 0.054 | 0.800 | 0.800 (0) | -0.002 |
| live | 0.050 | 0.872 | 0.872 (0) | -0.013 |

Software renderer (best shift is always 1 px left, 1 px up):

| pose | best |
|---|---|
| centre-n | 0.544 |
| centre-e | 0.465 |
| centre-s | 0.826 |
| centre-w | 0.602 |
| overview | 0.583 |
| ridge | 0.802 |
| lm-crowd01_sx04 | 0.736 |
| lm-thqsxgate | 0.550 |
| start | 0.791 |
| live | 0.822 |
| lm-leaderlight1 | no ground drawn |

- The software renderer draws no ground on lm-leaderlight1. This is the known software ground reach, as in T51.
- The old 0.25x rule scores about 0 on every pose.
- These are T51's numbers within about 0.01. One example: start on GPU was 0.808 in T51 and is 0.800 now.

## Not verified

- The port was not shot again today. Today's original was compared with T51's port shots from 2026-12-10.
- No commit on main since T51's shots touches the files that read `DetailMapTilingMultiplier` (git log), so the port's detail map is taken to be unchanged. Its pictures were not shot again to prove it.
- The "live" pose is a fixed pose from `poses.txt`. It is not the game's own live camera today.
- B148 (software crowd white) and R95 (blank big screen) were not looked at again.
