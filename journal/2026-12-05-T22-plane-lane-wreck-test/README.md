# T22 — a test for S511's plane lane

New test `the_plane_lanes_wreck_bike_files_mirrors_on_the_struck_riders_list` in crates/game-sim/tests/ridden_wreck_seats.rs. It drives the real plane lane's walk, not a copy of it.

## What was done

- One Sim: player 1 flying, two more riders added with `add_player`.
  - Rider 2 rides at the spawn.
  - Rider 3 is down 1.5 ft along x, its wreck bike sliding at rider 2 (the same setup as the seats' tests).
  - Player 1's bike also stands at the spawn, out of the bikes' world while it flies.
- The plane is an empty `Plane` (no files), flown 500 ft above the spawn. It only puts the Sim in the plane lane; it reaches nobody.
- Stepped 10 ticks with `step_all`, which hands a flown Sim to the plane lane.
- Each tick a cloned probe runs the wreck bike's meet with the lane's bikes (player 1 out). The test checks:
  - no mirror on player 1's record, none on rider 3's own;
  - every mirror on rider 2's record is kind 1.
- The probe runs before `step_all`; the lane runs the meet after the plane's frame. They match here only because the empty plane reaches nobody. The printed counts are the probe's.
- After: rider 2 moved 0.56 ft along x; the same lane with rider 2 lacking the bike's collision files moved it 0.0006 ft. Player 1's bike did not move.
- Result: 5 ticks struck, 9 mirrors. `cargo test -p game-sim --test ridden_wreck_seats` passes (4 tests).
- Mutation check: removing the lane's filing of the mirrors (`file_struck` in `step_flown_riders`) fails the new test (rider 2 moved 0.0006 ft struck). Source restored.

## Tried that failed

- Nothing.

## Not verified

- The two riders are added with `add_player` and ride their pads (no AI brain). The lane treats them the same apart from levers; with no-input pads and wrecks off, the brain would only change the levers. No AI brain set up, as it needs a race or free-ride track the flat world lacks.
- The mirrors on the list are not read directly: the list lives inside the lane's walk. The push (and the mutation check) stands in for it.

## Next

- none
