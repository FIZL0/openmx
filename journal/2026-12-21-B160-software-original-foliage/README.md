# B160: software renderer reads Glamis' original-foliage bushes bilinearly

Result: fixed. Reproduced: yes.

## Bug

- MX vs. ATV Glamis (nat03), centre-e, software renderer, `--plants original --foliage original`: the hill bushes broke into bright single-pixel dots and holes.
- The GPU drew the same bushes soft and filled.

## Why it was missed before

- B150 changed only the GPU path (`gpu/mips.rs` `full_size_only`, the FULL_SIZE read in `gpu/wgsl.rs`).
- Its check shots were GPU only (`--renderer gpu`). The software renderer was never shot.
- T56's later runs shot software and saw the dots. That filed B157.
- B157 fixed the default Crisp foliage only.
- B157's bilinear try looked like it changed little. It was judged by `magick compare -metric AE`, which counted 315 pixels on the whole frame.
- Measured this time, the mean change inside a hill bush is 2.5 levels, up to 95. Most bush pixels did change, by small steps.
- A magenta test colour on the bilinear path showed every hill bush takes it.

## Cause

- Glamis' `Nat03eco.pst` (512x256) has a lot of soft alpha.
- About 88k of its 131k texels are clear. The rest spread over all 16 alpha bands. About 11k are solid.
- The GPU reads it bilinearly at its full size (B150).
- The software path read the nearest texel.
- At about three texels a pixel, nearest picks a solid or clear texel by chance.

## Proof

- A scratch harness drew one card of the real `Nat03eco.pst` with the bush surface (blend, cutoff 130, no levels) on both renderers. It compared them pixel by pixel.
- Measure: red, green and blue summed, mean over the drawn pixels.

| Card width (px) | Nearest, levels apart | Bilinear, levels apart |
|---|---|---|
| 400 | 54.8 | 1.9 |
| 250 | 53.5 | 1.8 |
| 170 | 56.7 | 2.0 |
| 120 | 52.6 | 1.9 |

- Drawn pixel counts matched within 0.5%.

## What changed

- `crates/game-render/src/world.rs`:
  - New `reads_smooth(surface)`. Same rule as the GPU's `full_size_only`: blended, not additive, tested, no levels in its .psm, does not keep coverage.
  - `tag_of` sets a new tag bit, SMOOTH (1<<29).
  - `texel_of` reads such a texture bilinearly at full size (`smooth_texel`). Along a clamped side it holds the edge texels, as the GPU's clamp does, rather than mixing in the far edge.
  - Everything else is unchanged.
- `crates/game-render/src/gpu/mips.rs`: `full_size_only` now calls `world::reads_smooth`, so the two renderers share one rule. Outside the task's file list; one line.

## Spec review

- Fixed: a clamped texture's edge mixed with its far edge (the wrap in `sample_smooth`); now held, with a test.
- Fixed: the rule was a copy of the GPU's; now one function.
- Left: the GPU's bushes are still a little fuller than software's in the shot. The one-card test puts them 3 levels apart a pixel, so what is left is in the scene, not the texel read.
- `crates/game-render/tests/software_plant_read.rs`: two new tests.
  - `a_bush_under_the_original_foliage_reads_its_full_size_bilinearly`: no GPU. Two texels magnified give grey between them. A material with levels keeps nearest.
  - `a_far_bush_under_the_original_foliage_draws_as_the_gpus`: GPU and software draw a made-up soft-alpha card at 170 px across. They sit 2.9 levels apart. With the fix disabled, they sit 139.6 apart. Both tests fail without the fix.

## Checks

- `shoot.sh` in `journal/2026-12-11-T56-glamis-solid-plant-edges`, run under `./kit display`, crop x 260-460, y 180-310, 3x: `hill-bushes-gpu-before-after-3x.jpg`.
  - Left: GPU (`gpu-orig`).
  - Middle: software on main (`sw-orig`), dotted.
  - Right: software after the fix. Softer, with far fewer lone bright dots. It looks like the GPU's. The GPU's bushes are still a little fuller.
- free06 (MX Unleashed) start, software, main vs this build: 32 pixels differ, mean 0.03 levels. The change reaches next to nothing there.
- `cargo test -p game-render` under `./kit display`: all 61 test binaries pass, 0 failed.

## Not verified

- The GPU's banners are blurrier than software's. The GPU reads the original's texture levels by depth (B101a). Not part of this task.
- Only the centre-e pose was shot. Other MX vs. ATV tracks were not shot.
- No comparison with the original's own pixels (T42's shot) for this change.
- Speed on a slow machine (T490) not measured. The bilinear read costs four texel reads a pixel, on these materials only.
- The web build's software path was not run. It uses the same code.
