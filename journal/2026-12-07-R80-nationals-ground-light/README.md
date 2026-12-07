# R80: nationals' ground is darker than the original's

The port's nat01 ground is about half as bright as the original's. The original draws nationals' terrain pages unlit, like supercross (B94). Fix filed as B107.

Next: B107.

## What we measured

- Original: PCSX2 kit copy 2, `research/journal/2026-10-28-s133-hierarchy-toy-parts/boot.py nat01 1 2 40`. League 1 is nationals.
- Pose: `2566.479,141.459,2448.952,111.059,-18.339,85.000` (from research/b87/pose.py).
- Original shot: `bash research/b93/shoot.sh PID OUT.png`.
- Port shot: `target/release/openmx --track nat01 --race --racers 1 --headless --frames 12 --shot X.png --shot-frame 5 --shot-pose <pose> --size 960x720 --overlay none`.
- Patches: research/r80/measure.sh (new).
- Picture: original-port-unlit.jpg.

## Mean RGB per patch

| Patch | Original | Port today | Port with pages_unlit forced on |
|---|---|---|---|
| dirt_far | 47,41,32 | 24,21,20 | 48,42,33 |
| dirt_mid_l | 62,54,42 | 32,28,26 | 64,55,43 |
| dirt_mid_r | 51,44,34 | 26,23,21 | 53,45,35 |
| dirt_near_l | 57,49,37 | 29,25,22 | 58,50,37 |
| dirt_near_r | 50,43,32 | 25,22,19 | 50,43,33 |

- Today's gap is far over the 3 levels the task allows.
- The forced-unlit trial lands within 2 levels.
- The trial was a one-line local edit in crates/openmx/src/main/ride.rs (pages_unlit on for every non-world track). It was reverted afterwards. No product change.

## What failed

- `boot.py nat01 0 2` (the sx24 settings, supercross league) hangs at frame 1. League 1 is needed.
- `research/b93/shoot.sh` is not executable. Run it with bash.
- The monitor was off. A Hyprland headless output was added for the emulator and removed afterwards.

## Not verified

- Only nat01, one pose, flat dirt at the start line.
- Other nationals and slopes were not shot.
- No ambient-black poke on nat01. B94 did that on sx24. The match with the unlit trial is the evidence.
- Free-ride areas were not shot. B107 asks for one.
- Riders differ (colours, gate up in the port, dropped in the original). The patches avoid them.
