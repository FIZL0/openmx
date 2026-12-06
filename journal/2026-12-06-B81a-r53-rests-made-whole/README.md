# B81a: R53 row 359, the joint rests made whole

reproduced: yes. Cause found and fixed.

## Before

`before-held-358-361.txt` comes from `r53_bones_beside_the_original` with `R53_BONES_HELD=426`, on main's code:

- Row 359: worst bone is 6, at 0.00024 ft.
- Rows 358 and 360: 0.

## How it was found

- Applied B81's `probes.diff`.
- Added a Sim-side dump, `sim-probe.diff`, on `crates/game-sim/src/ragdoll.rs`:
  - At constraint 0 of each substep, for all 18 bones: last force, last moment, rates, quat, velocity, position.
  - Every pin's hit and sticky lanes.
  - Bones 6 and 7 after each constraint that moves them.
- Switched on for tick 358 only, with `B81_TICK=358` (`test-probe.diff` on `c16_fly.rs`).
- Diffed against the original's dump.

## Finding

- At substep 1's first constraint, the bones' last moments already differ.
  - Nearly every bone differs by about 1e-6 relative.
  - Bones 16 and 17 differ by about 3e-4 (larger lanes of a hand or foot joint; not traced further, as the fix makes them match too).
  - Over all 4 substeps, 62 of the 72 bone moments differ (`moments-tick-358-orig.txt` against `moments-tick-358-sim-before.txt`, one line per bone, substep after substep; the moment the bone took in the substep before that constraint).
  - Bones 7 and 11's clamped lanes (±7.9260907) are the same on both sides; only their other lanes differ. So the clamp at the joint's max angle is not the gap.
- The bones' places, quats, velocities, rates and the pins' sticky lanes match.
  - They are put on the original's values at the tick's start.
- So the joint torque springs differ. The gap comes from forces, not from the pin.

## Cause

- The Sim's joint rests come from the test's `r53_doll::rests`.
- It read the original's joint records (+0x234, 0x60 each, turn at +0x50).
- It made each quaternion whole again: divided by its length, and flipped w to be non-negative. The shell's `Body::ragdoll_posed` does the same.
- The original's torque reads the stored quaternion as it stands.
- Normalising moves the lanes by an ulp. That moves every torque by about 1e-6.
- On tick 358, substep 4's pin of joint 6-7 sits near its y-lane limit. It grows that 1e-6 to 0.00024 ft.

## Checked two ways

- Rests read raw after the node update.
- Rests caught raw at the original's normalise call right after the step (actor vtable +0xac, the rule in `tests/ragdoll_riding.rs`).
- Both give the same result: tick 358's moments match bit for bit (all 72, substep 4's too: `moments-tick-358-sim-after.txt` is byte for byte `moments-tick-358-orig.txt`), and row 359 is 0.

## Fix

- `r53_doll::rests` in `crates/game-sim/tests/c16_fly/r53_doll.rs` returns the rests as they stand.
- No product code changed.
- `ragdoll.rs` is unchanged. The probe was removed.

## After

- `after-held-358-361.txt`: row 359 is 0.
- Held to 426, run to 427:
  - Every row from 350 to 426 is 0, except:
    - 385: 2e-5.
    - 387: 0.00049 ft, bone 16.
    - 392, 399, 405: 2e-5 each.
- `after-sim-pins-tick-358.txt`: the Sim's pin 5-6 and 6-7 outputs (con 11 and 12) now equal the original's. B81's pin file has the original's.
- Unheld (default `R53_HELD=349`), from `after-unheld-rows.txt`:
  - Bones match through 384. Before, they matched only through 358.
  - 0.00028 ft on 386.
  - 0.0055 ft by 410 (was 0.14 ft by 410).
  - 0.07 ft by 433.
- `R53_PARTS` moved from 411 to 427.
  - The Sim's bones now wake the truck on 410, as the original's do.
  - The truck moves on 411 in both.
  - 427 is the row the original's own node update replay misses too (R76).
- Docs of `R53_PARTS`, `R53_HELD` and `r53_the_sim_parts_from_the_original_on_the_bounce` are updated.

## Tests

- `cargo test -p game-sim --test c16_fly`: passes (22 tests).

## Not done

- The drift from the bones' strike on the truck at 385 to 387 is not traced. Even held, 387 is at 0.00049 ft on bone 16.
- The shell's `Body::ragdoll_posed` also makes its rests whole.
- Not checked: whether the original's skeleton rests are exactly unit length. So whether the shell should stop normalising is open.

## Not verified

- The whole gate `cargo test` is run by agent-runner done.

Next: trace row 387's bone 16 gap (held to 426), from the strike on 385.
