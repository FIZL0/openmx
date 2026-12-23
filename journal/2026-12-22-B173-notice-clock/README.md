# B173: the slow drawing notice vanished before the player could see it

## What was wrong

- The "Running without your graphics card" notice (B167) was gone before the player saw it.
- T93 found it on Windows 11 in a VM.
- The warm frame (drawn behind the loading screen) took 11.4 s on nat01.
- The notice's 12 s clock started on that warm frame, so the notice used up its time while loading.
- Cause: ride.rs started the clock when the first picture was laid out, just before the warm frame.
  The warm frame's time counted.

## Reproduced before the fix

- Unit test `the_slow_drawing_notice_waits_for_the_first_picture` in crates/openmx/tests/ride_hud.rs.
  - Run against the old rule, moved unchanged into the new `NoticeClock` type.
  - FAILED: "1 s after the first picture, left: false, right: true" (13 s warm frame).
- Real ride on main's build: nat01, 4 riders, 1280x800 window on a private weston display.
  - Mesa llvmpipe adapter. Process held to 5% of one CPU once loading ended.
  - Warm frame 15.0 s.
  - Window pictured every 3 s.
  - The notice was on the first picture only. That picture stayed up about 9 s, because frames were that slow.
  - The notice was gone in the second picture.

## What changed

- `NoticeClock` in crates/openmx/src/ride_hud.rs.
  - `shown` reads 0 until `seen` is called.
- ride.rs calls `seen` after the picture has gone to the window.
- Applies to GPU and software drawing both.

## After

- The same unit test passes.
- All 107 ride_hud tests pass.
- Same real ride, warm frame 15.4 s: the notice is on every picture taken (5 of 5, over about 12 s).

## Tried that failed

- A CPU share of 30%, then 12%. Warm frames were only 3 s and 6 s, too short to show the bug.

## Spec review

- Skipped. The diff is small (under 50 lines).

## Not verified

- Real Windows with its Basic Render Driver. The VM is not on this machine.
- llvmpipe on Linux was used instead.
- Pictures are not committed (game content).
