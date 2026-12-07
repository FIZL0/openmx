# T29: make models_given_back_draw_again_on_the_next_frame robust.

## What it raced

- Wall-clock time.
- After a give-back (`Renderer::give_back_models`), frames upload under a 4 ms budget (`LAZY_UPLOADS_A_FRAME` in `crates/game-render/src/gpu.rs`).
- The test asserted all three walls (3 models, 3 materials, 3 textures) were back after ONE frame.
- On a loaded machine the uploads took longer than 4 ms, so only part came back. "Uploaded again as drawn" failed.

## Fix

- Only `crates/game-render/tests/give_back.rs` changed.
- Draw frames until everything is uploaded again. The bound is a frame count (`FRAMES_TO_COME_BACK = 12`), not time.
- Each budgeted frame makes at least one upload. The budget only counts as spent once something was uploaded.
- There are six uploads, so 12 frames is never reached by a working renderer.
- Then compare the picture to the one before, byte for byte, as before.
- The second give-back uses the same loop.
- No timeout was widened. The product code is unchanged.

## Proof

- Set `LAZY_UPLOADS_A_FRAME` to 0 ms locally. That gives one upload per frame, the worst load.
- Old test: failed with "uploaded again as drawn, left (0,0,1) right (3,3,3)". Same failure as B102's gate.
- New test: passed.
- Budget put back to 4 ms. Normal run passes (2 tests ok).

## Found along the way

- Sibling test `many_models_given_back_come_back_over_frames` also fails at 0 ms budget.
- Its bound `frames < 400` assumes about 2 uploads a frame.
- Filed as T31 (low). Not fixed here.

## Not verified

- The new test was not run under the real merge-gate load. The 0 ms budget stands in for it.

## Next

- T31 for the sibling test.
