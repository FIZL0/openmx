# C49: split gpu.rs by area

Result: split done, no behaviour change. Open tasks no longer wait on one 8358-line file.

## Answer

- `crates/game-render/src/gpu.rs` was 8358 lines. Open tasks all queued behind it.
- It is now about 800 lines: module docs, the Renderer struct, shared frame types, and small settings methods.
- The rest moved into `crates/game-render/src/gpu/`, one file per area:
  - setup, props, sky, ground, paint, ground_wgsl, wgsl, mips, materials, models, give_back, cull, views, overlay (each `.rs`).
- Unit tests:
  - `gpu/tests.rs` holds the shared helpers.
  - `gpu/tests/{mips,overlay,ground,shaders,views}.rs` hold the rest.
  - Test paths changed from `gpu::tests::x` to `gpu::tests::<area>::x`.

## How

- `split.py` (in this folder) moved the items byte for byte.
  - It added only `pub(super)`, module lines, `use super::*`, and `impl Renderer` wrappers.
  - Public paths stay the same through `pub use`.
- `check.py` (in this folder) compares every line of main's `gpu.rs` with the new files.
  - Only `mod tests {` is gone.
  - Only module glue is new.
- Both scripts run once. They read main's `gpu.rs`.

## Tried that failed

- First run left `Renderer::request` (async) in `gpu.rs`. It was not on the list.
- Fix: added it to setup, then reran.
- A scratchpad script was refused by the worktree fence. The scripts live in this folder instead.

## Plan

- Narrowed the files of B120, K89, B117, B116, B114 and F94 to the new files.
- B120, K89 and B117 no longer share a file.

## Checked

- `cargo build -p game-render --all-targets` passes.
- `tools/web.sh --check` (wasm build) passes.
- The gate runs at done.
- Two dead-code warnings: `ground_world_wgsl` and `filtered_share`. Both are test-only functions, as before the split.

## Not verified

- iOS, Android, Windows and macOS builds were not run.
- The renderer has no target-specific code apart from the web's, and the web build was run.
