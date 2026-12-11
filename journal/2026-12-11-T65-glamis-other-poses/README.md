# T65: B151's check at the other Glamis poses

Result: passes. At all 10 other Glamis (nat03) accuracy poses, the GPU renderer with `--plants original --foliage original` draws the bushes the original draws. None is dropped. No code changed.

## What was done

- Built release `openmx` from this worktree at main's code (8bb2793ff), before B155's light change, which shares this branch.
- No code changed, so neither file on the task's line (`eco.rs`, `gpu/wgsl.rs`) is touched by T65.
- Same three port columns as B151's `shoot.sh`, so the rows read as B151's centre-e picture does.
- Turned T42's poses (`~/repos/openmx-mods/out/accuracy/nat03-2026-12-10/poses.txt`) into `--shot-pose` yaw and pitch (yaw = atan2(forward x, forward z), pitch = asin(forward y)). All have no roll.
- Shot every pose but centre-e with `shoot.sh` in this folder, 640x480, under `./kit display`:
  `./kit display bash journal/2026-12-11-T65-glamis-other-poses/shoot.sh target/t65`
- First run named its files wrong (the shot function overwrote the loop's `name`). Fixed with `local` and shot again.
- Each row of `poses-1.jpg` and `poses-2.jpg` is one pose. Columns, left to right:
  - The original (T42's PCSX2 shot, 593x445, stretched to 320x240).
  - GPU, original plant flags.
  - GPU, default.
  - Software, original plant flags.
- `poses-1.jpg`: start, centre-n, centre-s, centre-w, overview.
- `poses-2.jpg`: ridge, lm-bleacher_small, lm-bleacher_long, lm-billboard_fullbore_05, live.

## What was seen

- start and live: the bushes on the hill behind the rider are drawn on the GPU, in the original's places.
- centre-s, centre-w, ridge, lm-billboard_fullbore_05: the near bush is drawn on the GPU.
- lm-bleacher_small, lm-bleacher_long: the far bushes on the dunes show as small dots, as in the original.
- GPU original flags and GPU default look the same at this size.
- No pose has a bush in the original that the GPU drops.

## Other differences seen (not this task)

- The software renderer draws no ground far from where the ride starts (overview, lm-bleacher_long, lm-billboard_fullbore_05). Known: software ground follows the rider.
- start and live: the port's sun glare is much brighter than the original's, and the rider's bike differs (the shot's ride, not the pose).
- The port's sand on sun-facing slopes is brighter than the original's (centre-s, centre-w).

## Not verified

- Compared by eye at half size only. No crops, no pixel numbers.
- overview: the original's far bushes are too small to make out at this size, so this row shows little either way.
- `shoot.sh` reads the mods from this machine's `~/repos/openmx-mods/out/mods`.
- The original's camera is not exactly the port's at every pose (the original is 593x445, and the HUD covers its corners).
- No new PCSX2 run. The originals are T42's shots from 12-10.
- No automated test: it needs the game files, which the gate does not have. B150's `full_size_leaves` test covers the cause.
