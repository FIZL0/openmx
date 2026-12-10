# R90: does the test gate give the shell a display?

## Findings
- The runner's gate is plain `cargo test` (runner.toml `[run] test`). It sets no display.
- The private headless weston + Xwayland (gate.toml `[display]`, ps2kit/platform_.py `PrivateDisplay`) belongs to `./kit check` / `./kit done`, not to `agent-runner done`. So the runner's gate runs with whatever the session has: no WAYLAND_DISPLAY, no DISPLAY (wayland-1 exists in /run/user/1000 but is not exported).
- tests/original_mode.rs skips its graphics checks only when the shell prints exactly `renderer: software`. The shell's other fallback line is `renderer: no GPU window (<err>); drawing in software` (screen.rs:74). B145/B137 saw that line, so the test did not skip and failed with no `graphics:` line.
- So GPU-meant tests do draw in software under the runner's gate, and most skip or pass quietly.
- Re-run here (no display env): `cargo test -p openmx --test original_mode the_original_switch...` passed by taking the skip ("skipped: no GPU window, the shell drew in software"). The shell took the `renderer: software` path in this session, so the failing path (the other line) was not reproduced.

## Follow-ups
- T41: make the test skip on both lines.
- Fix on the runner side (export a display to its gate, e.g. WAYLAND_DISPLAY=wayland-1 or a private weston) is the runner's, not this repo's; workaround meanwhile: prefix `done` with `WAYLAND_DISPLAY=wayland-1`.

## Not verified
- Which path printed "no GPU window" in B145's gate: could not reproduce it here (my run printed `renderer: software`). Not traced further.
