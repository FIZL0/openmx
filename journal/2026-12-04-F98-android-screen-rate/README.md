# F98: the Android app asks its screen for the menus' low rate

The Android window now asks its screen for the frame limit through `ANativeWindow_setFrameRate`, as
the iPhone's P248 ask does: 30 for the menus at rest (F84); in a ride the frame limit only where it divides the screen's rate
(60 on a 120 Hz screen), else nothing (0, the screen's top), as on the iPhone.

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
- winit's monitor did not say the emulator's refresh, so the first build asked "its top rate" even
  at rest. A screen with no stated rate is now taken as 60, as the loop's floor already takes it
  (in `pace::window_frame_rate`, so the unit test covers it; the spec review caught it untested).
- The `unsafe` FFI (`dlopen`/`dlsym` and the call) lives in `crates/openmx-android/src/sys.rs`
  (`openmx_android::ask_frame_rate`), as the crate's other JNI and libc calls do: `crates/openmx`
  denies unsafe code, and the first APK build failed on that.

## Checked

- `cargo test` unit test `the_android_window_asks_for_the_resting_rate` (pace.rs, run from
  tests/markers.rs).
- Emulator (AVD openmx36, Android 16 / API 36, x86_64 APK from `tools/apk.sh`), app log:
  - title screen at rest: `menu rate: at rest, 30 fps` then `android: the screen asked for 30 fps`
  - a touch: `menu rate: up to the asked rate (60)` then `android: the screen asked for its top rate`
  - into a ride (Cross on the touch pad): `asked for its top rate`, and no 30 ask through the ride
  - the pause, still: `menu rate: at rest, 30 fps` then `android: the screen asked for 30 fps`

## Not verified

- That the emulator's or a phone's display really switched rate: the ask returned 0 (taken), but
  Android is free to pass over it, and the emulator's display has no rate of its own to change.
  A real 90/120 Hz Android phone is not attached to this machine.
- The Android 8-10 path (no `ANativeWindow_setFrameRate`, logs "not asked"): no such image here.

Next: none.
