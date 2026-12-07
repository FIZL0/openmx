# T27: test that a ride's end stops a pad's rumble.

## What it checks

- B83a tested the rumble stop only at the Seats level (`tests/rumble.rs`).
- Nothing tested that the ride loop's end stops the rumble on a real pad.
- New test: `a_ride_ending_in_a_wreck_stops_the_pads_rumble` in `crates/openmx/tests/ride_end_rumble.rs`.
- It builds a uinput pad, as `tests/rumble.rs` does.
- It runs the shell headless: `--headless --track free06 --play wreck.tape --frames 240 --pad /dev/input/jsN --pads 0`.
- The tape holds the gas. From tick 61 it holds the No Hander, so the bike wrecks on landing (wreck reason 5).

## Why the stop is hard to see

- A taped ride never reads the seats.
- So nothing stops the rumble when its timer runs out.
- The first stop comes from one of two places: the ride's end, or the pad being let go.

## How the test tells them apart

- uinput stamps events on the monotonic clock.
- The test reads the shell's stdout line by line.
- It notes the monotonic time when the `ride hash` line is read. That line prints after the ride loop.
- The stop must be stamped before that line.
- With the ride-end stop, it always is. The stop is written before the line.
- Without it, the stop comes in teardown, about 35 ms after the line.

## Product change

- File: `crates/openmx/src/main/ride.rs`, the window-and-pad block.
- Before: `--headless` opened no seats, so `--pad` did nothing headless.
- Now: a headless ride with `--pad` opens that pad and reads the seats once.
- So the pad holds its `--pads` seat from the first tick, even under a tape.
- A tape reads no seats, and seats are only filled by a read.
- Headless rides without `--pad` are unchanged.

## Tried and failed

- First run: the pad said "none found". Headless opened no seats.
- Next run: the pad opened but never got a seat under a tape. The one read at open fixed it.
- First check: the gap between the first stop and the erase of the effect (at least 2 ms).
- It passed even with the ride-end stop removed.
- As the pad is let go, the shell's own stop comes about 15 ms before the erase. The js node's close takes that long.
- The `ride hash` line check replaced it.

## Proof

- With the stop: passes. Six runs, 2.3 to 5.5 s each.
- With the ride-end `stop_rumbles` removed: fails.
- The failure reads: "stop 904 ms after the play, the ride's last line read 869 ms after it, the pad let go 918 ms after it".
- Without `/dev/uinput`: skips. Run under bwrap with `/dev/uinput` replaced by `/dev/null`, it prints "skipped: /dev/uinput is not writable here" and passes.
- It also skips without a disc (`Disc::open_configured`), without a joydev js node, or when the nodes do not open.

## Not verified

- "Quit to menu" was not driven. The front end needs a window, and a headless ride has none.
- Quitting to the menu breaks out of the same ride loop (`leave = Leave::Menu; break`).
- So it passes the same stop call that the test covers.
- A false pass is possible only if the test's read of the `ride hash` line lags the shell by more than about 30 ms under heavy load.
- A false fail is not possible from load.

Next: none
