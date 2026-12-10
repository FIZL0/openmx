# B141 — a saved stepped-down render scale no longer caps Auto's scale ladder

Cause: the ladder's top was the saved fixed scale. A phone that Auto had stepped down to 50% stayed at 50% for the whole ride.

## What the phone did

- The iPhone 15 Pro had `render_scale = 50` and `video = auto` saved, from an earlier Auto step-down.
- Under Auto with a fixed scale, the GPU-timed scale ladder (P399) only climbed back to that fixed scale.
- So 50% held all ride. The GPU used about 5 of 16.7 ms.
- At 100 the ladder settled at 0.75 and held 60 fps.
- Found in research/b78/findings.md (R75).

## Fix

- `crates/openmx/src/main/ride.rs` used the saved fixed scale as the ladder's top. It now takes `ladder_top` from `crates/openmx/src/video.rs`.
- The top is the higher of two values:
  - the saved scale
  - the Auto preset's first pick on this device, `pick(&Device::here())`, computed once per ride
- Examples:
  - iPhone 15 Pro: Phone preset, 75%.
  - Desktop: High, scale Auto, whole.
  - Weaker phone (iPhone 11, pick at 50%): climbs no higher than 50%.
- The saved setting does not change. The ladder's scale is never saved.
- In a ride the ladder is stopped until Auto's timing is through, so when it starts it starts from the top. A ladder already running keeps its scale under a raised top and climbs from there (the unit test runs that case). It steps down if the GPU is over budget.
- Why not "do not save the step-down":
  - the fix is a two-place change
  - Auto's other saved steps (fog, shadows) stay as they were
  - the GPU ladder decides the scale, because it times the GPU

## Reproduced and fixed in tests

- Test: `menu::video::tests::a_saved_step_down_climbs_back_to_the_devices_pick`.
- Run: `cargo test -p openmx --bin openmx menu::video`.
- On main's behaviour it failed: `ladder_top` returned the saved scale (left 0.5, right 0.75).
- With the fix it passes.
- The test also runs the real game_render AutoScale under the top, with a GPU at 5 ms at 50%. It checks the scale climbs to 0.75 and holds.

## Live check on the desktop

- Machine: AMD Radeon 8060S, RADV Vulkan, Fifo, 60 Hz.
- The monitor was off, and windows on it ran at 1 fps, so the ride ran on a Hyprland headless output (`hyprctl output create headless B141`, focused, removed after; DP-3 focused again).
- Command: `openmx --menu --screen pause --size 960x540 --seconds 45`, run from a scratch folder target/b141-live.
- Settings: the phone's saved settings (research/b78/phone-settings.txt, without its track line). free06 ridden.
- Before (fix reverted for the build), in before.txt:
  - `render scale: 0.5`
  - `auto graphics: 60 fps holds at Custom (... scale 50 ...)`
  - no `render scale: ... (auto)` line all ride. Same as the phone's log.
- After, in after.txt:
  - same start
  - `render scale: 1 (auto)` right after the timing holds
  - 59.9 fps held

## Tried and failed

- Desktop display :0: monitor off, 1 fps.
- Private headless weston: llvmpipe GL, no GPU timestamps, about 30 ms a frame. Auto stepped down to 40% and saved `render_scale = 40`. That is how the phone's 50 was saved.

## Not verified

- The phone log showing the scale rising on the iPhone 15 Pro itself. Not run, because the phone is not to be tested unless absolutely necessary (12-05).
- The desktop ride shows the same ladder path, with a GPU that times itself.
- Expected on the phone: `render scale: 0.75 (auto)`, or a sixteenth near it, after the ride's first seconds.
