# B153: MX vs. ATV plants test alpha at 64, as the original's plant draw

Result: fixed. Reproduced: yes.

## Bug

- Glamis (mxvatv_nat03) bushes speckle: holed leaf edges.
- `nat03eco.psm` names `alphaBlendingOnOff = 1`, `alphaReferenceValue = 120`, no `alphaTestOnOff`.
- The port read it with MX Unleashed's default (test on, greater than 120): cutoff 242.
- So leaf texels of alpha 65 to 120 were dropped.

## What changed the plan

- R97 read MX vs. ATV's default material as test OFF, and the brief asked for that. A first version did that (soft, untested bushes). It was reverted before landing.
- T58's GS dump of the original at Glamis (journal/2026-12-11-T58-glamis-gs-dump) shows the plant draw's TEST is ON: ATE 1, greater, AREF 64, fail keep, depth written.
- In the same dump, other draws' AREF match their `.psm`:
  - 16 for the billboards (`Nat03BB.psm` says 16).
  - 1 for the shadow receivers (they say 1).
- No draw shows the default descriptor's 120.
- So the 64 is set for the plant draw. It is not read from the `.psm`. R97's "test off" default is not established.
- Where SLUS-21104 sets the 64 was not found:
  - No TEST constants match (0x40d, 0x5040d) in the ELF.
  - No writes of 0x40 to the descriptor's AREF field (+0xbc).
  - The `.psm` reader at 0x16c8d0 passes `alphaReferenceValue` through unchanged.
  - Filed R98 to trace it.
- So no per-game default was chosen.
- B154 (the same default for ATV cars, packs and tiles) was dropped as overtaken.

## What changed

- `crates/game-render/src/eco.rs`:
  - `MXVATV_PLANT_REFERENCE` = 64.
  - `MXVATV_PLANT_CUTOFF` = 130 (greater than 64 of 128, in the decoder's doubled alpha, as `Surface::of` reads a greater test).
  - `mxvatv_plant_test` and `Grove::test_as_plants`: the species' models' sun-lit materials take cutoff 130. Their `--foliage cutout` copies keep 128 or 130, the higher one, so 130. No depth cutoff.
  - Runs in `Grove::load` only where the scene names `EcoAmbientScale` or `EcoDiffuseScale`, as B149's plant light does.
  - MX Unleashed scenes name neither.
- Test: `crates/game-render/tests/atv_alpha_test_default.rs`, 3 tests:
  - The plant cutoff equals what a `.psm` with ATE 1, method 6, ref 64 gives (130).
  - An ATV plant's surface goes from 242 to 130. It is still blended and writes depth. Its cut copy is at 130.
  - Only a scene with the eco scales takes it. MX Unleashed's reading of `nat03eco.psm` is still 242.

## Before / after

- Shot command: `target/release/openmx --mods ~/repos/openmx-mods/out/mods --track mxvatv_nat03 --headless --no-sound --frames 2 --size 640x480 --overlay none --graphics original --renderer gpu --foliage original --shot <png> --shot-pose 2880,459.7345,2880,-90,-8,85`, run under `./kit display`.
- `before.png`: this branch before any change (main's code). Speckled, holed leaf edges.
- `after.png`: the fix. Fuller bushes.
- `before-after-3x.jpg`: crop x 260-460, y 180-310, at 3x. Before on the left, after on the right.
- The after matches the right panel (scratch `.psm` at reference 64) of T58's `hill-bushes-ref120-ref64-3x.jpg`.

## Checks

- `cargo test -p game-render --test atv_alpha_test_default`: 3 pass.
- MX Unleashed unchanged. Nat01 start-pose shot, old binary vs new: 0 pixels differ.
- free06, new vs old: 38 pixels differ. But four runs of the old binary differ from each other by 12 to 37 pixels. That is run-to-run noise.

## Not verified

- No test runs `Grove::load` or `Grove::test_as_plants` itself: it needs a track's archives. The tests cover the surface change and the scene flag that gates it; the Glamis after shot shows the load path takes it.
- A plant material that names `alphaTestOnOff = 0` is left untested (spec review): the dump has no such plant draw to say otherwise.

- Where 64 comes from (R98). If it depends on the species, the distance or the `.psm`, other plants or tracks may need another value.
- Only one frame's plant draws were dumped (T58), and both were at 64.
- Other MX vs. ATV tracks were not shot. Every ATV scene with eco scales now tests its plant models at 64.
- MX vs. ATV props with no `alphaTestOnOff` still take MX Unleashed's default (test on, against their reference). Whether the original tests them is part of R98.
- Untamed scenes: if they name the eco scales, their plants take 64 too. Not checked.
