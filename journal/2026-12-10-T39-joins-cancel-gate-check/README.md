# T39: the gate's own red of back_while_a_worlds_joins_build, checked after B145

## What the task asked

- B145 fixed `back_while_a_worlds_joins_build_returns_to_the_pick_promptly` (tests/loading.rs).
  The test was red in the gate.
- B145 skipped the check "the gate's own red". The test passed here alone and under load.
- T39 runs that check now that B145 is on main.

## What I found

- B137's gate was the one that went red on this test (2026-12-10 08:13).
- B145 landed at 07:09. B137 was reopened after that, and its gate passed. It was merged and ticked at 08:16.
- Merges after that also passed their gates: T35, T34, T37, R90.
- T36 and T38 merged too (their tasks blocked, but the merges passed the gate).
- B137's red at 08:13 came after B145 landed at 07:09, but its branch did not have B145 yet.
- So the gate no longer reds on this test.
- Source: `.runner/events.jsonl` in the main checkout.

## What I ran

- `cargo test -p openmx --test loading -- --nocapture --test-threads 4`: 87 passed.
- The test really ran. It was not a "skipped: no disc" skip.
- It printed `world_mxu_free: back at the pick 0.02 s after Back, 1.1 s from the start`.
- The close test printed `shell gone 0.01 s after the close`.
- The aimed-step test from B145 passed too.
- No code changed.

## Tried that failed

- A full `cargo test` run here hit my 50-minute timeout before it reached the openmx crate.
- It was stuck in game-sim's tests/tick.rs: `the_frame_matches_the_original` and `the_wall_clock_matches_the_original`, "running for over 60 seconds".
- The load average was about 30, with other slots running.
- All earlier test binaries passed.
- The runner's `done` runs the gate again.

## Not verified

- The merge gates' own logs are not kept.
- So "this test ran inside those gates, not skipped for no disc" is inferred.
- The test needs the disc. B137's gate once failed on it, so the disc was probably there.
