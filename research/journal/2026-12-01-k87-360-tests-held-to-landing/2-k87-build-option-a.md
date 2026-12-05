# 2 — K87: option A built (whip_tricks' 360 checks follow S467)

Task K87, 2026-12-05. The person picked option A.

## What was done

- The build was already on wip/K87-2 (commit 1c626159a). Its two merges were parked on red game-sim
  `--test ai` tests; that was the merge worktree missing kit.toml, not this change (fixed 12-03).
- Merged wip/K87-2 into task/K87. Put plan/TODO.md and plan/DONE.md back to main's copy: the old
  branch carried an earlier `done`'s tick and two stale build tasks (F87, F90).
- whip_tricks.rs (from wip/K87-2):
  - `a_360_fades_back_to_the_airborne_row` is now `a_360_holds_its_row_to_the_landing`. It checks the
    360 row holds to the landing, leaves it at the landing (or one frame after), and measures the
    exit's fade over the 30 frames after that.
  - `a_360_taking_off_under_two_pi_plays_its_clip_twice` compares the body against
    `air::Spin::shown()`. It still expects two clip starts.
  - `a_360_throws_the_rider_off_the_pegs` expects a ground row on landing, not the airborne row.

## Check

- With ~/repos/openmx/mods/tricks copied into the slot: `cargo test -p game-render --test whip_tricks`
  passes all 7 (6.75 s). The copy was removed afterwards.

## Not verified

- none
