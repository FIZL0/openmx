# F98: the Android app asks its screen for the menus' low rate

The Android window now asks its screen for the frame limit through `ANativeWindow_setFrameRate`, as
the iPhone's P248 ask does: 30 for the menus at rest (F84), nothing (0, the screen's top) in a ride.

## What changed

- `pace::window_frame_rate`: the rate to ask, from the screen's top rate, the limit and whether the
  present waits for the refresh. Same rule as the iPhone's (`pace::screen_rate`): a limit that divides
  the top rate at least twice, else 0. Unit test `the_android_window_asks_for_the_resting_rate`.
- `android_gpu.rs`: `GpuWindow::screen_rate` asks only when the rate changes or a new native window
  comes (the old one goes away when the app leaves the screen), and logs `android: the screen asked
  for 30 fps` / `... for its top rate`.
- `ANativeWindow_setFrameRate` is Android 11's (API 30) and the app runs from 8 (API 26), so it is
  looked up with `dlsym` in libandroid.so, not linked; older phones log that it is not there.
- `frame_timing.rs` and `screen.rs`: the screen-rate call is made on Android as well as the iPhone.

## Decisions

- The window's `refresh` stays the screen's top rate on Android (on the iPhone it becomes the asked
  rate). Android treats the ask as a hint it may pass over, so the loop's floor keeps holding 30;
  dropping the floor would let a phone that ignores the ask run the menus at 60 again.
- Compatibility "default" (the app's own pictures), not "fixed source" (video).
