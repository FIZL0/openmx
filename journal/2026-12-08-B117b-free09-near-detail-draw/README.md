# B117b: free09's near-ground detail pass, drawn

Result: fixed. reproduced: yes (before/after port shots at B113's pose, below).

Before: [before.jpg](before.jpg)
After: [after.jpg](after.jpg)

## Answer

- The port now draws the near-ground detail pass that B117 found but did not draw.
- The texture is `free09_d.pst` from the disc.
- Near ground (under 448 ft from the eye) gets the detail. Farther ground does not.
- On the B107 boxes, the after shot is 0.94 of the before shot. The check range was 0.92 to 0.96.

## What was done

- Found the texture.
  - `research/b117b/texture.py` runs `research/b117/passes.py` on R87's GS dump.
  - It takes the texture and palette uploads where the pass drew (TBP 15010, CLUT 15693).
  - It compares their colour histograms with every 256x256 `.pst` in free09's archives.
  - `free09_d.pst` matches at distance 0.0000. The next best is 0.96.
  - Mean colour is 19, 19, 19, mean alpha 9.15 (0.0715 of 128).
  - The histogram ignores order, so the GS swizzle does not matter.
- Why that name.
  - free09's `terrainusescreenspace.psm` has `textureMap_2` empty.
  - So the port takes `<track>_d.pst`, as it already does for mod tracks.
  - The same file gives TerrainColor 128 and DetailReplacementColor 116.
- Repeat.
  - `free09.scn` has DetailMapTilingMultiplier 24. The dump's u is x/24.
  - So the repeat is the multiplier in feet, 24 ft per repeat.
  - The port reads the number from the scene.
- Near and far.
  - B113's LOD number, 9 x 280 x 16 x 4 / distance, against threshold 360, gives 448 ft.
  - Each 144-ft leaf (16 samples x 9 ft) is checked. Its nearest point is taken at the pixel's own height.
  - Under 448 ft: paint times TerrainColor/128, then detail blended as (Cs-Cd)*As+Cd. Each step is floored, as the GS does it.
  - Over 448 ft: paint times 116/128, no detail.
- Code.
  - `crates/game-render/src/splat.rs`: `NearDetail` (load, `is_near`, `over` as a CPU reference, `gs_map`). `Splat.near` is set in `Splat::load`.
  - `crates/game-render/src/gpu/ground_wgsl.rs`: `near_detail_wgsl` is appended to the lone-track ground shader, after the layers.
  - `crates/game-render/src/gpu/ground.rs`: binds it, lone track only.
  - `crates/game-render/src/gpu/paint.rs`: `upload_near_detail` uploads the disc's own mip levels with GS alpha.
  - Other files that build `Splat` by hand now set `near: None`: `gpu/tests/shaders.rs`, `tests/ground_mesh_views.rs`, openmx's `tests/world_texture.rs` and `tests/menu.rs`, and `world_dress.rs`.
- Tests.
  - `splat.rs`: `near_leaves_get_the_detail_map_and_far_ones_the_replacement_colour`.
  - `splat.rs`: `free09s_near_detail_is_its_d_map`. Uses the disc. Checks colours, 256x256, mean alpha 0.0715, scene multiplier 24.
  - `gpu/tests/shaders.rs`: `the_near_detail_pass_is_written_out_after_the_paint`. Parses and validates the shader with naga.
- Shots.
  - Command: `openmx --track free09 --headless --frames 12 --shot X.png --shot-frame 5 --shot-pose 4309.890,215.024,3305.229,0.010,-18.47,85 --size 640x448 --overlay none --no-sound`.
  - Before: built from the branch start, 4f69f4f5f. After: with this change.
  - `research/b117b/patches.py BEFORE AFTER` prints after/before per B107 box.

| Box | After / before |
|---|---|
| near_l | 0.937 |
| near_r | 0.943 |
| mid_r | 0.936 |
| mid_l | 0.940 |
| bank_l | 0.933 (not in the check; about 292 ft, so near) |

- Patch means, before to after (R, G, B):
  - near_l: 75.8, 73.4, 60.3 to 71.0, 68.8, 56.5
  - near_r: 95.8, 93.0, 75.2 to 90.3, 87.7, 70.8
  - mid_r: 88.7, 86.2, 67.5 to 83.0, 80.7, 63.2
  - mid_l: 70.1, 68.4, 55.0 to 65.9, 64.3, 51.8
- R87 had predicted 0.94 to 0.95 for this pass.

## What failed / changed on the way

- The repeat was first a constant 24. After reading `free09.scn`, it reads the scene's number. The shots after the change are the same.
- A throwaway probe test listed the archives' `psm` and `pst` files. It was deleted.

## Choices the brief left open

- Detail map filtering uses the hardware mip levels, not the GS's K=-100 LOD.
- No filter-loss correction for the detail map. Its alpha mean is 9, so the GS's floored bilinear loses well under a level of the pass's effect.
- The leaf box is taken at the pixel's own height, because the shader has no leaf heights.
- Leaves are aligned to multiples of 144 ft from the terrain's origin at 0.

## Follow-ups filed

- F115: free09 inside a streamed world. The world ground shader does not draw the near detail yet.
- R89: mod tracks' detail repeat. `Pages::with_detail` uses spacing x multiplier (216 ft for 24). The GS dump reads as multiplier in feet.

## Not verified

- The port's shot against the original's screen. Only the port's before and after were compared, as the check asks.
- The leaf origin at 0, and the pixel-height distance. The 448 ft edge could sit up to one leaf off from the original's. Not compared with the dump's leaf colours.
- The GS's mip level for the detail map.
- Other tracks with `terrainusescreenspace.psm` (free06, free07, free10, and others) also get the pass now, from their own `psm` and `_d` map. Only free09 was shot.
- The software (CPU) renderer does not draw it. `NearDetail::over` is a reference only.
- The 1.5 ft v offset from B117's journal is not applied. The port uses v = z/24.
