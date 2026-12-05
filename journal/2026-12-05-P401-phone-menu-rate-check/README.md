# P401 — F84's phone check: the menu rest does not reach the picture

F84's menu rest does not reach the iPhone's picture. The menu asks for 30 fps, but a paused ride still draws 60 fps. Rides run at the full rate (60, the phone's own frame limit). Filed B73.

## What was checked

- Built main on the iPhone 15 Pro path and installed it on the phone.
- Read the frame rate in a menu, then in a ride, then in a paused ride.

## Build

- Main at 29ebc9f87. Build 6168, v0.23.0 shown on the menu.
- Built with `PATH=$HOME/.cargo/bin:$PATH tools/ios-ipa.sh`, on this machine (omarchy-corsairai). Took 1m19s.
- Not built on omarchy-desktop.
  - Both machines have the same iPhoneOS.sdk and rustup toolchain.
  - omarchy-desktop's openmx checkout is behind main and has its own `.runner/`. Left alone.
- Copied the .ipa over. Installed it with iFizBox `tools/ui-15.sh P401 install`. Lock P401 taken and released.

## Phone before

- The v0.22.0 release app, build 6054.
- It predates F84. F84's commit is not in v0.22.0.

## Phone settings

- `settings.txt`: vsync = on, frame_limit = 60.
- Log: "ios: the screen up to 120 fps, low power mode off, thermal state nominal". GPU: Fifo.
- So "the full rate" here is 60, not 120.

## Menu results

- Title screen (landscape) and main menu. Log lines, in order:
  - "ios: the screen at 60 fps"
  - "menu rate: at rest, 30 fps"
  - "ios: the screen at 30 fps"
- A Cross tap gives:
  - "menu rate: up to the asked rate (60)"
  - "ios: the screen at 60 fps"
- 1.5 s later:
  - "menu rate: at rest, 30 fps"
  - "ios: the screen at 30 fps"
- The track list reads the same.
- The front end prints no line a second. Its real drawn rate could not be measured. Only the ask is logged.

## Ride results

- Free Ride → MX Unleashed: the freeride maps (world_mxu_free, spawn mxu_free07). Gas held 15 s.
- Line a second: "60.0 fps" (58.0 the first second).
- "ms a frame: ... all 16.66-16.73". Widest gap 17.5-20.7 ms.
- Full rate held.
- The gas hold gave only about 1 mph. The touch spot is likely off. The ride loop still ran at full rate, which is what was checked.

## Paused ride results

- PAUSE tapped, then 8 s of waiting.
- Log: "menu rate: at rest, 30 fps", then "ios: the screen at 30 fps".
- Every following second still reads:
  - "60.0 fps"
  - "all 16.67" ms a frame
  - "wait 11.7 ms" a frame
  - Bike "(frozen)"
- So the asked 30 is not kept.

## Cause (read from code)

- `crates/openmx/src/main/frame_timing.rs`: `picture_floor` calls `GpuWindow::screen_rate` in `crates/openmx/src/ios_gpu.rs`.
- `screen_rate` sets refresh = 30. It asks the screen through `openmx_ios::set_frame_rate` (CADisplayLink preferredFrameRateRange 30-30, in `crates/openmx-ios/src/sys.rs`).
- iOS treats that as a hint. Under Fifo it keeps presenting at 60.
- Refresh now reads 30, so `pace::frame_floor` adds no sleep. Nothing holds 30.
- The 60 ask works. Rides measure 60.0.

## Filed

- B73.
- Fix idea: keep the loop's own sleep floor when the ask is below what the present keeps, as Android does. Or pace the present.
- Check on the phone.

## Phone put back

- The v0.22.0 release's `openmx-ios.ipa` installed again.
- CFBundleVersion checked: 6054.

## Not verified

- The front end's actual drawn rate. There is no per-second line there, only the ask. B73's fix should be checked there too.
- First-tap lag by eye. Not looked at. No person was present, so only screenshots were used.
- 120 Hz full rate. Not tried. The phone's settings hold frame_limit 60, and changing the person's settings was not wanted.

## Files

- Log copy: `/tmp/p401/openmx-log-p401.txt` on omarchy-desktop.

## Next

- B73.
