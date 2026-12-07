# B111: an awake parked car in a driven car's world wakes the props its tires' sort strikes

reproduced: yes. Fixed.

## What I did

- B110 already did two planes' joint world (flight.rs `Together`). Only the driven car's world was left:
  `AmongCars::preforce` in car.rs called `InPlane::preforce` (no knocks) for each awake parked car.
- It now calls `InPlane::preforce_sorting` with the car's `knocks` and adds what it struck to the car's
  `sorted` list (each once). `Machine::step_among` already wakes every prop in `sorted` after the step.
- Test: crates/game-sim/tests/awake_parked_car_sort_props_joint.rs. free09's truck from recording2's
  image, woken, its matrix over a sleeping prop the original's sort meets; a second truck driven 600 ft
  over it with `Machine::step_props_in` (the shell's car ride with traffic props).
  - Before (main's code): the parked truck steps, the prop stays asleep (`0x11bcae0 ... (0, 0)` assert).
  - After: passes. tests/awake_parked_car_sort_props.rs and tests/asleep_car_preforce_flown.rs still pass.

## Decision

- The brief's check names `Machine::step_cars`. That function hands its step an empty prop set (the
  shell calls it only when there are no traffic props), so no prop can wake there. The test uses
  `step_props_in`, which runs the same world (`step_among`, `AmongCars`) with props. The fix covers both.

## Not verified

- none

Next: none.
