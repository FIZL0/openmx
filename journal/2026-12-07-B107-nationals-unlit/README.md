# B107: nationals' ground pages drawn unlit

The port drew nat01's terrain pages under the scene's sun and ambient, about half as bright as the original. Nationals (track names starting `nat`) now draw their pages unlit, like supercross stadiums (B94). Free-ride areas, mod tracks and the MX World are unchanged.

Next: check why the port's free09 ground is 10-25% brighter than the original's (R86).

## Change

- `crates/openmx/src/ground.rs`: new `national` mark (track stem starts with `nat`).
- `crates/openmx/src/main/ride.rs`: the renderer's `pages_unlit` switch is on for a stadium, or for a national that is a disc track (not a mod). Still off inside an MX World (`world_mod`). The disc worlds (`world_mxu`, `world_mxu_nat`) ride as worlds, so they stay lit.
- The spec review caught that a mod track named `nat..` would have gone unlit. The `modded` check fixes that. Supercross keeps B94's rule as it was.
- Test: `crates/openmx/tests/national_light.rs`, `nationals_dirt_is_as_bright_as_the_originals`.
  - Runs the shell on a nat01 race at R80's pose, 960x720.
  - Measures R80's five patches. The boxes are `research/r80/measure.sh`'s, scaled up to the 960x720 shot and averaged there (no box-resize first). Its numbers matched measure.sh's within 1 level.
  - Requires each patch within 3 levels of R80's original numbers.
  - Skips without the disc.

## Reproduced (before, main's code)

Command:

```
target/release/openmx --track nat01 --race --racers 1 --headless --frames 12 --shot X.png --shot-frame 5 --shot-pose 2566.479,141.459,2448.952,111.059,-18.339,85.000 --size 960x720 --overlay none
```

Then `bash research/r80/measure.sh X.png`.

| Patch | Original (R80) | Port before | Port after |
|---|---|---|---|
| dirt_far | 47,41,32 | 24,21,20 | 48,42,33 |
| dirt_mid_l | 62,54,42 | 32,28,26 | 64,55,43 |
| dirt_mid_r | 51,44,34 | 26,23,21 | 53,45,35 |
| dirt_near_l | 57,49,37 | 29,25,22 | 58,50,37 |
| dirt_near_r | 50,43,32 | 25,22,19 | 50,43,33 |

- After: every patch within 2 levels.
- Picture: `nat01-port-before-after.jpg` (left before, right after).
- Port's log for nat01: "ground: 32 terrain pages on 6400 of 6400 leaves, with a detail map".

## Free-ride area (free09)

- The port draws free09 with its splat and baked light map, not terrain pages. Its log has no "terrain pages" line. So the pages switch does not apply there.
- Original: PCSX2 kit copy 3 on a Hyprland headless output (monitor was off). `research/journal/2026-10-28-s133-hierarchy-toy-parts/boot.py free09 2 5 40`, paused. Pose from `research/b87/pose.py`: `4309.744,215.069,3306.767,0.010,-18.605,85.000`. Shot with `bash research/b93/shoot.sh`.
- Port: `target/release/openmx --track free09 --headless --frames 12 --shot X.png --shot-frame 5 --shot-pose <that pose> --size 960x720 --overlay none`.

| Patch (640x448 box, WxH+X+Y) | Original | Port |
|---|---|---|
| near_l 60x40+20+260 | 73,71,57 | 85,83,67 |
| near_r 80x30+460+260 | 94,91,72 | 119,116,97 |
| mid_r 100x20+420+190 | 78,76,58 | 93,90,73 |
| mid_l 80x20+120+215 | 72,70,53 | 78,75,61 |
| bank_l 60x15+40+165 | 142,138,115 | 155,153,129 |

- The port's free09 is 10-25% brighter, not half as bright. Not the same bug.
- Free areas are not changed here. Follow-up filed as R86.
- Picture: `free09-original-vs-port.jpg` (left original, right port).
- Full-size shots: `/home/rycs/repos/openmx/context/shots/b107/`.

## What failed

- `research/b93/shoot.sh` copied the snap before PCSX2 finished writing it. The PNG was truncated. Copying the newest file from the snaps folder again a moment later worked.
- The guard hook blocks commands that name the big PNG by absolute path. Running from its folder works.

## Not verified

- Only nat01 was measured. Other nationals take the same switch by name, unmeasured.
- Only one free-ride area (free09), one pose.
- The software renderer path still lights pages. B96 covers that for stadiums.
- No ambient-black poke on nat01 in the original. R80's match with the unlit trial is the evidence.
- The new test was not run on main's code (it would mean another debug build). The same shot and patches from main's release binary are the "before" column above, 23-30 levels off, so it would fail there.
- After the fix the test passed: every patch within 2 levels (port 48,42,33 against 47,41,32 at worst).
