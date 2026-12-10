# T41: original_mode skips on "renderer: no GPU window" too

## What I did
- `crates/openmx/tests/original_mode.rs`: the GPU-only skip now fires on `renderer: software`
  or on a line starting `renderer: no GPU window` (what `screen.rs` prints when the window gets no GPU).
- Ran `env -u WAYLAND_DISPLAY -u DISPLAY cargo test -p openmx --test original_mode` Result: `skipped: no GPU window, the shell drew in software`, 75 passed, 0 failed.

## Found
- `main/ride.rs` prints `renderer: software` after any fallback, so in a ride the old check
  usually caught it already; the new match covers the shell paths that print only the screen.rs line.

## Not verified
- none
