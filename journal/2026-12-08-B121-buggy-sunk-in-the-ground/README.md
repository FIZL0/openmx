# B121: the buggy looked sunk into the ground on the phone

Result: fixed in the port. Not checked on the iPhone itself; headless phone settings stand in.

## Answer

- On the phone, the buggy looked sunk into world_mxu's ground after a switch from a bike ride.
- The car was fine. The ground under it was the wrong ground.
- The world built only coarse ground at the car's place, so it did not match the real ground.
- The fix: the world now also builds fine ground near the car you took.

## Before and after

- Before: [before-phone-driven.png](before-phone-driven.png). The dune is smooth. No road beside it.
- After: [after-phone-driven.png](after-phone-driven.png). The real mound and road show.

## Cause

- A world streams its tiles and builds fine ground only near its riders and the flown plane.
- In a car, the rider waits at the start (free07). The buggy is parked at free11, 5800 ft away.
- On the phone, fine ground reaches 1500 ft (2500 on desktop). So free11 stayed "built coarse, 36 chunks" for the whole car ride.
- Coarse ground sits off the real levels. In hollows it stands over the wheels. On crests it stands under them.
- The car draws at its sim body's place, so the car itself was right. The sim's wheels rode the correct ground.
- Checked on desktop: the parked buggy has its wheels on the ground, with the body above. Tire compression 0.3–0.5 of a 2.0 stop.

## Change

- crates/openmx/src/vehicle.rs: new `Garage::machine_at()`. It gives the flown plane, or the taken car, helicopter, quad or MX vs. ATV car, at its place.
- crates/openmx/src/main/ride.rs: the "A world loads the tiles ahead of the riders" block now uses `machine_at()` for `near`, not only the flown plane.
- After the switch, free11 builds 400 chunks fine at tick 49 to 59 (1.3 to 1.6 s after the switch at tick 10).

## Test

- New file: crates/openmx/tests/world_car_ground.rs, test `a_car_taken_far_from_the_rider_gets_the_fine_ground`.
- It is `#[ignore]`, like the other world_mxu rides. Run:
  `cargo test --release -p openmx --test world_car_ground -- --ignored`
- Without the ride.rs change it fails: "free11's ground was never built fine round the buggy".
- With the change it passes (the whole test takes about 30 s of wall time). In its parked ride the fine ground arrives at tick 59, 49 ticks (1.6 s) after the switch; in the 130-tick drive shot it arrived at tick 49.
- After the spec review it also checks the drive is on all four wheels in at least three frames in four, and the parked buggy at desktop settings (free11 is fine there from the start).
- It checks the sim's wheels, not the drawn ground's height: up close the fine ground is drawn off the same heights the wheels ride, so the fine build is the check. The shots show it by eye.
- The helicopter, quad and MX vs. ATV car are in `machine_at()` too: the same cause (the rider waits at the bike) would leave them over coarse ground, so the fix covers every machine taken from the pause.
- It checks that the buggy sits on its wheels in its bay and drives more than 5 ft with no spring through its stop.
- It writes parked.png and driven.png under target/tmp/b121-world-car-ground. I looked at both by eye.

## Repro (before)

- Headless world_mxu at phone settings: `--video-preset phone --world-reach 3000,4500 --world-fine 1500,2200 --world-lean`.
- Tape: switch to the buggy at tick 10, gas from tick 30, stick left 30–60.
- Shot at frame 120.

## Tried and failed

- A 50-tick test ride ended before the fine ground came. The parked ride is now 100 ticks with no gas.
- A drive tape with no steering drove the buggy into the gas station. Steering left 30–60 (as car_switch.rs does on free11) gets it out.

## Not verified

- The iPhone itself. The memory note says to avoid iPhone 15 tests unless needed.
- The first 1.3 to 1.6 s after the switch is still coarse. The stream does not wait for the fine build, by design.
- The helicopter, quad and MX vs. ATV car paths of `machine_at()` were not ridden. Only the buggy was.
- Phone memory with the extra fine tile near the car is not measured. The rider's tiles at the start stay held too, so a car ride far away holds up to twice the fine ground.

Next: if the short coarse window shows on the phone, build the car's tile before the switch's first frame.
