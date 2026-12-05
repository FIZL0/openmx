# B73 — the iPhone's paused ride now really rests at 30 fps

Fixed. On the iPhone 15 Pro a paused free ride now draws 30.0 fps (33.33 ms a frame). A ride still draws 60.0. Reproduced first with a unit test, then checked on the phone.

## Cause

- The iPhone asks its screen for the menus' resting 30 (CADisplayLink preferredFrameRateRange 30-30, P248).
- iOS treats that as a hint. Under Fifo it keeps presenting at 60.
- The window then reported refresh 30, so `pace::frame_floor` put no sleep in. The loop ran at 60.
- Found by P401.

## Fix

- `crates/openmx/src/pace.rs`: new `PRESENT_KEEPS` (60, the lowest rate the iPhone's present is seen to keep) and `paced_refresh(top, asked)`.
  - It returns the asked rate where that is at least 60, else the screen's top.
  - So under the 30 rest the loop keeps its own ~33 ms sleep floor, as the Android window does (F98).
  - A ride's 60 asked of a 120 screen stays the present's, with no sleep on top (P248's reason).
- `crates/openmx/src/ios_gpu.rs`: `GpuWindow::screen_rate` sets refresh through `paced_refresh`.
  - The screen is still asked for 30. That ask is harmless.
- `crates/openmx/src/main/frame_timing.rs`: comments updated.
- Chose the loop floor over pacing the present (CAMetalLayer present `afterMinimumDuration`).
  - It is smaller, matches Android, and needs no change in the wgpu present path.

## Reproduce (before)

- Unit test: `pace::tests::an_iphone_asked_for_30_still_gets_the_loops_floor`.
- With `paced_refresh` written as today's rule (`asked.or(top)`), it failed.
  - Floor for 30 under 60 was None. Wanted 33.3 ms.

## After

- The test passes, with the other 19 pace tests.

## Phone check (after)

### Build and install

- Built with `PATH=$HOME/.cargo/bin:/usr/bin:/bin tools/ios-ipa.sh` on omarchy-corsairai, at commit 7276ac82e. That is the build stamp shown on the title screen.
- Installed with iFizBox `tools/ui-15.sh B73 install` on omarchy-desktop.
- Lock B73 taken and released.

### Settings

- As P401: vsync on, frame_limit 60, screen top 120.

### Steps

- Title → Cross → Free Ride list → MX Unleashed, the freeride maps → Cross.
- Ride about 37 s, then PAUSE tapped, then 14 s waited.

### Ride lines

- "60.0 fps".
- "all 16.66-16.69" ms a frame.
- Wait about 10.8 ms.

### Pause lines

- "menu rate: at rest, 30 fps".
- "ios: the screen at 30 fps".
- One 54.5 fps second, then every second 29.9-30.1 fps.
- "all 33.31-33.36" ms a frame.
- "pace 24.6-25.2" ms (the loop's sleep).
- Wait 0.15 ms.
- Bike "(frozen)".

### Files

- Log copy: `/tmp/b73/openmx-log-b73.txt` on omarchy-desktop.

## Phone put back

- The v0.22.0 release's `openmx-ios.ipa` installed again (`gh release download`).
- CFBundleVersion read back: 6054.

## Seen, not changed

- In the pause, some seconds read "pictures 25.1-41.6 ms apart".
- The picture moments now step on the 120 Hz top's grid, while pictures come every 33.3 ms.
- The ride is frozen there, so nothing moves on screen.
- Not looked into further.

## Not verified

- The front-end menus' drawn rate.
  - They print no line a second (as P401 found).
  - They take the same `picture_floor` path, so they should rest at 30 too.
- A 120 fps frame limit on the phone. Not tried. The phone's settings hold 60 and were left alone.
- By eye on the phone. No person was present, so only the log and screenshots were used.

## Next

- None needed for B73.
