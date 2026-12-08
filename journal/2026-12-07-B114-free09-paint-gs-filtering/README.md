# B114: free09's paint was 5% bright; the GS's filtering explains it

Result: fixed on both whole-target checks (fit.py 1.007-1.010 on R86's target, split.py 0.990-0.992 on R87's). near_r is still bright; filed as B119. The screen check was not re-shot.

## Answer

- After B113, free09's paint was about 5% brighter than the original's paint target.
- Five causes, each proven from the disc or the GS's rules. Fixing all five brings the paint to 1.007-1.010.
- The light map was the biggest single fix. The port read its grey; the GS multiplies by its alpha.
- Full fit outputs: `fit-before.txt` and `fit-after.txt` beside this README.
- Per-band ratios still swing 0.90-1.09. That is alignment and local spread, as before.

## Check

- Tool: `research/b107/fit.py`, the "all ... ratio" line.
- Target: R86's slot 05, `/home/rycs/runs/openmx/s1/tmp/r86/target.raw`.
- Want at most 1.02 per channel.

| step | ratio (R, G, B) |
|---|---|
| main (before) | 1.050, 1.052, 1.058 |
| + the disc's own mip levels for the 8-bit layers | 1.036, 1.038, 1.042 |
| + alpha halved back exactly, GS bilinear and trilinear kept to sixteenths and rounded down | 1.022, 1.024, 1.026 |
| same, but rounding instead of floor in the lerp | 1.043, 1.046, 1.050 |
| + light map read with the GS bilinear | 1.019, 1.021, 1.023 |
| + the 4-bit detail map's own disc levels | 1.019, 1.021, 1.022 |
| + light map multiplies by the tile's alpha, not its grey | 1.007, 1.008, 1.010 |

## Texel-for-texel check (R87)

- The paint target starts at GS page 238, not 240.
- So the fit.py inputs taken from 240 were 128 texels off.
- `research/r87/split.py` compares the two targets texel for texel instead.
- It lives in R87's work (slot s1) and is not on main yet.
- Run on R87's slot 43 (eeMemory.bin, GS.bin, Screenshot.png, ground.bin).
- The port's target came from `research/r87/probe.rs`.
- Saved beside this README: `split-before.txt` and `split-after.txt`.
- Whole target, port / original, before → after:
  - 1.037, 1.038, 1.041 → 0.991, 0.992, 0.990.
- 128-row bands, after:
  - rows 96..224: 1.01, 1.02, 1.02
  - rows 224..352: 1.02
  - rows 352..480: 1.00, 1.01, 1.01
  - rows 480..608: 0.95, 0.95, 0.94
  - rows 608..736: 0.98, 0.97, 0.97
  - rows 736..830: 0.96, 0.97, 0.97
- Before, the same bands ran from 1.06 down to 0.99.
- The near/far gradient (about 7%) was already there before B114.
- B114 moved the whole level down.
- Patches, after (before):
  - near_l 1.02 (1.07)
  - near_r 1.14, 1.15, 1.19 (1.22, 1.23, 1.29)
  - mid_r 1.01, 1.00, 1.04 (1.07, 1.06, 1.11)
  - mid_l 0.98, 0.96, 1.00 (1.02, 1.01, 1.05)
  - bank_l 0.97, 0.98, 0.99 (1.01, 1.03, 1.05)
- near_r is a local bright patch, not alignment.
- `research/b114/localshift.py` (new in this task) finds no shift within 24 texels that fixes it.
- The ratio at the best shift is still 1.08-1.12.
- Filed B119 for near_r and the near/far gradient.
- B116 is filed for the world path's disc mip levels.

## The five causes

- Mip levels: box halvings round half up, and drift +0.13 a level. The disc's own levels are about one level darker.
- Alpha: the .pst decoder doubles raw alpha and clamps at 255. So raw 128 becomes 255. The old ×0.5 gave 127.5. Now `gs_alpha(a) = (a+1)/2`, exact.
- Rounding: the GS rounds down. Worth about 2 points.
- Light map: read with the GS bilinear, not a plain sample.
- Detail map: its disc levels sit 0.3-0.4 alpha lower than box halvings. Its filter loss fell from 0.88 to 0.55.

## Light map proof

- All 176 `<track>_shadow_NN.psm` files on the disc are the same.
- Each is one pass, "Multiply frame buffer by source alpha":
  - inputColorA 1, B 2, alphaC 0, D 2.
  - So the output is (Cd − 0)·As + 0.
  - ShaderRGBA is 128,128,128,255.
- So the GS multiplies by `gs_alpha(a)·255 >> 7`.
- On free09: mean tile grey is 136.84. Mean GS alpha is 68.49. That gives about 135.5 after the multiply, floored.
- The port read the grey until now.

