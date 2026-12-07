# F109: the race put-back goes to the pose the course's aim keeps

Result: fixed.

## What changed

- The off-track put-back (OffTooLong) in a race no longer goes to the nearest path point.
  - `Laps::way_back` is removed.
  - The bike is set down at its saved pose (`ride.back`).
  - The original's reset does the same: R79 `FUN_0027b9f0` -> `FUN_00250580` reads bike+0x3b0/0x3c0/0x3d0.
- Who writes that pose in a race: `FUN_0027e9d0` in SLUS-20767.
  - The course update calls it for each race card.
  - With card flag 0x800000 (the computer aim, `race_card_flags::COMPUTER_AIM`), it takes the aim's point and way. It does not take the bike's own spot.
  - Every sx01 race card has that flag.
  - It runs the clearance test (`FUN_0027e530`, the port's `ride::clearance`).
  - It keeps the spot only when the spot is clear and ground up.y > 0.8.
  - Facing is the way with height zeroed, made unit length.
  - Up is the ground normal.
  - The course only tells the aim while the rider is on the track. Off the track, the pose stays at the last one kept there.
- New `race::aim_back` does that write.
- New `Laps::keeps_back` is true when the race has started and the card has the computer aim.
- `Sim::aims_kept` in lib.rs applies each Aim notice before `off_too_long`.
- The bike's own per-frame record update (`Ride::keep_back`, from the bike's spot) does not count for such a card.
  - `Sim::race_ride` takes the pose before the bike's frame.
  - `Sim::race_bike` puts it back after.
  - A cannonball is the exception. The original keeps that branch (bike+0xc84 = 0xd), whatever the flag.
- No lift. bike+0x13a0 is 0 (R81), so none is added.
- There is only one saved pose. So the hand reset (L1+R1) and the reset after a wreck in a race now also land on the aim-kept pose, as in the original.
- F105 test in `crates/game-sim/tests/race.rs`, `an_ai_rider_off_the_track_too_long_is_put_back_on_it`:
  - Holds the AI rider on sx01's track for 10 ticks first.
  - Checks the kept pose equals the last aim's point on the floor, and faces the aim's way flat.
  - Checks the pose does not move while the rider is off the track.
  - Checks the put-back lands on the kept pose (0.0000 ft off).

## Compared with the original (RAM image)

- `pose.py` (in this folder) reads every bike out of a RAM image.
  - A bike has vtable 0x454ef0 at bike+0x48.
  - Run on `context/states/s282c-sx01-race.ee.bin`, a live sx01 race with 4 riders.
- All four cards have flag 0x800000.
  - Flags: 0x198000a, 0x1880c06, 0x1980c0a, 0x1980c0a.
- The lift bike+0x13a0 is 0.0 on all four.
- Each saved pose is 26-29 ft ahead of its bike on the track. It is on the ground, not under the bike.
  - Example: bike at (72.4, 92.5, 450.5), saved (101.8, 90.0, 448.5), facing (0.066, 0, 0.998), up (0, 1, 0).
  - Another: bike at (494.0, 94.5, 689.4), saved (495.9, 92.7, 715.6), facing (1.0, 0, 0.018).
- bike+0x1350 equals the saved pose. Card +0x40 is 1.

## Why the aim's point, not the bike's own spot

- The brief says "the bike's own last position". That is the writer's branch for a card without flag 0x800000.
- Every live sx01 race card has the flag, and the RAM image shows the saved poses ahead of the bikes. So the aim's point is what the original keeps here.
- The save-and-restore around the bike's frame is needed: without it the bike's own update keeps writing its off-track spot, and the put-back would land off the track.

## What failed

- The bike addresses from an older note (0x8c9af0 and others) in s282c were AI brain objects, not bikes.
  - The bikes were found by scanning for the vtable instead.

## Not verified

- The saved point was not compared number for number with the port's computer aim from the same image.
  - That needs the image's cards and track loaded into the port.
  - The race_sx01 test tools load C31's start image, not s282c.
  - Only this was checked: the saved point lies ahead on the track, at ground height.
- No ride off the track in PCSX2.
  - No pad tape that rides off sx01 for 5 s was made.
  - The RAM image check stands in for it.
- Before the race starts (laps not started), the bike still keeps its own spot, as before.
  - What the original does before the course's first update was not read.
- Hand reset and wreck reset in a race now use the aim-kept pose.
  - No capture of those in a race was compared.

Next: compare the saved pose number for number.
- Load s282c's cards into the port, as `tests/ai/race_sx01.rs` does for C31.
- Run `RaceRules::computer_aim` and `race::aim_back`.
- Compare with each bike's +0x3b0.
