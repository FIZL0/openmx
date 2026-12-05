# B74: R53's bones posed as the original's

Task B74. 2026-12-05.

## What was found

- B74 asked why P2's bones in R53 part from the original's when not held.
- New ignored test `r53_bones_beside_the_original` in `crates/game-sim/tests/c16_fly.rs`. It prints each bone
  beside the original's node update, row by row.
  - `R53_BONES_HELD`, `R53_BONES_TO`: the rows to run.
  - `R53_BONES_FIELDS`: rates, quats or joints.
  - `R53_BONES_RESTS`: the rests.
- Before the fix (held to 384):
  - Bones match exactly on 379..385, and within an ulp on the limp ticks 386..400.
  - On row 401 the doll settles and stiffens on both sides, the torques come on, and the bones part.
  - The bones are 0.8 ft off by 413. R53 parted on 413.
- Cause: the test set no posed skeleton for P2. So the joints' torques pulled toward the rig's fixed riding pose.
  - The shell poses one each tick from the wreck animation.
  - The original's rests differ a lot. Part 0: `[-0.089, 0.007, -0.011, 0.996]` against the rig's `[-0.217, -0.075, 0.186, 0.955]`.

## What changed

- `r53_ride` now runs the original's node update for the tick before the Sim's tick.
- It gives P2 the original's rests for that tick, through a new `r53_doll::rests` that reads the joint records.
- Tried the rests from the row before ("lag"). They part on 402.
- The tick's own rests keep the bones within 0.001 ft through 412.

## Result

- `R53_HELD` goes from 384 to 370.
- `R53_PARTS` goes from 413 to 428. The horizon goes from 418 to 433, because the Sim's P2 gets up after 442.
- Held at 384, the truck parts on 427.
- Held at 369 or below, the truck moves on 386.
- On 428 the bones strike the truck on 427 on both sides.
  - The original's truck moves within 427.
  - The Sim's truck moves only on 428.

## What did not work or is left

- Stiff ticks still drift. That is rows 350..378 and from 401, with the torques on.
  - About 0.002 ft and 0.1 rad/s per tick, even with the original's rests.
  - Filed B76.
- With no hold at all, the bones are 3 to 4 ft off by 385. Row 349 is already 2.3 ft off.
  - The Sim's P2 also ends its crash early, before row 433.
  - Part of B76.

## Not verified

- Whether the shell's own posed skeleton (render `Body::ride` and `ragdoll_posed`) matches the original's rests in this wreck.
  - The test uses the original's rests, not the shell's.
- Why the Sim's P2 gets up near row 443, or earlier with other holds, against the original.

## Gate

- `cargo test -p game-sim --test c16_fly`: 21 passed, 8 ignored.

Next: B76. Find the torque and fade difference on the stiff ticks (row 365, `R53_BONES_FIELDS=1`).
