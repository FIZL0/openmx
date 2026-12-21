# B156: software world paints a disc map's sharp splat per pixel

## Answer

Fixed. A world's disc map in software now gets its blotches back. The right patch of the world software frame, against free09 alone in software, went from r 0.07 to 0.94.

## Result

The brief's check (world software right patch against alone software), run on main's code before the fix, fails: r 0.073 and 0.105, not "well above 0.1". After the fix it passes.

- Early right patch: r 0.073 before, 0.939 after (at (0,0)).
- Late right patch: r 0.105 before, 0.932 after (at (0,0)).
- Left patch: 0.962 / 0.953 before, 0.989 / 0.993 after.
- Before the fix, the world's software ground looked near-plain olive. Alone it showed brown blotches.
- Against the original's frame, the world's software right patch is now 0.289 / 0.312. Free09 alone in software gives 0.289 / 0.304.
- World GPU is unchanged (0.717 / 0.709).
- Raw output: `compare-before.txt` and `compare-after.txt` in this folder.

## Why it failed

- The software world path read only the baked pages (about 4.5 ft a pixel).
- The GPU runs the sharp splat per pixel and multiplies it by the modulate pages (MD35).
- Software never did that step, so its blotches were lost.

## What changed

- `crates/game-render/src/terrain.rs`: new `WorldPaint::paint_sharp(x, z, depth)`.
  - For a map with a sharp splat, it runs `Splat::paint_at` (with road meshes, at the paint depth) and multiplies by the modulate page.
  - It decodes that page with a new `modulation_of(byte)`, the inverse of `modulation_byte`.
  - Maps with no sharp splat, or with modulate pages that are let go (P283), use the baked paint.
  - `paint` and `paint_sharp` share a new private `blended` for the join blend.
- `crates/openmx/src/world_dress.rs`, `draw_ground`: the software paint calls `paint_sharp`, with the paint depth from the camera. This matches what `Ground::draw` does for a map alone.
- New test `world_dress::tests::a_worlds_software_paint_runs_a_disc_maps_splat_per_pixel`.
  - A 2 ft checker splat. `paint_sharp` must match the splat's own paint within 1. The baked paint must be off by more than 60.
  - The test does not compile on main, because `paint_sharp` is new.
  - It passes with the sharp-bake test and game-render's 12 terrain tests.

## How it was checked

- Built release.
- Ran `./kit display sh research/t52/shoot.sh <dir>`.
- Ran `research/t43/ground_shift.py --height 480` on alone-sw and world-sw.
- Ran `compare.sh` for the world GPU and world software against the original.

## Not verified

- No near-detail map in the software world paint. Software alone has none either, so it matches alone, not the GPU.
- The GPU's sharp reach fade (F97) is not copied. Software runs the splat everywhere, which is the GPU default (SHARP_EVERYWHERE).
- In shade, paint over 255 before the sun is still clipped in software. `draw_world`'s paint is bytes. This is the same as before; it is B140's cause 1 on the software side.
- Wrapped worlds' copies take the paint depth from the main camera, not the moved one. This only changes how soft far copies look.
- Software frame time was not measured. It does the same per-pixel splat work as a map alone in software.
- Only free09 in `world_mxu_free`, at two poses, was checked.
- The full `cargo test` gate runs in `done`.
- Release pictures were kept in a scratch folder, not in this journal.
