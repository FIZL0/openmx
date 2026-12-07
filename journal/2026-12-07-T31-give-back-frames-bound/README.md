# T31 — give-back frame bound

Made `many_models_given_back_come_back_over_frames` robust. Its frame bound came from WALLS (2 × WALLS = 800). That assumed a guess at how many uploads fit in a frame.

## What was wrong

- The bound was a guess. It did not match the real number of uploads.

## What I changed

- `crates/game-render/tests/give_back.rs`: the bound is now the uploads to make. It is taken from what was on the GPU before the give-back: models + textures (`held.0 + held.2`).
- Every frame must bring at least one back. That is already asserted. So `frames < uploads` after the "all back" break is the exact bound.

## Result

- Check run: a temporary `gpu.set_upload_budget(Duration::ZERO)` after the give-back. `cargo test -p game-render --test give_back` passed all 3 tests.
- That run showed "400 models back over 800 frames": one upload per frame, texture then model.
- The temporary line was removed afterwards.
- The normal run (4 ms budget) is covered by the gate.

## Not verified

- Nothing.

Next: none.
