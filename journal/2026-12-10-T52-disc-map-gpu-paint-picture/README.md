# T52: GPU picture of free09 as a disc map in a world (the disc-map paint shader), after B147

Result: in a world, the disc-map paint shader now draws free09 the same as free09 drawn alone. Both match the original about equally. Undoing B147 drops the paint patch's match to about 0.5. So B147's fix of `splat_passes_wgsl` works on screen.

## Answer

- The disc-map shader in a world now draws free09's paint like the single-map shader. Match is r 0.99 at 0 px on both patches.
- It matches the original as well as free09 alone does (see T48). On the paint patch: 0.72 world, 0.72 alone (early); 0.71 world, 0.71 alone (late).
- Undoing B147 drops the paint patch's match to 0.49 to 0.53.
- Surprise, not this task's: the software renderer draws the world's disc map as near-plain ground, without the paint blotches. Filed as R96.

## What was done

- Ran the check T48 skipped: a GPU picture of a disc map in a world. The map is `mxu_free09` in `world_mxu_free` (installed in `~/repos/openmx/mods`), at (15840, -720) ft. Its log says "5 sharp splats", so the disc maps there are drawn by the splat passes near the camera.
- Poses are T48's two camera poses (T34's early and late), moved by (15840, -720):
  - Early: `20149.7930,215.0564,2586.1292,0.0101,-18.5650,85`.
  - Late: `20149.6431,214.9976,2588.8032,-0.1150,-18.2021,85`.
- The bike is put 10 ft behind the camera with `--trace-at`, so it is out of the frame.
- Frames: 640x480, `--overlay none`, `--headless --frames 40 --shot-frame 30`.
- No display in this session. I started a private weston by hand:
  - `weston --backend=headless --shell=kiosk --idle-time=0 --socket=t52w --renderer=gl --width=1600 --height=720`
  - Then `WAYLAND_DISPLAY=t52w`.
  - The log said AMD Radeon 8060S (RADV) Vulkan and `renderer: gpu`.
  - I stopped weston after.
- "Before B147" GPU frames:
  - Temporary edit: `splat_passes_wgsl` back to `pass.angle.sin_cos()` in `crates/game-render/src/gpu/ground_wgsl.rs`.
  - Rebuilt release, shot both poses with direct openmx commands, named `*-world-gpu-before.png`. They were `shoot.sh`'s world GPU command lines; `research/t52/shoot.sh OUT_DIR -before` now draws the same two frames.
  - Reverted. `git status` is clean on that file. Rebuilt release.
- New: `research/t52/shoot.sh OUT_DIR [TAG]` draws `{early,late}-{world,alone}-{gpu,sw}.png`.
  - It shoots `world_mxu_free` and free09 alone, on GPU and in software.
  - My first try used `bc`, which is not installed. I switched to awk.
- New: `research/t52/compare.sh SHOTS_DIR [TAG]` runs `research/t43/ground_shift.py --height 480`.
  - It compares world GPU with alone GPU, and world GPU with world software.
  - It also compares both with the original's frames `context/t34/*/Screenshot.png`.
  - With TAG, it also compares against the untagged world GPU.
- Pictures are in `~/repos/openmx/context/shots/t52/` (git-ignored):
  - `early-world-gpu.png`, `late-world-gpu.png`, `early-world-gpu-before.png`, `late-world-gpu-before.png`.
  - `early-world-sw.png`, `late-world-sw.png`, `early-alone-gpu.png`, `late-alone-gpu.png`, `early-alone-sw.png`, `late-alone-sw.png`.
- Raw outputs: `journal/2026-12-10-T52-disc-map-gpu-paint-picture/compare-after.txt` and `compare-before.txt`.
- By eye, `early-world-gpu` against `early-alone-gpu`: same view, same blotches. Only the sky differs. The world has its own sky. The alone frame shows the RACE gate marker.

## Numbers

Best shift in px, with r at that shift. All at (0, 0) unless noted.

- World GPU against alone GPU, after B147:
  - Early: left 0.991, right 0.989.
  - Late: left 0.994, right 0.987.
- World GPU before B147:
  - Early: left 0.943, right 0.605.
  - Late: left 0.939, right 0.585.
- Against the original, right patch (paint):
  - World GPU after: early (-1, 0) 0.722; late (0, 0) 0.709.
  - Alone GPU: early 0.724; late 0.713.
  - World GPU before: early 0.529; late 0.488.
- Against the original, left patch:
  - After: 0.856 early, 0.885 late.
  - Before: 0.804 early, 0.850 late.
  - Alone GPU: 0.850 early, 0.883 late.
- World GPU before against after, right patch: early 0.609; late 0.595.

## Tried and failed

- `bc` is not installed on this machine. `shoot.sh` used it at first. It now uses awk.

## Not verified

- Only free09 as a disc map, and only in `world_mxu_free`. Two near-identical poses.
- Other disc maps (`mxu_free06`, `07`, `10`, `11`) are not pictured.
- Past the sharp reach, the world draws baked pages, not the splat passes. That far ground is not part of this check.
- No GS dump of a disc map in a world. The check is pictures. Pictures show match strength, not the exact size of the turn.
- The software world frames could not serve as a reference (see the surprise above).
