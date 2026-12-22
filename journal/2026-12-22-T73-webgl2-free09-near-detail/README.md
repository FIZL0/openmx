# T73: free09's near detail on the world ground, WebGL2 web build

Result: blocked. The web build cannot open a streamed world yet. The shader was checked on the GL backend instead.

## What was done

- Built the web module with `tools/web.sh --check` (output in `target/web/pkg`).
- Wrote `shot.mjs` in this folder, based on `crates/openmx/tests/web/gpu.mjs`.
  - Serves `web/`.
  - On a first visit to the same origin, writes a mod folder into the page's OPFS `mods/` (all 2868 files of `world_mxu_free`).
  - Opens the page with `?webgl2&args=...`, picks the disc, waits, and takes a 640x448 screenshot.
  - It saves the shot either way, but exits 1 when the page fell back from the API asked for (here: a panic, then software).
- Command, run from the repo root. `TMPDIR` is a short `/tmp/t73.X` dir, because chromium needs a short socket path:

  ```
  TMPDIR=/tmp/t73.X node journal/2026-12-22-T73-webgl2-free09-near-detail/shot.mjs web target/web/pkg "<disc iso>" ~/repos/openmx/mods/tracks/world_mxu_free tracks/world_mxu_free /tmp/t73.X/profile /tmp/t73.X/webgl2.png webgl2 "--ride --mods mods --track world_mxu_free --shot-pose 20149.890,215.024,2585.229,0.010,-18.47,85 --overlay none" --enable-unsafe-webgpu --enable-features=Vulkan --use-angle=vulkan --ignore-gpu-blocklist
  ```

## What failed

- The page panicked before its first frame on WebGL2: "no pids on this platform" (`std::process::id`).
- It panicked again on the software fallback.
- The screenshot is black: `web-fallback.jpg`.
- Cause:
  - `worlds.rs` reads world mods with `std::fs`. The browser never sees the installed world, with or without `--mods mods`.
  - The ride then builds the world from the disc. That build calls `std::process::id`.
  - Filed as B161.

## Stand-in check, GL backend

This uses the same naga-to-GLSL path that WebGL2 uses. It is desktop GL through EGL, not ANGLE in a browser.

- Command: `WGPU_BACKEND=gl target/release/openmx --track world_mxu_free --mods ~/repos/openmx/mods --headless --frames 12 --shot gl.png --shot-frame 5 --shot-pose 20149.890,215.024,2585.229,0.010,-18.47,85 --size 640x448 --overlay none --no-sound`
  - Log said `gpu: AMD Radeon 8060S ... (Gl) offscreen`.
- The same run without `WGPU_BACKEND` (Vulkan) gives `vulkan.jpg`.
- `research/b117b/patches.py vulkan gl`: near_l, near_r, mid_r, mid_l and bank_l all read 1.000.
- ImageMagick's AE metric (no fuzz) gives 7.6 of 286720 pixels: the two pictures are the same to well under 1 in 10000.
- So the GL path draws whatever Vulkan draws. It does not by itself show the detail is there: that rests on F115, which measured Vulkan with the detail at 0.92 to 0.94 of without.
- No fresh "without" shot was taken (it needs a build with the shader step switched off). Against F115's old `before.jpg` the ratios are 0.89 to 1.00 (mid_l 1.00), but main has changed the picture since 12-08, so that old shot is not a fair "without".
- Shots: `gl.jpg`, `vulkan.jpg`.

## Not verified

- The task's own check: a headless chromium WebGL2 screenshot of free09 in the streamed world. This is blocked on B161. T73 waits for it.
- ANGLE and WebGL2 limits in a real browser. The page reported 16 sampled textures per stage. The GL stand-in did not test this limit.
