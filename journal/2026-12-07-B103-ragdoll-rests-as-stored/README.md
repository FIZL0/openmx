# B103: the ragdoll's rests as the original stores them

Fixed. `Body::ragdoll_posed` and `Body::ragdoll_rig` now take each part's rest from `Skeleton::nodes`: the pose's own quaternion for a turned joint, with no normalise and no w >= 0 flip.

## Before and after

- New test: `crates/game-render/tests/ragdoll_rests.rs`. It writes every r14/s62 image's stored joint quaternions into the live pose and asserts `ragdoll_posed`'s rests equal them bit for bit.
- On main's code it failed: `left: 3, right: 1584`. First miss, r14 south-bones-after actor 0x158d410 part 0:
  - want `[-0.042299423, -3.5781613e-6, -1.9187903e-5, 0.9991046]`
  - got `[-0.042299457, -3.578164e-6, -1.9187917e-5, 0.999105]`
  - That is R78's count and R78's first value.
- After the fix: it passes, 1584 of 1584.

## What changed

- `ragdoll_posed`: rests come from `skeleton.nodes(pose).rot`. Bones still come from the composed matrices, unchanged.
- `ragdoll_rig`: same, from the pose clip's frame 0. Unturned joints still go matrix to quaternion (that is what `Skeleton::nodes` does), but now without normalise or flip.

## Tried and failed

- none

## Not verified

- How much the rig's riding-pose rests moved (the `ragdoll_rig` change) was not measured on its own. The test only reads `ragdoll_posed`. The full `cargo test` gate covers the ragdoll tests that use the rig.
- Bone positions in a real wreck were not compared to the original (R84 covers the blend on a real ride).

Next: R84, measure the shell's blend against the original on a real ride.
