# B155a1: MX vs. ATV plant light clamp at 2, B155's journal and check landed

Result: fixed, and already on main. The clamp at 2 landed in B155. Today's main has it, and the picture check still matches B155's after column.

## What is on main

- Commit `18eab80fc` (test) and `0f6643786` (fix), from B155.
- `crates/game-render/src/world.rs`: `PLANT_LIGHT_TOP = 2.0`.
- `crates/game-render/src/gpu/wgsl.rs`: shading 3 (plants) uses `vec3f(2.0)` for `base` and `lit`.
- Both checked on main today.

## What was missing

- B155's journal and its before/after picture never reached main.
- The B155 and B155a sessions ended before they committed.
- The runner saved them on branch `leftover/B155a`, commit `fe122f40b`.
- That commit also had a temporary edit setting `PLANT_LIGHT_TOP` back to 1.0. It made the "before" shot. It was not brought over.

## What this task did

- Brought `journal/2026-12-11-B155-glamis-plant-light-clamp/` from `fe122f40b`:
  - `README.md`
  - `centre-e-bushes-original-before-after-3x.jpg`
- No code change.

## Reproduced

- Yes, on the code from before the fix. The clamp at 1 was already fixed on main when this task began.
- Checked out `18eab80fc` (B155's test, before its fix) in a scratch worktree and ran the test there. It fails:
  `normal V3 { x: -1.0, y: 0.0, z: 0.0 }: [1.0, 1.0, 1.0], want [1.075, 1.106, 1.333]`
- Today on main, `cargo test -p game-render --lib a_glamis_plant` passes (`world::tests::a_glamis_plant_takes_the_ambient_colour_twice`).

## Picture check, re-run on today's main

- Built release `openmx`. Shot centre-e on the GPU:
  `./kit display target/release/openmx --mods ~/repos/openmx-mods/out/mods --track mxvatv_nat03 --headless --no-sound --frames 2 --size 640x480 --overlay none --graphics original --renderer gpu --foliage original --shot <file> --shot-pose 2880,459.7345,2880,-90,-8,85`
- Cropped 200x140+420+300 at 3x (600x420); the boxes below are in that 3x crop. Measured again from this shot with `journal/2026-12-11-B149a-glamis-plant-light/leafstat.py`.

| Crop | Original | B149a after | Today's main |
|---|---|---|---|
| Top bush (160x140+260+30) | 84,73,54, red .398 | 86,70,49, red .421 | 97,82,59, red .409 |
| Left bush (120x150+0+150) | 68,62,46, red .385 | 62,57,40, red .390 | 72,67,51, red .380 |
| Bare sand (140x60+450+0, all pixels) | 97,79,56, red .418 | 96,75,53, red .428 | 96,75,53, red .428 |

- These match B155's after column exactly.
- Top bush: the red-share gap fell from .023 (B149a) to .011. Closer.
- Left bush: the gap is .005, the same size as before, now on the bluer side.

## Not verified

- The software renderer was not shot. It uses the same `plant_light`, which the unit test covers.
- Only the centre-e pose was shot.
- Untamed was not shot.
- Whether the original clamps light times paint at 255 is not known.
- The port's top bush is a bit brighter than the original's (97 vs 84 red). Not traced. Leads: B153's fuller leaves, texture filtering, the leaf-edge speckle (R97).
