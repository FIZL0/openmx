# R103: why the WebGL2 web build draws world ground about 10% brighter than desktop

Result: **partial**. The cause is narrowed to the ground's page texture as the browser's GPU holds or reads it. The exact line is not found.

All shots: `world_mxu_free`, free07 pose `14677.890,215.024,2585.229,0.010,-18.47,85`, 640x448, patch means by `journal/2026-12-22-T73-webgl2-free09-near-detail/detail.py`. Web = headless chromium, ANGLE on Vulkan, WebGL2, shot 8 s after the first frame (same build, rebuilt with `tools/web.sh --check`). Desktop = `WGPU_BACKEND=gl ... --headless --frames 12 --shot-frame 5`.

## Reproduced

Web near_l/near_r/mid_r/mid_l/bank_l: 38.4 / 78.7 / 90.1 / 67.8 / 69.4. Desktop GL: 34.5 / 71.2 / 82.8 / 61.7 / 60.9. Sky equal (100.1 vs 99.9). The picture side by side: `web-vs-gl-free07.png` (web left).

## Ruled out (each changed the web or desktop shot by under 0.5 grey)

- Time: web shot at 8 s and at 40 s are identical; desktop at frame 5 and frame 290 are identical.
- Shadows: desktop `--shadows off|on|all` identical on the ground; web `--shadows off` identical to default. (The wasm build halves the shadow maps, so this was the first suspect.)
- Filtering: `--texture-filtering off|16` on desktop, `off` on web: grain moves by 0.1, brightness not at all.
- `--world-lean`: no change, desktop or web.
- Desktop GL vs Vulkan: same picture (T73). wgpu's desktop GL path is GLES through EGL with the same naga GLSL ES output, so the generated shader text is not the cause.
- Far pages: web debug colouring shows every ground pixel in the picture reads its near page, none the far atlas.
- Lighting and fog: with the ground shader returning the bare paint colour (no sun, no fog) the web is still about 11% brighter (near_l 74.1 vs 66.7).
- Near detail / splat stage: the page read `t` alone is already brighter, by the same amount as the finished paint (red channel 84.3 vs 93.9; the detail stage's output 67.6 vs 75.1).
- Anything after the ground shader: an all-black ground shader gives black on the web (0.0 on every patch), so no pass adds light over it.

## What the numbers say

Debug build, ground shader returns the baked page's green channel read at mip level 0, 3 and 5 (R, G, B of `web-mode6.png`, `gl-mode6.png`):

| patch | desktop L0/L3/L5 | web L0/L3/L5 |
|---|---|---|
| near_l | 83.4 / 77.1 / 83.4 | 93.6 / 85.8 / 93.1 |
| mid_r | 111.9 / 110.5 / 91.9 | 121.2 / 119.1 / 101.6 |
| fore | 55.3 / 58.6 / 64.6 | 67.1 / 69.9 / 75.6 |

Pixel by pixel, web against desktop below the horizon (corr 0.98 to 0.99): web minus desktop is +11.1 for pixels near 55, +9.9 near 85, +8.5 near 115, +8.3 near 145, with a spread of only 0.6 to 1.5 at level 5. So:

- Same picture, a smooth rise on top: roughly +10 grey levels, a little more for dark texels. Neither a straight line (`0.95 * v + 13.5` gives +10.8 at 55 and +6.3 at 145; measured +11.1 and +8.3) nor a gamma of 0.9 (+9.1 at 55) fits well; the shape is not settled.
- The rise is the same at levels 0, 3 and 5, and the pictures correlate at 0.98 to 0.99, so it is not different pages. A different mip choice is unlikely (it would show as a different grain, and the three levels read nearly the same rise); this is not proved.
- The all-black test returns black from the shader without reading any texture, so it rules out a pass over the ground, not an offset in the page texture. The sky is not drawn from the page array and does not move. So the page array's read or upload is the suspect.
- Colour format and view format are still open: both sides create the array as `Rgba8Unorm`, but the web's actual texture view and ANGLE's handling were not checked.
- Fine grain: free07 web is 1.2x desktop (as T73 said); it rides on the same curve (a steeper curve at low values stretches contrast) and is not a separate cause.

## Not found, and what comes next

Everything on the CPU side of the page array is shared code (`paint.rs upload_array_of`, `mips.rs page_layer_mips`; B161's web streaming calls the same `layers_of`), and the pages are `Rgba8Unorm` on both. What differs is wgpu's WebGL upload (`write_texture` to a layer and level of a 2D array) and ANGLE's read of it. Next experiment (queued as a follow-up): in a debug web build, read one fixed texel of one page with `textureLoad` (no sampler) and compare it with the CPU's byte for that texel, by writing the value as the pixel colour. Equal means the sampler or a texture view format is to blame; unequal means the upload is.

`ground-debug.patch` is the debug patch used (modes `GROUND_DEBUG=1..8` through `option_env!`, built with `GROUND_DEBUG=n tools/web.sh --check` and `GROUND_DEBUG=n cargo build --release -p openmx`). It is a diff against `crates/game-render/src/gpu/ground_wgsl.rs` at this commit and is not applied. `channels.py` prints per-channel patch means.

## Not verified

- The root cause line.
- Other browsers or GPUs: only headless chromium with ANGLE on Vulkan (AMD) was run.
- Whether the curve is exactly affine or a gamma: only three level means and binned differences were taken.
- The check (web and `WGPU_BACKEND=gl` desktop patch means within 2%) is not met: the gap is about 10% and stays. The journal names no reason the means may differ legitimately; none is known.
- free09 (T73's near_l 68.8 vs 58.3) was not re-measured; only the free07 pose was.
- The fix is not filed: the cause is not known. The next experiment is task R104.

# R104: step 2 — the page bytes already differ on the web, before any upload

Result: **partial**. R103's guess (the upload or the sampler) is wrong. The bytes the CPU hands to the GPU are already brighter on the web.

Method (`texel-probe.patch`, built with `GROUND_DEBUG=9`): the ground shader returns `textureLoad(pages, (64,64), page, level 0)` (no sampler) as the pixel colour; every level-0 `write_layer` logs its layer, size and the CPU byte at texel (64,64) (`web-page-texels.txt`, `gl-page-texels.txt`; on the web the line goes to the page console through a hook). Same free07 pose, `WGPU_BACKEND=gl` desktop vs headless chromium WebGL2.

- Desktop: pixel at (100,300) = (151,149,111); the CPU byte of layer 79 is exactly (151,149,111). Pixel at (500,300) = (100,97,77) = layer 67's byte. So `textureLoad` returns what was written.
- Web: pixel = (154,153,118) = the web's own CPU byte of layer 79; (105,103,84) = the web's layer 67. So on the web too the upload and the read return what the CPU wrote. The upload, the texture view and the sampler are cleared.
- The CPU bytes differ between the builds: 487 of 910 logged page layers differ (the rest are equal, many of them black), by +8 / +8.4 / +10 grey (R/G/B) on average. Examples (desktop → web): (80,64,51)→(80,72,64), (57,55,46)→(75,74,60), (48,46,40)→(58,55,52).
- So the brightening is in how the pages are baked on wasm (`worlds::map_paint`: `Pages::of`, `with_detail`, `Lighting` / `bake_splat_sharp`), or in the files the web reads. Which stage: not found; filed as R105.

Dead end on the way: the first two web probes read page layer 0 and printed nothing, because the streamed world writes the nearest maps' layers, not layer 0 first; the probe then read the pixel's own page.

## Not verified

- Which bake stage differs; not measured (R105).
- The check (web patch means within 2% of desktop GL) is not met; no fix is possible before the stage is known.
- Only texel (64,64) of each layer was compared, not whole pages.
- Other browsers or GPUs: headless chromium, ANGLE on Vulkan (AMD), only.

# R105: step 3 — the cause is the desktop's texture pack, not the bake

Result: **explained, no fix needed in the bake; whether the web gets texture packs is F124**. The default desktop is still 0.2% (sky) to 20% (fore) darker per patch than the web, about 10% on most ground. The bake is the same on both builds. The desktop shell swaps in a texture pack by default; the web cannot load one. No product change.

Method: `bake-hash-probe.patch` (against `crates/openmx/src/worlds.rs` `map_paint` and `world_dress.rs` `bake_splat_sharp`; not applied). It logs FNV-1a hashes per tile: scn, terrain, `terrainscreenspacemesh.psm` bytes, the Lighting (sun, sun_color, ambient), the splat's texture hashes, pass params, the light-map hash, and per baked page the output hash, mean, and the c/l/sunlit/lit values at texel (64,64). Same free07 pose; desktop `WGPU_BACKEND=gl` vs headless chromium WebGL2 (`shot.mjs` from T73); same disc and `world_mxu_free` mod.

- Inputs first: scn, terrain, psm hashes and light values are equal on every tile (free06, 07, 09, 10, 11) on both builds. The web's mod files are byte-for-byte from the same folder, and the disc is read in place.
- Desktop log line 1 says `textures: 2408 from 1 texture packs`. The shell sets a replacement source (`game_render::replace`, V84). The splat's layer textures (`Splat::load` via `replace::parse`) and `Pages::of` (`swap_all`) are swapped.
- The web has no source. It bakes from the disc's own textures; some layers are 128x128 where the pack's are 256x256.
- So the bake stages are fine; only the textures differ. R104's 487 of 910 differing layers were pack vs disc.
- Control: desktop with `--textures original` (log: "textures: the disc's (Upscaled Textures off)") gives a bake log of 1455 R105 lines identical to the web's (diff: 0 lines). Its patch means match the web: sky 100.1, near_l 38.4, near_r 78.7, mid_r 90.1, mid_l 67.8, bank_l 69.4, fore 42.0 (`detail.py`).
- Desktop with the pack gives 99.9 / 34.6 / 71.2 / 82.9 / 61.7 / 61.0 / 34.9.
- So the check (web within 2% of `WGPU_BACKEND=gl` desktop) passes against desktop with the same textures (0%). It fails against the desktop's default pack (about 10%). That gap is by design.
- Pictures in this folder: `gl-texture-pack.png`, `gl-original-textures.png`, `web-r105.png`.
- Follow-up filed: F124 (later): decide whether the web reads texture packs.

## Not verified

- Other browsers or GPUs: chromium with ANGLE on Vulkan (AMD) only.
- free09 (pose 20149.890,215.024,2585.229,0.010,-18.47,85) was measured too: web vs desktop `--textures original` patch means are equal (near_l 68.9 / 68.9, near_r 86.9 / 86.9, bank_l 141.8 / 141.8, sky 102.0 / 102.0). So T73's free09 gap was the pack as well.
- Why the pack is darker than the disc was not examined; it was not needed.
- The web with a pack was not tried, since the web cannot load one.
