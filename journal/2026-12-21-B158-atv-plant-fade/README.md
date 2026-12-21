# B158: MX vs. ATV plant models fade out as the original's

Result: with `--plants original`, distant plant models now fade out the way SLUS-21104 does. Before, they stayed solid until they were dropped for their pictures at EcoDistance2D.

## What changed

- T67 (journal/2026-12-11-T67-plant-alpha-ref) found that the plant draw at 0x004730a0 builds its alpha test per plant, per frame:
  - k = min(128, 128 - 4/3 * (f - 32)).
  - AREF = (int)(k * 0.5).
  - Vertex alpha = k / 128.
  - f is the plant's fade byte.
- Before: the port's Lod::Original (`--plants original`) drew the model at full alpha and AREF 64, all the way to EcoDistance2D.
- Now in `crates/game-render/src/eco.rs`:
  - `mxvatv_plant_fade(f)` returns k / 128.
  - `mxvatv_plant_reference(f)` returns AREF.
  - A new grove field `fades_models` is set by `Grove::load` for MX vs. ATV scenes. These are the scenes with EcoScale, where `test_as_plants` runs.
  - `Grove::draws` under Lod::Original gives the model draw alpha k.
  - Other groves (MX Unleashed) keep solid models.
- Why the test cutoff stays at 64 per texel:
  - Texel alpha times k, against 64 times k, is the same as texel alpha against 64. So the leaf shape stays.
  - The GPU's see-through ("ghost") pass applies the draw alpha as the blend constant after the texel test. That matches the original.
- k is computed as (f - 32) * 128 / 96, not with 4/3. 4/3 has no exact float. With 4/3, f = 80 gave AREF 31, not 32.
- The software renderer has no see-through pass. It also dropped any draw under alpha 1. So a fading model would vanish from fade byte 33 until the picture turns solid at 97.
  - Two one-line changes keep a fading model solid there:
    - `crates/game-render/src/world.rs` (the scene batch).
    - `crates/openmx/src/main/ride.rs` (the ride's software path).
  - These two files were outside the task's file list.
- The comment on MXVATV_PLANT_REFERENCE in `eco.rs` no longer says the 64 is untraced. It now names 0x004730a0 and T67.

## Checks

- New test file `crates/game-render/tests/atv_plant_fade.rs`. All 3 pass.
  - k and AREF at f = 0, 32, 80, 128 give AREF 64, 64, 32, 0. At f = 56 it gives 48.
  - A made-up grove, with Glamis's 200 and 300 distances, draws models at alpha 1, 1, 1, 0.5, 8/96 for fade bytes 0, 16, 32, 80, 120.
  - A grove not flagged keeps alpha 1.
- On main the file does not build, because the two functions and the field are not there.
  - On main's code every model draw had alpha 1. The third test checks that for the other game.
- `cargo test -p game-render --test ecosystem`: 17 passed, 1 ignored. The ignored one is the timing test, ignored by design.
- Port shots, GPU, before and after:
  - Command: `./kit display <openmx> --mods ~/repos/openmx-mods/out/mods --track mxvatv_nat03 --headless --no-sound --frames 2 --size 640x480 --overlay none --graphics original --renderer gpu --foliage original --plants original --shot <file> --shot-pose 2880,490,3030,-90,-6,20`
  - The 20-degree view is narrow. It makes distant bushes big. By the original's rule (distance stretched by fov / 77), the fade band falls at about 390 to 520 ft.
  - Before, on main: the far tree on the right is drawn at full alpha in the fade band. This is the failing check.
  - After: the tree's left half is fainter. 38 pixels differ, by up to 20 levels. Glamis's fog softens it.
  - `zoom-before-after-diff.jpg`: before | after | compare diff. Red marks the changed pixels.
  - `far-tree-before-after-3x.jpg`: the 150 x 110 crop at +490+270, at 3x, before | after.
- Tried first: B155's pose (2880, 459.7, 2880, fov 85), and the same pose moved back 150 ft. Both gave 0 changed pixels, or a handful.
  - At 85 degrees the bushes in the band are only a few pixels wide.

## Not verified

- No GS dump of the original with plants in the fade band. T67 had none either. So the port's faded look is not compared against the original's pixels.
- The software renderer keeps fading models solid, since it has no see-through pass. That is not the original's look. It is only no worse than before.
- The species branch with record byte +0x40 == 4 (fixed fade from the species) is not followed. T67 did not follow it either.
- No shot on the software renderer after the change. The ecosystem tests that run it pass.
