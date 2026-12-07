# T30 — give-back test race

Made `many_models_given_back_come_back_over_frames` robust. It failed under load in B102's merge gate and passed alone.

## What was wrong

- The test raced the wall clock. After a give-back, each frame uploads within a 4 ms budget (`LAZY_UPLOADS_A_FRAME`, measured with `Instant`).
- In `model_within` (`crates/game-render/src/gpu.rs`), a model's texture goes up first. The budget is then checked again before the model itself.
- Under load, one 128-texel texture upload can take over 4 ms. The texture goes up, and the model waits for the next frame. That frame brings back 0 models.
- The test counted only models (`drawn.uploads > 0`), so that frame looked like "brought nothing back" and failed.

## What I tried and dropped

- Making a frame's first model go up whole (its textures and itself).
- It broke `a_budgeted_upload_stops_between_one_models_textures` in `tests/upload_budget.rs`. B62 stops between one model's textures on purpose, so a many-texture model can't blow the budget.
- So the renderer is right, and the test's reading was wrong. `gpu.rs` is back to its old behaviour.

## What I changed

- `crates/game-render/tests/give_back.rs`: the progress check now asserts that `gpu.uploaded()` (models, materials, textures) changes each frame. A texture alone counts.
- `crates/game-render/tests/give_back.rs`: the frame cap is now 2×WALLS. In the worst case a texture and its model each take a frame.
- `crates/game-render/src/gpu.rs`: kept the hidden `Renderer::set_upload_budget(Duration)`. Once everything is back it changes nothing. A test can set the budget left by a give-back to zero. That stands for a machine where every upload outlasts the budget, with no clock.
- `crates/game-render/tests/give_back.rs`: new test `a_frame_whose_upload_outlasts_the_budget_still_brings_something_back`. It uses 12 walls and a zero budget. Frames take turns: a wall's texture alone (0 models uploaded), then its model. Then the picture equals the one before.
- `crates/game-render/tests/give_back.rs`: the wall setup moved into a `wall_grid` helper, shared by the tests.
- No time limit was widened. The one limit made wider is the frame cap (WALLS to 2×WALLS), a count of frames: it is what the worst case, a texture and its model a frame each, needs.
- The real 4 ms budget stays in the original test on purpose: it checks P342's real behaviour. Load only makes its first-frame check ("the first frame back uploaded all 400 models") easier to pass. The zero-budget test covers the slow machine without the clock.

## Result

- The new test's first frame shows the exact state that failed the old check: 0 models uploaded.
- `give_back` (3 tests) and `upload_budget` (5 tests) pass.
- The original test reports 400 models back over 30 frames.

## Not verified

- The original test under the real gate's load. I can't make that load on demand. The zero-budget test stands in for it.
- The first-frame claim "the first frame back uploaded all 400 models" still reads the clock. It would need 400 texture uploads in 4 ms, which no machine here does.

Next: none.
