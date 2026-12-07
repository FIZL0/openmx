# B96: the software renderer's stadium dirt was lit

After B94, the GPU drew supercross dirt unlit. The software renderer still lit it. This entry fixes the software path.

Context: `journal/2026-12-06-B94-supercross-dirt/`.

## Summary

- B94 left the software renderer as the one place stadium dirt was still lit.
- The MX World tiles stay lit on purpose. So the world shader needed no change.
- Fix: `Ground::pages_unlit` in `crates/openmx/src/ground.rs`. The software path now reads it.
- The GPU and the software path now use the same switch, so they cannot drift apart.
- After the fix the software dirt matches the GPU to within 1 level per channel.

## Numbers before the fix

- Reproduced on main, release build, sx24, start-line pose. Measured with `research/b93/measure.sh`.
- Mean RGB, GPU against software before the fix:
  - `dirt_mid_l`: 87,64,46 against 64,47,37.
  - `dirt_mid_r`: 85,63,45 against 63,46,37.
  - `dirt_near_l`: 81,60,43 against 60,44,35.
  - `dirt_near_r`: 83,61,44 against 61,45,36.
  - `dirt_far`: 87,64,46 against 65,47,38.
- The software dirt was about 23 red levels darker.

## Cause

- `Ground::draw` in `crates/openmx/src/ground.rs` is the software path's ground.
- It always lit paged cells with ambient plus sun (`sunlit`).
- The GPU had the `pages_unlit` switch since B94 and B107. The software path did not.

## Fix

- `crates/openmx/src/ground.rs`: new field `Ground::pages_unlit`.
  - With it set, `Ground::draw` draws a paged cell at light 1.
  - Bare dirt where no page reaches still takes the light.
- `crates/openmx/src/main/ride.rs`: sets the field once, right after `dressed`.
  - Same rule as the GPU: disc stadiums (`sx*`), and disc nationals (`nat*`) that are not mod tracks.
  - Never in an MX World.
- The GPU's `r.pages_unlit` now reads `ground.pages_unlit`.

## After the fix

- Software now, against the GPU:
  - `dirt_mid_l`: 87,64,45 against 87,64,46.
  - `dirt_mid_r`: 85,62,44 against 85,63,45.
  - `dirt_near_l`: 81,60,43 against 81,60,43.
  - `dirt_near_r`: 83,61,44 against 83,61,44.
  - `dirt_far`: 88,65,46 against 87,64,46.
- The GPU shot did not change.
- nat01 at the default start camera (bottom 960x200 strip): software 41,42,26, GPU 42,42,27.

## Test

- `crates/openmx/tests/stadium_soft_dirt.rs`, test `supercross_dirt_pages_drawn_in_software_take_no_sun_or_ambient`.
- Mounts `ground.rs`. Draws sx24 looking down at the start line in software.
- Runs under sx24's light and under a dim light.
  - Unlit: 90.7,66.6,47.3 under both.
  - Lit: 67.2,48.8,39.0 against 17.4,12.6,8.9.
- With the fix line removed, the test fails: unlit equals lit (67.2 against 17.4).
- It needs the user's disc. Without it, the test skips and says why.

## Pictures

- `gpu-soft-before-soft-after.jpg`: left is the GPU, middle is software before, right is software after (sx24, start-line pose).

## Not verified

- The web build draws through its own path. `web.rs` uses `draw_scene`, not `Ground`. Its stadium dirt was not checked.
- Only sx24 and nat01 were shot.
- The original was not re-shot. B94's original numbers (86,63,44 for `dirt_mid_l`) still stand. The software path now matches the GPU, which matches those.
- Next: check the web build's stadium dirt against the desktop GPU shot.
