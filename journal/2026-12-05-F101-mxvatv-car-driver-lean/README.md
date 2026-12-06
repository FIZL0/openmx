# F101 — the MX vs. ATV car driver leans with the steer

The MX vs. ATV pack cars' driver now leans with the steer. Before, the shell never stepped the driver's lean. The phase stayed 0.5, so the wheel stayed centred.

## What was found

- SLUS-21104's rule. Found by scanning its code for stores to car +0x8d0 (2256).
- Each car class's driver request writes `phase = 0.5 * (1 + car[+0x11d0])`.
- Requests and pelvis boxes:
  - 0x004c5370: buggy, baja, sandrail. Box at +0x1400.
  - 0x004d6d80: truck. Box at +0x14c0.
  - 0x004cf7f0: golf cart. Box at +0x1640.
- +0x11d0 is the steer after its rate limit. In the port it is `atv_car` `State::steer_input`. The `mxvatv_car_frame` test maps it.
- The request copies the car's latch (+0x31c) as the holding flag. It leaves the mix at 0, as MX Unleashed's car request does.

## Port

- `game_render::car::mxvatv_driver_phase` computes the phase. It uses the PS2's float type. Plain host f32 math was one ULP off at steer -0.1.
- `vehicle.rs` `PilotLean::step_mxvatv_car` eases the lean to that phase. It uses the latch as the holding flag. `step_car` does the same for MX Unleashed's cars.
- `ride.rs` steps the lean when an MX vs. ATV car is up.

## Proof

- New test: `crates/openmx/tests/mxvatv_car_driver_seat.rs`.
- It runs each car's own request in the interpreter on its MD39a image. The steer is poked to seven values, from -1 to 1.
- The phase it writes matches the port bit for bit, for all five cars.
- Held, the port's lean takes that phase at once.

## Tried that failed

- No captured image has the wheel turned. All five MD39a images read 0.5. So the test pokes the steer and runs the request.
- Host-float rule was one ULP off.

## Not verified

- The lean's easing over time in SLUS-21104 (the rider-side lag). It is assumed to match MX Unleashed's, since the Lean code is shared. It was not traced.
- No picture of a steering driver in the shell. No steering tape for the car was made.
- The golf cart's driver still uses the held path (B77). Its lean shows through that path only.

## Closing session (with B71)

- The code landed on main earlier as a0557a665. That session ended before `done`, so this journal and the release line were saved on leftover/F101.
- This session brought them back. It ran `mxvatv_car_driver_seat` again on this tree to check it before ticking the task.

Next: B77 traces the golf cart's driver rule.
