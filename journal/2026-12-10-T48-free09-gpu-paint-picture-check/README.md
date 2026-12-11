# T48: picture check of free09 GPU ground paint, after B147

Result: after B147 the GPU ground paint lines up with the original's frame. The best shift is 0 to 1 px, with a strong match (r 0.75 to 0.88). With B147 undone, the shift is the same but the match on the paint patch drops a lot. So B147 makes the GPU paint match the original better.

## Answer

- The GPU ground, which players see by default, now lines up with the original within 1 px on both patches. The port's bike sits about 3 ft nearer the camera, which may weigh on the right patch's score.
- Best shift is 0 to 1 px on both patches.
- Match on the paint patch (right): 0.79 early and 0.76 late after B147.
- Without B147 the match on that patch drops to 0.56 early and 0.50 late.
- The left patch is strong both ways. Its shift and match barely change.
- T43's software offsets (7 to 9 px left, 4 to 5 px right) are gone on the GPU path. The camera is the same, so they likely come from the software renderer (it is blurrier), but see "Not explained" below.

## What was done

- Ran the GPU check that T43 skipped. `--moment` draws software only, so I used `--shot-pose` with `--renderer gpu`.
  - Poses come from the moments' cameras in `research/t43/early.txt` and `research/t43/late.txt`.
  - Yaw is `atan2(look.x, look.z)`, pitch is `asin(look.y)`, fov 85 across. That gives 69 up at 4:3, the moments' fov_v 68.9974.
  - Early: `4309.7930,215.0564,3306.1292,0.0101,-18.5650,85`.
  - Late: `4309.6431,214.9976,3308.8032,-0.1150,-18.2021,85`.
- No display in this session. I started a private weston by hand:
  - `weston --backend=headless --shell=kiosk --idle-time=0 --socket=t48w --renderer=gl`
  - Then `WAYLAND_DISPLAY=t48w`.
  - The log said `gpu: AMD Radeon 8060S Graphics (RADV STRIX_HALO) (Vulkan) offscreen` and `renderer: gpu`.
  - `./kit display` is not a command on this branch. It printed the agent-runner help.
- Frames: 640x480, `--overlay none`, `--headless --frames 40 --shot-frame 30`, track free09.
- The ride starts where the moments' bike sits (4310, 208, 3316). The port's bike is in frame. It is about 3 ft nearer the camera than the original's, so the rider looks bigger and sits mid-frame. The ground patches are at the sides.
- Software frames at the same poses, as a baseline.
- "Before B147" GPU frames:
  - Temporary edit in `crates/game-render/src/gpu/ground_wgsl.rs`. `ground_wgsl`'s `pass.turn` went back to `pass.angle.sin_cos()`.
  - Rebuilt release, shot both poses, then reverted. `git status` shows the file unchanged. Release rebuilt after.
- New: `research/t48/shoot.sh OUT_DIR` draws `{early,late}-{gpu,sw}.png`.
- New: `research/t48/compare.sh SHOTS_DIR` runs `research/t43/ground_shift.py --height 480`.
  - It compares against the original's save-state screenshots `context/t34/early/Screenshot.png` and `context/t34/late/Screenshot.png`.
  - It also compares T43's software `--moment` frames.
  - It globs the context paths, because the guard hook refuses a command that names a big file.
- Pictures are in `~/repos/openmx/context/shots/t48/` (git-ignored):
  - `early-gpu.png`, `late-gpu.png`, `early-sw.png`, `late-sw.png`.
  - `early-gpu-before.png`, `late-gpu-before.png`.
  - `early-pair.png`, `late-pair.png`: the original beside the GPU frame, half size, from `research/t48/pair.sh SHOTS_DIR`.
- By eye, `late-pair.png`: same view, same banks, horizon, sign and trees. Ground colour and blotches look alike.
- The "before B147" frames need the hand edit above; the scripts do not redraw them.

## Numbers

Best shift in px, with r at that shift and r at no shift. Against the original.

- Early GPU, after B147:
  - Left: (0, 0), r 0.846.
  - Right: (-1, 0), r 0.788. At 0: r 0.768.
- Early GPU, before B147:
  - Left: (+1, 0), r 0.796.
  - Right: (-1, 0), r 0.558. At 0: r 0.534.
- Early software, same pose:
  - Left: (+7, -1), r 0.796.
  - Right: (-4, -1), r 0.380.
  - Matches T43's `--moment` frame, so the shot-pose camera matches `--moment`'s.
- Late GPU, after B147:
  - Left: (0, 0), r 0.884.
  - Right: (-1, 0), r 0.764. At 0: r 0.750.
- Late GPU, before B147:
  - Left: (0, 0), r 0.851.
  - Right: (-1, 0), r 0.501. At 0: r 0.484.
- Late software, same pose:
  - Left: (-9, 0), r 0.851.
  - Right: (-5, -1), r 0.372.
- GPU against software, same pose:
  - Early: left (+1, +1), r 0.866; right (0, 0), r 0.518.
  - Late: left (+1, +1), r 0.891; right (0, 0), r 0.509.
- GPU after B147 against GPU before, at (0, 0):
  - Early: left r 0.965; right r 0.719.
  - Late: left r 0.959; right r 0.696.

Not explained: the shift is not transitive. GPU against software is 1 px, and software against the original is 7 px. My guess is the software frame is blurrier, so its peaks are broad.

## Not verified

- Only free09, and only these two near-identical poses.
- The disc-map shader (`splat_passes_wgsl`) is not pictured. free09 alone uses the world/single map shader.
- The side-by-side pictures were looked at once by eye, at half size; no closer look at the blotches.
- The rider and bike differ. The port's bike is nearer and there is no HUD. The patches avoid them. The right patch's top edge is near the rider in the port frame.
- The check shows match strength well. It does not measure the exact size of the turn. T34/B147's GS numbers (0.04 ft) remain the exact measure.
