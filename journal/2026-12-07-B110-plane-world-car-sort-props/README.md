# B110: an awake parked car in a plane's world meets the props in its tires' sort

An awake parked car stepped in a plane's world (one plane alone, or split screen's two planes
together) now has the knockable props in its tires' sort. The plane's frame wakes each prop the sort
struck, as the ground lane does since B108.

Next: the same in a driven car's world (B111).

## What I did

- Reproduced on main's code: `tests/awake_parked_car_sort_props.rs` puts free09's truck from
  recording2's image awake, with its machine matrix over a sleeping prop the original's sort meets
  (as in `tests/parked_car_sort_props.rs`). A lone biplane flies 600 ft over it, and the cars are
  handed in as the Sim's lane does (`search_downed_parked`, then `met.cars`). One `frame_props`.
  On main the truck steps but the prop stays asleep (`before.txt`).
- Fix:
  - `car.rs`: `InPlane::listen_sorting`, which takes the knocks and a "sorted" list into `Stepping`.
    `InPlane::listen` calls it with none.
  - `car.rs`: new `InPlane::preforce_sorting`, which gives back which knocks the sort struck.
    `preforce_among` calls it with none.
  - `flight.rs`: the lone plane's `Listeners` holds the props' knocks at their own places (the first
    `own` of `posed`, no seam copies). Its car preforce uses `preforce_sorting` and collects the
    struck ones. After the step and `set.pushed`, each one is woken with `PropSet::struck`.
- After: the new test passes, and so do B108's four tests and B102's two (`after.txt`).
- The spec review pointed out that two planes flying together (`frames_together`) still gave the
  car no props. I fixed that the same way in `Together`, using `own` (the props at their own
  places), and added `an_awake_parked_truck_in_two_planes_world_wakes_a_prop_under_it`.
  - Before: with the previous commit's `flight.rs`, the lone-plane test passed and the two-planes
    test failed with "the awake truck's sort in two planes' world wakes its prop (0, 0)".
  - After: both tests pass, and so do B102's two.

## Choices

- Woken after the world step and after `set.pushed`, as `Machine::step_struck_sorting` wakes them
  after its step.
- The car's sort gets only the props at their own places, not the plane's seam copies. Those copies
  are moved for the plane's position, not the car's.

## Not verified

- A parked car near a wrapping world's seam: it does not see the props across the seam in its sort.
  The ground lane (B108) has the same limit. No test covers it.
- The driven car's world (`AmongCars`) still sorts with no props. That is not a plane's world, so
  it is filed as B111.
- The full gate runs in `done`.
