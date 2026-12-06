# B97a: the sleeping truck probes its ground on the ground too

Task B97a asked whether the original runs a parked car's ground probes while it sleeps in the
ground lane too. B97 fixed only the plane lane. It also asked whether the whole car_preforce runs
asleep, or only the probes. Both answers are yes, and the whole preforce runs. Fixed.

## Reproduced

- New test `a_sleeping_truck_on_the_ground_probes_and_wakes_as_the_original` in
  crates/game-sim/tests/asleep_car_preforce.rs.
- recording2's truck is put back at its spawn with its own calls. free09's collision_node_update
  steps it in the interpreter. The port's `Parked` steps beside it, through `Parked::frame` (the
  ground lane's step, `Sim::parked_cars_frame`, and the shell's held path in world_pass.rs).
- Both settle bit for bit and sleep on frame 56.
- Then 6 sleeping frames. Then the truck wakes, with the original's own enable and the port's
  `Parked::struck`. Then 40 frames more.
- The test compares body (place, velocity, quat, rates). It also compares each tire's probe normal
  (+0x1d0) and its normal as the car sees it (+0x130), bit for bit.
- On main's code it failed on the first sleeping frame. Full output is in before.txt:

```
asleep frame 0: tire 0's normal as the car sees it Vf([1.7790526e-5, 0.9999644, 0.0084199095, 0.9999999]) want Vf([1.8525001e-5, 0.9999606, 0.008862639, 0.9999999])
```

- With the fix it passes. c16_fly (23 passed, 8 ignored) and car_spawn (7 passed) still pass.

## What runs while asleep

- Hooks counted calls on the truck over the 6 sleeping frames:
  - preforce 6
  - controls 6
  - cofg travel 6
  - contact sort 6
  - tire clear 24
  - tire probe 24
  - force 0
  - post 0
- So the whole car_preforce runs on every sleeping frame, in any world.
- The reason: dynamics_world_step runs every preforce listener on its list, awake or not.
- The tires' probe normals move on sleeping frames. Tire 1's x goes from 0.007858425 to
  0.0078642145.

## Fix

- `Parked::frame` (car.rs): when asleep, it runs `Parked::preforce_asleep` and returns false.
- `Parked::preforce_asleep` now also runs the tires' contact sort. It does this through
  `Machine::preforce_with` with sort_contacts, as an awake parked car's preforce does.
- This changes the plane lane (B97) too. R53's bit-for-bit tests still pass.
- lib.rs needed no change. The ground lane already goes through `Parked::frame`.

## Not verified

- The contact sort's effect on a sleeping car. On the truck's free09 spot the sort finds nothing,
  so the test cannot tell sort from no sort. It is in the fix because the original's sort ran on
  6 of 6 sleeping frames.
- A captured ride, not the interpreter replay, where a ground-lane parked car sleeps and a bike
  wakes it. Not run. The interpreter replay of the node update stands in for it.
- A driven car's world and the two planes' joint world (flight.rs) still skip a sleeping car's
  preforce. Filed as B102.
- The asleep sort leaves out knockable props, as the ground lane's awake step does. A sleeping car
  in a plane lane with props near it may sort against fewer meshes than the original. Noted on B102.

Next: B102, the same sleeping preforce in flight.rs's driven-car and two-plane lanes.
