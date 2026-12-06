# S512: car mounts and inertia off the placed model

2026-12-01. Task: `./kit plan S512`. Follows S508, which seated the tests' truck off the image.

## What I did

- Read how the original's car constructor (0x393cc0) takes each tire mount off the model with the model
  placed. Per tire: 0x1b37b0 finds the node, 0x1b2870 runs the node world update 0x1b1750, and the world
  translation (+0xb0) is taken. It is brought back into the root's frame by 0x1b3180: p − t, then each
  rotation row dotted with it. The tire Width is added after.
- The inertia comes off the root's bounds (part init 0x1597b0). Its node bounds also go through the placed
  worlds.
- The Sim used the unplaced model. Its mounts were 0.0005 to 0.002 ft off, and its inverse inertia about
  1e-5 off (relative).
- Tests had taken the mounts and inverse inertia (body and collision object) off the RAM image.
- `crates/game-sim/src/car.rs`:
  - `CarModel` keeps its nodes.
  - `CarModel::placed(root)` does the round trip, with VU0 rounding. 0x1b1750's row 3 adds the parent's
    translation first, unlike `math::mul`.
  - New `car::spawn_root(at, facing, up)` places the root by `math::basis(at, spawn_axes(facing, up),
    orthogonalise, keep nose)`.
  - `Machine::new` and `collision_of_model` use it. `collision_of_model` now also takes the facing and up.

## Key finding

- The root must be the look-at of the squared nose and up. The body's quaternion as a matrix is not enough.
- On recording2's, first_recording's and R48's unturned truck, both give the same bits.
- On R52's leaning free07 baja, the quaternion gives mounts 1 to 3 ulps off. The look-at gives them to the bit.

## How it was proved

- Checked to the bit, not taken off the image:
  - `crates/game-sim/tests/car_spawn.rs`: constructor test on the truck, recording2 settle, R52 baja.
  - `crates/game-sim/tests/c16_fly.rs`, `seat_truck` for R48.
- The s149a free07 and free11 states exist nowhere, so those cases skip.

## Not verified / not 1:1

- R53's truck inverse inertia is 0.3 to 0.5% off the placed model's. R48's is exact.
  - R53's spawn is 0.02 ft higher (y 141.4098 against 141.38817).
  - So its inertia was built off other bounds, not rounded differently.
  - Its mounts match to the bit.
- `seat_truck` still takes R53's inertia off the image (`own_inertia` false).
- A follow-up task is filed for R53's inertia.

## Retry on 12-06

- The two earlier merges failed only because the merge worktree had no kit.toml (fixed 12-03).
- Cherry-picked the three code commits onto B81b's merge. All applied cleanly.
- B81b added a second `seat_truck` call (R53's held ride seats the truck each held tick). It now
  passes `own_inertia` false, as R53's first seat does.
- The shell's vehicle.rs change auto-merged into the wrong function: P402 split `restrike` out of
  `stand`, so `facing`/`up` were out of scope and openmx did not build. `restrike` now reads the nose
  and up off the body's turn (a marker's put-back has no stand pair to hand), as split_car.rs does.
- car_spawn, c16_fly, car_drive, car_props, replay and ai all pass; openmx builds.

## Next

- Follow-up task for R53's inverse inertia.
