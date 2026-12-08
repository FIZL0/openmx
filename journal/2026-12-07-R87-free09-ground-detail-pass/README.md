# R87: free09's ground near the rider is a detail pass short

Result: research only. No product change. The task's check is not met, because its premise was wrong. The original's screen is 0.88-0.90 of its paint near the rider, not 0.97-1.0.

## Answer

- The port's near ground is 1.17x the original's on screen.
- Three things stack up to make that gap:
  - Paint: the port's paint is 1.01-1.07x the original's, and near_r is 1.22x.
  - Missing detail pass: the original draws the near ground a second time. The port does not. The original's pass takes it to about 0.94-0.95x.
  - 16-bit screen: the original's copy loses about 5 levels, about 0.92-0.95x.
- On near_l the sum is 1.07 (paint) x 0.96 (port's own screen / paint) / 0.88 (original's screen / paint) = 1.17.
  - The port's screen is also 0.95-1.01 of its own paint (near_l 83 against 86). Why was not looked at.
- B113 said the near ground's final draw is x1. It missed the second pass.
- The next step is B117: draw the second detail pass.

## What the original does near the rider

- The terrain's own S,T/Q matches the paint camera.
  - Paint camera is camera +0xc0.
  - Flat ground at y=0, 512x832.
  - Median error is 0.06 texel across and 0.29 down.
  - No road fit was needed.
- The scene is drawn 512 wide into a 32-bit buffer (page 70).
- The buffer is copied to the 16-bit screen (page 0). On the way it is stretched to 640 and dithered.
- The near ground is drawn twice:
  - The paint, at vertex colour 128 (x1).
  - A detail pass on the same triangles. It blends with (Cs - Cd) * As + Cd.
    - Texture is 256x256, 8-bit.
    - Mean alpha is 0.0715, so the ground goes to x0.929 + 1.4.
- Far ground gets one draw at colour 116 (DetailReplacementColor) instead.
- Near patches have fog F about 254, so almost none. The far bank (bank_l) has F 241.

## Per-patch numbers (slot 43)

Values are R,G,B. Ratios are port over original.

| patch | original paint | scene buffer | original screen | scene/paint | screen - scene | port paint / original paint | port screen / original screen |
|---|---|---|---|---|---|---|---|
| near_l | 81,79,63 | 76,74,60 | 71,69,55 | 0.94 | -4.8 | 1.07,1.07,1.08 | 1.17,1.18,1.20 |
| near_r | 97,94,75 | 92,89,71 | 87,84,66 | 0.95 | -4.7 | 1.22,1.23,1.29 | 1.29,1.30,1.39 |
| mid_r | 85,82,64 | 80,77,60 | 75,72,55 | 0.94 | -4.8 | 1.07,1.06,1.11 | 1.22,1.22,1.30 |
| mid_l | 77,76,58 | 73,72,55 | 68,67,51 | 0.95 | -4.7 | 1.02,1.01,1.05 | 1.11,1.10,1.17 |
| bank_l | 151,147,121 | 141,137,114 | 136,132,109 | 0.93 | -5.0 | 1.01,1.03,1.05 | 1.11,1.12,1.15 |

- The predicted scene buffer is within 1.3 levels of the measured one on all five patches.
- Over the whole target, port paint / original paint is 1.037, 1.038, 1.041.
  - Best shift is 0,-1 texel.
- Original screen / paint is 0.88-0.90 near the rider.
  - Detail pass: 0.94-0.95.
  - 16-bit copy: 0.92-0.95. It is a fixed 5 levels, so the ratio is nearer 1 on bright ground (bank_l 0.96).
- Live pokes in the emulator agreed. The near ground follows TerrainColor. DetailReplacementColor 0 and a far-off fog end change nothing near.

## Why the task's check failed

- The check was: original screen / paint within 0.97-1.0 near, for the 16-bit loss.
- That premise was wrong. The ratio is 0.88-0.90, and the detail pass causes most of the gap.

## How it was done

- Scripts are in research/r87/. Read each script's docstring for what it does.
  - extract.py: unpacks the .p2s into a directory.
  - probe.rs: copy to crates/game-render/tests/zz_r87_probe.rs, then delete the copy.
  - split.py: per patch, screen against paint, and port paint against original paint.
  - gsdump.py: reads the .gs.zst GS dump.
  - buffers.py: compares buffers against the dump's triangles.
  - dump.py: takes the one-frame GS dump from copy 2. restore.py then puts copy 2's ini back.
- Source: PCSX2 copy 2, save slot 43. This is B113's pose, software renderer. Plus a one-frame GS dump of the same pose.
- Port screen: shot as <dir>/port.raw with:
  `openmx --track free09 --headless --frames 12 --shot-frame 5 --shot-pose 4309.890,215.024,3305.229,0.010,-18.47,85 --size 640x448 --overlay none`

## Rerun

- Run extract.py on the .p2s into a new directory.
- Run the probe test:
  `R87_DIR=<dir> cargo test --release -p game-render --test zz_r87_probe`
- Delete the copied probe file.
- Run split.py on <dir>, then gsdump.py on the .gs.zst.
- Run buffers.py <dir> <dump>.tris.json.

## What failed on the way

- Reading the target from page 240. R86 did this, and it slid the target 128 texels sideways. This is why R86 said only 384 columns hold it.
- Reading the terrain's S,T as if the scene were 640 wide.
- Reading the scene buffer 10 pages across. It is 8 pages.
- The GS dump needed ShowAdvancedSettings. The menu item was pressed over AT-SPI.

## Side effects

- PCSX2 copy 2 has save slots 47-51, from the pokes. The poke scripts are not kept (commit 4e183050b has them).
- It has one .gs.zst dump in its snaps.
- The copy is stopped. Its ini is back as it was.

## Follow-ups

- B117: draw the second detail pass. This is the fix.
- B114: compare with split.py, starting at near_r.
- K89: the 16-bit loss measured at 4.8 levels.

## Not verified

- The detail pass's tiling and distance limit.
- The detail texture was not matched to a file on the disc.
- Only one pose, and only free09.
- Mean alpha is for the full-size level only.
- The far bank (292 ft) is assumed to get the same pass as near.
- The two last draws on the paint target itself (page 238 to 246 and back) were not analysed.

Next: B117.
