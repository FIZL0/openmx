# B93b: sx24 crowd speckle, the original's display blend

On sx24 the port's crowd is sharp and speckled. The original's crowd is softer. This entry makes the port blend the picture the way the PS2 display does.

Context: B93 found the cause.

## Summary

- The PS2 display reads two frame-buffer circuits at once, one shifted by one pixel.
- That mixes each picture pixel with the one up and left of it. Fine speckle goes soft.
- Fix: the renderer's `display_blend` switch (`crates/game-render/src/gpu.rs`, off by default).
- The shell turns it on for every ride, beside `render_scale`.
- After the fix the crowd's speckle is close to the original's. The mean colour does not change.

## Numbers

Red channel standard deviation (sd), measured on the same patches in each shot. The mean RGB stays within 2 levels.

- `crowd_low_l`: original 3, port before 6, port after 5.
  - After the fix: 4, 4 and 5 at 640x480, and at render scale 0.667.
- `crowd_low_c`: original 3 to 4, port before 6, port after 4.
- `crowd_up_c`: original 10, port before 20, port after 17.
  - See "Why crowd_up_c stays at 17" below.
- `dirt_mid_l`: 87,64,46 before and after the fix. Original 86,63,44.

## Why crowd_up_c stays at 17

- The patch is 140x12 at y=60. It crosses the railing's top edge.
- Most of its sd comes from that edge, not the crowd.
- The port's edge falls a little differently (the B87a framing difference), and it is sharper.
- Rows of pure upper-tier crowd, same 140-pixel-wide patch:
  - y=52: original 6, port before 7, port after 6.
  - y=56: original 6, port before 8, port after 6.
- Below the edge the port is busier than the original:
  - y=64: original 19, port after 27.
  - y=68: original 21, port after 25.

## Cause

- The original's GS reads two circuits: PMODE ALP is 0x80, and DISPLAY1 is offset by +1 in DX and DY.
- The switch is set by `FUN_00192150` from the struct at global 0x0048aba8.
- So the screen shows about 0.5 × fb(x, y) + 0.5 × fb(x-1, y-1), in PS2 pixels.
- The port drew each pixel on its own. The crowd's fine speckle stayed sharp.
- The original does this for the whole game, not only stadiums.

## Fix

- `crates/game-render/src/gpu.rs`: the `display_blend` switch, off by default.
- When it is on, the views go into the render-scale offscreen texture, even at scale 1.
  - `crates/game-render/src/gpu/scale.rs` `Upscale` does this.
- The stretch pass blends each pixel 50/50 with the picture one PS2 pixel up and left.
  - One PS2 pixel is frame width / 640 by frame height / 448 target pixels.
  - It reads with the linear sampler.
- The overlay is drawn after the blend, so it stays sharp.
- `crates/openmx/src/main/ride.rs`: the shell turns it on for every ride, beside `render_scale`.

## Reproduced

- Port shot of sx24, race, at the `research/b87/pose.py` pose:
  - `target/release/openmx --track sx24 --race --racers 1 --headless --frames 12 --shot X.png --shot-frame 5 --shot-pose 214.013,96.459,162.244,69.879,-18.339,85.000 --size 960x720 --overlay none`
- Measured with `research/b93/measure.sh` against `context/shots/b93/original.png`.
- The picture is 4:3 (960x720), like the original.

## Test

- `crates/game-render/tests/display_blend.rs`, test `a_sharp_edge_spreads_down_and_right_with_the_display_blend_and_not_without`.
- A white board on black, 640x448.
  - Switch off: the edges are sharp.
  - Switch on: the board's left column, and the column past its right edge, are half grey.
  - An overlay box stays sharp.
- Mutation check: with the blend removed from `gpu.rs`, the test fails with "on, the board's left column is half grey: 255".
- On main the test does not compile, because the switch does not exist there.
- 16 GPU test files read exact pixels. That is why the switch is off by default.

## Split screen

- The blend runs over the whole picture, as the original's display does. So in a split, view 2's first row takes half of view 1's last row.
- `crates/openmx/tests/world_look.rs` `a_view_crossing_a_join_leaves_the_other_views_sky` compared view 2 to the pixel and failed on that row. It now leaves view 2's first row out.
- The shell tests that take shots or compare renderers (63 test files) pass with the switch on.

## Pictures

- `crowd-original-before-after.jpg`: upper stands crop at 4x.
  - Top: original.
  - Middle: port before.
  - Bottom: port after.

## Not verified / not 1:1

- Why the port's railing edge is sharper than the original's. Not looked at.
- Other tracks against the original. Only sx24 was shot.
- The look on a phone or at 4K. At 3840 wide the offset is 6 px, which is still the same PS2 pixel by design. Not seen.
- GPU time cost of the extra pass at scale 1. It is one more full-screen pass. Not timed.
- Next: compare the railing edge and the upper tier below it (y=64 to 68) with the original. The original's textures may draw one mip further.
