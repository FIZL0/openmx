# B162: software renderer, MX vs. ATV Glamis hill bushes speckle under --plants original --foliage original

Result: PASS on this branch. The software renderer now fills the hill bushes like the GPU does. On main the check fails.

## Answer

- With `--renderer software --plants original --foliage original`, the hill bushes at centre-e on Glamis (nat03) showed as single-pixel bright dots.
- The GPU renderer with the same flags draws them filled.
- Cause: the GPU lays the original's display blend over the 3D views. The software renderer never had it.
- Fix: a new module, `crates/game-render/src/display_blend.rs`, called from `ride.rs`. It does the same mix on each software view.

## Task

- Check the bushes with the brief's script: `journal/2026-12-11-T56-glamis-solid-plant-edges/shoot.sh`, under `./kit display`.
- Crop x 260-460, y 180-310 (200x130+260+180).
- Measures:
  - Detail score over box 30x40+365+250: mean of |image - blur 0x1|. Higher means more speckle.
  - RMSE of the sw-orig crop against the gpu-orig crop. Lower is closer.

## Findings

Before, on main (2a7bc34e5). This is the check failing.

- Detail score: gpu-orig 5.13, sw-orig 7.30. sw-default 6.73, gpu-default 4.68.
- RMSE, sw-orig crop vs. gpu-orig crop: 0.0327.

After, this branch.

- Detail score: sw-orig 5.24. sw-default 4.77.
- RMSE, sw-orig crop vs. gpu-orig crop: 0.0154.
- gpu-orig is unchanged from main (AE 0).
- The sw-default change is on purpose. It now matches the picture the GPU gives.

Picture: `centre-e-hill-bushes-gpu-main-after-3x.jpg`. Left is GPU. Middle is software on main. Right is software after the fix. 3x, nearest.

## Cause

- The GPU lays the original's display blend (B93b) over the 3D views on every frame. `ride.rs` sets `display_blend = true`.
- Each pixel is half itself and half the pixel one PS2 pixel up and left, read bilinearly.
- Single-pixel leaves stayed as lone dots in software.
- Through the blend they spread into their neighbours and read as filled, as on the original's screen.

## How it was found

- A probe painted the bush material pure red in the GPU shader.
  - About 1,600 pixels showed at exactly 50% red over the ground.
  - With alpha 0 the red vanished. So it is not a blend constant.
  - Particles off changed nothing.
- The same probe in the software renderer showed the bushes cover the same pixels. So coverage matched.
- The 50/50 mix came after the mesh draw. It is the display blend in the GPU's stretch pass (`gpu/scale.rs`, `UPSCALE_WGSL`).

## Fix

- New module `crates/game-render/src/display_blend.rs` with `offset` and `lay`.
  - The GPU's same mix, at render scale 1.
  - Offset is one PS2 pixel, at most one drawn pixel.
  - Edges are clamped. Results are rounded to nearest.
- Called in `crates/openmx/src/main/ride.rs` on each software view.
  - After the glows.
  - Before the page black and the HUD, as the GPU lays it under the overlay.
- Unit tests are in the module.

## Why the earlier checks missed it

- B157 judged only the default flags (Crisp cut-out foliage). Its check ran on sw-default. sw-orig was out of its scope.
- B160 took sw-orig on, with a bilinear full-size read. Its test was one flat made-up card in a bare scene. There was no display blend on either side. GPU and software matched there, so it passed.
- T70's capture was made before B160 and F121.
- None of the checks compared an in-game software shot against the GPU shot with the original flags. That is where the display blend shows.

## Tried and ruled out

Before the cause was found:

- F121's dither on fading models.
  - A see-through blend at the alpha brought a made-up fading-bush test from 177 to 2.5 levels apart.
  - It did not change the in-game shot. The hill bushes are not fading. All models there are at alpha 1, in both renderers.
- Depth writes.
- The world-tile grove path.
- Render scale, anisotropy, texture cap and replacements.
- See-through billboards.
- GPU sampler and mip level.
- MSAA (none).
- Texture format.
- Sun shadows. Off on the GPU, identical.
- A single card with the real Nat03eco texture.
- The real bush models a-e in a bare scene. GPU and software matched exactly in each.

## Files

- `sw-orig.sh` shoots the software renderer with the original flags.
- `gpu-orig.sh` shoots the GPU renderer with the original flags.
- Usage, from the worktree:
  `./kit display bash journal/2026-12-21-B162-software-original-plants-speckle/sw-orig.sh OUT.png [flags]`
- `centre-e-hill-bushes-gpu-main-after-3x.jpg`: the picture described above.

## Follow-up

- The software renderer's fading MX vs. ATV plant models still use F121's dither. The GPU blends them at their alpha. Filed as a new plan task (see the plan).

## Not verified

- The 16-bit colour setting (F114, frame16) is still GPU-only. The software picture with "16-Bit Colour" on is not the GPU's. Not in this task's scope.
- Split-screen software views were not shot. The offset uses the whole frame's size, as the GPU's does.
- The web/wasm software path was not run. It uses the same `ride.rs` code.
- The performance cost of the extra full-frame pass on the software renderer was not measured. It is one clone and a bilinear read per pixel per view.
