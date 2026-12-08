# B116 — GPU paint layers hold the disc's own mip levels on both paths

Result: the GPU paint now uses the disc's own mip levels on both paths. The old test reference was wrong, not the GPU. A full world render check is still open.

## Answer

- The GPU paint layers now hold the disc's own mip levels, on the single-track path and the world path.
- The test's expected road colour was the thing that was wrong.
- The cause was not alpha weighting, and not `filter_loss`.
- Against the CPU paint at the same depth, disc levels match the light map.

## Cause

- `ground_meshes` built its expected GPU road colour from a light factor: GPU bare paint divided by CPU full-size paint.
- The GPU reads the layers at the paint camera's mip levels. From the test's eye at 300 ft, that is about 230 ft of paint depth, several levels down.
- Box levels matched the full-size paint at free06's road point by luck (GPU bare 169, CPU full 168). So the light came out about 1.0.
- Disc levels gave 178. So the light came out 1.06. The expected road rose to 117.6, while the road pixel stayed at 112.
- Against the CPU paint at the same depth (`Splat::paint_passes_at`), disc levels match the light map:
  - free06 road point: 1.06–1.07, against a light of 1.070.
  - free06 off point: 1.20–1.23, against 1.242.
  - free09: 1.16–1.18 against 1.180, and 1.18–1.22 against 1.211.
- With box levels, free06's road point was about 1.01. That is 6% dark.

## Change

- `crates/game-render/src/gpu/paint.rs`, `upload_splat_layer`: the single-track path uploads `Splat::gs_layer`'s picture plus the disc's own smaller levels.
  - It uses `Mips::of_levels(SOLID_MIPS)`: the disc levels, then plain box halvings (`solid_mips`).
  - That is the same chain the CPU paint (`splat::Mip`) reads.
  - Before: `Mips::of(t, 0)`, alpha-weighted box levels.
- `upload_world_paged`'s splat array now uploads `world_splat_gs_layers` (each `gs_layer`) through `upload_splat_array`.
- New `crates/game-render/src/gpu/mips.rs`, `splat_layer_mips`, gives each layer its levels:
  - A layer the array's size takes its own chain.
  - A bigger layer starts at the level that matches the array's size.
  - A smaller layer is resampled up. From its own size down, it is its own chain again.
  - Other shapes are resampled with box levels.
- `upload_array_shaped` now shares a new `upload_array_of` with it.

## Checks (before and after)

- `ground_meshes` now measures against the CPU paint at the GPU's paint depth.
- New assert: the GPU's bare paint at both points is within 10 of the CPU paint at depth, times the light map.
- Box levels: the assert fails.
  - Message: "free06: the GPU's bare paint at [3060.9, 3258.8] is [169, 142, 109], the CPU's lit [179.8, 149.8, 115.6]".
- Disc levels: the assert passes. free06 bare is [178, 150, 116].
- New unit test `gpu::mips::splat_levels::the_gpus_paint_layers_hold_the_discs_own_levels` (free06 and free09; needs the disc):
  - The single-track levels equal the CPU chain's disc levels, byte for byte.
  - Every level of the world array's layer is within 1 of the CPU chain's mean, per channel.
  - With the old world upload (`page_layer_mips`), it fails: "free06 layer 4 at 128x128: the world's [74.87, 62.08, 46.40, 128], the CPU's [73.74, 60.96, 45.31, 128]".
  - With `splat_layer_mips`, it passes.

## Tried and set aside

- Nothing failed beyond the checks above.
- The brief's numbers (GPU 113 against expected 126; main at 14.6 of 16) no longer show on this base.
- On this base, the old code gave road 111 against expected 111.7.
- With disc levels, the road was 112 against expected 117.6. Both are inside the limit of 16.
- The bare-paint lift (169 to 178) did reproduce exactly.

## Seen, not this task

- free06's GPU road pixel is still about 6 below expected (112 against 117.6).
- Likely cause: the road mesh's own texture level on the GPU, against the CPU's full-size road.
- It is within the test's 16.

## Not verified

- No GPU render of a world with a disc map's baked page, compared with the single-track paint. That was the requested check.
- Instead, I checked the level data the world array uploads. Its means sit within a level of the CPU chain.
- A full world render test needs a `WorldPaint` built from disc maps. No existing test builds one.
- Non-square layers smaller than the world array fall back to box levels of a resample.
- None on free06 or free09 hit that path. The test would have panicked. Other tracks were not checked.
