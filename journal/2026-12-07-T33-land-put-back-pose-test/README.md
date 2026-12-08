# T33: land R85's put-back pose test

R85 compared the race put-back pose (F109) with the pose the original saves on each bike of
S282c's live sx01 race image, and left the test as a patch, since a research task lands no code.

## What I did

- Applied `journal/2026-12-07-R85-put-back-pose-compare/test.patch` as it is (it applied cleanly):
  - new `crates/game-sim/tests/ai/put_back_pose.rs` (the R85 test), mounted in `tests/ai/main.rs`;
  - `race::aim_back` is now `pub`, so the test crate can call it;
  - in `tests/ai/race_sx01.rs`, `Track` (with its `paths` and `course` fields), `quad_at`, `card_of`
    and `track_of` are now `pub(crate)` (four items, not five, as the plan note says).
- Checked that every early return in the test prints a skip (`Kit::load`, the image, `named`,
  `sx01_files` all call `skip`), so "no skip printed" means the test really ran.
- Ran `cargo test -p game-sim --test ai r85 -- --nocapture`: see the result below.

## Result

`test put_back_pose::r85_the_race_put_back_poses_are_the_originals ... ok`, no skip printed. For all
four bikes, the port's spot, facing and up match the bike's saved pose bit for bit
(`worst: spot 0 ft, facing 0, up 0`), the same as R85 found.

Slip: while waiting I started a pointless `timeout 3500 tail --pid=1 -f /dev/null` in the
background; it does nothing and ends at its own time limit.

## Not verified

none
