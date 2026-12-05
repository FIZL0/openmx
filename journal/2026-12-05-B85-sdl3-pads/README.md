# B85 SDL3 pads

## What was done

- B85 ports opentennis's B788: desktop pads (Windows, macOS, Linux) now read through SDL3's gamepad API.
- SDL is built in statically via sdl3-sys 0.7 (SDL 3.4.22, build-from-source-static).
- New crate `crates/openmx-sdl` holds all unsafe SDL calls. openmx forbids unsafe code.
- `crates/openmx/src/sdl_pad.rs` puts each SDL pad out as a js device `sdl/<id>`.
  - Xbox js button order.
  - Triggers as js trigger axes.
  - D-pad as hat.
  - Seats, bindings and the menus are unchanged.
- `sdl_pad.rs` is mounted inside `pad.rs`, so the ~13 integration tests that mount `pad.rs` need no change.
- Removed: gilrs and `win.rs`. The gilrs backends were Windows XInput, Windows.Gaming.Input and macOS IOKit.
- Removed: the `windows` crate dependency from openmx.
- Linux:
  - The machine's own pads (`/dev/input`) go through SDL.
  - The js reader stays only for stand-in folders (`OPENMX_PAD_ROOT`, tests) and for `--pad`'s named node.
- Steam rules:
  - SDL applies `SDL_GAMECONTROLLER_IGNORE_DEVICES` and the Steam virtual-pad rule itself.
  - The old id check (`readable`) is not applied to SDL pads. Steam's virtual pad wears the ignored pad's ids.
  - Still skipped: a program's own uinput pad (P46, found via sysfs of SDL's node path, Valve 28de excepted).
  - Still skipped: motion sensors.
  - Still read: joycond's "Nintendo Switch Combined Joy-Cons".
- Rumble on SDL pads goes through `SDL_RumbleGamepad`.
- Rumble on Linux js-folder pads keeps the evdev motor, renamed `EventMotor`.
- `tools/release.sh` refuses a Linux, Windows or macOS binary without SDL built in.
  - It checks for `SDL_GAMECONTROLLER_IGNORE_DEVICES`.
  - opentennis's script does the same.
- B786 (virtual-pad classifier) is not ported, as asked.
- XWayland (B787) is its own task.

## Reproduced

- `before.txt`: on main, the Steam Controller from a terminal got no seat.
  - Its only kernel pad is Steam's virtual 28de:11ff, which is skipped.
  - Reproduced: yes.
- After the change:
  - Unit test `pad::tests::sdl_pads_take_their_seats_the_steam_controller_too` passes.
    - Two Xbox pads and a Steam Controller 28de:1304 take 1P, 2P and 3P.
    - A press reaches its own seat.
    - A pulled pad's seat waits.
    - Back under a new SDL id, it retakes 1P.
  - `sdl_skips_a_programs_pad_and_a_motion_sensor` passes.
  - Three `sdl_pad` tests pass.
  - 87 pad tests pass.
  - 82 rumble integration tests pass.
  - All integration tests that mount `pad.rs` build.
- Live: `cargo test -p openmx-sdl -- --ignored --nocapture` starts SDL 3.4.22 on this machine.
  - It lists no pads, because none are plugged in.

## What failed

- A debug Windows cross-build fails linking the `openmx_web` cdylib with "export ordinal too large".
  - This is a mingw limit on debug DLLs. It does not come from this change.
  - The release build that `tools/build.sh` uses is the one checked.
  - The release cross-build (`--release --bin openmx --target x86_64-pc-windows-gnu`, crt-static, as tools/build.sh runs it) builds, and its openmx.exe carries SDL (SDL_GAMECONTROLLER_IGNORE_DEVICES found in it).
- The system rustc lacks the Windows target.
  - `~/.cargo/bin`'s rustup rustc has it.

## Not verified

- Live check with a real Steam Controller (Steam Input on and off, from a terminal) and a regular pad. This machine has no pad.
- macOS build. No macOS SDK build was tried here.
- Rumble on a real pad through SDL.
- Linux release build in the Steam Runtime sniper docker image. It needs cmake there. opentennis builds the same way.
- Steam's virtual pad read under Steam Input on Linux: the Valve exception in the virtual-pad check reads real sysfs, so no unit test covers it.
- Risks the spec review raised, to watch in the live check:
  - SDL gives no USB port path. Two identical pads with no serial are told apart only by join order ("#2"), so after an unplug a returning pad takes the first free of the two names.
  - SDL lists gamepads only. A device it does not map (some wheels, arcade sticks) no longer gets a seat on Linux, as it did through js.
  - Joy-Cons: SDL can pair two itself, and joycond's combined pad is still let through. Check that one pair is one seat.
- The SDL hub is one per thread, as win.rs' gilrs was. The shell reads every pad from one thread.

Next: run the live check on a machine with the Steam Controller and a regular pad (Steam Input on and off, from a terminal). Then build the Mac app.
