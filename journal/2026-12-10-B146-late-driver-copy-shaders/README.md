# B146: the driver built a copy shader after the first frame

## Summary

- Symptom: with Mesa's shader cache warm, `openmx --headless --track free06 --timings --frames 60` printed bytes read after the first frame.
- B137 had turned Mesa's cache off in the `one_fps` test to hide it. B146 removes that switch and fixes the cause.
- Cause: not a game pipeline. The driver (RADV) built a compute shader for a buffer copy the first time it saw that copy's shape, a few frames into the ride.
- Fix: warm every copy shape at renderer start, in `crates/game-render/src/gpu/setup.rs`.
- After the fix, the same command reads 0 bytes after the first frame.

## Reproduced (before)

- Machine: AMD Radeon 8060S, RADV STRIX_HALO, Mesa 26.3.1.
- Command: `openmx --headless --track free06 --timings --frames 60`, on main's code, cache warm.
- Two runs. Each printed "after the first frame: 0 disc reads, 0 archive reads, 0 texture decodes, 83904 bytes read".
- B137 saw 37080-byte entries, 74160 in total, on its run.

## How it was found

- gdb breakpoints on wgpu-hal's Vulkan pipeline creation: no game pipeline is made after the first frame.
- gdb on `openat`: no file under `~/.cache/mesa_shader_cache` is opened after the first frame.
- gdb on `read`: every read after the first frame is from `~/.cache/radv_builtin_shaders/part0/mesa_cache.{idx,db}`. That is the driver's cache of its own built-in shaders.
- The reads sit under `vkCmdCopyBuffer`. The callers are `queue.write_buffer` from the ground's index writes (`crates/game-render/src/gpu/ground.rs`, `ground_for`) and a write in `views.rs` render.
- Symbols from Arch's debuginfod show the path: `radv_CmdCopyBuffer2`, then `radv_compute_copy_memory`, then `get_fill_or_copy_memory_pipeline`, then `vk_meta_create_compute_pipeline`. That last step looks up the pipeline cache.
- Mesa 26.3 copies and clears buffers with compute shaders. Each shape gets its own pipeline. The shape is set by:
  - bytes each thread moves (on Strix Halo: 2 dwords up to 2 KiB, else 4),
  - where the destination starts, within 16 bytes,
  - whether it starts on a 256-byte boundary,
  - bytes the last thread moves.
- The ground's index writes can be any multiple of 4 bytes, at any address. New shapes kept turning up a few frames in.

## What failed

- First fix: warm only two `write_buffer` sizes (64 KiB and 64 KiB + 4) at renderer start.
- Result: still 83904 bytes read. The late copies were other shapes.

## Fix

- `crates/game-render/src/gpu/setup.rs`:
  - New `Renderer::warm_buffer_copies`, called from `Renderer::request`.
  - Vulkan only. Desktop and phones. The web page uses `request_watched` and WebGL, so it is not touched.
  - One command buffer. It clears and copies into scratch buffers at every destination offset 0 to 252, step 4. Sizes are 4, 1024, 4096 and 65552, each with +0, +4, +8 or +12 bytes. That is 1024 shapes.
  - Every shape is built at start, not during the ride.
- Cost on a debug build: 11 ms with the driver cache warm, 23 ms with `RADV_DEBUG=nocache`.
- `crates/openmx/tests/one_fps.rs`: no longer sets `MESA_SHADER_CACHE_DISABLE`. The "nothing is read after the first frame" test now runs with the cache on.

## Tests

- After the fix, the same command printed "0 bytes read" on two runs.
- Also 0 with `--players 4`.
- `cargo test -p openmx --test one_fps` passes with the cache on.
- Two new unit tests in `setup.rs`, both pass:
  - shape coverage,
  - warming makes no wgpu validation error.

## Not verified

- Other GPUs and drivers: NVIDIA, Intel, older Mesa, Metal on the iPhone, Android. Only this AMD/RADV machine was tested. The shapes cover the key fields in Mesa 26.3's source. Other drivers may differ.
- Texture uploads (`vkCmdCopyBufferToImage`) and render-pass meta shaders are also built lazily by RADV. They happened before the first frame on free06. Another track, or a late texture, could still meet one after it.
- Release build timing of the warm-up. Only the debug build was measured.
