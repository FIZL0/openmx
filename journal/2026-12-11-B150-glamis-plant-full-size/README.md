# B150: Glamis' bushes read their full-size texture on the GPU, as the original does

Result: partial. Far bushes now draw where the original's do, but leaf edges still speckle next to the original's, and mips are not the cause of what is left.

## Answer

- The original reads only the full-size leaf texture for these plants. `nat03eco.psm` names no mipmap levels.
- The port's GPU path read smaller, made-up levels. Their alpha, mixed with the clear texels around each leaf, fell under the alpha test (cutoff 242). Leaf edges broke up, and far bushes drew nothing.
- Now a blended cut-out with no levels in its `.psm` reads its full-size texture. Crisp foliage keeps its own levels.
- Follows R94 (`journal/2026-12-10-R94-glamis-plant-edges`).
- Mips explain the vanishing far bushes. They do not explain the speckle close up.

## Proof

- New test `crates/game-render/tests/full_size_leaves.rs`: a blended leaf card with no levels, 48 px across at about 83 ft.
  - Before the fix: 0 of 2304 pixels drawn. Fails.
  - After: 512 of 2304 drawn. Passes, close to the chequer's real share.
- Shots at centre-e (pose 2880, 459.7345, 2880, -90, -8, 85; 640x480; `--graphics original --foliage original --renderer gpu`):
  - Before: the bushes almost all vanish.
  - After: they stand where the original's do.
  - `centre-e-original-before-after.jpg`: left the original (software renderer, `nat03-r92-sw`), middle the port before, right after.
  - `centre-e-bushes-zoom.png`: 3x zoom of the near bushes. Columns: original, before, after. Top row Crisp foliage, bottom row Original foliage.
- `centre-e-bushes-no-fade.png`: the same 3x zoom, Original foliage. Columns: the original, the port after the fix, and the port after the fix with `--plants original` too (no plant fade dither). The last reads full size with no dither, and its leaf edges still speckle. So the mips are not the whole story close up.

## What changed

- `gpu/mips.rs`: new `full_size_only(surface)`. It is true for a blended, not additive, cut-out whose `.psm` names no levels and that does not keep its coverage.
- `gpu/materials.rs`: `lod_uniform` gives such a material a new flag bit, FULL_SIZE (1<<10), plus the phone cap and replacement levels. This file was not in the task's file list, but the flag is set there.
- `gpu/wgsl.rs`: the mesh fragment shader reads with `textureSampleLevel` at a level no smaller than the disc's full size. On a phone with a capped level count, or with a larger replacement, levels above that may still be read.
- `gpu/wgsl.rs`: the shadow pass (`fs_shadow`) takes the same full-size read, through the shared WGSL function `full_size_read`.
- Unit test `gpu/tests/mips.rs` `a_blended_cut_out_with_no_levels_reads_its_full_size`.

## Why Crisp stays

- Tried first: full size for Crisp too. It made the V85 test `texture_lod::a_leaf_card_walked_from_far_to_near_sharpens_without_a_step` fail. Reading level 0 alone aliases as a bush nears (coverage step 0.043 at 25.5 ft against a 0.04 bound; colour 4.84 against 2.5; detail 2.58 against 2.2).
- Crisp is our own default and its levels are made to keep coverage, so it keeps them.

## Tests

- `full_size_leaves`: pass.
- `texture_lod`: pass.
- `ecosystem`: pass.
- Game-render lib `gpu::` unit tests (51): pass.
- Texture check: `Nat03eco.pst` is 512x256. Alpha is mostly 0 or near 255, with soft edges.

## Not verified

- Leaf edges still look stippled next to the original in both foliage modes. The plant fade dither (`Lod::Smooth`, 4x4 pattern) is not the whole cause either, since the speckle stays with `--plants original`. Not changed here.
- Likely next lead, not checked: what the original does with a texel that fails the alpha test. `nat03eco.psm` names no fail mode. The port takes "fail draws nothing" (`Surface::of`, `fail_keeps_color` false). If MX vs. ATV's default keeps failed texels in colour (blended, no depth), soft leaf edges would be drawn and look solid. Needs the original's default material read, or a GS dump of the draw (TEST register AFAIL).
- No GS dump of the original on hardware. The claim that it reads level 0 only comes from the `.psm` having no mipmap words.
- Plant shadows not compared in a picture.
- Phone with capped levels: not run. Only reasoned through the shader.
