# B148: SX04's crowd blown-out white on the software renderer

Result: fixed.

The software renderer drew SX04's stands white and speckled. The cause was the camera flashes, not the crowd. Numbered flash props are now hidden on MX vs. ATV tracks.

## What I did

- Reproduced it on main's code. Built release.
- Shot SX04 at centre-s (pose 448,114.99921,448,0,-8,85) with T51's flags: 640x480, `--overlay none --graphics original`, `--mods ~/repos/openmx-mods/out/mods`, `--headless --frames 2`. Shot it on both renderers.
- The software stands came out white. The GPU stands were normal.
- Traced one white pixel (480,170) through the rasteriser.

## Cause

- Not the crowd. The crowd texture (seating_blue.atm) is normal. Its vertex light is dark, not bright.
- The white came from SX04's camera flashes:
  - 4,652 props named CameraFlash01 to CameraFlash03, out of 4,846 props in the scene.
  - Each is one triangle, about 23 ft wide and 20 ft tall.
  - Material cameraflash.psm is additive. Texture cameraflash.pst is a white glow (mean alpha 18.6 of 255).
- Pixel trace: the crowd gave (141,124,117). Two flash layers of the white glow then pushed it to (207,187,180).
- The port only removed Unleashed's whole-name `cameraflash` props, and only in a disc race. MX vs. ATV's numbered flashes were drawn all the time, on both renderers. The original shows none in T51's shot.

## Fix

- `camera_flashes::hide_numbered` (`crates/openmx/src/camera_flashes.rs`) hides any model named `cameraflash` plus digits, in any case, from the drawn scene.
- It is called from `crates/openmx/src/main/ride.rs`, after the V127 stadium take.
- It prints "stadium: N camera flashes hidden, none lit".
- Unit test: numbered_camera_flashes_are_hidden.
- Unleashed's tracks are unchanged. Their whole-name flashes are still kept.
- The task named `crates/game-render/src/raster.rs`. The rasteriser was not at fault, so I did not change it.

## Check (numbers)

Stands band (y 90..200 of 640x480), grey mean:

| | GPU | software |
|---|---|---|
| before | 82.6 | 103.3 (+25%) |
| after | 74.7 | 77.5 (+3.7%) |

- The task's check passes: software within 10% of the GPU shot.
- Whole-picture RMSE against the original:
  - software 0.138 to 0.084
  - GPU 0.073 to 0.062
- Flashes added +7.8 to the GPU stands, as small dots. The GPU draws one model's copies together, so the crowd covers most glow halos.
- Flashes added +25.8 to the software stands. It draws in scene order: +1.3 in some stands, +57 as large blobs in others.

## What I tried that failed

- A half-pixel size cull for software props, like the GPU's PROP_PIXELS cull. No change. The flash props have a 13.9 ft radius. Reverted.
- Back-face cull: not it.
- LOD groups: the flash has one group, so not it.
- Mip levels: seating_blue has none, so not it.

## Pictures

- `before-gpu-software.jpg`: before the fix. GPU left, software right.
- `after-gpu-software.jpg`: after the fix. Same layout.
- `flashes-software-before-minus-after.jpg`: difference of the stands, what the flashes added on software.
- `flashes-gpu-before-minus-after.jpg`: same, on GPU.

## Files in this folder

- `atm.py`: reads an .atm or .pst file, level by level.
- The four jpgs above.

## Not verified

- How MX vs. ATV's own game lights its flashes. I did not look in its code. Unleashed's batches flash during a race. I do not know if MX vs. ATV's do. The port now shows none on MX vs. ATV tracks.
- Only SX04's centre-s pose was shot. Other MX vs. ATV sx tracks were not shot. The name rule covers them only if they use the same names.
