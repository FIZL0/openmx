# F117: does the test gate give the shell a display? (next try at R90)

## What I did
- Rechecked this agent session's env: no `WAYLAND_DISPLAY`, no `DISPLAY` (only `XDG_RUNTIME_DIR`; `/run/user/1000/wayland-1` exists but is not exported). `agent-runner done`'s gate is plain `cargo test` (runner.toml `[run] test`), so it runs with this same env: no display.
- Ran `cargo test -p openmx --test original_mode -- --nocapture` here: 75 passed, and the fog/picture test printed `skipped: no GPU window, the shell drew in software`. So the GPU-only checks still do not run in the runner's gate.
- T41 (skip on the `renderer: no GPU window` line too) is still open; this run took the `renderer: software` path, so it passed either way.
- Looked for a way to export a display without changing agent-runner: runner.toml `[run] slot_env` can set `WAYLAND_DISPLAY=wayland-1` for every slot. I did not choose it: it puts every gate's windows on the desktop the person sits at, which K16 moved away from (the kit gate uses a private headless weston + Xwayland, `PrivateDisplay` in ps2kit/platform_.py).
- Filed T45: a `./kit` command that runs a command under `PrivateDisplay`, and runner.toml's `test` through it. This task's files are journal/** only, and the change touches the gate of every slot and merge, so it gets a task of its own.

## Tried and failed
- none

## Not verified
- How long the whole gate takes with a display: memory says over an hour beside other slots with `WAYLAND_DISPLAY=wayland-1` (F116). Not measured with the private weston; T45 will see it.
- Whether the merge's gate (run by the runner, not a session) would get `slot_env`; not needed since T45 changes the `test` command itself.
