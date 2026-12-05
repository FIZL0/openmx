# B80: R53's truck does not wake on 427 in the Sim, and the original does not wake it in its node update either

Result: partial. The check as written (`R53_PARTS` past 427) cannot pass. The original's own replay
also misses 427, so there is nothing to match. The 355 offset is fixed. The 373 jump is gone when held.

## What was asked

- R53's Sim parked truck is not moved by P2's bones on row 427. The original's truck is (awake, and
  its velocity changes on 427, 429 and 431).
- With the bones held on the original's through tick 426, they match to an ulp after it. But the Sim's
  truck sleeps through 433.
- Also small: the stiffening tick (row 355) is 0.0015 ft off while held. Bones 15..17 jump 0.016 rad/s on 373.
- Check: `cargo test -p game-sim --test c16_fly` passes with `R53_PARTS` past 427.

## What was found

- Reproduced. Held to 426, the Sim's bones match the original's to about 0.00002 ft through 427.
  The Sim's truck still sleeps on 427.
- The original's own node update (0x26f800 on node 0x7a7fd0) does not wake the truck either.
  Replayed from `states/r53/r53-348.ram` with no Sim at all:
  - Its wreck body velocity matches the capture within 1e-3 ft/s on rows 389 to 433 (the truck's through 426).
  - Nothing enables the truck (0x398c50) after row 410.
  - Its velocity holds still on 427, 429, 431 and 433. The capture changes on those rows.
  - So something else in the frame, outside the node update, moves the truck on 427.
- Ruled out:
  - The pose rests read at step time (hooked body vt+0xac) equal the end-of-tick ones.
  - The replay's rests change every tick.
  - The rng differs from the capture's, but the bones draw nothing after the entry.
- Row 355: cause found. The held print (`r53_doll::put`) copied the bones but not the joints' pin
  limit marks (pin +0xa0 hit, +0xb0 sticky). The Sim's marks kept its own unheld history from before
  the hold. The stiffening tick is the first joint torque step, and it reads those sticky marks.
- Row 373: exact when held. The jump only shows when unheld, as drift.

## What changed

- `crates/game-sim/tests/c16_fly/r53_doll.rs`: `put` now copies the joints' limit marks as well as
  the bones. Row 355 is exact held.
- `crates/game-sim/tests/c16_fly.rs`: docs on `R53_PARTS`, `R53_HELD` and the parting test updated.
- `crates/game-sim/tests/c16_fly.rs`: new test `r53_the_originals_node_update_leaves_the_truck_asleep_on_427`
  (1 s, not ignored). It pins the original's node update leaving the truck asleep on 427.
- Side effect: the real ride (`R53_HELD=349`) also calls `put`, so it now gets the original's marks too.
  - Unheld, it matches through 358. It was off from 355 before.
  - It drifts from row 359 (bones 6 and 7 are 0.00024 ft off even held). It reaches 0.14 ft by 410.
  - It no longer wakes the truck on 410, where the original's node update does (its last enable).
  - So `R53_PARTS` moved from 427 to 411.
- Decision: keep the faithful copy. The old 427 held only because errors cancelled.
- No source changes under `src/`.
- `cargo test -p game-sim --test c16_fly` passes, 22 of 22, in the debug and release builds.
- Filed:
  - R76: find what moves the original's truck on 427, outside the node update.
  - B81: the row 359 gap on bones 6 and 7.

## Tried and dropped

- No torques on the stiffening tick. Worse: 0.0025 ft.
- No throw pull on the stiffening tick. Far worse: 0.06 ft.
- Clearing the marks every tick. Closer, 0.00056 ft, but wrong. The original never clears them
  while torques are off.

## Not verified

- What wakes the truck on 427 is unknown. Either other code in the frame, or the replay's P2 bones
  are no longer the capture's there: the capture has no bone columns, so they were never checked.
- That the 410 enable comes from P2's bones was not checked. Only that it is the last enable.
- Why bones 6 and 7 are off on row 359 (B81). Their limit marks match there.

Next: B81 (row 359 drift), then R76 (the outside wake on 427).
