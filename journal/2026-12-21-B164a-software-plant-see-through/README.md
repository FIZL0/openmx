# B164a: the software renderer lays fading MX vs. ATV plant models see-through, as the GPU

Result: fixed. With `--plants original`, a fading MX vs. ATV plant model is now drawn see-through by the software renderer, as the GPU draws it. Before, F121's screen-door dither broke its leaves into a pattern.

## The bug

- Found in B162. Filed as B164.
- A fading plant model (B158's fade band) got F121's dither at its alpha.
- The GPU draws the same model as a see-through copy, blended at that alpha:
  - Blend constant: `Cs*a + Cd*(1-a)`.
  - Additive: `Cd + Cs*As*a`.
- So the software leaves showed a dot pattern where the GPU showed a soft fade.

## How it was done

- B164's session ran out before it committed. The runner saved its uncommitted work as `c8b5e682e`, which is not on main.
- This task reused that saved work. It checked the files against main (no drift since the base) and against the GPU's ghost blend states in `crates/game-render/src/gpu/materials.rs`.
- `views.rs` draws the see-through copies last, so the software path does the same.

## What changed

- `crates/game-render/src/raster.rs`:
  - New `Mode::see`. At 1 the pixel is solid. Below 1 the model is laid over the frame at that share, whatever its own blend. Additive models add at that share.
  - New `Rows::fill_seen`.
- `crates/game-render/src/glow.rs`: sets `see` to 1.0.
- `crates/game-render/src/world.rs`:
  - `soft_cover` is now just the pattern's cover. It no longer scales by alpha.
  - New `soft_see`. For a fading `Part::Model` it returns the alpha. Otherwise 1.
  - New `draw_model_seen` and `queue_model_seen`.
  - `draw_scene` queues fading models after everything else.
- `crates/openmx/src/main/ride.rs`: the world tiles' groves draw fading models with `draw_model_seen`, after the scene.

## Checks

- Reproduced first. New test `a_fading_bush_draws_see_through_as_the_gpus` in `crates/game-render/tests/atv_plant_fade.rs`.
  - Setup: B160's soft-leaf card, bush surface, alpha 0.5. It compares the GPU Actor at 0.5 with the software path.
  - On main's code: 77625 pixels drawn, 178.0 levels apart. FAILED, wants under 8.
  - After the fix: 77910 pixels drawn, 2.7 levels apart. Passes.
- For the main run, the old `soft_cover` unit test got a stand-in `soft_see` so the file compiled. Only the new test was run on main.
- All 5 tests in `atv_plant_fade` pass under `./kit display`.
- `cargo build -p openmx` and `cargo test -p game-render --no-run` both build.

## In-game shot

- Command: `./kit display target/debug/openmx --mods <main checkout's mods folder> --track mxvatv_nat03 --headless --no-sound --frames 2 --size 640x480 --overlay none --graphics original --renderer software --plants original --shot-pose 2880,490,3030,-90,-6,20`.
- This worktree has no `mods/` folder, so the track needs the main checkout's.
- Crop 150x110+490+270, at 3x: `far-tree-after-3x.png` in this folder.
- The far tree in the fade band shows see-through. No dot pattern.
- For the before look, compare F121's `far-tree-before-after-diff-3x.jpg`.

## Not verified

- No before shot of this pose on main's binary in this task. F121's journal has the dither one. The test is the proof of the fix.
- No original GS dump has plants in the fade band (B158's check). So the match is to the GPU path, not to the original.
- Speed on a slow machine was not measured. The see-through pass reads the frame per pixel.
- The world-tile grove path in `ride.rs` was built, not shot on its own. The nat03 shot may have gone through either path. Not checked which.
