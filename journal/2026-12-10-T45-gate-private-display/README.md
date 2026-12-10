# T45: the runner's gate gets a display of its own

## Summary

- Agent sessions and `done`'s gate had no `WAYLAND_DISPLAY` or `DISPLAY`.
- Tests meant for the GPU window drew in software or skipped.
- `original_mode`'s fog/picture test printed "skipped: no GPU window, the shell drew in software".
- New `./kit display` runs a command on a private display. Test windows stay off the person's desktop.
- `runner.toml` `[run] test` now uses it.

## What changed

- `ps2kit/platform_.py`: new `cmd_display`.
  - Runs the command under `PrivateDisplay`.
  - That is the headless weston + Xwayland `./kit check` already uses (K16).
  - X11 only: sets `DISPLAY=:200` and up, drops `WAYLAND_DISPLAY`.
  - The display ends with the command.
  - If weston or Xwayland cannot start, the command runs with the env it had. One stderr line says why.
  - Exit code is the command's. It is 127 when the command is not found.
- `ps2kit/cli.py`: `display` is listed under "prove it".
  - Usage: `./kit display [--size WxH] [--] <command...>`.
- `runner.toml`: `[run] test = "./kit display cargo test"`. Arguments the runner appends pass straight through.
- `tests/test_kit_display.py`: new self-test.
  - Run: `python3 tests/test_kit_display.py`.
  - Result: 10 ok, 0 failed (with the spec review's `--size` case and the two kill cases below).
  - Covers: exit code passes back, args pass through with or without a leading `--`, missing command gives 127, weston off PATH runs the command with its env and says why, weston on gives a private display `:200+` with no `WAYLAND_DISPLAY`, and the display is gone after.

## The first `done` was cut off, and left the display running

- The first `done` ran under my own `timeout 3500`. The gate was still going after 58 min, and the timeout killed it.
  - Not a hang: the other slots' plain `cargo test` gates (T41, T43) were at 40-50 min at the same moment.
- The kill left that gate's weston and Xwayland `:200` running: they run in their own session, so no group kill reaches them. I stopped both by pid.
- Fix, in `ps2kit/platform_.py`:
  - `PrivateDisplay` starts weston and Xwayland with a parent-death signal (`prctl PR_SET_PDEATHSIG`, SIGTERM). If the process that started them dies, even by SIGKILL, the kernel stops them. `./kit check` gets this too.
  - `./kit display` turns SIGTERM into a clean exit: the command is killed, then the display is closed.
- Self-test now kills `./kit display` with SIGTERM and with SIGKILL, and checks the X and Wayland sockets are gone: 10 ok, 0 failed.
- The second `done` ran with a longer limit.

## Rejected

- Setting `WAYLAND_DISPLAY=wayland-1` in `slot_env`.
  - It puts every gate's windows on the desktop the person sits at.

## Checks

- Task check, with no `DISPLAY` or `WAYLAND_DISPLAY` in the env:
  - `./kit display cargo test -p openmx --test original_mode -- --nocapture`: 75 passed.
  - No "skipped: no GPU window" line. The fog/picture test ran its graphics asserts.
  - The same test without the wrapper printed "skipped: no GPU window, the shell drew in software".
- Shell under the wrapper:
  - `./kit display target/debug/openmx --headless --menu --screen pause --frames 2 --no-sound`.
  - Printed `renderer: gpu` and `graphics: farther (fog 2816..6144 ...)`.
  - The test itself never prints the `graphics:` line. It only asserts on it, and it passed, so the line was there.
  - The task's check says the test run "prints a 'graphics:' line". It cannot as the test stands. Making it print one means editing `crates/openmx/tests/original_mode.rs`, outside this task's files, so the shell run above stands in.

## Not verified

- The full `cargo test` gate through the wrapper on a merge.
  - Only `done` runs it. Its result goes in the `done` output.
- GPU memory and time cost.
  - Every gate now opens real GPU windows on a private weston.
  - Not measured.
- When the change takes effect.
  - The `done` gate may read `runner.toml` from the main checkout.
  - If so, the new test command only applies after merge.
