# F108a — Phone app touch pad haptics

The phone's touch pad now gives a short tick on a button press and at the stick's edge. The tick is off when the Vibration setting is off.

## What I did

- `crates/openmx/src/touch_pad.rs`:
  - New `Tick` type (`Press`, `Edge`). The pad asks for a tick. `take_tick(vibration)` hands it over once. It gives none when Vibration is off.
  - A button press ticks only when no other finger already holds that button. A second finger on a held button is not a new press.
  - Several presses in one frame make one tick. A press beats the stick's edge in the same frame.
  - The stick ticks once when it reaches its base radius (full deflection). It re-arms only when it comes back inside 90% (`REARM`). A new finger on the stick starts armed.
  - Touches on no control give no tick. Touches on the hidden pad (menu clicks) give no tick.
- `touch_pad::VIBRATION`:
  - An atomic, default on. It holds the Vibration setting. `--no-vibration` turns it off.
  - The front end's frame loop (`main/front.rs`) stores it.
  - Each ride frame (`main/ride.rs`) stores it too, beside the wreck rumble's own `vibration`.
- `ios.rs` and `android.rs`:
  - The touch pad's read (snapshot with `read=true`) takes the tick and plays it.
  - The tick lands on the read that hands the press to the game. That is at most one frame after the touch.
- `openmx-ios` `sys.rs`, `haptic(edge)`:
  - Uses `UIImpactFeedbackGenerator`, style light, on the main queue.
  - One generator is kept.
  - Intensity 1.0 for a press, 0.5 for the edge.
- `openmx-android` `sys.rs`, `haptic(edge)`:
  - Uses the decor view's `performHapticFeedback`.
  - `VIRTUAL_KEY` (1) for a press. `CLOCK_TICK` (4) for the edge.
  - Runs on its own thread, like `vibrate`.
- `GLOSSARY.md`: new term "Haptic tick".

## Decisions

- The tick is taken at the pad read, not on the touch event. This keeps the change inside `ios.rs` and `android.rs`. It does not touch `ios_gpu.rs` or `android_gpu.rs`.
- The edge's "smaller tick" is half intensity on iOS and `CLOCK_TICK` on Android.

## Checks

- `cargo test touch_pad`: 17 pass. Three new tests:
  - `a_press_ticks_once`
  - `the_stick_ticks_at_its_edge_until_it_comes_back_in`
  - `no_tick_with_vibration_off`
- `cargo check` of the Android app (example `openmx`, feature `android`, `aarch64-linux-android`, NDK clang). Builds clean.
- `cargo check` of the iOS app (bin `openmx`, `aarch64-apple-ios`, clang and the iPhoneOS SDK in `~/.local/share/hst-ios`). Builds clean.
- First try: the iOS check failed without a C compiler, in the `blake3` and `ring` build scripts. Setting `CC=clang` and the SDK as the sysroot fixed it.

## Not verified

- The feel on a real iPhone or Android phone. No device was driven in this task. The user asked to avoid iPhone 15 testing unless needed. The Android emulator has no vibrator to feel.
- Whether `impactOccurredWithIntensity` and `CLOCK_TICK` feel "smaller" enough. That is a judgment for a device.
- The spec review noted some Android phones play little or nothing for `CLOCK_TICK`. If the edge tick is missing on a phone, use `VIRTUAL_KEY` for it too.

## Next

- Try it on a phone.
- Tune the edge tick's strength if it feels too strong or too weak.
