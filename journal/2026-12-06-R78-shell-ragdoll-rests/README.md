# R78: do the shell's ragdoll rests equal the original's?

No. Dropping the normalisation would not make them equal. Handing `ragdoll_posed` the pose's own quaternion would, for the same animation input.

## What differs

- Original: a rest is the quaternion in the joint record (actor `+0x234`, 0x60 bytes each, quaternion at `+0x50`).
  - The animation blend writes it: a slerp of decoded keys, and a cross-fade.
  - It is stored raw. No normalise, no w sign rule.
  - The actor's vtable `+0xac` call does not write these records.
- Shell: `Body::ragdoll_posed` in `crates/game-render/src/rider.rs` (about line 1124) goes pose quaternion, then matrix, then `mat4_to_quat`, then normalise, then w >= 0.
  - `ragdoll_rig` (about line 1103) does the same.

## Measurement

- 22 RAM images: captures r14 (south bones, before and after) and s62 (20 of them).
- 4 rider body actors each, 18 parts: 1584 rests.
- Many rests repeat the same rider across near ticks. So 1584 is not 1584 independent values.
- 19 of the 88 actors read are in wreck mode (`+0x47c` is 2), so ragdolls. The rest are riding.
- Each stored quaternion was written into the shell's live pose, then `Body::ragdoll_posed` was called.

| Case | Bit-equal | Sign flipped | Worst lane gap |
| --- | --- | --- | --- |
| `Body::ragdoll_posed` | 3 of 1584 | 3 | 390.5 x 2^-23 (about 4.66e-5) |
| Normalise dropped, w >= 0 kept | 5 of 1584 | 3 | 225.5 x 2^-23 |
| Normalise and w >= 0 both dropped | 5 of 1584 | 12 | 225.5 x 2^-23 |
| `Skeleton::nodes` (hands the pose's own quaternion on) | 1584 of 1584 | 0 | 0 (expected: it is what was written in) |
| `skin::slerp` vs original `motion_slerp`, 2000 inputs | 7 of 2000 | 0 | 4 x 2^-23 |

Stored rests:

- 19 of 1584 have length exactly 1.0 in f32.
- 3 have w < 0.
- Worst |length - 1| is 5.2e-5.
- B81a saw an ulp of movement from making a rest whole. That was the small end. Through the shell's path the gap reaches 390 x 2^-23.

Part 0 of the first actor, original | `ragdoll_posed` | without normalising:

- [-0.042299423, -3.5781613e-6, -1.9187903e-5, 0.9991046]
- [-0.042299457, -3.578164e-6, -1.9187917e-5, 0.999105]
- [-0.04229943, -3.578162e-6, -1.9187906e-5, 0.9991044]

## Run it

- Copy `research/r78/rests.rs` to `crates/game-render/tests/r78_rests.rs`.
- Run `R78_IMAGES=<s62 folder>:<r14 folder> cargo test -p game-render --test r78_rests -- --ignored --nocapture`.
  - The folders are `context/capture/s62` and `context/capture/r14` in the shared context.
- It ran and passed. The copy was then removed.
- It stays under `research/` because a research task may not add code under `crates/`. So the task's check ("runs with `cargo test -p game-render`") holds only after that copy.

## Tried and failed

- The task's example capture s109 (`tests/ragdoll_riding.rs`) is not on this machine.
- Remaking its RAM image from the animandpump save state was refused by the big-file guard hook.
- So r14 and s62 were used.

## Filed

- B103 (low): hand the pose's quaternion on. Test in `crates/game-render/tests/ragdoll_rests.rs`.
- R84 (later): measure the shell's blend against the original on a real ride.

## Not verified

- The shell's animation was not run tick for tick beside the original's. So how far its pose sits from the stored quaternion on a real ride is not measured (R84).
- The s109 capture is not available.
- The effect of the fix on bone positions was not measured.
- Joint records of unturned joints (no clip channel) were not separated out.

Next: do B103.
