# B96: supercross dirt still lit in the software renderer

B94 drew the supercross dirt unlit on the GPU, as the original does. The software renderer still lit it, so its dirt was about a quarter darker. This entry fixes that.

Context: `journal/2026-12-06-B94-supercross-dirt/`.

## Summary

- Software renderer (`--renderer software`): a stadium's paged ground now takes light 1, the page texel as it is.
- Bare dirt where no page reaches still takes the light, as on the GPU.
- MX World is unchanged. B94 kept MX World tiles, mod maps and nationals lit.
- Files:
  - `crates/openmx/src/ground.rs`: the software ground draw.
  - `crates/openmx/src/main/ride.rs`: `ground.stadium` is cleared in an MX World ride, so both renderers decide the same way.
  - `crates/openmx/tests/stadium_dirt_software.rs`: the new test.

## Numbers before the fix

- sx24 race shot, software renderer. Mean RGB:
  - `dirt_mid_l`: 64,47,37.
  - `dirt_mid_r`: 63,46,37.
  - `dirt_far`: 65,47,38.
- GPU for the same shot: 87,64,46, 85,63,45 and 88,65,46. Original: 86,63,44.

## Reproduced

- Port: `target/release/openmx --track sx24 --race --racers 1 --headless --frames 12 --renderer software --shot X.png --shot-frame 5 --shot-pose 214.013,96.459,162.244,69.879,-18.339,85.000 --size 960x720 --overlay none`.
- Measured with `research/b93/measure.sh`.

## Cause

- The software ground draw lit the dirt pages with the scene's ambient plus sun.
- The GPU draws stadium pages unlit (B94), so the two renderers disagreed.

## Fix

- Stadium pages take light 1 in the software draw.
- `ground.stadium` is cleared in an MX World ride, so an sx tile inside a world is not treated as a stadium.

## Test

- `crates/openmx/tests/stadium_dirt_software.rs`, test `a_stadiums_dirt_is_as_bright_drawn_in_software_as_on_the_gpu`.
- Shoots sx24 at the pose above at 640x480 on each renderer.
- Compares three flat dirt patches. Pass if the means are within 3 levels.
- Before the fix: `dirt_mid_l` software 64,47,37 against GPU 87,64,45. Fails.
- After the fix:
  - `dirt_mid_l`: 87,63,45 against 87,64,45.
  - `dirt_mid_r`: 84,62,44 against 85,63,45.
  - `dirt_far`: 87,64,46 against 87,64,46.

## Not verified

- An sx tile inside an MX World on the software renderer. It should stay lit by design. Not shot.
- Slopes away from the sun on the software renderer. Only flat patches were measured.
- Stadiums other than sx24.

## Next

- Nothing needed.
- R80 (whether the original lights nationals) may change which tracks count as unlit.
