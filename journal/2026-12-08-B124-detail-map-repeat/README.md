# B124: MX vs. ATV maps' detail map repeat

Result: fixed. Reproduced on main's code first.

## What changed

- `Pages::with_detail` (`crates/game-render/src/terrain.rs`): one repeat is now spacing x 64 / multiplier.
  - It was spacing x multiplier, right only at 8.
  - 4.5 ft samples: 36 ft at 8 (Lago), 48 ft at 6 (Glamis), 18 ft at 16.
- New `Pages::detail_at`: the detail's u and v start again at 0 on every 16-sample leaf.
  - u = (sample mod 16) x spacing / repeat, the rule R89 measured.
  - The CPU paint (`Pages::paint`) reads through it.
- GPU (`crates/game-render/src/gpu/ground_wgsl.rs`):
  - A map ridden alone: the detail reads the same in-leaf coordinate.
  - Its mip level comes from the world position's slope, so no seam line shows at leaf edges.
  - A map in a world: the same, from the map's own `samples` and `leaf`.

## Checks

- `cargo test -p game-render --test mod_ground`.
  - `before.txt`: on main's rule, 3 of 5 tests fail. Glamis drew 27 ft, not 48. The GPU's quarter into leaf 1 was dark ([79, 12, 12]) where leaf 0 was clear ([232, 35, 35]).
  - `after.txt`: 5 of 5 pass.
  - For `before.txt`, `detail_at` was added with main's rule (x / repeat) so the tests could build.
- `cargo test -p openmx --test world_texture`: 5 of 5 pass.
  - New test: at multiplier 6, the map in a world paints as alone on the CPU.
  - On the GPU across a leaf edge, 0 pixels differ by more than 8 (worst 4).
- The GPU tests ran on this machine's adapter, not skipped.

## Not verified

- No picture compare against the original on a multiplier-6 map (Glamis). The rule is R89's, from GS dumps. A side-by-side shot needs the game in PCSX2 and the swap R89 used.
- SX04 (16) was not dumped in R89. Its 14 ft follows from the rule.
- MXU national terrain's `tiling` (`terrain.rs`, spacing x 8) was left alone. It is another renderer, and every MXU track uses 8.
