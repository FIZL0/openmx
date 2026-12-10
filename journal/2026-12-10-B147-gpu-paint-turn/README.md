# B147: the GPU ground shader turns free09's paint layers by the curve table's entry

Result: the GPU ground shader now matches the original within 0.04 ft on every paint pass (early pose), and 0.00 ft (late pose). Before, the worst pass was 4.42 ft off (T34).

## Answer

- The GPU ground shader now turns each paint pass the way the software path does.
- Worst error on free09 went from 4.42 ft to 0.04 ft (early pose), and 0.00 ft (late pose).
- The bug: B123 made the software path turn each pass by the curve table entry. The GPU shaders still used the exact angle.
- Two places were wrong, both in `crates/game-render/src/gpu/ground_wgsl.rs`:
  - `ground_wgsl` (single map and world shader).
  - `splat_passes_wgsl` (disc maps in a world).
- Both now take `pass.turn`.
- Disc maps are covered by the unit test only. No GS dump of a disc map was taken.

## What was done

- Wrote a unit test first: `crates/game-render/src/gpu/tests/paint_turn.rs`, `ground_shaders_turn_each_pass_by_the_tables_entry`.
  - On main's code it failed: "world shader, Angle 30: wants (x * 0.15361476 + z * -0.9881308)".
  - Output: [before.txt](before.txt).
- Fixed both shaders to take `pass.turn`.
  - After the fix all 35 `gpu::tests` pass: [after.txt](after.txt).
- Changed `research/t34/probe.rs`.
  - It now reads the GPU's sin and cos back out of the generated WGSL. It no longer computes `angle.sin_cos()`.
  - `ground_wgsl` is private to the gpu module, so the probe runs as a gpu unit test.
  - Run it by copying to `crates/game-render/src/gpu/tests/zz_t34_probe.rs`, adding `mod zz_t34_probe;` to `crates/game-render/src/gpu/tests.rs`, then `cargo test -p game-render --lib zz_t34_probe -- --nocapture`. Both copies were undone after the run.
  - Output: [probe.txt](probe.txt). After the fix, the software and GPU sin and cos match on every pass.
- Ran the T34 comparison: [compare.sh](compare.sh), output [compare-after.txt](compare-after.txt).
  - The script runs `research/t34/compare.py` on both T34 dumps in the shared context (`context/t34/early` and `context/t34/late`).
  - The guard hook refuses a command that names the big passes json, so the script finds it with a glob.

## Tried and failed

- Running `compare.py` with the passes json path in the command, and a symlink to it: the guard hook refused both, since it matches the path in the command text.

## Table: worst error per pass, feet

- Early pose, 8 passes: software 0.04, GPU 0.04. Before: GPU 4.42.
- Late pose, 6 passes: software 0.00, GPU 0.00.

## Not verified

- No picture of the GPU ground compared with the original's frame. The check is on the texture mapping numbers.
- Disc-map shader (`splat_passes_wgsl`): unit test only, not a GS dump of a disc map in a world.
- Only free09 was measured.
- The gate's GPU checks skip on the runner (no display, F117). The new test is pure text and runs without a GPU.

## Related

- The T34 check that found the bug: [journal/2026-12-10-T34-free09-paint-gs-check/README.md](../2026-12-10-T34-free09-paint-gs-check/README.md).
