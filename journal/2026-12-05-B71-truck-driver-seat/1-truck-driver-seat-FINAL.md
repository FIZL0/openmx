# 1 — the MX Unleashed monster truck driver sits where the original seats the driver (FINAL)

Task B71. 2026-12-05.

## The ask

- Prove the MX Unleashed monster truck's driver seat.
- Replace the port's guess, `game_render::car::truck_seat`, with what the original does.

## Before (main)

- The truck's driver root was at (0.393, 5.199, 0.040) in the model's space. B52's `car_driver_seat.rs` prints it.
- The guess put the baja clip's feet on the truck's foot nodes.
  - `truck_seat` took the middle of the foot nodes, plus `SEAT_FROM_FEET`.

## What the original does

- The truck's driver request is 0x003e02a0.
  - The buggy and baja use 0x0039e850.
- The request writes three things:
  - Base (car +0x7d0) = car +0xfe0.
  - Offset pointer (car +0x740) = car +0x1010.
  - Phase (+0x7c0) = (+0x4c0 + 1) × 0.5.
- The truck's measure, 0x003e1710, writes car +0xfe0.
  - +0xfe0 = body (+0x160) +0x50 (centre of mass), minus the body's offset turned by its quaternion (body +0x170, offset +0x180).
- Proof on recording2's image (`context/states/recording2.p2m2_SaveState`).
  - The truck is parked. Car 0x00e1e210, body 0x4fdd90.
  - Offset is (0, 1, 0).
  - +0xfe0 = (4593.9614, 133.6189, 3837.8965). That is the root node's world position (0xcb64f0), exactly.
  - +0x1010 = (0.25, 4.25, 0.5). That is the truck .phy's `PelvisBoxPosition`.
- So the base is the model's origin, and the root is the pelvis box alone.
  - This is the same rule as SLUS-21104's cars (B72).
  - The buggy and baja request uses the centre of mass as the base instead (B52).

## Cross-check

- SLUS-21104's `monstertruck.phy` has the same `PelvisBoxPosition`, (0.25, 4.25, 0.5).
- Its driver bones are `baja_steer` there. B72 measured them at 0.05 ft.
- The port's MX Unleashed truck driver's pelvis now lands at (-1.493, 9.188, 0.395).
  - That is the pelvis read from SLUS-21104's truck RAM in B72.

## What changed

- `crates/openmx/src/main.rs`, `car_drivers`
  - The monster truck uses `game_render::car::origin_seat(&car.car)`.
- `crates/game-render/src/car.rs`
  - `truck_seat` and `SEAT_FROM_FEET` are deleted.
  - The module doc and `origin_seat`'s doc say B71.
- `crates/openmx/tests/car_driver_seat.rs`
  - New test: `the_original_seats_the_trucks_driver_at_the_pelvis_box_on_the_model_origin`.
  - On recording2 it checks three things:
    - The box equals `origin_seat`, (0.25, 4.25, 0.5).
    - The base equals the measure's centre of mass, less the turned offset.
    - The base equals the root node's position.
  - The skins test now seats the truck at `origin_seat`.
    - With the baja clip, the truck driver's feet hang 0.8 ft under the truck's foot nodes.
    - The head is 0.05 ft under the wheel node.
    - So for the truck, only a 0.9 ft foot check stays.
- `crates/openmx/tests/car_picture.rs`
  - The truck's expected seat is `origin_seat`.
- Tests pass: `car_driver_seat` (3), `car_picture` (2).

## What failed

- Recording a driven truck in PCSX2.
  - `/dev/uinput` ACL was redone with docker alpine `setfacl`.
  - `research/b71/boot.py` is R52's boot script, with the racer flag as an argument.
  - It booted these, and in every case the pause menu's "Switch To Machine" was greyed out:
    - free09, kind 4, flags 0 and 1.
    - free06, kind 4, flag 0.
    - free06, kind 3 (buggy), flag 0.
  - So there was no driven truck.
- The pause item 0x0028fcf0 only does the swap. What greys it was not found.
- The walk-up prompt path (0x3a8330 and 0x3a7210: within 30 ft and under 40 mph) was not tried.

## Not verified

- The driven truck's driver bones in MX Unleashed's RAM. There is no image. Filed as R74.
  - The seat rests on the decomp, the parked truck's values, and SLUS-21104's proved truck.
- That 0x003e02a0 is the request a driven truck runs each tick.
  - This is read from the decomp. It was not watched running.
- Whether the driver's feet visibly hang under the truck's floor.
  - No shot was made of the MX Unleashed truck after the change.

## Follow-ups

- R74: record a driven truck and read its bones. It was filed as R73 here, but that plan line was lost when the session ended. The runner had it as R74 already.

## Closing session

- The code landed on main as c1d8173f2. That session ended before `done`. The runner saved this journal and the release line on leftover/B71.
- This session brought them back. It moved the journal from research/journal to journal/.
- It ran `car_driver_seat` (3 pass), `car_picture` (2 pass) and `mxvatv_car_driver_seat` (2 pass) on this tree. Nothing was skipped.
- The before capture is the earlier session's printout: the truck's driver root at (0.393, 5.199, 0.040) on main. This session did not run the old code again.
- No new attempt at a driven-truck PCSX2 state. This session judged it R74's work, after the earlier session's tries failed.

Next: R74.
