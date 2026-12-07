# T30 — give-back test race

Made `many_models_given_back_come_back_over_frames` robust. It failed under load in B102's merge gate and passed alone.

## What was wrong

- The test raced the wall clock. After a give-back, each frame uploads models within a 4 ms budget (`LAZY_UPLOADS_A_FRAME`, measured with `Instant`).
- In `model_within` (`crates/game-render/src/gpu.rs`), a model's texture went up first. The budget was then checked again before the model itself.
- Under load, one 128-texel texture upload could take over 4 ms. The texture went up, but its model waited. The frame brought back 0 models, and the test's "frame N after the give-back brought nothing back" assert failed.
- The code's own comment promised "every frame brings something back however slow one upload is". The code broke that promise.

## What I changed

- `crates/game-render/src/gpu.rs`: the frame's first model now goes up whole, its textures and itself, however long that takes. Later models still stop at the budget. The off-thread mip path (B62) is unchanged.
- `crates/game-render/src/gpu.rs`: new hidden `Renderer::set_upload_budget(Duration)`. A test can set the budget left by a give-back to zero. That stands for a slow machine, with no clock.
- `crates/game-render/tests/give_back.rs`: new test `a_frame_whose_upload_outlasts_the_budget_still_brings_a_model_back`. It uses 12 walls and a zero budget. Each frame after the give-back brings exactly 1 model and 1 texture back. Then the picture equals the one before.
- `crates/game-render/tests/give_back.rs`: the wall setup moved into a `wall_grid` helper, shared by the tests.
- No timeout was widened.

## Result

- With the fix turned off for one run, the new test fails at frame 1 with uploads 0. That is the same failure as the gate.
- With the fix on, all 3 `give_back` tests pass.
- The original test reports 400 models back over 32 frames.

## Not verified

- The original test under the real gate's load. I can't make that load on demand. The zero-budget test stands in for it.
- The first-frame claim "the first frame back uploaded all 400 models" still reads the clock. It would need 400 texture uploads in 4 ms, which no machine here does.

Next: none.
