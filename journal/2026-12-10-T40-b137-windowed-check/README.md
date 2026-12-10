# T40: B137's skipped check: a windowed game at 1600x720 and its render scale line

## Summary

- B137 fixed the blur at 100% scale. Its checks were headless shots only.
- T40 ran the check B137 skipped: the game in a window at 1600x720.
- Result: both windowed rides log `render scale: 1` and never step down.
- The windowed shot is as sharp as B137's fixed headless shot. By eye, no doubled ghost on the rider or the road line.
- This is as close as this machine allows. The user's own machine and GPU were not used.

## Run

Build: release, `main` at this branch, 2026-12-10.

Weston: `weston --backend=headless --shell=kiosk --socket=t40-wl --width=1600 --height=720`.

- The window is 1600x720 because weston is 1600x720. No `--size` flag.
- First try had weston at 1920x1080: the window was 1920x1080 drawing 1600x720 inside. Both rides were run again at 1600x720 after the spec review.

1. Front-end ride, the user's path.
   - Scratch folder under `target/`, removed after. It holds the iso link and a `settings.txt`.
   - `settings.txt`: `track = free09`, `render_scale = 100`, `video = chosen`. That is what picking 100% by hand does.
   - Command: `openmx <iso> --screen pause-garage --seconds 25`.
   - Log: `render scale: 1`, `video: chosen, Custom (... scale 100 ...)`, `window 1600x720 (screen 1600x720), drawing 1600x720 at scale 1`.
   - No "(auto)" scale line in 25 s. The ride ran at only a few fps, so the GPU-timed ladder stayed off.
   - Its shot showed the Garage menu over a dimmed ride, so it was not kept.
2. Direct windowed ride.
   - Command: `openmx --track free09 --render-scale 1 --trace-at 4462,4060,352 --seconds 15 --shot research/t40/window-1600x720-scale1.png --shot-frame 300`.
   - Log: `render scale: 1`, `window 1600x720 (screen 1600x720), drawing 1600x720 at scale 1`. No step-down. About 8 fps.
   - This is the only shot. It takes the same render scale the 100% setting gives (both log `render scale: 1`).

## Sharpness

Script: `research/b137/sharp.sh`. Mean |Laplacian| x1000 of three crops. Higher is sharper.

Table: whole frame / road band / rider box.

- T40 windowed: 5.14 / 3.39 / 11.71
- B137 fixed, headless: 4.96 / 3.07 / 11.47
- B137 before the fix: 4.47 / 3.05 / 10.26
- Blend off: 7.44 / 3.57 / 17.00

## Files

- `research/t40/window-1600x720-scale1.png`: the windowed shot.
- `research/t40/log-lines.txt`: the log lines above.

## Tried and failed

- A window on Hyprland, on the real monitor (output off, dpms 0). It ran at 1 fps with 0 triangles.
- A window on a temporary Hyprland headless output (`hyprctl output create headless T40`). Same result.
- Cause: the desktop was locked. The lock screen stalls every output, headless too.
- What worked: a private headless weston (`weston --backend=headless --shell=kiosk --socket=t40-wl --width=1600 --height=720`).
- First weston at 1920x1080: the window was 1920x1080 drawing 1600x720 inside. Not a 1600x720 window. Run again at 1600x720.

## Clean-up

- The Hyprland output was removed.
- The weston was killed.
- The scratch files were deleted.

## Not verified

- The user's own machine and GPU.
  - The window drew on llvmpipe (software GL under weston), not the Radeon.
  - The scale and blend math are the same. The driver is not.
- The sharpness by eye is on a software GL frame. It does not stand in for the user's own GPU.
  - The user should glance at their own game at 1600x720 with 100%.
- The Auto scale setting in a window at full speed.
  - On llvmpipe the ladder would step down for slowness. That says nothing about the user's machine.
  - Not run.
- The user's own spot and fog. Same road, different place, as in B137.

## Review

- Spec review said the window was 1920x1080. Fixed: both rides re-run at a 1600x720 window.
- Spec review said the shot came from the flag ride, not the settings path. Noted: the front-end shot is covered by the Garage menu, so the only shot is from the direct ride.
- The user's own machine was not used. Not possible here: the desktop is locked, left for the user.
