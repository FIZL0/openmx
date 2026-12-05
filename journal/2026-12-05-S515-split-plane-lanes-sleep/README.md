# S515 — split screen's plane lanes now sleep a parked car like the Sim does

Split screen's two plane lanes kept a parked car awake one tick longer than the Sim does. Both lanes now sleep the car on the same tick as the Sim. S510 had already fixed the Sim's own plane lane.

## What was wrong

- A parked car woken in this frame stayed awake one more tick.
- This was the "was awake before" rule from S487.
- It sat in `crates/openmx/src/main/world_pass.rs`, in two places:
  - the lone flown plane's lane
  - the joint lane for two planes flown together
- S510 dropped this rule from the Sim's plane lane in `crates/game-sim/src/lib.rs`. R53's oracle showed the original sleeps a car woken in a frame on that same frame.

## What changed

- `crates/openmx/src/main/world_pass.rs`: both lanes drop the rule.
  - A car that stepped and is at rest now sleeps after the bikes.
  - This holds whether or not it was awake at the start of the frame.
  - The kept "was awake" list is gone.
- `crates/openmx/src/main/split_contact_tests.rs`: new test `split_screens_plane_lanes_sleep_the_truck_on_a_lone_sims_ticks`.

## The new test

- Uses R53's shape on the flat floor, with the disc's truck and biplane.
- A lone `game_sim` Sim runs one case. Player 1 flies 100 ft off. Player 2's rider wrecks on the way to the truck at tick 4. The wreck bike tumbles into the truck.
- Split screen runs two cases:
  - a lone plane: seat 0 flies, seat 1 wrecks
  - two planes flown together: seats 0 and 1 fly, seat 2 wrecks
- At 25, 35 and 60 ft/s, the truck must be awake on the same ticks in all three.

## Why the speeds

- The first try used only 60 ft/s. It passed before the fix too. The truck is shoved and stays awake on ticks 9 to 45, so the rule never shows.
- Speeds 8 to 50 ft/s were probed.
  - Below 25 ft/s, the wreck bike never reaches the truck.
  - At 25 ft/s, before the fix, the lone plane's truck was awake on ticks [25, 26, 27, 29, 31]. The lone Sim's was [25, 26, 27].
  - At 35 ft/s, before the fix: [15, 17, 19] against [15].
  - At 40 and 50 ft/s, they matched.
- After the fix, all three rides match at 25, 35 and 60 ft/s.

## What was checked

- `cargo test -p openmx --bin openmx split_contact`: 22 passed.

## Not verified

- R53's own image is not run in split screen. Its helpers are private to the `game-sim` test crate: the seeded plane, the wrecked P2, `seat_truck`, and the free09 split world. This is why the split test uses R53's shape on the flat floor against a lone Sim.
- Not checked by hand in the shell. No person was present. The headless tests cover the lanes.

## Next

- None.
