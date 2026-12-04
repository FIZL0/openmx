# P397 — the away rest is its own stage

The iPhone's away rest is its own stage, `away`, in the line a second; present is the encoding alone again. Checked on the iPhone 15 Pro.

## Cause

`GpuWindow::draw` in `crates/openmx/src/ios_gpu.rs` waits up to 100 ms (`AWAY_REST`) while the app is away. That wait was billed to the `present` stage. So frames at going away, in the background, and the first one back read about 105 ms present.

## Fix

- `GpuWindow` keeps `rested`, the time its last draw's rest took. That is the value `openmx_ios::rest_while_away` returns.
- The ride loop (`crates/openmx/src/main/ride.rs`) moves that time from `present` to a new stage `away` (`crates/openmx/src/stages.rs`). This holds whether or not a frame was drawn. It also takes the time out of the `--timings` draw count.
- `away`, like `pace`, is not frame work. It is left out of the worst frame, slow frames and peaks.
- `gpu_rested()` in `crates/openmx/src/main/frame_timing.rs` reads it. It is zero off iOS.
- `draw` now zeroes `waited` first. A frame skipped while away no longer reports the last frame's surface wait.

## History

- An earlier attempt on `wip/P397` did the same. Its merge was parked because game-sim's ai tests failed on that merge. The failure was not this change.
- `main.rs` has since been split into `main/*.rs` (C48). This attempt re-applied the change onto the new layout.

## How it was proved

- Unit test `stages::tests::an_away_rest_is_its_own_stage_and_no_work` passes.
- Built the iPhone app locally with `tools/ios-ipa.sh`.
- Installed it on the iPhone 15 Pro over `ssh omarchy-desktop` with `tools/ui-15.sh` (iFizBox).
- Started a free ride on MX Unleashed's freeride maps. Sent the app home for 6 s and back, then home again. Pulled `Documents/openmx-log.txt`.
- Results:
  - Going away: `present 1.43 away 45.82, all 56.24; worst 17.61 ms (wait 9.10, present 3.12)`.
  - Background: `present 0.40 ... away 756.92; worst 15.44 ms (input 13.73, hud 0.85)`.
  - First second back: `present 0.73 away 5.14 ... worst 56.26 ms (upload 23.77, submit 19.11) ... 21 models uploaded in the draw`.
  - Going away again: `present 0.50 away 103.62`.
- Before the change, those seconds read about 105 ms present.

## Finding

- With the rest out, the first frame back shows its real cost. Upload is 23.77 ms, well over P342's 4 ms resume budget. Filed as B62.

## Mistake

- The first commit missed the `main/*.rs` edits. `git apply --3way` staged only its own files, and `git commit` without `-a` took only those. Amended.

## Phone put back

- The phone had 0.21.0 build 6035 (a local build) before. It now has the v0.21.0 release app, build 5968.

## Not verified

- The menu and front end. They do not use the per-second stages, so they were not checked.

## Next

- B62: the first frame back's upload overrun.
