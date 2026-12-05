# P396 — sx01 Los Angeles in Safari on WebGPU: the fix holds

P336a's fix holds on the iPhone 15 Pro. Safari rode sx01 on WebGPU with no validation error and no page reload.

The ride ran on openmx.dev (v0.23.0, 3cc23c3), which has the fix. beta.openmx.dev still serves 998d107, which does not.

## What I did

- Checked the two sites.
  - beta.openmx.dev: 998d107, no fix.
  - openmx.dev: v0.23.0 3cc23c3, has the fix (`git merge-base --is-ancestor c2e81f096 3cc23c3` is true). Rode on https://openmx.dev/?fps.
- Phone was on omarchy-desktop over USB (05ac:12a8, usbmuxd active).
- Locked the phone with iFizBox `tools/ui-15.sh lock P396`, then opened the URL with `ui-15.sh P396 open`.
- "Play in your browser" opened the file picker at On My iPhone > openMX. mxu.iso was already there from 11-21, so nothing was pushed. Picked it.
- The page refuses portrait. Set landscape through WDA `POST /session/<sid>/orientation`.
- Drove the page by tap (screenshot pixels):
  - Cross (2057,580) on the title.
  - Down (1570,785), then Cross for Race.
  - Cross on Los Angeles (sx01, 1 of 24).
  - Cross on Start Race (3 laps, 4 riders).
- The race was on screen at the next screenshot, 30 s after Start Race.
- Rode two 40 s gas holds (GAS at 2187,880), with a wreck. The picture kept drawing.
- Read the page log with `ios webinspector eval --timeout=30 1 "openmxLog.lines.join(String.fromCharCode(10))"`.
  - Without `--timeout=30` it failed with "timed out waiting for Web Inspector pages".
- Put the phone back: orientation PORTRAIT, `ui-15.sh unlock P396` (state free).

## What the log shows

- "renderer: gpu, webgpu".
- "gpu: apple (BrowserWebGpu) into a Bgra8Unorm canvas (webgpu)".
- The last lines, "pads: 1P: Touch controls" at 171585 ms and music at 171624 ms, line up with pressing Start Race (page start 10:34:03Z + 171.6 s ≈ 10:36:55Z). No log line marks the race itself; the screenshots do (race on screen about 30 s after Start Race).
- The log was read twice: after the first 40 s gas hold (~10:37:40Z) and after the second (~10:38:30Z, page time ~265 s). Both reads end at 171624 ms, so about 90 s of riding added no line. The log stays quiet in a good ride, so the screenshot taken just before the second read (mid-wreck, LAP 1/3) is what shows the worker was still drawing.
  - No "gpu: validation error".
  - No "webgpu failed in a ride".
  - No "page loaded again".
- The 11-21 log failed on the race's first frame with "number of bind groups set(2) is less than the pipeline uses(3)". See research/p336a/openmx-log-iphone-2026-11-21.txt.

## Files

- research/p396/openmx-log-iphone-2026-12-05.txt: the page log.
- research/p396/sx01-ride-webgpu-2026-12-05.jpg: mid-ride screenshot, LAP 1/3, POS 4/4.
- research/p336a/openmx-log-iphone-2026-11-21.txt: left unchanged.

## Not verified

- The ?fps frame-rate readout was not read. The task asked only for the log.
- No full 3-lap race. The run covered about 80 s of riding, past the point where 11-21 failed.

## Next

- Nothing needed for P336a. WebGPU on Safari rides sx01.
- The Safari tab is left open on openmx.dev.
- The disc copy in openMX Documents was there before and is left.