## Change

- `crates/game-render/src/splat.rs`
  - `Mip` gains `disc` (count of disc levels) and `Mip::of_levels`.
  - New `gs_alpha`, `gs_texture`, `gs_bilinear` (floored sixteenths) and floored trilinear.
  - `Splat::load` uses the disc's own levels only when the picture is the disc's, not a texture pack's.
  - New `Splat::parse_with_levels`, `Splat::gs_layer`, `Splat::filter_loss(pass)`.
  - `Shadow::strength(a)`, `Shadow::at` and `Shadow::filter_loss` read the alpha.
  - Module docs updated.
- `crates/game-render/src/pst.rs`
  - New `Texture::parse_levels_any`: 4-bit files' own levels, for the paint only.
  - Models still use `parse_levels` and box levels, so model rendering is unchanged.
- `crates/game-render/src/gpu.rs`
  - Each paint pass's shader read subtracts that pass's mean filter loss. This is in `ground_wgsl` and `splat_passes_wgsl`.
  - The 0.5× on source alpha is gone.
  - The light map texture holds `Shadow::strength`. The shader subtracts `Shadow::filter_loss`.
  - The GPU's layers keep their box mip levels, with the GS's alpha. The disc's own levels on the GPU lifted free06's GPU paint about 6% against the CPU's at its road point. That broke `ground_meshes` (GPU 113, expected 126; main passes it at 14.6 of 16). Moved to B116.
- Tests:
  - `splat`: `the_light_map_multiplies_by_its_alpha_as_the_gs_does`, `the_decoders_doubled_alpha_halves_back_exactly`, `bilinear_reads_round_down_as_the_gs_does`, `a_mip_chain_takes_the_discs_own_levels_first`.
  - `splat`: `a_light_map_row_stored_backwards_is_turned_round` now expects 127/128.
  - `pst`: `the_picture_is_the_last_mip_...` checks `parse_levels_any`.
  - `gpu`: `the_paint_program_is_written_out_as_the_shader` checks the loss subtraction and no 0.5×.

## How it was done

- Copied `research/b107/probe.rs` to `crates/game-render/tests/zz_r86_probe.rs`. Scratch, deleted after.
- Ran:
  `R86_TOP_ONLY=1 R86_DIR=<dir> cargo test --release -p game-render --test zz_r86_probe`
- Then ran:
  `python3 -I research/b107/fit.py target.raw <dir>/target.raw.top`
- Extra scratch printing in the probe: per-pass loss, disc vs box level means, raw alpha histograms, and a dump of every shadow `.psm` blend line.

## What failed

- Putting 4-bit levels into `parse_levels`. That changes model rendering (B101a). Reverted; `parse_levels_any` was used instead.

## Not verified

- No new PCSX2 picture. The checks are `fit.py` on R86's target and `split.py` on R87's slot 43. The B113 screen check (near_l, mid_l) was not re-shot.
- `split.py` is R87's work and is not on main yet.
- near_r's bright patch is not explained. B119 is open.
- The GPU uses a mean loss per pass, not a per-pixel floor. Only the CPU paint is exact. GPU and CPU paint were not compared on a real track picture.
- Both GPU paths upload splat layers as `gs_texture` but still use box mip levels. Why the disc's own levels lift free06's GPU paint is not known (B116).
- The GS's LOD fraction quantization is not modelled.
- Only free09 was measured. The light map is the same on all 176 tiles, so the change should apply to every track.

Next: B119 (near_r and the near/far gradient), B116 (the GPU's disc mip levels), R87 (split.py, not on main yet), and K89 (the 16-bit frame, still open).

## Reopened 2026-12-08 (after B98 landed)

- B114's work landed on main in merge 7093498d9 (commit 10d0025f4). Its done left the line at [~] for Needs you (missing: no new PCSX2 screen shot; GPU uses a mean filter loss per pass).
- The runner reopened it when B98 landed (commit 976cd99fa). No new work was asked.
- Checked after C49's split of gpu.rs: the paint passes still subtract `Splat::filter_loss` and the light map's loss (now in crates/game-render/src/gpu/ground_wgsl.rs, lines ~59-61, ~106, ~401-403).
- The `d.a * 255.0 * 0.5 / 128.0` left in ground_wgsl.rs (lines 342, 549) is the paged ground's detail map, not the splat paint passes B114 changed. Left as it is.
- No code change in this session. Follow-ups stay B116 and B119.

**Not verified** (this session)

No new fit.py or split.py run; the code those numbers came from is unchanged on main, only moved by C49.
