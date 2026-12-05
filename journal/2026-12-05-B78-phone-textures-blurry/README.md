# B78: MX World's textures blurry on the phone again.

Cause: F97 (12-04, in 0.23.0), not B62 or P399. F97 made Reduced model detail, which the Phone and Low presets use, paint the world maps' ground from the baked pages alone (about 4.5 ft a pixel), without MD35's per-pixel splat. Fix: Reduced keeps the splat everywhere again (crates/openmx/src/video.rs Detail::sharp_reach returns None for both); the renderer's switch stays for views-off.txt's 'splat' step.

Next: time the Phone preset on the iPhone 15 Pro at mxu_free07 (F97 measured 9.5 ms a GPU frame with the splat; still inside a 60 fps frame, and P399's ladder steps the scale down when not).

## What the user saw

- iPhone screenshots: `.runner/uploads/20261205-100204-IMG_2758.png`, `-2759`, `-2760` (0.24.0 most likely).
- Dunes and road look smooth, with smears.
- The truck's wooden ramp is blurry.

## Reproduced on the desktop

Command:

```
target/release/openmx --headless --track world_mxu_free --mods ~/repos/openmx/mods --size 1280x590 --overlay none --video-preset phone --frames 60 --shot X
```

- `before-phone.png`: ground near the rider is a flat smear.
- `phone-detail-full.png`: same command plus `--detail full`. Ground texture is back.
- `after-phone.png`: Phone preset after the fix. Matches the detail-full picture.
- Render scale is 0.75 in all three.

## B62 ruled out

- New test: `crates/game-render/tests/upload_budget.rs`, `a_big_texture_made_off_the_frame_arrives_with_all_its_levels`.
- It uses 1024² textures, a give-back, and budgeted frames.
- It passes on this code. Each texture comes back 1024x1024 with 11 levels, same as before the give-back.
- Added `Renderer::texture_levels` for the test.
- A first try read the levels before any frame was drawn and found none. The test now draws one frame first.

## P399 ruled out as the ground cause

- The phone shots' pole textures are sharp. Edges are only lightly stepped.
- So the blur is the ground's paint, not the ladder.
- The ladder can still drop the scale to 0.5 under Auto (AUTO_MIN). That would soften everything. Not seen in these shots.

## Ramp

- The ramp is a model texture.
- Reduced detail only picks simpler models at half the distance. It never changes texture size.
- The phone caps model textures at 512 px (P223).
- I did not reproduce or explain the ramp's blur on the desktop.

## Also changed

- `crates/openmx/src/menu_pages.rs`: the Model Detail row's help no longer says Reduced paints the ground without fine detail.
- `crates/openmx/src/video.rs` test: now asserts Phone and Low keep the splat. It fails on the old code, which returned `Some(0.0)`.

## Cost

- Undoes F97's GPU saving on Phone and Low.
- On the iPhone at mxu_free07, standing: about 6.1 ms -> 9.5 ms.

## Not verified

- No iPhone ride. omarchy-desktop (the iPhone 15 Pro's host) was unreachable over ssh (connection timed out). A phone build also needs a release.
- So there is no phone shot of sharp textures.
- So there is no phone GPU timing.
- The ramp's blur is not reproduced. It may come from the disc texture's own size, or from the 512 px cap.
