# B140 — A disc map in a world paints on the GPU as it does alone

Result: a world holding a disc map now paints on the GPU the same as the map alone. The blue-green patch on a shaded slope is gone.

## Answer

- B116 left one check open: a GPU render of a world with a disc map, compared with the same map's single-track paint.
- No test built a disc-map world. B140 adds that test.
- The test found two bugs. Both are fixed.
- After the fixes, every test view matches the alone paint within the limits.

## Cause

- Cause 1, the blue-green patch:
  - A disc map's modulate page holds the light map divided by the sun.
  - The world's shader multiplies by the sun last.
  - So in shade, the paint before the sun is about 3.5 times the lit paint.
  - The near-detail step (F115, `world_near_detail_wgsl` in `crates/game-render/src/gpu/ground_wgsl.rs`) clipped that at 255.
  - Red, the brightest channel, came out 255 x ambient red (0.4235) = 108. It should be 135.
  - Patch centre: alone [135, 113, 83], world [108, 113, 83].
  - Alone's path clips the lit value instead, so it is right.
- Cause 2, blotches a sample wide along slopes (seen in the diff pictures after fix 1):
  - `bake_splat_sharp` in `crates/openmx/src/world_dress.rs` took out the sun of the nearest sample (the floor).
  - The GPU puts the sun back mixed between the mesh corners, from the same stored normals.
  - The two did not agree across each sample.

## Change

- `crates/game-render/src/gpu/ground_wgsl.rs`: the near-detail step works on the paint times the sun on the pixel.
  - It uses a new private `ground_sun`, set from the vertex sunlit.
  - It clips at 255, as alone does, then divides by the sun again.
- `crates/openmx/src/world_dress.rs`, `bake_splat_sharp`: the bake mixes the sun between the four samples around the pixel (bilinear), not the nearest one.
- `crates/game-render/src/gpu/tests/shaders.rs`: the near-detail string assertion is updated. The shader still validates.
- New `crates/openmx/src/world_disc_paint_tests.rs`, mounted in `crates/openmx/src/main.rs`.
  - Test: `a_disc_map_in_a_world_is_painted_on_the_gpu_as_alone`.
  - It reads free06 off the disc as a world reads a disc map (`worlds::map_paint`). It makes that the one map of a world.
  - It draws the world on the GPU from four cameras: "rider" at the start, "high", "down" (straight down from 300 ft), and "shade" (straight down from 200 ft on a shaded slope near x 2994, z 3162).
  - It draws free06 alone from the same cameras and compares 8-pixel squares.
  - It fails if more than 1% of squares are off by more than 8 in any channel, or if a channel's mean is more than 2% off.
  - It needs the disc and a GPU. Without them it skips and says why.
  - With `GPU_TEST_PNG=<dir>` it writes alone, world and diff PNGs.

## Checks (before and after)

- Before (main's shader and bake), squares off and worst square:
  - rider 1.8% (28.4)
  - high 2.6% (41.9)
  - down 4.8% (21.7)
  - shade 17.6% (53.0), with shade's red mean at 0.988
- After fix 1 only: shade is still 13.8% off (worst 47.1).
- After both fixes: every view is 0.0% off.
  - Worst squares: 5.2 (rider), 4.9 (high), 2.9 (down), 7.5 (shade).
  - Channel means are within 0.3%.
- game-render `shaders` tests pass.
- openmx `world_d*` unit tests pass, including the sharp-bake test.
- `world_texture` and `world_disc_roads` pass.
- Full `cargo test`: see the done gate.

## Ruled out

- The road and rut meshes: removing them changed nothing.
- The bake's 0.2 sun floor: free06's ambient is at least 0.42, so the floor is never hit.
- Wrong modulate bytes: at the patch, [186, 184, 181] is right for light 1.49 over ambient.
- Tried and dropped: store the light map alone in the modulate page with alpha 0 as a flag, and divide by the pixel's sun on the GPU.
  - Much worse: shade view mean 0.84, 84% of squares off.
  - Not looked into. A likely reason: the page's mip chain weights colours by alpha, so alpha cannot carry a flag.
  - Reverted.

## Not verified

- Only free06 is tested on the GPU. Other disc maps are not drawn.
- Outside a light map, the near-detail offset is scaled by 1/sun. It is exact inside a light map, which covers nearly all of a disc map.
- Not looked at in the running game, only headless frames.
- Far chunks at coarser mesh levels mix the sun over bigger triangles than the bake's samples.
- Past the sharp reach, the baked page is drawn anyway.

## Reopened after B143 (2026-12-10)

- The fix had already merged. B140 was held only by the one_fps red, which B143 fixed.
- Re-ran `a_disc_map_in_a_world_is_painted_on_the_gpu_as_alone` on main: passes.
  - All four views have 0.0% of squares off. Worst squares: 5.2, 4.9, 2.9, 7.5.
- No code change in this run. The full gate runs in `done`.
