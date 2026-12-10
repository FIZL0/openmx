# T35: Glamis side by side, the port against the original

Result: done. The port's detail map on Glamis (multiplier 6) matches the original: same repeat, same phase, both sides of a leaf edge.

## What was compared

- Glamis is Nat03, with `DetailMapTilingMultiplier=6` in its `Nat03.scn`.
- The original's pictures were already shot. openmx-mods' accuracy harness shot them on 2026-10-22 in PCSX2, at 11 fixed camera poses.
  - Files: `~/repos/openmx-mods/out/accuracy/nat03/*.original.png`. Poses are in that folder's `poses.txt` and `index.md`.
  - They show only the original, so B124's change does not make them stale.
- The port's pictures were shot today.
  - Built `import-mxvatv` from openmx-mods in a scratch target dir.
  - Imported nat03 into a scratch mods folder.
  - Built this worktree's openmx (main with B124 merged).
  - Shot every pose with `--shot-pose` on the GPU renderer, 640x480, `--overlay none --graphics original`, plus `--renderer gpu` and `DISPLAY=:0`.
- `shoot.sh` in this folder does the shots. Its header has the usage.
- I did not use the harness's `accuracy pair`. `shoot.sh` pairs the pictures with `magick +append` instead.

## Pictures

Original on the left, port on the right.

- `centre-s-original-vs-port.jpg`
- `centre-w-original-vs-port.jpg`
- `start-original-vs-port.jpg`
- `centre-w-ripples-original-over-port.jpg`: a 2x crop of the dune face. Original on top, port below. The ripple marks line up feature for feature.

## Numbers

- `align.py` in this folder high-passes both greyscale shots, then takes the normalised correlation of a crop. Its header has the usage.
- In the centre poses, the eye is at x 2880, z 2880. That is a leaf corner, so the middle column of the screen is a leaf edge. There multiplier 6 has its half-repeat step.
- Correlation, original against port:

| crop | no shift | best (shift) | shifted 12 px or more (mean) | port scaled 1.78x |
|---|---|---|---|---|
| centre-w whole 320x140 | 0.826 | 0.945 (1 px) | -0.008 | 0.010 |
| centre-w left of the edge | 0.889 | 0.928 (1 px) | 0.004 | -0.018 |
| centre-w right of the edge | 0.777 | 0.958 (1 px) | -0.018 | 0.020 |
| centre-s whole 400x130 | 0.801 | 0.825 (1 px) | -0.014 | 0.015 |
| centre-s left | 0.853 | 0.853 (0) | -0.012 | 0.013 |
| centre-s right | 0.882 | 0.953 (1 px) | -0.022 | -0.007 |

- Reading the table:
  - In place, the pattern correlates 0.8 to 0.96.
  - Moved 12 px, or scaled 48/27, it drops to about 0.
  - 48/27 is what the old rule's 27 ft repeat would do.
  - This holds on both sides of the leaf edge.
- So the repeat (48 ft) and the phase (start again on each leaf) both match.

## Seen, not this task's

- On sunlit dune faces the port looks a little warmer and brighter than the original.
- Plants look different.
- The start pose shows a sun flare in the port that the original's shot lacks. The original may simply have been shot at another moment.
- In the start pose the rider is not where the original's is: the port's sits at its own start spot, farther from the camera, and wears another outfit. Only the camera is posed, not the rider. The detail map is judged from the centre poses, which have no rider in view.
- None of this is about the detail map. Not filed.

## Not verified

- The original was not shot again today. The 2026-10-22 shots are what I compared against. The emulator was not booted for this task.
- Multiplier 16 (SX04) was not compared. I did not look at original shots of SX04's ground at this zoom.
- The CPU (software) renderer was not shot. Only the GPU one was. B124's tests cover the CPU paint.
- That x 2880 is a leaf edge depends on the ground starting at 0, with 72 ft leaves (1280 samples x 4.5 ft = 5760 ft map).
- The "port scaled 1.78x" column scales the port's picture. It stands in for the old rule. It is not a render of the old code.
