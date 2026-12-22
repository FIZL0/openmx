# T80: why PCSX2's hardware renderer draws part of the sun flare on Las Vegas (sx13)

Proved. The hardware renderer gets the flare's occlusion (visibility) wrong, not the sky. The game measures sun visibility on the GS. PCSX2's software renderer runs that step as five draws. The hardware renderer merges them into one, so four of the five read stale alpha. The flare then comes out at about 0.54 of its full strength. That matches the measured hardware share of about 0.5. No port change. Software PCSX2 stays the reference, and the port's full-strength flare is right.

## Short version

- The game marks the sun in the frame's alpha, then shrinks that mark with five halving draws.
- The last texel's alpha becomes the flare's visibility.
- Software draws all five in order. Hardware merges them into one draw.
- So on hardware the last texel keeps the frame's old alpha, 128 (1.0), not the measured 237 (about 1.85).
- 128 / 237 = 0.54. Measured hardware share: 0.48 to 0.58 across rings.
- Flare off, hardware and software agree within about 1 level. The whole gap is the flare.

## What I did

- Copy 9 (MX vs. ATV Unleashed, PCSX2 v2.9.192), Las Vegas.
- Same state route as T62: slot 5, 48 Downs, Cross twice. Saved to slot 8.
- Same camera poses as T62 (sun-mid, sun-high), viewport 0x1104630, 640x480.
- Flare off: wrote 1 to RAM 0x5423a8 with `pine write 0x5423a8 1 --as u32`. 0 turns it back on.
  - That global is read only by the flare update (FUN_004f3770) and the flare draw (FUN_004f3a70).
- Shots on hardware and software, flare on and off. Renderer switched live with "Toggle Software Rendering" over AT-SPI.
- One GS dump (Tools > Save Single Frame GS Dump), taken on hardware with the camera on sun-mid.
- Replayed the dump with `pcsx2-qt -nogui` under a private config (`tmp/t80/cfg`), once on software and once on hardware.
  - Dump options: DumpGSData, SaveInfo, SaveRT, SaveTexture, SaveAlpha, SaveDrawStart 446, SaveDrawCount 17.
- Game side matches: atv.c FUN_001dbeb0 (z-sample box setup) and FUN_001dc0c0 (flare filter draw). No read-back from the EE.

## Numbers: ring median luminance

Rings are radius in px from the sun at 316,182. Values are upper half, in levels out of 255.

sun-mid:

| renderer, flare | 0 | 32 | 48 | 64 | 80 | 100 | 130 | 160 |
|---|---|---|---|---|---|---|---|---|
| software, on | 255 | 255 | 237.3 | 226.5 | 218.2 | 203.6 | 186.3 | 184.7 |
| software, off | 195.8 | 197.1 | 202.4 | 207.6 | 204.2 | 194.2 | 181.6 | 179.9 |
| hardware, on | 250.8 | 236.1 | 222.6 | 217.4 | 212.5 | 199.5 | 184.1 | 182.7 |
| hardware, off | 196.7 | 197.1 | 203.2 | 207.9 | 204.6 | 194.7 | 182.4 | 180.8 |

sun-high:

| renderer, flare | 0 | 32 | 48 | 64 | 80 | 100 | 130 | 160 |
|---|---|---|---|---|---|---|---|---|
| software, on | 255 | 230.0 | 221.5 | 206.5 | 199.2 | 188.3 | 180.6 | 172.1 |
| software, off | 198.1 | 205.4 | 205.6 | 194.0 | 191.1 | 185.0 | 174.6 | 172.1 |
| hardware, on | 242.3 | 218.3 | 214.6 | 200.9 | 195.9 | 187.2 | 178.5 | 173.1 |
| hardware, off | 198.4 | 206.2 | 205.6 | 194.9 | 191.7 | 185.3 | 175.5 | 173.1 |

Hardware share = (hw on − hw off) / (sw on − sw off):

| pose | r32 | r48 | r64 | r80 | r100 |
|---|---|---|---|---|---|
| sun-mid | – | 0.56 | 0.50 | 0.56 | 0.51 |
| sun-high | 0.49 | 0.57 | 0.48 | 0.52 | 0.58 |

- Flare off, hardware and software agree within about 1 level. So there is no sky or glow difference.
- Software with flare on matches T62's software shots.
- Hardware with flare on is close to T62's hardware shot (within about 6 levels near the sun).
- Sun-mid r32 is left out of the share table: software is clipped at 255 there, so the share reads too high (0.67).

Picture: `sx13-sun-mid-sw_hw-on_off.jpg`.
- Top row: flare on. Software left, hardware right. Hardware's rays are fainter.
- Bottom row: flare off. Both look the same.

## Draw list

Software replay draw numbers. Main frame at FBP 0x1180, 640 wide. Z buffer 0x2300 (Z24).

