# 2 — waits for the buggy recording (PART)

Task S507. 2026-12-05.

## What I did

- S507 is reopened. The person answered "Keep: wait for a recording of the buggy driven into free09's truck."
- S507 now waits on that recording. It no longer waits on S499, which is dropped.
- No code change in this session.
- research/r48/index.md already says the drivers' world has the change, not checked against a drivers' capture.

## What I checked

- The change is on main already (commit 3d1518440 / a28a8eb58). In a driven car's world, a parked car whose own rays strike the driven car's hull calls its enable (driven word set, brakes off). See `Machine::cars_met` in crates/game-sim/src/car.rs, the S507 comment near line 4187.
- No recording of the buggy driven into the truck exists yet.
- context/capture/s499/ holds only switch.p2m2 and an empty switch.csv. S499's try with a generated tape never put the buggy out.
- There is no ride.p2m2.

## What I did not do

- I did not record it myself. S499 already tried with a generated tape and failed.
- Driving the buggy into the truck needs a person with a pad in the emulator. The steps are in context/notes/wizards/S499.sh.
- The desktop is unlocked today, but that does not supply the drive.

## Not verified

- The change against the original. There is no drivers' capture. A person needs to record it.

## Next

- Once ride.p2m2 is recorded from save slot 4, capture rows from it with research/c34/capture.sh (car and truck bodies).
- Compare whether the parked truck's brakes are off on the ticks its own rays strike the buggy.
- Keep the change if they agree.
- Revert it if the original's truck stays braked. S491 found that in the riders' world.
