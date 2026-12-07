# B83a — land the rest of B83 (a wreck's rumble never stops)

## What I did

- Cherry-picked commit `e06f36c32` from branch `leftover/B83`. Not the branch itself: its base is old. It brings:
  - `crates/openmx/src/main/ride.rs`: when the ride loop ends, every pad's rumble is stopped (`Seats::stop_rumbles`). No pad rumbles on into the menus or the next load.
  - `crates/openmx/tests/rumble.rs`: `a_wreck_rumble_stops_on_a_uinput_pad` now runs in the gate (no `#[ignore]`). Without `/dev/uinput` it says "skipped" and passes. It compares times on the kernel's event clock (stop minus play), not `SystemTime`.
  - B83's journal.
- New test in `crates/openmx/tests/rumble.rs`: `a_ride_ending_with_a_rumble_stops_it_on_a_uinput_pad`.
  - A uinput pad with a js node. The seats open it as `--pad /dev/input/jsN` does, and seat it as player 1 as `--pads 0` does.
  - It asks for the wreck's rumble.
  - The ride ends (`stop_rumbles`) 0.1 s later.
  - The pad is let go 1.5 s after that.
  - It checks that the pad got play, then stop. It also checks that the stop (on the kernel clock, after the play) came before the let-go.
  - The seats are not read after the ask. So neither the let-go nor the rumble's one-second deadline can be the stop.
  - It skips (passes, and says why) without `/dev/uinput`, without joydev's js node, or when udev does not open the nodes in 5 s.

## Reproduced

- Before: the same test with the `stop_rumbles` line left out. It FAILED: "the stop came at the ride's end, not as the pad was let go: 1.600155s vs 1.600138864s". The only stop came when the pad was dropped.
- After: passes. A real run, not skipped, 1.70 s.
- This shows that without the ride-end stop, the motor runs until the pad is let go or read past its second.
- It does not drive `ride.rs` itself. The ride loop is one 9000-line async function with no test harness for its end. The call there is checked only by reading it and by the build.

## Whole tests/rumble.rs

- `cargo test -p openmx --test rumble`: 85 passed, 0 failed, 1 ignored (pad.rs's older uinput test), 1.74 s.
- Quit to menu sets the ride's leave to Menu and breaks out of the ride loop (ride.rs, loop from line 4176), so it reaches the same stop. A tape ride's mid-loop error return skips it, but the seats dropped then stop their pads anyway.

## Not verified

- The `ride.rs` call in a real ride. There is no harness for the ride loop's end. No person or real pad here.
- Quit-to-menu. It goes through the same ride loop end, so the same call covers it. It has no test of its own.
- A real Bluetooth or USB pad by hand. No pad here.

## Next

- A test that drives the shell's ride loop to its end with a uinput pad (headless ride, `--pad`), if a headless ride harness gets a way to end a ride.
