# T19 — a wreck bike meets the truck beside two planes

F75a1 let split screen's two planes meet the shared parked cars. Its test flew with wrecks off.
T19 adds a test with wrecks on, so a downed rider's bike is checked too.

## What was added

- Test `split_screens_planes_flown_together_meet_a_wreck_bike_at_the_shared_truck`
  in `crates/openmx/src/main/split_contact_tests.rs`.
- Three seats:
  - Seat 2 rides F75's ride. The disc truck sits 25 ft up its way. The bike comes in at 60 ft/s.
    Wrecks are on from tick 4. The wreck bike comes from `wreckbike.phy` and `mrider.phy`.
  - Seats 0 and 1 fly the disc biplane. They sit 100 ft off either side, at x = -100 and x = +100.
    They fly low and level at 40 ft/s.
- Comparison ride: only seat 0 flies, a lone plane. Seat 1's bike stands at x = 100.

## Why three seats

- The joint plane frame (`world_pass.rs`, `fly_held`) takes the flying seats out first.
- So a downed rider in that frame is always a seat that is not flying.
- A flying seat's rider is never the downed one, so the downed rider needs a third seat.

## Result

- The rider wrecks on tick 4 in both rides.
- The wreck bike's z matches for 12 ticks after the wreck (printed equal; asserted within 1e-6 ft).
- The rider is down on the tick wrecks are switched on, short of the truck (as in F75's test); the wreck bike then tumbles into the truck's tail.
- The truck wakes on ticks 9, 11, 13, 15 and 17 in both rides.
- Truck z is equal every tick (asserted within 1e-6 ft, a thousandth of the push).
- The wreck bike turns back off the truck's tail. The truck is pushed, z 24.972855 to 24.9738 by strike + 11.
- The asserts also check that all seats hold one truck, and that the planes fly all 60 ticks.

## How it was checked

- Mutation: `planes_cars` was forced to false in `world_pass.rs`, then reverted.
- With that change the test fails. The truck never wakes beside two planes.
- At strike + 5 the wreck bike sits at z 17.708. It should be at z 16.869. It goes into the truck.
- So the test guards F75a1's wreck-bike path.
- The test needs the configured disc. This machine has it, and the test ran here.

## Not verified

- None.

## Next

- None.
