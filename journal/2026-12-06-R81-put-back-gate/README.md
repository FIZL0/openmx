# R81: which object gives the race record its put-back spot, and the lift value

Result: fixed. Both questions are answered from the disassembly (SLUS-20767, boot.elf). Nothing is compared in PCSX2.

## Answers

- The object is the gate the rider just crossed: a checkpoint gate or the finish line.
- Record `+0x90` = gate centre (gate `+0x40`).
- Record `+0xa0` = gate forward direction (gate `+0x50`).
- This record belongs to MachineRace. It is not shown to drive a motocross race's put-back (see below).
- The lift `bike+0x13a0` is 0.0.
  - Only three accesses exist in the whole disassembly.
  - The bike constructor stores zero (`0x27a6f8`, `$f1` from `mtc1 $zero` at `0x27a634`).
  - Loads at `0x27db54` (message 4) and `0x27ebc4` (`FUN_0027e9d0`).
  - No address of `+0x13a0` is taken with `addiu`.
  - This does not rule out a block copy or a write by computed offset.

## How it was read

- `FUN_003a5200` is not a real caller.
  - It is a this-adjusting thunk (`j 0x3a4210; addiu $4,$4,-352`).
  - It sits in slot `+0x1c` of the listener vtable `0x45d370`.
- The constructor `FUN_003a21b0` sets that listener at activity `+0x160`.
  - It registers the listener on the course object (activity `+0x50`) with `FUN_0025f270`.
- The course calls slot `+0x1c` with (listener, course, racer progress record, gate).
  - `FUN_00262aa0` handles checkpoint gates (list at course `+0x70`).
  - `FUN_00260820` handles the finish line.
- `FUN_00246720` is the crossing test. Gate fields:
  - `+0x40` centre.
  - `+0x50` forward normal.
  - `+0x60` width axis.
  - `+0x70` width.
  - `+0x74` height.
- `FUN_003a4210` acts only when progress record `+8` has flag `0x4` set.
  - It writes the same gate spot and facing into every record in activity `+0x1c4` with `+0x6c` set.
  - It re-aims them at the next gate.

## Corrections to R79

- The class that owns `FUN_003a4210` is MachineRace (`MXActivityMachineRace.cpp`). It is not the motocross or supercross race.
- `FUN_003a3320` is MachineRace's start. Its spot comes from the course path, not the camera.
- `FUN_0027bef0` is not the bike's tick. It handles an input event (actions 76 and 77), apparently the manual reset button.
- The mode word is course `+0x64`.
  - Run, HitProgression and StuntCompetition (freestyle activities) set 3.
  - MachineRace sets 1. Hit fast lap sets 2.
  - So 3 does not mean a race.
- With mode 3, the reset sends message 4 with the record spot.
  - Exceptions by name: StuntCompetition and HitFreeride.
- With mode 1 or 2, the reset copies `bike+0x1350..` to `+0x3b0..` only if progress record flag `0x800000` is set.
  - Then it does the put-back `FUN_0027b9f0`.

## A second writer of the saved pose (missed in R79)

- `FUN_0027e9d0` writes the saved pose. The course update `FUN_00262aa0` calls it for each racer.
  - The call goes through the bike's listener (vtable `0x45504c`, slot `+0x20`, thunk `0x281ae0`).
  - It passes a position and a facing (progress record `+0x120`).
- Normally it takes the bike's own position, not the passed one.
- With progress record flag `0x800000` (or no activity), it takes the passed position. The course builds that from the course path.
- If it finds ground there with up.y > 0.8, it saves three values:
  - `bike+0x3b0` = that position + up * lift (0).
  - `+0x3c0` = the passed facing, height zeroed, made unit length.
  - `+0x3d0` = the ground normal.
- When `bike+0xc84` is 0xd, this ground check is skipped. A separate branch can save a pose instead.
- So outside the mode-3 reset, the OffTooLong put-back goes to the last spot saved this way, not to a gate.

## What failed

- `FUN_003a5200` has no function entry. `./kit fn` fails. `./kit dis` was used instead.

## Not verified

- Nothing is compared in PCSX2 or a RAM image.
- The course mode word of a supercross or motocross race.
- The meaning of progress record flags 2, 4 and `0x800000`, and of record `+0x40`.
- What the facing at progress record `+0x120` is.
- Who reads the record spot in MachineRace, whose mode word is 1.
- `FUN_003a7f80` (called by `FUN_0027b9f0`) was only glanced at. It did not appear to write the saved pose.

Next: F109 should match `FUN_0027e9d0`'s saved pose. Then compare with PCSX2 by riding off sx01 and reading `bike+0x3b0` and the lift `bike+0x13a0`.
