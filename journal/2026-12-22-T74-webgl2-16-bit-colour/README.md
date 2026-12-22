# T74: check 16-Bit Colour in the WebGL2 web build (F114, concept K89)

Result: passed. The check F114 left undone is now run.

- Turned 16-Bit Colour on in headless chromium, WebGL2 build.
- The picture shows the dithered 16-bit look.
- The page log has no shader errors.

## What ran

- Built the test web module with `sh tools/web.sh --check` into `target/web/pkg`.
- Ran `crates/openmx/tests/web/gpu.mjs` twice, once with 16-Bit Colour off and once on.
- The setting was given as the page's `?args=--ride --colour16 off|on`, not clicked in the Graphics tab. Both feed the same setting.
- Both runs: `--ride`, WebGL2, 12 seconds, GPU ANGLE on Vulkan (AMD Radeon 8060S, RADV).
- Both runs drew at 1280 x 577. Pictures a second, each second, from the driver's output:
  - off: 56.7, 59.8, 60.1, 59.9, 60, 60.2, 60, 59.9, 60, 59.9, 60.2, 60
  - on: 55.6, 59.9, 60.1, 59.9, 60.2, 60, 59.8, 59.8, 60.4, 60, 60, 59.8
- Page logs (the page's Save log): `shots/off-page-log.txt`, `shots/on-page-log.txt`. No errors, warnings or panics in either.
- The Chromium-level log was only captured for the on run: `shots/on-browser-log.txt`. It shows two audio warnings and nothing from WebGL or the shaders.
- The driver in the repo was not changed. The extra log run used a scratch copy.

## What the pictures show

- Unique colours fell from 18334 to 4257 with the setting on.
- The low 3 bits of each channel are nearly all zero on, so the frame is cut to 5 bits.
- The HUD stays 8-bit, as F114 says.
- `shots/zoom.png` is the same 80 x 60 patch at 4x: off on the left, on on the right. The 4x4 dither grain shows on the right.

## Not verified

- WebGPU in the browser, and phones. The check asked for WebGL2 only.
- A side-by-side at the same pose. `--ride` moves the bike, so the two shots are about a second apart.
- The grain against a real PS2 screen (not checked in F114 either).

## What failed

- Nothing. Pillow is not installed, so the pixel counts used ImageMagick.

## Files

- `shots/off.png`, `shots/on.png`: the default ride, 12 s after it starts, the bike moving (28-29 on the speedometer).
- `shots/zoom.png`: the 4x patch.
