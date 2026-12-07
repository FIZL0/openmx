# R76: the original's whole frame wakes R53's truck on 427

Result: fixed. The cause is found and replayed. The truck wakes on 427 in the original's whole-frame replay.

## What was asked

- Find what moves the original's truck on 427, outside the node update (B80's open question).

## What was found

- On R53 rows 426 and 427, a P2 ragdoll bone sphere collider (class 5, vtable 0x451cd0, object 0x1630230) strikes the truck's mesh collider (class 0, vtable 0x451b50, object 0x13d1650).
- The strike happens in the node update's own collision pass: 0x26f800 -> 0x2708a0 -> 0x11a9d0, called at 0x11accc.
- It calls the truck's listener `physics_object_struck` (0x15ad40), which enables the truck body (0x15ad6c -> 0x15b790).
- So B80's "outside the node update" was wrong. The wake is inside it. The node-update-only replay still diverges.
- Why the node update alone missed it:
  - It runs no particle emitter (0x150540, one particle per frame, two rand draws from return addresses 0x15070c and 0x150744).
  - It runs no rider animation pick (0x248a70, rand * 5 + 0x29, the draw at return 0x249098, once near row 410).
  - Without those draws the generator (words at 0x423b30 and 0x423b34) is off the capture's.
  - The bone sphere's path then differs by about 0.6 ft by row 420.
- Replaying the whole frame from `states/r53/r53-348.ram`, with the capture's rng_state of row 400 put back before row 401, reproduces truck_vel on every row 401 to 433 (within 1e-5).
  - It is bit for bit on 427, 429, 431 and 433.
- Seeding before 410, 411 or 361 alone is not enough: 410 and 411 are wrong, and 361 alone is wrong.
  - Seeding at 400 or 401 is right.
  - Seeding at 401 is enough.
- The capture draws many more per frame on rows 350 to 359 (11, 9, 9, 9, 5, 5, 5, ..., 3), and sometimes later (row 381: 15).
  - The whole-frame replay draws 1 per frame.
  - The extra draws come from code the whole-frame replay does not run, probably render or sound time.
  - Not found.

## What changed

- `crates/game-sim/tests/c16_fly/r53_frame.rs` (new): helper `whole_frame`, a copy of `ragdoll_wrecks.rs` `whole_frame` minus pads and clock. It runs the original's whole engine step.
- `crates/game-sim/tests/c16_fly.rs`:
  - New test `r53_the_original_frame_wakes_the_truck_on_427`. It pins the wake on 427 in the whole-frame replay.
  - `r53_capture` keeps only the extra column `rng_state` (not `p2_chassis_pos`).
  - Doc of `r53_the_originals_node_update_leaves_the_truck_asleep_on_427` now points at the cause.
- No source changes under `src/`.
- The new test takes about 2 s.

## 2026-12-07

- The person answered "Ship them". The held code was brought from `wip/R76` onto today's main. It applied cleanly.
- Removed an unused enable-call hook from the new test.
- `cargo test -p game-sim --test c16_fly` passed: 24 passed, 8 ignored, before the removal. The four `r53_the_original*` tests passed after it.

## Not verified

- Where the extra draws on rows 350 to 400 come from.
- That the Sim's own bones, given the original's draws, strike the truck. The Sim does not yet draw the emitter or animation rand, so `R53_PARTS` stays at 411.
- That seeding at 401 is the earliest useful point. Only 400 and 401 were tried near it, plus 361, 410 and 411.

Next: B112, to carry those draws into the Sim's R53 ride.

result: fixed
