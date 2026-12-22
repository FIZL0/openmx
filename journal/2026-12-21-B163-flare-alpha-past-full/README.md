# B163: sun flares past full strength draw at their strength on the GPU renderer

Austin's moon (`mxvatv_fs02` and `mxvatv_sx05`, MoonFlare01, flareAlpha 90) draws at tint alpha
90 x 1.64 / 128 = 1.153. The GPU glow shader clamped the fragment alpha at 1, so it drew as alpha 78
(R102: 9 % short of the original in total, 18 % on the disc).

## Before (main)

- New test `an_additive_glow_past_full_strength_adds_more_light` (`crates/game-render/tests/sun_flares.rs`):
  a headless GPU frame, an opaque grey glow added at alpha 78 x 1.64 / 128 and at 90 x 1.64 / 128.
- On main's shader it failed: `alpha 90 added 230400, alpha 78 230400: 1.000 times, want 1.154`.
- R102 measured the same on Austin's moon (clamped port 2495k vs. original 2740k on sun-up).

## Fix

- `gpu/glows.rs`: the additive pipeline uses a fragment entry of its own, `fs_added`, which returns the
  colour times the unclamped alpha (only the written alpha is held to 0..1), with blend `One, One`.
  The CPU path (`glow.rs`) already folds the alpha into the colour this way.
- Below alpha 1 nothing changes: `rgb x a` added is the same sum the `SrcAlpha, One` blend gave.
- The blended (non-additive) pipeline is untouched.
- The 8-bit target clips the shader's colour at 1 before the add. That changes nothing: a source at 1
  or more added to a frame at 0 or more already reaches 1, where the sum is clipped anyway (as the
  original's GS clamps the sum). So no texel loses light it would otherwise show. (Spec review raised it.)

## After

- The same test passes (ratio 1.154). `warm_pipelines` and the lib's shader tests (WebGL2 translation
  of every shader, `fs_added` included) pass.
- Austin FMX, port (GPU, `--graphics original`, 640x480, T62's `shoot.sh`, R102's `fs02.poses`) vs.
  the original on PCSX2's software renderer (R102's shots), R102's `moon_rings.py`, no row limit:

| pose | sum r100, original / port | disc r0..r40 mean, original / port | worst ring r8..r40 |
|---|---|---|---|
| sun-up | 2734k / 2700k (-1.2 %) | 223.9 / 204.4 (-8.7 %) | r8 -8.5 % |
| sun-mid | 2745k / 2715k (-1.1 %) | 228.6 / 210.4 (-8.0 %) | r16 -8.6 % |
| sun-edge | 2810k / 2791k (-0.7 %) | 228.5 / 212.9 (-6.8 %) | r24 -8.6 % |

- Totals within 3 % and disc rings r8 to r40 within 10 % on all three poses: the check passes.
  The single centre pixel (r0) on sun-up is -11 % (215 vs. 242); it is one pixel, and the rings
  round it are within 8.5 %.
- Before the fix (R102, clamped): totals -8.3 to -9.0 %, disc 18 to 22 % low.
- Austin supercross (`mxvatv_sx05`), what R102 skipped: its toy's [SunFlare1] is the same as fs02's,
  word for word (same Position, TargetPosition, alpha 90, size 80, MoonFlare01). The port's sx05 shots
  on the same three poses give the same moon to the pixel (same sums and rings; the pictures differ
  only below the stands, the track itself). `sun-up-orig_fs02_sx05.jpg`: original fs02, port fs02, port sx05.

## Not verified

- The original's sx05 picture was not shot: it needs the PCSX2 copy driven to Austin supercross
  through the menus. Its toy flare is the same as fs02's text for text and the port draws them alike,
  so the fs02 comparison stands for it.
- The disc is still 7 to 9 % under the original (R102 saw the same with its simulated fix); not traced.
- Port shots are in the worktree's ignored `tmp/b163/` (not in git).
