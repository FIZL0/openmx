# B143: one_fps reads after the first frame

## Summary

- Test: `crates/openmx/tests/one_fps.rs`, `nothing_is_read_or_decoded_after_the_first_frame`.
- It was red on main. After the first frame it read 74160 or 111240 bytes, and the count varied per run.
- Cause: the Mesa disk shader cache. Each entry is 37080 bytes.
  - 74160 is 2 x 37080. 111240 is 3 x 37080.
  - So each count is one or more cache entries read by the driver.
  - This is the driver's read, not the game's.
- Fix: B137's, not B143's.
  - B137 found the same (`journal/2026-12-09-B137-blurry-at-100`).
  - Its commit `ec884cbbc` makes the test's ride run with `MESA_SHADER_CACHE_DISABLE=true`.
  - B137 is merged into this branch but not yet on main.
- B143 changes no code. It lands this journal only.
- The test passes once B137 merges.

## Reproduced

- Before:
  - Built shell: `target/debug/openmx`.
  - Run: `openmx --headless --track free06 --timings --players 4 --frames 60`, with no cache switch.
  - Output: "74160 bytes read", then "111240 bytes read" twice. Three runs.
- After:
  - Same run with `MESA_SHADER_CACHE_DISABLE=true`.
  - Output: "0 bytes read" in 5 runs of 5.
  - `cargo test -p openmx --test one_fps` passed 5 times in a row.

## Not verified

- Not checked on other GPU drivers, such as NVIDIA's own cache, or on other machines.
- Only this machine's Mesa driver was tested.
- Not looked for: which pipeline the driver builds after the first frame.
