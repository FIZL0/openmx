# B155: MX vs. ATV plant light clamped at 2, not 1

Result: fixed. A Glamis plant facing the sun now takes twice the ambient (1.07, 1.10, 1.34), as T58's GS dump of the original shows. Before, the port stopped each colour at 1.

## What changed

- `crates/game-render/src/world.rs`: `plant_light` clamps at the new `PLANT_LIGHT_TOP`, 2 (the GS modulate's top, 255 of 128). It was 1.
- `crates/game-render/src/gpu/wgsl.rs`: shading 3 (plants) clamps `lit` and `base` at 2 the same way.
- Test `world::tests::a_glamis_plant_takes_the_ambient_colour_twice` (renamed from `..._and_no_more_than_one`):
  - lambert 1 wants 1.075, 1.106, 1.333 (137,141,170 of 255, twice).
  - half paint halves that.
  - a bright ambient stops at 2.

## Reproduced

- The test was changed first and committed alone (18eab80fc), on main's code.
- `cargo test -p game-render --lib a_glamis_plant` failed:
  `normal V3 { x: -1.0, y: 0.0, z: 0.0 }: [1.0, 1.0, 1.0], want [1.075, 1.106, 1.333]`
- After the fix it passes.

## Picture check

- Shot centre-e on the GPU, before (main's build) and after, same flags as B149a:
  `./kit display target/release/openmx --mods ~/repos/openmx-mods/out/mods --track mxvatv_nat03 --headless --no-sound --frames 2 --size 640x480 --overlay none --graphics original --renderer gpu --foliage original --shot <file> --shot-pose 2880,459.7345,2880,-90,-8,85`
- `centre-e-bushes-original-before-after-3x.jpg`: original | before | after.
  - The original is `~/repos/openmx-mods/out/accuracy/nat03-r92-sw/centre-e.original.png`, stretched to 640x480 first.
  - Each panel is the 200x140 crop at +420+300, at 3x.
- Measured with B149a's `leafstat.py` (brightest 20%, mean colour, red share), on the same crops as B149a:

| Crop | Original | B149a after | Before (main today) | After B155 |
|---|---|---|---|---|
| Top bush | 84,73,54, red .398 | 86,70,49, red .421 | 96,80,53, red .419 | 97,82,59, red .409 |
| Left bush | 68,62,46, red .385 | 62,57,40, red .390 | 71,65,44, red .395 | 72,67,51, red .380 |
| Bare sand (all pixels) | 97,79,56, red .418 | 96,75,53, red .428 | 96,75,53, red .428 | 96,75,53, red .428 |

- Top bush: the red-share gap halves, from .023 (B149a) to .011. Closer.
- Left bush: the gap is .005, as in B149a's after column, now on the other side (bluer, not redder). Not closer, not further.
- Blue share of the top bush: original .257, before .231, after .247. Closer.
- Sand is unchanged, as it should be.
- The lower bush is not compared: the original's HUD covers it.
- Today's "before" is brighter than B149a's after column (96 vs 86 red at the top bush). B153 (alpha test at 64) landed in between and fills the leaves.

## Not verified

- The software renderer was not shot. It uses the same `plant_light`, which the unit test covers.
- Only centre-e was measured. Other poses were not.
- Untamed's plants change too (its scenes name the Eco scales). Untamed was not shot.
- Whether the original clamps the final vertex colour (light times paint) at 255 is not known. The port clamps the light at 2 before the paint, as before.
- The port's plants are now a little brighter than the original's at the top bush (97 vs 84 red). Not traced: B153's fuller leaves, texture filtering, or the leaf-edge speckle (R97) are leads.
