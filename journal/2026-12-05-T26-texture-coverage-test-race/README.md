# T26: `a_texture_keeping_its_coverage_is_made_off_the_frame` raced the levels thread

Next: none.

## What failed

T22's merge gate: `still not all back after 20000 frames: (0, 0, 4) of (1, 6, 6)`
(`crates/game-render/tests/upload_budget.rs`, `Ride::back`). T23 had already moved the first
frame's check from the clock to a count; this was the catch-up loop after it.

## What it raced

After a give-back, slow textures' levels (B62) are made on the renderer's own "mips" thread. A
frame never waits for it. `Ride::back` drew frames until everything was back, capped at 20 000
frames. A 160×120 frame is far quicker than making a 1024² texture's levels that keep their
coverage, so under load the thread lost the race and the cap was hit.

Shown here: test pinned to one CPU beside a busy `yes` on the same CPU, without the fix, the
cover-keeping test took 14 973 frames (cap 20 000); the plain one 935.

## Fix

- `Renderer::wait_for_levels_made_off_the_frame` (gpu.rs): blocks till the thread has made
  every level asked of it so far. Test use only; nothing in the game calls it.
- `Ride::back` calls it before each frame after the first frame back. The first frame back still
  does not wait, so the check that it made none in the frame (T23) is unchanged.
- Same load with the fix: 2 frames (cover-keeping), 3 (plain); all 4 tests pass.

## Not verified

- The full gate under real merge load is left to `done`'s gate and the next merges.
