# T73: free09's near detail on the world ground, WebGL2 web build

Result: done. After B161 landed, the web build opens the streamed world on WebGL2, and its shot has free09's near detail grain on the ground. Shot: `webgl2.jpg`. Whether the detail also darkens the ground by as much as on desktop is not settled (see Not verified).

## Second run (after B161), 2026-12-21

- Rebuilt the web module (`tools/web.sh --check`) on main with B161.
- Same shot.mjs command as below, with `/tmp/t73.d`. Exit 0, `"gpu":"webgl2"`, no panic. Console: "gpu: ANGLE (AMD, Vulkan ... radv) (Gl) into a Rgba8Unorm canvas (webgl2)", "mods: world_mxu_free ...".
- Shot: `webgl2.jpg` (free09 pose). Desktop GL at the same pose, same build: `gl-free09.jpg` (`gl.jpg` is the first run's).
- New script `detail.py` here: per patch, the grey mean and the fine grain (std of pixel minus a 5x5 blur). The near detail map adds fine grain.
- Fine grain (near_l / near_r / mid_l):
  - desktop without the detail (F115's before.jpg): 0.49 / 0.53 / 0.65
  - desktop with it (gl-free09.jpg): 0.79 / 1.39 / 1.29
  - web (webgl2.jpg): 0.79 / 1.29 / 1.21
  - So the web shot has the detail's grain, about as much as desktop.
  - Is F115's old `before.jpg` still a fair "without" for grain? F115's `after.jpg` (same day as `before.jpg`) has 0.85 / 1.36 / 1.18, close to today's `gl-free09.jpg`, so the grain has not moved since 12-08. Its brightness has (mid_l 56.3 then, 61.1 now), which is why it is no baseline for means.
  - The web adds some grain everywhere: on free07 (no near detail) web has 1.00 / 2.96 vs desktop 0.82 / 2.41 (near_l / near_r), about 1.2x. That cannot turn 0.53 into 1.29 on free09's near_r; the near detail does.
- But the web ground is brighter: near_l 68.8 vs 58.3 grey, near_r 86.7 vs 75.4, bank_l 141.8 vs 132.2. The sky is the same (102.3).
- To see if that comes from the detail: same local pose on free07, which has no near detail (`--shot-pose 14677.890,215.024,2585.229,0.010,-18.47,85`). Web is brighter there too: near_l 38.4 vs 34.5, near_r 78.6 vs 71.2 (about 1.10x). Shots `web-free07.jpg`, `gl-free07.jpg`.
- So the web build draws world ground about 10% brighter everywhere; not the detail's doing. On free09 the gap is a bit larger (about 1.15x), so the detail's darkening may be slightly weaker on the web; this cannot be told apart from the general gap without a web build with the step off.
- Filed R103 (low) to find out why the web ground is brighter.

## Not verified

- Whether the near detail darkens the web ground by exactly as much as desktop (0.92-0.94 in F115). Needs a web build with the detail step switched off; not made, since the general ~10% brightness gap (R103) would hide it anyway.
- A real phone or another browser than headless chromium with ANGLE on Vulkan.

## First run (before B161)

### What was done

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

### What failed

- The page panicked before its first frame on WebGL2: "no pids on this platform" (`std::process::id`).
- It panicked again on the software fallback.
- The screenshot is black: `web-fallback.jpg`. This is the first run's shot.
- Cause:
  - `worlds.rs` reads world mods with `std::fs`. The browser never sees the installed world, with or without `--mods mods`.
  - The ride then builds the world from the disc. That build calls `std::process::id`.
  - Filed as B161, which has since landed.

### Stand-in check, GL backend

This uses the same naga-to-GLSL path that WebGL2 uses. It is desktop GL through EGL, not ANGLE in a browser.

- Command: `WGPU_BACKEND=gl target/release/openmx --track world_mxu_free --mods ~/repos/openmx/mods --headless --frames 12 --shot gl.png --shot-frame 5 --shot-pose 20149.890,215.024,2585.229,0.010,-18.47,85 --size 640x448 --overlay none --no-sound`
  - Log said `gpu: AMD Radeon 8060S ... (Gl) offscreen`.
- The same run without `WGPU_BACKEND` (Vulkan) gives `vulkan.jpg`.
- `research/b117b/patches.py vulkan gl`: near_l, near_r, mid_r, mid_l and bank_l all read 1.000.
- ImageMagick's AE metric (no fuzz) gives 7.6 of 286720 pixels: the two pictures are the same to well under 1 in 10000.
- So the GL path draws whatever Vulkan draws. It does not by itself show the detail is there: that rests on F115, which measured Vulkan with the detail at 0.92 to 0.94 of without.
- No fresh "without" shot was taken (it needs a build with the shader step switched off). Against F115's old `before.jpg` the ratios are 0.89 to 1.00 (mid_l 1.00), but main has changed the picture since 12-08, so that old shot is not a fair "without".
- Shots: `gl.jpg`, `vulkan.jpg`.
