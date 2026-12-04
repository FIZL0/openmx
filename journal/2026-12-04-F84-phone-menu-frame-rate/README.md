# F84: phone menus rest at 30 fps

Phone menus now draw at a low rate to save battery. Rides keep the full rate. Desktop is untouched. Next: F98, the Android screen-rate ask.

## What changed

- New module `crates/openmx/src/menu_rate.rs`: the `MenuRate` chooser, `RESTING_FPS = 30`, `REST = 1.5 s`. Five unit tests.
  - A menu at rest runs at 30 fps.
  - A touch, press or animation gives the asked rate in the same frame.
  - A ride always gives the asked rate.
  - Desktop is untouched.
  - A lower asked limit is kept.
- `main/front.rs` marks the menu busy on any press, click, touch, the Garage's turning stand, or a download holding `keep_awake`.
- `main/ride.rs` counts a ride as a menu only when it is offline, every seat is paused, and no Tricks, Pause Garage or Photo screen is open. Otherwise it runs at the full rate.
- `keep_awake::Awake::on` is no longer test-only.

## How the limit reaches the screen

- iPhone: the limit goes through the existing P248 screen-rate ask (`picture_floor` to `GpuWindow::screen_rate`). The screen itself runs at 30 Hz.
- Android: the loop's floor holds 30. There is no window frame-rate ask there yet (F98).
- Web: unchanged. It paces by the browser's frames.
- Log lines: `menu rate: at rest, 30 fps` and `menu rate: up to the asked rate (...)`.

## First tap after a rest

- The chooser runs after the frame's input is read. So the frame where a tap is seen already waits at the full rate.
- Worst added delay before a tap is read: one 33 ms frame.

## Decisions (from the spec review)

- Web page: left out. It runs the same menu loop, but `pace::Limiter::wait` never sleeps on wasm; the browser's animation frames pace it. So it does not share the frame-limit path the brief names.
- Ambient animations (the title's breathing prompt, the track list's slideshow, long names scrolling by themselves, rain under a still pause) are not counted as busy: they would keep the title up at 120 Hz for ever, which is what the task wants gone. They draw at 30 fps at rest. Scrolls and screen changes follow a press, so the 1.5 s rest after it covers them.
- "No redraw at all while nothing changes" skipped: the menu's picture changes on many screens every frame (the prompt, the slideshow), so it would rarely help.
- First tap: a tap that lands mid-rest waits at most one 33 ms frame before it is read; on the iPhone the screen then asks for its top rate on that same frame. Not measured on a phone.

## History

- An earlier attempt on `wip/F84` did the same work but did not land. The merge gate failed on game-sim's ai tests, which this work does not touch.
- `main.rs` has since been split into `main/*.rs`. The patch was re-applied by hand to `main/front.rs` and `main/ride.rs`.

## How it was proved

- `cargo test -p openmx --bin openmx menu_rate`: 5 passed.

## Not verified

- iPhone 15 Pro: no log of the asked rate in a menu or a ride. The phone only runs release builds, and this branch has no iOS build until it is released.
- Android: no device or emulator check. No APK of this branch was built here.
- Visual lag on the first tap on a real phone: not checked by hand.

## Next

Next: F98, the Android screen-rate ask (filed here; the earlier attempt named it F86, which never landed).
