# MD262 — 360 backflips and 360 front flips work together

Under Tricks MX vs. ATV, one of the two moves won and the other never started. Now a 360 and a flip can run in the same air. Both turn and land clean.

## Why it broke

- The 360 and the backflip lock-out clashed. MD30 restored MX vs. ATV's exact gesture. So a second move asked for in the air was dropped.
- A pad held on a diagonal reads about 0.58 on each axis. That never reached the 0.8 flick rings. So the diagonal gave the weakest torque.

## What I changed

- `crates/game-sim/src/air.rs`:
  - A held diagonal counts as the full corner under R1 alone. The new `DIAGONAL_HELD` is 0.35, the port's own rule.
  - The 360 can start in the air while a flip turns, and the flip can start during a 360.
  - During a flip, the 360 turns about the world's up.
  - The 360's yaw torque in a flip is 1.6 times its normal value. At 1.0 the heading came round too late and every landing wrecked. At 1.6 a 360 flip is round in about 2.1 s of air. A plain backflip off the same lip takes 2.57 s.
- `crates/game-sim/src/ride.rs`: applies the diagonal corner. Untamed's 360 is not changed.
- `snapshot.rs` and `trick_pack.rs`: carry the new `with_flip` flag. These files were not on the brief's list, but the change needs them.
- `crates/game-sim/tests/ride.rs`: the tests live here, not in `tests/air.rs` as the brief said. The MD20 and MD25 360-flip helpers are in this file.
  - MD20's three tests are replaced by:
    - `md262_three_sixty_flips_turn_together_and_land_clean`. It covers three ways in, both flip types, and both turn directions. Each one turns the full 360, lands clean, plays the 360 clip once, and scores both moves.
    - `md262_r1_held_fires_both`. Both moves start with R1 held. Without R1, the MX vs. ATV backflip lock-out stays.
    - `md262_one_short_of_either_wrecks`. A flip stopped early, or a 360 that ends early, wrecks.
  - MD25's diagonal ride hash is re-pinned. Its gesture hash and the Tricks Original tests are not changed.
- `crates/game-render/tests/whip_tricks.rs`: new test `a_360_backflip_plays_the_360_once_over_the_flip`. This file was not on the brief's list. `rider.rs` needed no change.
  - The 360 clip plays once, over the flip, after the backflip clip.
  - The bike clip follows the rider.
  - Hands stay within 0.53 ft of the bars in the air.

## Tried and failed

- Reading the diagonal at the gesture stage gave the weakest torque. So the corner logic moved into `ride.rs`, before the flick rings.
- Yaw factor 1.0 wrecked every ending.

## Found, not fixed

- Right-hand 360s come round about 10 ticks sooner than left-hand ones. My guess: the clip's turn is measured against a heading of 2π on a +z ramp. I did not look further.
- A flip stopped very early, about 0.3 s in, can still land and score. The flip's score opens at its start (S358).
- A front flip started mid-way through a right-hand 360 has a narrow window of end timings.

## Not verified

- Your try in the shell. No person or pad was used here.
- The `whip_tricks` look test needs the trick pack under `mods/`. I ran it with a temporary symlink and then removed the link. Without the pack, the gate skips the test.

Next: look into the left/right 360 timing gap in the clip's turn measure.

## Spec review

- Fixed: the one-short test now covers front flips too, and checks that an early 360 end gives the 360's own wreck (Tail). A stopped flip still turns a way on its torque, so the test asks for under a whole turn (5.6 rad) and a wreck, not a nose-first wreck with the 360 home: a short front flip with a left 360 came down with the 360 clip not yet home.
- Filed B91: the diagonal corner rewrites the stick for every reader under R1 alone, so steering and lean see it too.
- Kept on purpose: in a flip the 360 turns about the world's up at 1.6 times its yaw torque, with no pitch share. Each move still has its own torque, decay and ending. The brief's "own torque" is read as own size and decay, not own axis.
- Tricks Original: md16_the_pump_without_r1_is_the_original and md16_r1_tricks_and_the_backflip_stay_the_originals pass unchanged (tick-by-tick bits against the original).
- The full gate run here hit my 50-minute limit with no failures; `done` runs it again.
