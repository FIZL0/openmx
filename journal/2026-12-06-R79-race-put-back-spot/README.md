# R79: where the original puts a race rider back after OffTooLong

Result: partial. The path is traced in the disassembly. The spot is not compared in PCSX2.

## The path (SLUS-20767, boot.elf)

- OffTooLong slot `FUN_0027f5a0` calls `FUN_0027b9f0(bike, 1, 0)`, unless card flag 0x10 is set.
- `FUN_0027b9f0` clears the bike's contact state (`FUN_0027b6e0`), then calls the bike's vtable `+0x248`.
  - The bike's vtable is `0x454ef0` (stored at bike `+0x48` by the constructor `FUN_00279ed0`). Its `+0x248` is `FUN_0027bb20`.
  - `FUN_0027bb20` resets the bike (`FUN_00252ee0`), then calls vtable `+0x138` = `FUN_0027b650` -> `FUN_00250580(bike, 0)`.
  - `FUN_00250580` sets the body node to the bike's saved pose: position `bike+0x3b0`, facing `+0x3c0`, up `+0x3d0`. It does not look at the track.
- So the put-back spot is whatever was last written to `bike+0x3b0/0x3c0/0x3d0`.

## Who writes the saved pose

- The bike's message slot (`FUN_0027da00`), message 4, writes it from a spot and a facing:
  - position = spot + up(`+0x3d0`) * `bike+0x13a0`
  - facing = the given facing with its height zeroed, made a unit vector (`+0x3c4 = 0`)
  - it also copies the pose to `bike+0x1350..0x137c`
- Message 3 copies a pose from `bike+0x3e0..0x40c` and resets the bike.
- The sender of message 4 is `FUN_003a6dc0`, on the rider's record in the race (spot at record `+0x90`, facing at `+0xa0`). The bike's tick `FUN_0027bef0` calls it in the activity's race mode (the mode word is 3), and on any other mode it resets from `+0x1350` instead.
- The record's `+0x90/+0xa0` are written by:
  - `FUN_003a3320`: the start grid. The spot comes from the camera, 15 ft along the facing.
  - `FUN_003a4210`: copies a position (`+0x40`) and facing (`+0x50`) of another object into every record. Probably a gate crossing, not confirmed.

## What this says about the port

- `Laps::way_back` uses the card's aim on the paths. The original uses a stored spot and facing from the race record, not the nearest path point.
- The original lifts the bike by `bike+0x13a0` along up. The port's put-back sets it on the ground.
- The facing is the stored facing with its height zeroed, not the path's way at the aim.

## Not verified

- Which object `FUN_003a4210` reads `+0x40/+0x50` from (a checkpoint gate is a guess).
- The value of `bike+0x13a0`.
- The PCSX2 check (ride off sx01 at the first turn, read the reset spot). The emulator here has no key automation, and the headless run was not compared.
- That the mode word 3 means a race. Read from the code only.

Next: read `FUN_003a4210`'s caller `FUN_003a5200` and the gate's `+0x40/+0x50`, then compare in PCSX2 with a pad tape that rides off sx01.
