# 1 — r53 truck searches asleep (FINAL)

Task S510. 2026-12-01.

## What was asked

S506 pinned the first difference between the Sim and R53's capture at row 359 (`R53_PARTS`). The
task: replay the original's node update on r53-348, find what the plane lane's wreck-bike and
parked-car resolve and sleep miss, and fix it.

## The oracle trace

The original's node update (0x26f800) on node 0x7a7fd0 replayed on `context/states/r53/r53-348.ram`
with each row's dt. Wreck body and truck velocities match the capture within 1e-3 ft/s on rows
350..388 (row 358 torn). Test: c16_fly `r53_the_originals_node_update_replays_the_bounce`.

## The cause

- The original searches every object each tick, the sleeping truck too.
- On row 358 the truck's rays strike the wreck bike's hull. The truck's hit listener (enable 0x398c50,
  from 0x15ad28) wakes it before anything is resolved. The wreck bike's rays strike the truck too
  (enable from 0x15ad6c).
- The Sim searched only awake cars, and a car's search knew only the plane's hull. So the truck's own
  entry on the wreck bike, its mirror on the wreck bike's list, and the wreck bike's mirrors on the
  truck's list were all missing.

## The fix

- `InPlane::search_with_wrecks` (car.rs) and `frame_met` (flight.rs): in the plane lane each parked car
  searches every tick, asleep too, against the plane's hull and each downed wreck bike's hull. Its
  strikes wake it.
- Its mirrors go on the wreck bike's list after the plane's.
- `InWorld::on_cars` (wreck_plane.rs): the wreck bike's mirrors on the car go on the car's list after
  its own entries, and wake it.
- `InPlane::wrecks`, lent in `Listeners::car_listens`: the car's resolve has the wreck bikes' bodies
  after the plane's.
- A sleeping car that nothing struck is left as it was.

## The sleep finding

- Each wake sets the truck controller's woken word (car +0x50, +0x1b0). It holds off the rest test
  (0x15b400, controller vtable 0x45edac +0x118). Each substep clears it (pc 0x15af5c). The rest test
  after the step then sleeps the truck (0x15b8c0, vtable +0x128).
- So a car woken by the frame's searches can sleep the same tick. The original does this on row 361.
- The Sim's plane lane held such a car awake a tick (S487's rule). `lib.rs` drops that rule for the
  plane lane now. The driven-car lane (`cars_from_car`) keeps S487's rule; not checked.
- The capture's `truck_awake` is read before the sleep test: on rows 360, 361 and 363 the replay ends
  with the word at 0 while the capture reads 1. So a row's word means "awake at some time in the tick".
  The parting test reads it that way.

## Result

- Bit for bit on rows 359..373 and within 1e-4 ft/s through 385. The bounce is at -2.31 ft/s. The
  truck is awake to 363, asleep 364..373, and wakes again on 374.
- Parts on row 386 (was 359). `R53_PARTS` is 386.
- The truck's z speed: -0.125 in the Sim, -0.179 in the original (0.05 ft/s apart). The wreck body
  stays within 2e-4 to 388.

## Left

- The 0.05 ft/s truck z on row 386. Cause not looked at.
- The driven-car lane's S487 rule. Not checked.

## Back on main (2026-12-05)

- The branch was parked twice because the merge checkout had no kit.toml (air/ai tests panicked).
  Not this work. Main has that fix now.
- Merged onto main again. Main's F75a1 (split screen's two planes flown together) had added its own
  `InPlane::search_among` for several planes. So S510's car search is now
  `InPlane::search_with_wrecks`.
- The car's listeners now lend the resolve all the planes' bodies, then the wreck bikes' bodies.
  Main passes a list of planes now, not one.
- The old branch's plan/TODO.md and plan/DONE.md edits were dropped. They would have undone newer
  plan changes. The follow-up for row 386 is filed again with `plan add`.
- The first gate failed: openmx's split_contact test `split_screens_planes_flown_together_meet_a_wreck_bike_at_the_shared_truck`
  found the wreck bike 6e-6 ft apart beside two planes and beside a lone plane. The lone plane had S510's search;
  planes flown together (F75a1) did not.
- `InPlane::search_with_wrecks` now takes the planes' hulls as a list and how many planes there are; the wreck bikes
  are named after the planes. A lone plane passes one.
- `frames_together_props_in` (flight.rs) now does what the lone plane's frame does: each parked car searches asleep
  too, against every plane's hull and each downed wreck bike's hull. The wreck bikes' strikes go on the car's list,
  and the car's strikes go on the wreck bikes' lists after the planes'. Its car listener lends the wreck bikes'
  bodies to the car's resolve.
- split_contact (21 tests), c16_fly, air and ai pass.
- Split screen's own lanes (crates/openmx/src/main/world_pass.rs) still hold a woken car awake a tick (S487's rule),
  in both lanes alike. Filed as S515.

## Not verified

- Two planes flown together over a wreck bike on a parked car, against the original: no such capture
  exists. The joint path is checked only against the lone plane (split_contact).
- The driven-car lane (`cars_from_car`) keeps S487's awake-a-tick rule; no capture checks it.

Next: S510c, the truck's z speed from row 386.
