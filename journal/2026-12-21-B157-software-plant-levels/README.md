# B157: software renderer's far bushes keep their leaves

Result: fixed. Reproduced: yes.

## Bug

- MX vs. ATV Glamis (nat03), centre-e: the software renderer drew the hill bushes as scattered single-pixel dots. The GPU renderer drew them solid (after B153).
- Cause: the software path read every texture at full size, by its nearest texel. A bush some way off squeezes several texels into each pixel. Whether a pixel lands on a leaf or a hole is chance, so sparse leaves broke up.
- The GPU reads the Crisp foliage (the default, `--foliage cutout`) from smaller levels made to keep the full size's coverage (V58), picked by size on screen.

## Before (main's code)

- Check: `journal/2026-12-11-T56-glamis-solid-plant-edges/shoot.sh`, run under `./kit display`, crop x 260-460, y 180-310.
- Before, on main (this branch before any change, binary kept as `openmx-main` in the scratchpad): `sw-default` and `sw-orig` both show the dots. `gpu-default` is solid.
- `hill-bushes-gpu-before-after-3x.jpg`: GPU (left), software on main (middle, dotted), software after the fix (right).

## What changed

- New `crates/game-render/src/soft_levels.rs`:
  - `coverage_levels`: a cut-out's levels, full size down to 1x1. Every texel all or nothing. Each 4x4 tile of a level draws as many texels as the full size draws of the part it covers (the GPU's tile size). Colour of a drawn texel: average of the drawn full-size texels it covers.
  - `level_of_corners`: the level a triangle reads, from its corners on screen and in texels, by the faster screen direction (as a GPU picks), rounded up.
- `crates/game-render/src/world.rs`:
  - `Assets` keeps the levels, made the first time a texture is drawn under a cut-out that keeps coverage. Dropped when a texture is replaced or released.
  - `queue_model` tags such triangles with their chain and level; `texel_of` reads the nearest texel of that level.
  - `smooth_read`: blended, tested plants the GPU reads at full size alone (B150's `full_size_only`, `--foliage original`) are read bilinearly, as the GPU does. Everything else still reads the nearest texel.
- `crates/game-render/src/raster.rs`: `Batch::size`.

## Tried and dropped

- Bilinear full-size read alone (first attempt): 315 pixels changed and the dots stayed. The default foliage is `cutout`, which that did not touch, and a bilinear read of a far bush still lands on holes. Kept only for `--foliage original` (`original-foliage-gpu-before-after-3x.jpg`: little change).
- Level by area (geometric mean of the two directions), rounded to nearest: fuller but still dotted.
- Level by the faster direction, rounded to nearest: chunkier, still holes.
- Rounded up (landed): matches the GPU's clumps and its dark hollow (`lower-bush-gpu-nearest-rounded-up-5x.jpg`: GPU, rounded to nearest, rounded up). Reason: a bilinear read spans about two texels, so the nearest texel's match is one level coarser.

## Checks

- After: the same shoot.sh, `sw-default` hill bushes are filled like `gpu-default` (right panel of `hill-bushes-gpu-before-after-3x.jpg`).
- `cargo test -p game-render --test software_plant_read --test atv_alpha_test_default`. The far-bush test (`a_far_crisp_bush_keeps_its_leaves...`) draws 0 pixels with main's full-size nearest read; it asks for 4 (a sixteenth of 64).
- free06 (MX Unleashed) start, software, old vs new binary: 107 pixels differ, all far trees on the horizon. Its bushes also keep coverage now.

## Not verified

- Speed on a slow machine (the T490) was not measured. Levels are made once per texture; per triangle the cost is one level pick. Glamis shot wall time was about the same (33 s vs 36 s, whole run).
- Other MX vs. ATV tracks and other camera poses were not shot.
- The web build's software path was not run; it uses the same code.
