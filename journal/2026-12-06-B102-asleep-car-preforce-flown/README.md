# B102: a sleeping parked car still runs its preforce in a driven car's world and in two planes' world

The bug is reproduced and fixed. A parked car asleep inside a driven car's world, or inside split screen's two planes flown together, skipped its whole preforce. The original runs it every sleeping frame. Now those lanes run `Parked::preforce_asleep` for every car that is asleep and did not step, as the ground lane (B97a) and the lone plane's lane (B97) already did.

## What the bad lanes skipped

- Controls.
- Cofg travel.
- Tire clear.
- Contact sort.
- Four ground probes.

## What I did

- New test `crates/game-sim/tests/asleep_car_preforce_flown.rs`.
  - free09's monster truck is settled on the ground and put to sleep.
  - Lane 1: a driven car's world. A second truck sits 200 ft off. Cars go in and out with `cars_in_car` and `cars_from_car`.
  - Lane 2: two planes flown together 600 ft above. Uses `search_downed_parked_by` then `flight::frames_together`.
  - Each frame, the tires' probe normals and the normals as the car sees them must match the ground lane's sleeping frame (`Parked::frame`) bit for bit.
  - `tests/asleep_car_preforce.rs` already proves that ground frame against the original's node update.
  - The test also asserts the sleeping preforce moves those normals at all.
- Fix in `flight.rs`.
  - `frames_together_props_in` (two planes) runs `preforce_asleep` after the world step, for cars not stepped and asleep.
  - `frame_struck` (lone plane) does the same.
- Fix in `car.rs`.
  - `Machine::step_among` (the driven car's world) runs `preforce_asleep` after its step.
- `lib.rs`.
  - Removed the Sim's own after-frame `preforce_asleep` loop (from B97). `frame_struck` now runs it at the same point. Keeping both would run it twice.
  - This also covers the shell's split-screen lone plane in `world_pass.rs`. That code called the plane frame directly and never ran the loop.
- `c16_fly` truck tests (R48, R53, the B97 second touch) still pass after the move.
- Knockable props check.
  - An awake parked car in a plane's or car's world also sorts with no knockable props. `car.rs` `InPlane::listen` builds its `Stepping` with `knocks: &[]`.
  - So the sleeping car's sort now matches the awake one. B102 adds no new gap.
  - Whether the original's parked car sort meets knockable props at all is unknown. It is older than this task. Filed as R83 (low).

## Results

- Before (main's code): both tests failed on frame 0. The tires' normals did not change (`before.txt`).
- After: both tests pass (`after.txt`).
- Tried and failed: nothing, beyond a type fix in the test (`parked_spawn` takes `&mut world`).

## Not verified

- No oracle capture exists of a car asleep in a driven car's world or in two planes' node.
  - The check compares against the ground lane, which is oracle-proved.
  - It does not compare against the original in those lanes directly.
- Whether the original's parked-car contact sort includes knockable props (R83).
- Not tried in the running game (shell). Headless tests only.

## Next

- R83: find out whether a parked car's tire sort meets knockable props in the original.
