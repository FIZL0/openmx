# S511 — split screen/online seats and the plane lane tick a downed rider's wreck bike among the other riders' bikes

Split screen and online seats, and the plane lane, now tick a downed rider's wreck bike among the other riders' bikes.

## What was done

- Earlier attempts wip/S511 and wip/S511-2 held the work. Commits:
  - seats' and plane lane's wreck bikes meet the other riders' bikes
  - a seat walking its own AI riders files the other seats' wreck bike strikes
  - the Sim's pinned size takes the other seats' wreck bike strikes
  - review fix: a plane Sim's handed wreck bike strikes are left to the plane lane
- Both merges failed only because the merge worktree lacked kit.toml. The game-sim air and ai tests panicked. This was not the branch. Fixed on main 12-03.
- This session merged wip/S511-2 onto main.
- Main had split crates/openmx/src/main.rs into main/*.rs (C48). The conflict was resolved by:
  - keeping main's main.rs
  - moving S511's seat-pass changes (wrecks_among, wrecks_for_first, the struck_wrecks hand-off in the seat loop) into crates/openmx/src/main/world_pass.rs
- The check: crates/game-sim/tests/ridden_wreck_seats.rs has a two-seat test. Seat 2's wreck bike strikes seat 1's bike and files mirrors on seat 1's list.
- Ran `cargo test -p game-sim --test ridden_wreck_seats --test air --test ai --test hash`. All pass (86, 15, 16, 3).

## Tried that failed

- Nothing new this session.

## Not verified

- No split screen or online ride was played by hand or by tape to see a wreck bike strike in the shell.
- Covered only by the game-sim tests and the shell building.

## Next

- None.