| draw | what it does |
|---|---|
| 447 | clear flare buffer 0x3480 |
| 448 | flare shape (8244 verts) into 0x3480 |
| 449–451 | blur passes, 0x3480 ↔ 0x3580 |
| 452 | shadow fan |
| 453 | sprite into 0x3480 from 0x3aa2 |
| 454 | two sprites on the main frame over the sun box (307..333 × 153.5..179.5, 26×26). Z test GEQUAL. Blend (0−0)*Af+Cd, so colour is unchanged and only alpha is written. First sprite A=0 at far Z, second A=255 at Z=480. Frame alpha becomes 255 where the sun is not hidden. |
| 455–459 | five bilinear halving sprites, frame 0x1180 onto itself: sun box → 32×32 → 16 → 8 → 4 → 2 → texel (1,111). Software flushes each as its own draw ("AUTOFLUSH OVERLAP DETECTED"). |
| 460 | sprite into 0x3480, FBMSK 0xffffff (alpha only), from texel (1,111). The flare texture's alpha becomes the visibility. |
| 461 | the flare sprite on the main frame. Texture 0x3480, blend (Cs−0)*As+Cd, vertex alpha 30 (FlareAlpha), 70..570 × −83.5..416.5. |

Hardware replay:
- Draws 455–459 become ONE draw (hardware draw 455, 10 vertices, flush reason "CONTEXT CHANGE").
- Hardware 456 = software 460.
- Hardware 457 = software 461.

## Alpha at each step

GS alpha: 128 = 1.0. Mean over each square.

| step | sun box | pass 1 (32) | pass 2 (16) | pass 3 (8) | pass 4 (4) | pass 5 (2) | texel (1,111) | flare texture |
|---|---|---|---|---|---|---|---|---|
| software after 454 | 255 | 123.3 | 128 | 128 | 128 | 128 | 128 | – |
| software after 459 | – | 201.1* | 221.3 | 231.4 | 236.4 | 237.5 | 255 | – |
| software 460 | – | – | – | – | – | – | – | 237 everywhere |
| hardware after 454 | 255 | 123.4 | 128 | 128 | 128 | 128 | 128 | – |
| hardware after merged 455 | 255 | 237.8 | 123.3 | 128 | 128 | 128 | 128 | – |
| hardware 456 (= sw 460) | – | – | – | – | – | – | – | 128 everywhere |

\* Pass 1's square mean after later passes overlap it. Right after software 455 it is 237.7, the same as hardware's 237.8.

What it shows:
- The first halving is right on both renderers.
- On hardware, pass 2 reads only the old pass-1 square (123.3).
- Passes 3 to 5 never change anything.
- So the texel keeps the frame's old 128. Software gets 237.

## Scripts

Files are in this folder.

- `menus.py`: lists PCSX2 menu paths over AT-SPI, so a press can be scripted.
  - Usage: `python3 menus.py PID [substring]`
  - Start the copy with `QT_LINUX_ACCESSIBILITY_ALWAYS_ON=1 QT_ACCESSIBILITY=1`.
  - It imports `atspi_lib` from the C6 folder in the main checkout (`research/journal/2026-10-20-c6-c6-recording2-capture/playback`), so it runs without `-I` and leaves a `__pycache__` there.
- `drawlist.py`: one line per GS draw from a dump's context and vertex files.
  - Usage: `python3 -I drawlist.py DUMPDIR [FIRST LAST] [--verts]`
- `alpha.py`: alpha at the sun box, each halving square, and the texel, from the dump's alpha pictures. Needs ImageMagick (`magick`).
  - Usage: `python3 -I alpha.py PICTURE...`

## Not verified

- San Diego and Glamis corner alpha. I expect 0 there (no flare), but did not check. Copy 9 was taken by another task (R102) partway, so I stopped using it.
- Why hardware merges the five draws. Not traced in PCSX2's source. Seen only in the dump's flush reasons and output.
- Only Las Vegas, one frame, two poses.
- The port was not re-shot. T62's port no-flare values (194 and 198) agree with the flare-off values here.
- Software texel (1,111) reads 255, but the flare texture reads 237. 237 is the mean of pass 5's 2×2 square (237.5), so draw 460 likely samples bilinear at the square's centre. Not traced further. On hardware all four pixels are 128, so the 0.54 holds either way.

## Left behind

- Copy 9 save slot 8 now holds a Las Vegas state. It was overwritten as scratch.
- Copy 9's ini was not edited. Renderer is still -1.
- My copy 9 instance exited on its own.
- At about 20:26 my slot-5 load, a 47 Downs run and a screenshot went to R102's new copy 9 by mistake. R102 was told.
- Scratch dumps are in `tmp/t80` (gitignored). Shots are in `openmx-mods` under `out/accuracy/sx13-t80-*`.
