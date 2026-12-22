# F121: the software renderer fades MX vs. ATV plant models out too

Result: done. With `--plants original`, the software renderer now thins distant MX vs. ATV plant models in the fade band. Before, B158 kept them solid there.

## What changed

- Before: the GPU draws these models see-through by k (the fade alpha) in the fade band. The software renderer has no see-through pass, so B158 kept the models solid.
- Now: the software renderer dissolves a fading model by the trees' screen pattern (the 4x4 ordered dither, `eco::covers`). The share of pixels drawn equals the model's alpha.
- `crates/game-render/src/world.rs`:
  - New `game_render::world::soft_cover(draw)`.
  - For a fading model (`Part::Model`, alpha < 1) it returns cover × alpha.
  - Everything else keeps its own cover.
  - `draw_scene` (a scene's own grove) uses `soft_cover`.
- `crates/openmx/src/main/ride.rs`:
  - The world tiles' groves (MD15) passed models with no cover.
  - A fading model is now left out of the scene's list. It is drawn after the list with `draw_model_covered` at `soft_cover`.
  - Plants that are not fading are unchanged.

## Checks

- `crates/game-render/tests/atv_plant_fade.rs`: new test `the_software_renderer_thins_a_fading_model_to_its_alpha`.
  - At fade bytes 80 and 120, cover equals alpha 0.5 and 8/96.
  - Solid models and pictures keep their cover.
- `atv_plant_fade`: 4 passed.
- `ecosystem`: 17 passed, 1 ignored. The ignored one is the timing test, ignored by design.
- Shot check, B158's pose, under `./kit display`:
  - Command: `--track mxvatv_nat03 --headless --no-sound --frames 2 --size 640x480 --overlay none --graphics original --renderer software --plants original --shot-pose 2880,490,3030,-90,-6,20`.
  - Main's binary against this build.
  - Default foliage (Crisp) on purpose, so B160's original-foliage change stays out of the comparison.
  - 39 pixels differ.
  - `far-tree-before-after-diff-3x.jpg`: crop 150x110+490+270 at 3x, main | after | compare diff. Red marks the changed pixels.
  - The far tree in the fade band is thinned by the dot pattern. A second tree at the top right thins more.

## Not verified

- B158's check is still skipped. Nothing compares the faded bushes with an original GS dump that has plants in the fade band. None exists. Making one needs a PCSX2 capture at a far-bush pose, which is more work than this task.
- The pattern is the port's dither, not the original's blend. A pixel is either drawn or not. At k = 0.5 half the pixels show the tree in full. The GPU and the original show every pixel half see-through.
- World tiles with an MX vs. ATV grove (the ride.rs path) were not shot. Only the scene grove path was. The code builds, and its draws use the same `soft_cover`.
- Slow machine speed was not measured.
