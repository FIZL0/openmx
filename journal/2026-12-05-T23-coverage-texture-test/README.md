# T23 — the coverage texture test no longer races the clock

The test `a_texture_keeping_its_coverage_is_made_off_the_frame` no longer checks wall-clock time. It failed under load in S511's merge gate and passed alone.

## What was done

- The shared helper `big_textures_are_made_off_the_frame` in crates/game-render/tests/upload_budget.rs now checks a count, not the clock.
- The first frame back must upload 0 textures. The first upload of a frame always goes, so a frame that made a texture's levels itself would upload at least one. With every slow texture handed to the mips thread, it uploads none.
- The helper also serves `a_big_plain_texture_is_made_off_the_frame`, so both big-texture tests use the count.
- The upload time is only printed now. The old `textures < TILES` check is gone; 0 is stronger.
- Why it failed: the gate log showed "first frame back: 0 of 6 textures in 51.555419ms" against a 40 ms line. The time went to copying six 1024² textures (4 MB each) for the mips thread, plus preemption under load. Alone it took 29.7 ms here.
- Checked: `cargo test -p game-render --test upload_budget` passes (4 tests).
- Mutation check: forcing every texture to be made in the frame (slow = false in gpu.rs model_within) fails both big-texture tests with "the first frame back made 1 of 6 textures' levels in the frame" (784 ms for the coverage one). Source restored.

## Tried that failed

- Nothing.

## Not verified

- The test under a loaded gate again. No way to reproduce the gate's load here. The new check counts uploads and does not read the clock, so load cannot change it.

## Next

- The first frame back still copies all six 4 MB textures for the thread, unbudgeted (about 30 ms here alone).
- If that matters on the iPhone, the copy could share the texture (Arc) instead. Not measured on a phone, not filed.
