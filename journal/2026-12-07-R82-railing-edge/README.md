# R82: sx24 upper railing edge sharper than the original's

Result: not framing. Texture filtering and mip level, plus missing fog. Already fixed on main by B101 and B101a. No code change. No task filed.

## Answer

- The edge sharpness came from what the texture drew, not from the camera.
- Same camera pose in every shot. The edge's offset moved from 1.1 rows to 0.2 rows with only texture and fog changes.
- The two big causes, both fixed by B101: missing fog, and blended cut-outs filtered unlike the PS2 (texture filtering).
- Mip level is the small one, fixed by B101a: level picked by depth, and the disc's own mip levels.
- The edge is now no sharper than the original's.
- Context: `journal/2026-12-06-B101a-seat-edge-mips/`.

## Examples in R82 were not single rows

- "Rows y=64 and 68" are the 140x12 `crowd_up_c` patch moved to start at those rows.
- They are not single rows.

## Numbers

Red sd. Original, then B93b state, then after B101, then current main.
The kept shot files, in that order: `original`, `port-b94.blend`, `port-b93`, and a new shot.
`port-b93` is named for task B93, which re-shot it after B101 landed.

- `crowd_up_c` (y=60): 10, 17, 12, 10
- Patch at y=64: 19, 27, 21, 19
- Patch at y=68: 21, 25, 21, 20
- Patches at y=52 / y=56 (pure crowd): 6/6, 6/6, 5/5, 5/5
- Single rows 68, 69, 70, 71:
  - Original: 10, 12, 12, 12
  - B93b: 15, 17, 21, 24
  - After B101: 11, 12, 14, 17
  - Current: 11, 12, 12, 12

Single rows 60-72, original against current:

- Original: 6, 6, 5, 4, 4, 5, 5, 7, 10, 12, 12, 12, 17
- Current: 5, 4, 4, 3, 4, 4, 5, 8, 11, 12, 12, 12, 14

## One fix switched off at a time

Current code, patch sd at y=60 / 64 / 68 (original 10 / 19 / 21):

- All fixes on: 10 / 19 / 20
- No fog: 14 / 23 / 23
- Old cut-out filtering: 13 / 22 / 22
- No depth-picked mip level: 11 / 20 / 21
- No disc mip levels: 11 / 20 / 21

To rerun: apply `research/r82/switches.patch`, build release, `bash research/r82/variants.sh OUTDIR`, then undo the patch.

Edge profile (grey row means, rows 62-75, cols 250-390):

- Original: steepest one-row climb 8.9.
- B93b state: shift -1.1 rows, climb 10.1.
- After B101: shift -0.4 rows, climb 9.0.
- Current: shift -0.2 rows, climb 7.8.
- Shift is the best vertical fit against the original. Plus means the port is lower.

## Why

- B93b guessed framing. That was wrong.
- B101a found the disc's mip level 2 puts the light strip one row lower than the port's own box-filtered level.
- Left over, not sharpness: rows 68-71 are still 4 to 6 levels too bright (67, 72, 75, 80 against 62, 66, 70, 76). Already filed as B104.

## How to run

- Build release.
- Port shot:
  - `target/release/openmx --track sx24 --race --racers 1 --headless --frames 12 --shot X.png --shot-frame 5 --shot-pose 214.013,96.459,162.244,69.879,-18.339,85.000 --size 960x720 --overlay none`
  - The pose is the one `research/b87/pose.py` printed from the original, as B93 recorded it.
- Compare from the repo root: `bash research/r82/compare.sh OUTDIR X.png`.
- `research/b93/measure.sh` now also prints `up_y` (patch at other start rows) and `rows` (single rows).
- `research/r82/shift.py` fits the vertical offset.
- `compare.sh` globs the shared shots. The repo's size guard refuses their paths in a command. Only numbers are printed.

## Not verified

- Each fix was only switched off alone, not in pairs, so their shares do not add up exactly.
- The B93b state is the kept `blend.sh` shot of the old port. It is not a new build of B93b. Its numbers match the ones in the task.
- No new PCSX2 shot. Used the kept original. Only sx24, this one pose.

Next: none for R82.
