# 1 — bones drive the truck (FINAL)

Task S510c. 2026-12-05.

## What was asked

S510 left R53 parting on row 386. The parked truck's z speed was -0.125 ft/s in the Sim and -0.179 in
the original. The task: find what the original does on row 386 that the Sim misses, and fix it.

## What changed (files)

- `crates/game-sim/src/car.rs`: new `Parked::struck_in_plane` (wakes the car and sets its driven word).
  `InPlane::struck` now calls it.
- `crates/game-sim/src/parked_wreck.rs`: new `Sim::parked_back_in_plane`. For the riders the plane lane
  steps, each car a bone struck gets `struck_in_plane`.
- `crates/game-sim/src/lib.rs`: `step_flown_riders` calls `parked_back_in_plane` in place of
  `parked_back`. The riders' lane (no plane) is unchanged: a parked car there stays undriven (S491).
- `crates/game-sim/tests/c16_fly/r53_doll.rs` (new): the ragdoll kit for R53's rider, and `put`, which
  puts each bone's body on the original's.
- `crates/game-sim/tests/c16_fly.rs`:
  - R53's ride (`r53_ride`) now carries P2's ragdoll.
  - The original's node update runs beside the ride. The bones are put on it before each tick up to
    `R53_HELD` (384, whose end is row 385).
  - New test `r53_the_originals_bones_drive_the_truck_late_on_385`.
  - The parting rule lets a truck woken late in a tick and unmoved match either awake word.
  - R53Tick keeps the truck's brakes and driven word. The parting test checks row 385 (1, 1, driven),
    row 386 (0, 0, driven), and row 386's z speed within 1e-4 of the capture.
  - `R53_PARTS` goes from 386 to 413.

## What the original does

- Row 385. The truck's controls step runs undriven: both brakes (car +0x3f4, +0x3f8) at 1. Its preforce
  clears the driven word (car +0x4ac, store at pc 0x3e1934).
- Later in the same tick, P2's rider update steps the thrown rider's bones. The chain:
  - node update 0x26f800 on node 0x7a7fd0
  - child walk 0x133500, then 0x3191b4
  - rider body update 0x24e640, then rider physics update 0x30f6e0
  - dynamics world step 0x1f29a0
  - bone collision solve 0x1f7550
  - pair search, which calls the objects' listeners from 0x11accc
- A bone strikes the truck. The truck's struck listener 0x15ad40 calls the enable 0x398c50 (from ra
  0x15ad6c), because controller +0x58 (car +0xa8) is 1. The enable sets driven to 1 and wakes the body.
- So row 386's controls step runs driven, with the brakes off. That is the missing -0.053 ft/s of z speed.
- Rows 386..410: bone strikes most ticks, 3 to 8 enables a tick. After 410 there are none. The original's
  truck sleeps from 411.
- The capture's awake word is read inside the tick. On odd rows 399..405 the original's node update ends
  with the truck awake (woken late by the bones, not moved). Yet the capture reads 1 on 399 and 0 on
  401, 403 and 405. So the read can land on either side of the late wake.

## What the Sim did before

- In the plane lane (P1 flying), a car a bone struck was only woken (`Parked::struck`, via
  `cars_back`). It was not driven.
- R53's test ride gave P2 no ragdoll. So nothing struck the truck.

## What the Sim does now

- A car a bone strikes in the plane lane is woken and driven (`struck_in_plane`). Row 386's controls
  step then runs with the brakes off.
- The test ride carries P2's ragdoll. The original's bones are put on it up to row 385 (`R53_HELD`).
  This holds the strike, not the tumble (S273's rule).
- Without the hold, the Sim's bones, entered from the 348 image, were 3 ft short of the original's by
  row 385. They never touched the truck.

## Result

- The Sim matches the capture within 1e-4 ft/s through row 412.
- `R53_PARTS` goes from 386 to 413.
- On 413 the Sim's truck moves where the original's sleeps. The Sim's free bones (after 384) still strike
  the truck on 412. The original's last strike is on 410.
- Tests:
  - `cargo test -p game-sim --test c16_fly`: 21 pass.
  - `--test hash`: 16 pass.
  - `--test replay`, filtered to parked, truck, split and plane: 17 pass.

## Not verified

- The Sim's ragdoll on its own from R53's image, without the hold. It parts by 3 ft.
- Whether the wreck entry tick's bones are entered right. The image still has the riding ragdoll on
  (`riding` is true).
- Split screen's two planes flown together (S515's lane) with bones striking a parked car.
- Any shell or real-play check.

Next: B74, the Sim's bones on their own from R53's image (move `R53_HELD` down, `R53_PARTS` past 413).
