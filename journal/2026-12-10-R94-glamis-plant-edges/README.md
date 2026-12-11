# R94: MX vs. ATV Glamis (nat03) plant edges, speckled in the port, solid in the original

Result: partial. Cause narrowed to two port-side parts, none proven by a new shot. No original address or GS dump named, no port shot with solid edges made.

## Answer

- Dither (part, shown by R91's `ce-cmp.png`): the port's default `Lod::Smooth` keeps a share of a plant's pixels by a 4x4 pattern (`eco::covers`, `cover < 1` discard in the GPU fragment shader). Close to a bush that is the dissolve noise. `--plants original` removes much of it (R91 picture).
- Leaf edge (part, read from the code): what is left after `--plants original --foliage original` is the leaf texture's own edge.
  - `nat03eco.psm` has no `MipMap_1` and no filter words: only `alphaBlendingOnOff = 1`, `alphaReferenceValue = 120`. So the original reads the full-size texture only (`TextureLod::reads_levels` false) and its test is alpha > 120.
  - The port's GPU path (`gpu/wgsl.rs` `fs`, `coverage & 1` branch for `Foliage::Cutout`, else the plain `textureSample` branch) reads mip levels by screen footprint. Leaf alpha thins at coarse levels, so a leaf's edge breaks into single pixels where the original keeps a solid blob.
  - Under `Foliage::Original` the surface (`cutoff` 242, blend) takes `SOLID_MIPS` (`gpu/mips.rs` `mip_keep`), again with levels read although the material names none.
- Original address: not found. The scene's plant draw was not traced.

## What was done

- Read R91's journal and its pictures (`centre-e.pair.png`, `ce-cmp.png`).
- Read `eco.rs` (`Lod`, `Foliage`, `cut_out`, `covers`), `world.rs` `Surface::of`, `gpu/mips.rs`, `gpu/wgsl.rs` `fs`.
- Read `nat03eco.psm`.

## What failed / not done

- No new port shot and no PCSX2 run: the cause above is from code and R91's pictures, so it is a lead, not a proof.

## Not verified

- That reading only level 0 for a material with no mip words gives solid edges in the port: not tried (needs a code change, which a research task does not make). Follow-up queued.
- That the original really reads level 0 only: the `.psm` says so, no GS dump of the texture's MIPTBP/TEX1 was taken.
- The dither share of the speckle was seen only in R91's one pair (`centre-e`).
