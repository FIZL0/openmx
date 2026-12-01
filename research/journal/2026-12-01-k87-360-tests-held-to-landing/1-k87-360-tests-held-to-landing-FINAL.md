# 1 — K87: whip_tricks' 360 tests held to the landing (FINAL)

Task K87 (concept). 2026-12-01.

## Finding

- With `~/repos/openmx/mods/tricks` copied into the slot, `cargo test -p game-render --test whip_tricks`:
  4 passed, 3 failed — `a_360_fades_back_to_the_airborne_row` (line 375, "never faded back to the
  airborne row before the landing at 304"), `a_360_taking_off_under_two_pi_plays_its_clip_twice`
  (line 607, "frame 268: body 157 under clip state 0"), `a_360_throws_the_rider_off_the_pegs`
  (line 848, "the 360 hands back to the airborne row").
- Cause: S467 (8a04ce4c2), not MD248. `air::Spin::shown()` = `clip != 0 || (starts != 0 && active)`:
  the 360 row stays from the first clip start to the 360's end (landing, touch, yaw torque under its
  floor). On this ramp the 360 ends only at the landing, so the body never returns to the airborne row
  in the air, and runs SPIN_RIGHT after the clip state clears at coming round.

## Options (concept.html)

- A (recommended): re-aim the three checks at `shown()` — exit fade measured after the landing; clip
  test compares the body against `shown()`; the pegs test expects the ground row after landing.
- B: A plus a slot `mods/tricks` link so the pack tests run in gates.
- C: delete the three tests; `mxvatv_stunt_cross` keeps the 360's timing proved.

Next: build A once a person picks it.
