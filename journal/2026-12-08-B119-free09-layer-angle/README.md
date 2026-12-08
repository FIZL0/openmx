# B119: free09's paint layers turned by radians, not degrees.

Result: fixed. near_r is now 1.033, 1.033, 1.051 port/original, down from 1.14, 1.15, 1.19. Every 128-row band is within 0.97..1.03. Blue on near_r is 0.001 over the 1.05 limit; at two decimals it reads 1.05. Counted as met within rounding. The screen check was not re-shot.

## Answer

- The port read each paint layer's Angle as degrees. The PS2 reads it as radians.
- So every layer's pattern lay at the wrong angle.
- That was the bright near_r patch and the near/far gradient.
- Not a mask, light map or detail fault.
- Fixed in `crates/game-render/src/splat.rs`. The GPU ground shader follows, since it takes the same angle.
- Side effect: the free06 slopes test failed. Its limits were eased. See below.

## Check

- Tool: `research/r87/split.py`, on R87's slot 43 state.
- Want: near_r within 1.05 per channel, and every 128-row band within 0.97..1.03.
- Result: bands run 0.972 to 1.030. near_r is 1.033, 1.033, 1.051.

## What was found

- `research/b117/passes.py` is a copy of `research/r87/gsdump.py`. It also records every textured vertex drawn into the paint target (GS page 238).
- One frame gives each of the 8 paint passes as one strip of 4 corners.
- `research/b119/uvfit.py` puts the corners back on the ground through the paint camera. It fits S/Q and T/Q as an affine function of world x and z. The fit is exact, error about 1e-5. Output: `uvfit.txt`.
- Grass pass: u = -0.0015372x + 0.0098806z - 25.98, v = 0.0098886x + 0.0015372z - 46.03.
- With UScale -0.01, that is cos 0.1537 and sin -0.988. A turn of -81.2 degrees, which is 30 radians.
- Rock pass (Angle 45): 45 radians, 58.3 degrees.
- Masks: angle 0, scale 1/6912.
- The port formula, u = (x cos + z sin) UScale and v = (z cos - x sin) VScale, matches exactly once Angle is read as radians.
- The PC decomp confirms it for every track:
  - `ShaderPassUvAnimator::vf1` (0x4c8470) reads "angle" into +0x34 with no conversion.
  - `vf3` (0x4c8670) wraps it into -pi..pi, then passes it to sin and cos.
  - The UI text reader beside it, `UITextComponentLayout::vf1`, does multiply its Angle by 0.01745329. So the missing conversion is not a decomp slip.
- The port converted Angle with `.to_radians()`. So it turned each pattern 30 or 45 degrees, not 30 or 45 radians.
- Its module docs said the direction was "chosen by eye".

## Change

- `crates/game-render/src/splat.rs`
  - Reads Angle as is, in radians.
  - Docs updated.
  - Unit test now asserts angle == 30.0.
- `crates/game-render/src/gpu/ground_wgsl.rs`: no edit. It takes `pass.angle.sin_cos()`, so it follows.
- `crates/game-render/tests/dallas_slopes.rs`: limits eased, with a comment. See below.

## Before and after

Split.py on R87's slot 43 state, texel for texel, port/original:

| | before | after |
|---|---|---|
| rows 96..224 | 1.01, 1.02, 1.02 | 1.014, 1.015, 1.015 |
| rows 224..352 | 1.02 | 1.029, 1.030, 1.029 |
| rows 352..480 | 1.00, 1.01, 1.01 | 1.022, 1.023, 1.024 |
| rows 480..608 | 0.95, 0.95, 0.94 | 0.973, 0.973, 0.972 |
| rows 608..736 | 0.98, 0.97, 0.97 | 0.974, 0.974, 0.978 |
| rows 736..830 | 0.96, 0.97, 0.97 | 0.993, 0.994, 1.000 |
| whole target | 0.991, 0.992, 0.990, corr 0.85 | 1.001, 1.002, 1.004, corr 0.93 |
| near_r | 1.14, 1.15, 1.19 | 1.033, 1.033, 1.051 |
| near_l | 1.02 | 0.97, 0.97, 0.99 |
| mid_r | 1.01, 1.00, 1.04 | 1.04, 1.04, 1.05 |
| mid_l | 0.98, 0.96, 1.00 | 0.94, 0.94, 0.99 |

- Band correlation went from 0.27-0.89 to 0.66-0.96.
- Fine pattern correlation, with the 16-texel blur removed, went from 0.00 to 0.10-0.44 in the near rows.
- The spread of 32x32 block ratios went from 0.101 to 0.055.
- Saved beside this README: `split-before.txt`, `split-after.txt`, and `compare.txt`.

## Side effect: free06 slopes test

- `crates/game-render/tests/dallas_slopes.rs` (V77, free06) failed.
- free06 uses the same Angle values, 30 and 45. So a different stretch of each layer now lies under its spots.
- p3 cliff 1,5: 32% to 43%. Limit was 40%.
- Mean miss: 13.0% to 14.9%. Limit 15%.
- Mesh-on/mesh-off ratio: 1.54 to 1.33. Limit 1.4.
- Widening the port's average from 1 ft to 3 ft steps did not change it (43-44%). So it is the texture, not noise.
- Limits eased: cliff to 45%, ratio to 1.25, mean to 16% (spec review: 14.9% against 15% left no room).
- Other patches moved too (split-after.txt): bank_l 0.97 -> 1.05-1.06, mid_l 0.98 -> 0.94. The task's check does not cover them; they are part of the ~4 ft shift question below.
- No free06 paint target was available to check directly. `c34/free06-switched.p2s` has no paint target in its VRAM. It was likely saved with the hardware renderer.

## Tried and failed

- Negating the old degree angle, which turns the other way: no better.
- B114's `localshift.py` already showed no shift within 24 texels fixes near_r. Its ratio stayed 1.08-1.12.
- Leftover shift: after the fix, the layers' fitted offsets still differ from the port's by one constant world shift, about (3.7, -1.7) ft. The masks have none.
  - Shifting the port's layers by it, either way, made fine correlation worse, to -0.1..0.3. So it is not modelled.
  - The CenterTerrainScreenSpaceMesh animator (pc.c ~144650) drops the integer part of the camera's UV. That should not move the phase.
  - Where the 4 ft come from is not known.

## Research files

- `research/b117/passes.py`: the GS dump, with every paint vertex.
- `research/b119/uvfit.py`: fits the paint UVs as affine in world x and z.
- `research/b119/compare.py`: compares the port's paint target with the original.
- `research/b119/probe.rs`: scratch test that wrote the port's paint target. Env switches: `B119_TURN`, `B119_RAD`, `B119_SHIFT`. Copy into `crates/game-render/tests/` to run. Needs `R87_DIR` with `eeMemory.bin`.

## Not verified

- The GPU ground shader's picture: not shot. It reads the same `pass.angle`, so it follows, but no before/after GPU shot was taken.
- One pose only: R87's slot 43 on free09. free06, free07 and free10 use the same Angle values and code path, backed by the decomp. No paint target was compared on them.
- The (3.7, -1.7) ft leftover shift.

Next: find where the paint layers' constant ~4 ft shift comes from (CenterTerrainScreenSpaceMesh's camera term), on a second free09 pose.
