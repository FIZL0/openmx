# P403: race off-track countdown, arrow and reset

Off the track in a race, the HUD now counts down 5 to 1. It points an arrow back to the track.
After 5 seconds off, a human rider goes back on the track.

Screens

- ![Countdown and arrow](countdown-and-arrow.png)
- ![Countdown and arrow, zoomed](countdown-and-arrow-zoom.png)
- ![Put back on the track](put-back.png)

## What was done

- Countdown:
  - Off the track in a race (not practice), the HUD shows a grey 5..1 under "Off Track".
  - Box `OffTrackCountdown` at x 320, y 98, size 32, grey 200,200,200.
  - Read every frame from the card's off-track clock (`LapCard::off_track`).
  - Up to 1 s shows "5". Up to 2 s shows "4". And so on to "1" at 5 s. None past 5 s.
  - From SLUS-20767's off-track nag slot `FUN_002814d0` (strings at 0x433bf8..0x433c18).
  - Code: `OffTrackShown`, `off_count` and `off_track()` in `crates/openmx/src/ride_hud.rs`.
- Arrow:
  - An orange arrow sits above "Off Track". Its middle is at layout 320, 64, between the lap and place box and the warning.
  - It turns by the card's `to_track`, against the view camera's look along the ground.
  - The original's arrow is a 3D model. The bike at +0xfd8 aims it, through the off-warning slot `FUN_0027f240` copying card +0x180.
  - Ours is a flat arrow, seen from about 50° above. Its side is darker orange (170,85,0) under an orange top. It is drawn with needle sprites.
  - The cameras' looks reach the HUD through a new `looks` field on `RideHud` (`main.rs`, filled in `main/ride.rs`).
- Reset:
  - The race says `OffTooLong` after 5 s off (supercross `off_limit`).
  - A human rider whose card lacks flag 0x10 (`NO_LINE`) goes back on the track inside the sim tick.
  - The path runs: `Sim::off_too_long` (game-sim `lib.rs`), then `Laps::way_back` (`race.rs`), then `World::ground`, then `Rider::put_back_on` (`rider.rs`).
  - `Laps::way_back` uses the point of the card's aim spot on the paths. If there is none, it uses the kept spot. It faces the path's way there, flat.
  - The original's OffTooLong slot `FUN_0027f5a0` calls the bike reset `FUN_0027b9f0(bike, 1, 0)` unless card flag 0x10 is set.
  - The race step now reports who it put back. The rider's frame says `respawned`, which snaps the camera. Without it, the camera stayed behind and the rider was out of view.
- Shell lines for tests:
  - `race: player N off track countdown K at T s`
  - `race: player N off too long at T s, now at (x, y, z)`
- Tests:
  - `off_the_track_too_long_counts_down_and_puts_the_rider_back` in `crates/openmx/tests/race_warning.rs`.
    - Headless sx01: off at 6.57 s, then 5, 4, 3, 2, 1 a second apart.
    - Put back at 11.57 s. The warning is gone at 11.60 s.
  - `off_the_track_the_hud_counts_down_and_points_back` in `crates/openmx/tests/ride_hud.rs`.
- Shots:
  - `countdown-and-arrow.png` and its zoom. Headless sx01, frame 420. It shows "Off Track", a grey "1", and an arrow pointing back-right to where the track is.
  - `put-back.png`. Frame 456. The rider stands on the track facing along it. The camera is behind.

## What failed or was fixed on the way

- The first try flashed "5" for one frame at the reset. The clock is set back to 0 while the rider is still off. The countdown now hides at a zero clock. The original's nag, a second apart, never shows it.
- The put-back first left the camera behind, so the rider was out of view. Fixed by marking the frame as put back.

## Decisions

- The spot on the track is our own choice. The original's put-back goes through the bike's respawn slot (vtable +0x248). Its race placement was not traced.
  - We use the card's aim spot, the last one it had on the track.
  - We ground it and face it along the path. The rider stops.
- Only humans are reset. The port's AI riders keep their own way back.
- The countdown steps on the clock, not on the nag ticks. The original's nag ticks are about 1.067 s apart. Ours can step up to about 0.3 s earlier.
- The arrow is flat 2D. It is not the original's model.

## Not verified

- The original's placement point and facing after a race reset. Only compared by eye, with B86's `original-reset.png`.
- The arrow's look against the original's model: size, tilt and the colour of its side.
- Split screen and the online race. Each view gets its own camera look. Neither was ridden.
- AI riders that go off too long.
- The GPU renderer's drawing of the arrow. The shots are from the headless software path.

Next: compare a race reset's spot against the original in PCSX2. Trace the race placement of vtable +0x248.
