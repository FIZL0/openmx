# F115: free09 inside a streamed world gets its near-ground detail map

Result: fixed. The world's ground shader now draws free09's near detail (B117b) on free09's tile.

## What was done

- The detail map rides in the world's splat-layer array, one layer after each disc map's own layers.
  - No new binding: the world shader already sits near the device's texture limit.
  - Files: `crates/game-render/src/gpu/paint.rs` (`world_splat_layers`, `world_splat_gs_layers`).
- The world shader gets the near/far step per disc map (`world_near_detail_wgsl` in `crates/game-render/src/gpu/ground_wgsl.rs`).
  - Same maths as the lone track's `near_detail_wgsl`: leaves under 448 ft get x TerrainColor and the map blended over; farther leaves get x DetailReplacementColor (116/128).
  - Worked in the map's own feet (`q`), with the eye moved into them, since leaves are the map's.
  - Applied to the blended colour (sharp splat and baked page), so the far side of the sharp reach gets the far step too.
  - The read uses explicit gradients: a map's block runs in non-uniform control flow.
  - The pixel's height comes in as a private (`ground_y`), set in `fs`.
- Test: `a_worlds_disc_map_takes_its_near_detail` in `crates/game-render/src/gpu/tests/shaders.rs`.
  - Before the fix it failed: the splat array held 2 layers, not 3.
  - After: passes, and the shader validates in naga.

## Check

- Pose: B117b's, moved by free09's tile offset in `world_mxu_free` (15840, -720): `--shot-pose 20149.890,215.024,2585.229,0.010,-18.47,85`.
- Command: `openmx --track world_mxu_free --mods ~/repos/openmx/mods --headless --frames 12 --shot X.png --shot-frame 5 --shot-pose ... --size 640x448 --overlay none --no-sound`.
- "Without it" = the same build with the new shader step switched off (layer still uploaded, not read).
- `research/b117b/patches.py before.png after.png`:
  - near_l 0.923, near_r 0.935, mid_r 0.925, mid_l 0.928 (bank_l 0.921, not checked). check: pass.
- Shots: `before.jpg`, `after.jpg` here.

## Not verified

- WebGL2 / phone: not run. The shader translates to GLSL ES in `every_shader_translates_for_webgl2`, but no world with a near detail is in that test's list.
- Pixels at a join (outside free09's own rectangle) read a mirrored point; the eye is moved by the same offset there, which is approximate. Not looked at in a shot.
