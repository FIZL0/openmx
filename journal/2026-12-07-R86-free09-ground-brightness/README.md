# R86: free09's ground is too bright in the port

Result: partly found. The gap was located, not fully explained: the larger share appears between the original's paint target and its screen, a smaller share is in the port's paint. Neither cause is proven. B107's 10-25% was hardware renderer; this table (software renderer) has 1.12 to 1.44 at the near patches.

## Answer

- Main part: the original darkens the ground again when it draws the terrain from its paint target.
  - Original: its own screen is 0.83-0.86 of its own paint at the four near patches, and 0.90 over all ground above the HUD.
  - Port: it draws its paint to the screen unchanged, 0.98-1.03.
- Smaller part: the port's paint is about 6.5% brighter than the original's paint target.
  - Port/original r,g,b: 1.062, 1.065, 1.073 over the whole target.

## Terms

- "paint target": the off-screen 512x832 picture the original paints the ground into. Only 384 columns hold it.
- The original draws the terrain from the paint target with terrainusescreenspace.psm.

## Patches

- Boxes are B107's, on a save state.
- The save state's camera: eye 4309.642,214.966,3310.102, yaw -0.401, pitch -18.133, fov 85. That is 3 ft forward of B107's pose.
- Original: PCSX2's software renderer. B107 used the hardware renderer. Its original values were:
  - near_l 73,71,57
  - near_r 94,91,72
  - mid_r 78,76,58
  - mid_l 72,70,53
- Port: shot at the same pose, 640x448, with --overlay none.

| patch | ground ft | screen original | screen port | port/orig screen | paint original | paint port | port/orig paint | screen/paint original | screen/paint port |
|---|---|---|---|---|---|---|---|---|---|
| near_l | 17 | 66,65,50 | 82,79,63 | 1.23,1.23,1.26 | 80,77,61 | 81,78,62 | 1.01,1.01,1.02 | 0.83,0.84,0.82 | 1.01,1.01,1.01 |
| near_r | 15 | 80,78,60 | 115,112,91 | 1.44,1.43,1.51 | 96,93,73 | 118,114,93 | 1.23,1.23,1.28 | 0.84,0.84,0.83 | 0.98,0.98,0.98 |
| mid_r | 29 | 79,76,56 | 88,86,68 | 1.12,1.13,1.22 | 91,88,66 | 86,84,66 | 0.95,0.95,1.00 | 0.86,0.86,0.85 | 1.03,1.02,1.03 |
| mid_l | 24 | 68,66,51 | 83,81,63 | 1.23,1.22,1.24 | 81,80,60 | 82,79,62 | 1.00,0.99,1.03 | 0.83,0.83,0.85 | 1.02,1.02,1.02 |
| bank_l | 292 | 134,130,106 | 154,152,129 | 1.15,1.17,1.21 | off the paint target | 156,154,130 | - | - | - |

- near_l and mid_l: all of the gap is the final draw.
- near_r: the final draw, plus a local paint difference (port 1.23 there).
- mid_r: the port has less paint than the original, so its gap is smaller.
- bank_l: not split.

## Ruled out

- Light-map strength. Port factor R/128 mean 1.069. Original Cd*As mean 1.066, over the 16 free09_shadow tiles. Tile R is about equal to A.
- Detail pass maths: identical.
- sRGB or gamma: none anywhere. All textures are Unorm.

## Paint gap

- Part of it: the PS2 GS rounds down after each modulate and blend (8 splat passes). The port keeps floats.
- Emulating the rounding moves the ratio from 1.062, 1.065, 1.073 to 1.050, 1.052, 1.058.
- So about 1.3 of the 6.5 points come from rounding. The rest is not found.

## Final-draw candidates (NOT proven)

- The VU1 program Vu1TerrainRendererUseScreenSpace takes:
  - TerrainColor 128.
  - DetailReplacementColor 116. 116/128 = 0.906.
  - GroundFogParameters 1000, 40, 0.02, 255.
- The port models neither of the last two.
- The original's frame is 16-bit dithered, which cuts low bits.
- The renderer may be part of it. B107's hardware-renderer original at near_l was 73,71,57; this software-renderer one is 66,65,50 (about 0.90, close to the factor). Pose differs by 3 ft, so this is not separated.

## How it was done (reproducible)

- Start PCSX2 copy 1 with env KIT_PCSX2=1, and QT_LINUX_ACCESSIBILITY_ALWAYS_ON=1 and QT_ACCESSIBILITY=1.
- Boot free09 as a free ride with research/journal/2026-10-28-s133-hierarchy-toy-parts/boot.py.
- Press the menu item Tools/Toggle Software Rendering over AT-SPI.
- Save a state. States land in /home/rycs/runs/openmx/pcsx2/s1/PCSX2/savestates/.
- The hardware renderer does not keep render targets in the state.
- A .p2s is a zip. Take GS.bin, eeMemory.bin and Screenshot.png from it.
- Resize the screenshot to 640x448 raw rgb as original.raw. The port shot is port.raw.
- Scripts in research/b107/:
  - vram.py: `vram.py GS.bin target.raw 240 8 832` dumps the paint target. The top 64 rows are overwritten by textures.
  - camera.py: prints the cameras.
  - probe.rs: copy into crates/game-render/tests/ to run, then remove. It writes the port's paint from above, and the ground under each screen pixel.
  - fit.py: maps the paint target to the ground. It fits on the road dashes, then refines on the whole target.
  - screen.py: makes the patch table.
- The matrices and dash positions in the scripts belong to that one save state.
- Read the docstrings of those scripts for exact usage.

## Side effects

- PCSX2 copy 1: save-state slot 5 was overwritten, and slot 40 was written.
- The copy is stopped.

## What failed

- Reading targets from a hardware-renderer state: empty.
- Using the paint camera's own matrix to map the target: it did not line up. Best correlation 0.42. Replaced by the road fit.
- A first port shot at the live camera pose instead of the state's pose: numbers discarded.

## Not verified

- The cause of the final-draw factor. The VU1 program was not read.
- The screen-to-paint-target alignment near the rider. Per-pixel correlation is poor (-0.44 to 0.47), because the ground there is smooth. Paint target to ground correlates 0.52-0.94 per band.
- Earlier, rougher fits gave screen/paint from 0.69 to 0.99 per patch. Read the per-patch split as about +-0.1.
- The original's hardware renderer at this pose.
- bank_l's split.

Next: B113
