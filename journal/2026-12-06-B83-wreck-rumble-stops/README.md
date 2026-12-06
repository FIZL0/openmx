# B83 — a wreck's rumble never stops

After a wreck the player's controller kept vibrating (reported 12-05; the platform and pad were not said).

## What I found

- The shell asked the pad for a 1 s rumble and left the stop to the kernel's replay length. That is an evdev FF_RUMBLE effect, played once.
- Only some kernel drivers (ff-memless ones) time that length.
- A uinput or userspace driver, and some Bluetooth or hid pads, only get "play" and "stop" events. The motor ran until the pad was let go. During a ride that is never.
- SDL's rumble path (desktop pads since B85) stops only when SDL is pumped. SDL's own Linux limit is about 65 s.

## Reproduced

Yes. A temporary uinput pad test on the code before the fix played `Rumble::WRECK` through the event motor and kept it 3 s.

- Play values seen: `[(1, 0.10 s), (0, 3.10 s)]`.
- The only stop came when the motor was dropped at 3 s. There was none at 1 s.
- Failing assert: "the motor was told to play and not stopped once its second was up".

## Fix

In `crates/openmx/src/pad.rs` and `crates/openmx/src/main/ride.rs`:

- Pads keeps when the rumble playing runs out (shell clock). Every read of the pad (drain) stops the motor once that time passes.
- Every Motor has a stop:
  - The event node's effect stop (play value 0).
  - SDL's rumble at 0.
  - On iOS and Android, stop does nothing. CoreHaptics and Android's one-shot vibration time themselves for the ask's seconds (checked in `ios.rs` and `android.rs`: both pass the seconds or milliseconds to the OS).
  - The browser has no motors.
- A Pads that is dropped (pad unplugged, seats closed) stops its rumble first.
- `Seats::stop_rumbles` stops every pad. The ride calls it each tick while a local seat is paused or Vibration is off.
- WreckRumble asks only when the bike's wreck flag is new. A wreck said on several frames in a row asks once.
  - In the normal ride loop the flag was already said once per entry.
  - This guards frames whose pass did not run.

## Tests

In `crates/openmx/tests/rumble.rs`:

- `a_held_wreck_asks_once_not_every_frame` runs in the gate.
- `a_wreck_rumble_stops_on_a_uinput_pad` runs in the gate. It says "skipped" and passes when `/dev/uinput` is not writable or the event node does not open. It passes here (5 runs out of 5): play, then a stop at the first read past 1 s, not at the 0.5 s read, then the kernel's own stop when the pad is let go. It compares times on the kernel's clock (stop minus play), so a slow read under load does not fail it.
- The whole `tests/rumble.rs`: 84 passed, 1 ignored (pad.rs's older uinput test).

## Tried and failed

- The first before-test pad had one button only. udev did not make its event node readable, so the test panicked with "a motor". With a second button (as the existing uinput test has) it opened.
- Comparing the events' times to `SystemTime`: the uinput events carry the monotonic clock, so the check failed. Gaps on the kernel's clock replaced it.

## Ride end and review

- The ride loop's end stops every pad's rumble (added after the spec review).
- The menus also read the pads every frame, so the deadline stops the motor within its second, and a dropped pad stops it.
- Two wrecks on back-to-back passes now ask once: a wreck lasts seconds, so this does not happen in a ride.
- On iOS and Android a pause cannot cut a rumble short: the OS times it, for one second at most.
- The ride-end stop landed in B83a with its own test (`a_ride_ending_with_a_rumble_stops_it_on_a_uinput_pad`); see `journal/2026-12-06-B83a-ride-end-rumble-stop/`.

## Not verified

- A real Bluetooth or USB pad by hand. No person or pad at this machine. The uinput pad stands in for a driver that ignores the replay length.
- The SDL path's stop on a real pad. No SDL pad here. The code calls `SDL_RumbleGamepad` with 0, which SDL documents as stop.
- iOS and Android. Not built here. Their stop is a no-op, so nothing changes there.
- The exact platform of the report is unknown. So whether this was the reporter's cause cannot be checked.

## Next

Next: try a wreck on a Bluetooth DualShock 4 or DualSense on Linux and on Windows. Check the motor stops after about a second.
