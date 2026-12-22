# T78a: software renderer shot of centre-e, MX vs. ATV plant light clamp at 2

Result: fixed (check run). The software renderer takes the clamp at 2, like the GPU. No code change.

## What this task did

- Ran the check B155a1 skipped: a software renderer shot of centre-e.
- Built release `openmx` on today's branch. `PLANT_LIGHT_TOP = 2.0` in `crates/game-render/src/world.rs`.
- The software path reaches `plant_light` through `vertex_light` in the same file. The unit test covers that function.
- No code change. Only this journal and its picture are committed.

## Commands

- Software shot and GPU shot differ only in `--renderer`:
  `./kit display target/release/openmx --mods ~/repos/openmx-mods/out/mods --track mxvatv_nat03 --headless --no-sound --frames 2 --size 640x480 --overlay none --graphics original --renderer software --foliage original --shot <file> --shot-pose 2880,459.7345,2880,-90,-8,85`
- Clamp-at-1 check: a temporary edit set `PLANT_LIGHT_TOP` to 1.0. Software was shot again. The edit was reverted and not committed.
- Crop 200x140+420+300 at 3x, point filter.
- Measured with `journal/2026-12-11-B149a-glamis-plant-light/leafstat.py`.
- The original picture is 593x445. Resized it to 640x480 before cropping. An unresized crop gives different numbers.

## Numbers

| Crop | Original | GPU | Software | Software, clamp at 1 |
|---|---|---|---|---|
| Top bush (160x140+260+30) | 84,73,54, red .398 | 97,82,59, red .409 | 102,87,62, red .408 | 101,85,55, red .418 |
| Left bush (120x150+0+150) | 68,62,46, red .385 | 72,67,51, red .380 | 80,75,56, red .378 | 78,73,48, red .394 |
| Bare sand (140x60+450+0, all pixels) | 97,79,56, red .418 | 96,75,53, red .428 | 95,74,53, red .428 | 95,74,53, red .428 |

- The GPU column matches B155a1's "today's main" column exactly. Same pose and crop.

## Findings

- Software's warmth matches the GPU's. Red share is within .002 on both bushes.
- With the clamp at 1, software's bushes lose blue (59-62 down to 48-55). They turn redder (.408 to .418, .378 to .394).
- B155's GPU before-shot showed the same change. So software takes the clamp at 2.
- Software's bushes are 5-8 levels brighter than the GPU's in the brightest 20%. Not traced. Likely cause: bright single texels on the dotted leaves survive in software, where the GPU blends them.
- Picture: `centre-e-bushes-original-gpu-software-clamp1-3x.jpg` in this folder. Panels left to right: original (HUD dial over it), GPU, software, software with clamp at 1.
- Software bushes still break into dots and holes where the GPU's are filled. Already filed as B162. Not this task.

## Not verified

- Only the centre-e pose was shot.
- Other MX vs. ATV tracks and Untamed were not shot.
- The software brightness gap (5-8 levels over GPU) was not traced.
- The web build's software path was not run. It uses the same code.
