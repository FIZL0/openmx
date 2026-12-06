# B81: R53, P2's bones 6 and 7 off on row 359

reproduced: yes. The Sim's bones 6 and 7 part from the original's on row 359. No code fix here.

## Before

`before-held-358-359.txt` comes from `r53_bones_beside_the_original` with `R53_BONES_HELD=426`, run to 362:

- Row 359: worst bone is 6, at 0.00024 ft.
- The velocity and spin gap is 0 on that row (prints `v 0.0000`).
- Rows 350..358 and 360 onward are 0.
- Bone 6 quat on row 359:
  - original `[0.2595095, -0.86058503, -0.08012752, 0.4308456]`
  - Sim `[0.25951883, -0.8605917, -0.08013812, 0.43082473]`

## What was found

- In tick 358, on both sides, only two pins move bones 6 and 7, in this order: joint 5-6, then joint 6-7.
- Pin 6-7's y-lane limit is hit in substeps 1, 2 and 4, not 3, on both sides.
- The two sides agree to about 1e-7 up to substep 4's pin 5-6 call.
- They part at substep 4's pin 6-7 call:
  - original q6 `[0.2595098, -0.860586, -0.08012761, 0.43084607]`, p6.z 3822.4976, p7.z 3822.9392
  - Sim q6 `[0.25951913, -0.86059266, -0.08013821, 0.4308252]`, p6.z 3822.4973, p7.z 3822.9395
  - The size of the correction differs by about 1.5%.
- The pin solve is not the cause:
  - A probe hooked the original's pin solve and `pin_two_body` for pin 0x160be50 (joint 6-7).
  - At each of its 4 calls in tick 358, it fed the port's Pin and bones, built from the original's memory, into the port's twist limit and solve.
  - All 4 calls gave the same quats, positions, rates, velocities and hit, to the bit.
  - So the Sim's inputs to that call differ by about 1e-7, and the call grows that gap.
- The gap on row 359 is in position and orientation only, not velocity or spin. So the cause is likely a position-side input. Which input is not found.
- `orig-bones-tick-358-start.txt` holds the original's 18 bones at the first joint pin of tick 358: last force, last moment, rates, quat, velocity and position.
  - Bone 7's and bone 11's moments have a lane at exactly ±7.9260907. That looks like a torque clamped at the joint's max angle.
- `probes.diff` holds the two `#[ignore]` probe tests (`b81_probe`, `b81_probe2`) as a diff on `crates/game-sim/tests/c16_fly.rs`. They are kept for the follow-up and are not in the commit's code.
- `R53_PARTS` stays 411.

## What failed / not done

- Not done: the same 18-bone dump on the Sim's side at the start of tick 358, to compare. It needs one more build of about 10 minutes. The session ran out of room.

## Not verified

- Whether the ±7.926 clamped moments match the Sim's.
- Whether the sticky lanes of the joint pins match at the start of tick 358.
- Whether the Sim's forces (the torque spring) in tick 358 match the original's.

Next: dump the Sim's 18 bones at the first joint pin of tick 358 (as in `probes.diff`) and diff them against `orig-bones-tick-358-start.txt`. The first field that differs names the input.
