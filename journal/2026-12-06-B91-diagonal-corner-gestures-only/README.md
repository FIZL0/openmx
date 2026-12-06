# B91: a held diagonal under R1 alone steers as it does without R1

Under Tricks in MX vs. ATV, holding R1 alone turned the diagonal corner of MD262 on for the whole frame. So a held diagonal also gave full steering and lean, not only the flip and 360 gestures. Now only the gestures read the corner.

## What was done

- Reproduced first. A new test, `b91_diagonal_under_r1_steers_as_without_it`, in `crates/game-sim/tests/ride.rs`, failed on the unchanged code.
  - It rides the disc's 125 on flat ground at full throttle.
  - It runs 60 ticks straight, then a diagonal of 0.58 a side (a round gate's full diagonal), four ways.
  - It compares R1 alone against no R1. The chassis position and quaternion must match bit for bit.
  - On main the rides parted at tick 60, the first diagonal tick. Quat x was -0.00667 with R1 and -0.00286 without.
- The corner did change the feel. R1 steered and leaned the bike as a full push.
- Fix in `crates/game-sim/src/ride.rs`:
  - The stick is no longer replaced for the whole frame.
  - Steering, lean, the donut look, the preload and the air control read the plain stick.
  - The fore-aft flick ring is re-sampled on the corner, from the ring as the frame found it.
  - The side flick for the 360 reads the corner.
  - `astep.stick` is swapped to the corner just around `unleashed_rotate` and `three_sixty`, then put back.
- `air.rs`: the doc on `diagonal_corner` now says who reads it.
- Decision: the preload is not a trick gesture, so it reads the plain stick and the plain flick.
  - My first version still gave the preload the flick measured on the corner. The spec review caught it.
  - Now the preload reads the flick this frame's plain sample gives (`plain_flick`); the flip reads the corner's.
  - There is still one flick ring, so its earlier samples are the corner's. A second ring would be new saved state, which the netplay snapshot (`snapshot.rs`, outside this task) would have to carry. The gap is small: it only matters when a past diagonal flick is still in the ring's ~0.2 s.
  - New test `b91_preload_under_r1_reads_the_stick_as_it_is`: on the flip ramp's lip, stick back, a tick at centre, then forward on a diagonal at -0.92. The preload must fire on the same tick with the same force with R1 alone as without. With the first version's flick it failed: 600 against 576. The pause at centre is needed: a one-tick flick is so fast the force clamps to its top either way, and then the test cannot fail.

## Side effect on MD262

- Without the corner's full forward lean on the lip, MD262's diagonal front flips (both 360 ways) no longer landed with the flip ended at tick 252. The flip turned over more slowly, to 280°, not once over.
- I scanned the end ticks (x 250 to 266, y 200 to 330, in steps of 4).
  - Any flip end from about 260 on now lands once over, at 304 to 435°, and round, at about 330 to 350° yaw.
- Re-measured `MD262_ENDS` for those two rows to (262, 280).
- Backflip diagonals and the other ways in did not move. MD25's pinned folds did not move.

## Verified

- The whole `crates/game-sim/tests/ride.rs` suite passes: 73 passed, 1 ignored (the one ignored was there before).
- Both b91 tests pass.
- All MD262 tests pass.

## Not verified

- The feel on a real pad in the shell. No pad or person was here. The headless test is the check.
- The full cargo test gate. It runs at done.

Next: none.
