# B137: the game looked blurry at 100% resolution

## Summary

- User report 2026-12-09: the free09 road at 1600x720, 100% scale. Everything was soft: ground, road lines, trees, rider. The HUD was sharp. Their picture is `research/b137/user-1600x720.png`.
- Cause: not the mips. It was B93b's display blend (landed 2026-12-06).
  - Each pixel is half itself and half the pixel one PS2 pixel up and left.
  - One PS2 pixel is frame/640 x frame/448 target pixels. At 1600x720 the second picture sat 2.5 x 1.6 pixels away.
  - So the whole 3D picture was doubled.
  - The HUD is drawn after the blend. That is why it stayed sharp.
- Fix 1 (the cause): `crates/game-render/src/gpu/scale.rs`, `display_blend_offset`.
  - The offset is one PS2 pixel, but never more than one rendered pixel.
  - At 640x448 and under, nothing changes. B93b's test and captures still match.
- Fix 2 (asked by the brief, no effect on this shot):
  - `crates/game-render/src/gpu/mips.rs`, `levels_over_original`, and the model shader in `gpu/wgsl.rs`.
  - The GS's depth level (B101a) is lowered by log2(render height / 448) when the render is taller than 448 lines.
  - The value is passed in the view uniform's `forward.w` (`gpu/views.rs`).

## Reproduced

- Spot: free09, `--trace-at 4462,4060,352`. That is on the road's centre line, facing up it.
- Scripts:
  - `research/b137/shot.sh` takes the shot.
  - `research/b137/sharp.sh` gives mean |Laplacian| x1000 of three crops. Higher is sharper.
- Bisect: done with temporary env switches in one build. Old commits were not built. The switches were removed before commit.
  - One turned the display blend off.
  - One turned the model mip floor (B101a) off.
  - One turned the paint mip floor (V97/B114) off.

Table: whole frame / road band / rider box.

- main: 4.47 / 3.05 / 10.26 (`research/b137/main-1600x720.png`)
- display blend off: 7.44 / 3.57 / 17.00 (`research/b137/no-blend-1600x720.png`; stands in for "before B93b")
- model mip floor off: 4.47 / 3.05 / 10.26 (no change)
- paint mip floor off: 4.70 / 3.05 / 10.26 (small)
- all three off: 7.90 / 3.57 / 17.00
- after the fix: 4.96 / 3.07 / 11.47 (`research/b137/fixed-1600x720.png`)

By eye at 2x:

- main shows a doubled ghost on the rider and on the road line.
- The fix is close to blend-off, with a light 1-pixel softening left.
- The Laplacian measure is very sensitive to the finest 1-pixel detail. That is why the number moves less than the look.

Render scale: every shot's log read "render scale: 1 (auto, offscreen)". Picking 100% by hand turns the Auto preset off (`menu_pages.rs`). That stops P399's ladder, so the ladder was not the cause.

## Decisions

- Kept a 1-pixel blend over the original's size, not off. The brief's rule is "follow the render size, keep the original at its size".
  - Off would be a little sharper still (7.44 vs 4.96 by the measure).
  - Follow-up if the user still finds it soft.
- Did the brief's model-mip fix too, though it did not change this shot. At 1600x720 the depth level was already at or under the screen's own level for the rider's materials.
- Left the paint mip floor alone.
  - It is the original's paint camera (world feet, V97, October), not tied to the screen.
  - It only moved the measure 4.47 -> 4.70.
- "Before B101a" was not the right reference. B93b landed before B101a, so a shot before B101a would already be blurry. The blend-off shot is the reference.

## Tests

- New unit tests:
  - `gpu::scale::tests::the_display_blend_reads_no_further_than_a_rendered_pixel`
  - `gpu::mips::splat_levels::a_taller_render_reads_models_levels_finer`
  - They do not compile on main, because the functions are new. The before/after shots are the reproduction pair.
- Passed:
  - the `display_blend.rs` test
  - the mip and paint level tests: `a_materials_level_rule_reaches_the_shader`, `a_solid_materials_levels_are_the_discs_own`, `the_gpus_paint_layers_hold_the_discs_own_levels`, `an_opaque_materials_levels_ignore_its_alpha`, `a_mip_chain_takes_the_discs_own_levels_first`

## Review

- Spec review found that the model shader took the render size's levels off after the nearest level was picked, which left a part level. Fixed: the levels come off first, then the nearest level is picked. The shot's numbers are the same after it.
- It also asked about paint and the near detail pass. Left as they are, for the reasons under Decisions. The near detail pass adds detail and does not soften. It was not switched off on its own.

## Gate: one_fps red on main too

- The first `done` failed on `crates/openmx/tests/one_fps.rs` `nothing_is_read_or_decoded_after_the_first_frame`: "74160 bytes read" after the first frame.
- Red with main's own gpu files too, so not this change. The software renderer read 0. 10 frames read 37080, 60 and 120 frames 74160: two one-off reads, not a read a frame.
- With `MESA_SHADER_CACHE_DISABLE=true` it read 0. So it is the GPU driver loading a pipeline's entry from Mesa's disk cache, for a pipeline built after the first frame. With the cache cold, nothing is read and the test passes. That is why it passed before.
- Fix: the test's ride runs with Mesa's shader cache off. Which pipeline is built late is filed as a follow-up.

## Reopened after B145

- The second gate was red on `loading.rs` (B145), not on this change. The work merged; the task waited on B145.
- B145 landed on 2026-12-10. The task was reopened and `done` run again with no code change.

## Not verified

- The user's own windowed game and its log line. The shots were headless (offscreen) on this machine. A windowed ride here ran at 1 fps before (memory note).
- The user's spot and weather differ. Theirs is foggy. Same road, different place.
- The look on a phone, at 4K, or in split screen with the change.
- Old commits were not built. The bisect used switches in one build.
