# T47: the 1600x720 window at 100%, on the Radeon this time

## Summary

- T40 ran the window on software GL (llvmpipe). T47 ran it on the real GPU.
- Result: the game draws on the Radeon 8060S (Vulkan), in a 1600x720 window, at `render scale: 1`.
- It runs at 56-60 fps and never steps the scale down.
- The shot is sharp. The jersey name reads clearly. No doubled ghost on the rider or the road line.

## How it got onto the GPU

- The desktop was still locked (Hyprland: `solitaryBlockedBy: session lock`, dpms 0). Hyprland windows stall when locked.
- New: a private weston with its GL renderer, not pixman:
  `weston --backend=headless --renderer=gl --shell=kiosk --socket=t47-wl --width=1600 --height=720`.
- Weston's log: `GL renderer: AMD Radeon 8060S Graphics (radeonsi ...)`, `dmabuf support: modifiers`.
- With dmabuf, the game's Vulkan surface works, so wgpu picks the Radeon.
- The game's log: `gpu: AMD Radeon 8060S Graphics (RADV STRIX_HALO) (Vulkan) into a Bgra8Unorm surface, Fifo`.

## Runs

Release build of `main` 580674735.

1. Direct ride: `openmx --track free09 --render-scale 1 --trace-at 4462,4060,352 --seconds 15 --shot research/t47/window-1600x720-scale1-radeon.png --shot-frame 300`.
   - `render scale: 1`, `window 1600x720 (screen 1600x720), drawing 1600x720 at scale 1`.
   - 56-60 fps. No `(auto)` scale line.
2. Settings path, as a person picks 100%: scratch folder under `target/` with the iso link and `settings.txt` (`track = free09`, `render_scale = 100`, `video = chosen`).
   - `openmx <iso> --screen pause-garage --seconds 25`.
   - `render scale: 1`, `video: chosen, Custom (... scale 100 ...)`, same window line.
   - 56-60 fps for 25 s. No `(auto)` scale line.

## Sharpness

`research/b137/sharp.sh`, mean |Laplacian| x1000. Whole / road / rider.

- T47 Radeon window: 4.83 / 3.34 / 11.02
- T40 llvmpipe window: 5.14 / 3.39 / 11.71
- B137 fixed, headless: 4.96 / 3.07 / 11.47
- B137 before the fix: 4.47 / 3.05 / 10.26

- The numbers do not settle it either way: the road is with the fixed shots, the rider halfway between, the whole frame near the blurry one.
- The rider is at a slightly different spot and pose, so these small gaps are not meaningful.
- The evidence is the shot itself. By eye (2x crop of the rider): crisp edges, readable "Baumsteiger", sharp road lines, no double image.

## Files

- `research/t47/window-1600x720-scale1-radeon.png`: the shot.
- `research/t47/log-lines.txt`: the log lines.

## Clean-up

- Weston stopped (by the pid holding its socket). Scratch folder deleted.

## Not verified

- The person's own launch: their spot, their fog, their window manager (not a headless weston). The GPU and driver are now the same as theirs, if they play on this machine.
- The Auto scale setting at full speed. Not asked; not run.
