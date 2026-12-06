# F100: whip_tricks 360 checks follow S467

Task F100 builds K87's approved option A. The three 360 checks in `crates/game-render/tests/whip_tricks.rs` now match S467's held 360 row. S467 caused the change, not MD248.

## What I found

- The work was already on main.
- Commit `1fab5b635` ("K87: wip — whip_tricks' 360 checks follow S467's held row") does option A.
- The fade test is now `a_360_holds_its_row_to_the_landing`. It measures hands-off-grips over the 30 frames after landing.
- The clip-twice test compares the body against `air::Spin::shown()`. It still expects two clip starts.
- The pegs test expects a ground row after landing.
- MD262 (`71ce220a2`) touched the file later.

## Check run (2026-12-05, slot s2, base 80be2a754)

- Copied `~/repos/openmx/mods/tricks` into the slot's `mods/tricks`.
- Ran `cargo test -p game-render --test whip_tricks`.
- Result: 8 passed, 0 failed.
- Passed tests include `a_360_throws_the_rider_off_the_pegs`, `a_360_taking_off_under_two_pi_plays_its_clip_twice` and `a_360_holds_its_row_to_the_landing`.
- Took 8.35 s, so the tests ran and did not skip.

## Notes

- No code change on this branch.
- The copied pack was removed after the run. It is git-ignored.
- Gates still skip these tests without the git-ignored pack. This is known.
- Nothing I tried failed.

**Not verified**: none.

Next: none.
