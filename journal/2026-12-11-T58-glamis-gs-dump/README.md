# T58: a GS dump of the original's Glamis (nat03) plants

Result: GS dump taken. The causes behind R93 and R94 were already fixed or filed. The dump confirms one claim and corrects two.

## Answer

- R93 (plant light): fixed by B149 and B149a. The dump confirms the main claim: plant colour is the ambient colour, with no sun colour.
- R94 (speckle, texture size): B150 landed the full-size texture.
- R97 (alpha test): the dump corrects it. The plant draw's alpha test is ON, not off. B153 is the follow-up.
- New: the port clamps plant vertex colour at 1.0. The original does not. Filed: B155 (plant light clamp)

## Task

- Run the check T54 skipped: a GS dump of the original's plants at Glamis.
- It tells the causes of plant brightness and speckle, which R93 and R94 were opened for.

## How

- One-frame GS dump of MX vs. ATV Unleashed in your own PCSX2 copy 2 (`KIT_PCSX2=2`).
- The state is copy 9's Glamis state, `SLUS-21104 (95BB1901).08.p2s.backup`, in `~/repos/ps2-decomp-kit-slots/pcsx2/s9/PCSX2/savestates/`.
- The current `.08.p2s` there was re-saved on 12-11 at 06:43. It is now a stadium (supercross) track, not Glamis. Its first dump was a stadium. `which.py` counted track names in RAM and did not tell them apart, since both counted nat03 most.
- Command, run from the worktree: `KIT_PCSX2=2 ./kit pcsx2 with -- python3 journal/2026-12-11-T58-glamis-gs-dump/dump.py "<state>" <out dir>`
- `dump.py` is based on `research/r89/dump.py`. It presses "Save Single Frame GS Dump" and "Screenshot" over AT-SPI. It puts the ini and slot 8 back afterwards.
- The dump is kept at `~/repos/openmx/context/mxvatv-ps2/t58/glamis-bushes.gs.zst` (6.8 MB). It is in the shared context, not in git.
- `dump-frame.png` is the frame: a rider on a hill, bushes behind, the Bell billboard.

## Files

- `dump.py`: takes the one-frame GS dump (see How).
- `which.py`: counts track names in each slot-8 state's RAM. It did not tell the Glamis state from the stadium.
- `plants.py`: reads a dump and prints how the plants are drawn. Run it as `python3 -I journal/2026-12-11-T58-glamis-gs-dump/plants.py <dump>`.
- `plants.out.txt`: the output of `plants.py` on this dump.
- `dump-frame.png`: the frame (see How).

## Reader

- `plants.py` finds plant draws by their palette. The upload of 1024 bytes equal to `Nat03eco.pst`'s bytes from offset 8 is the palette.
- The index data is not found byte for byte in the `.pst`. It is uploaded in another layout, so the palette is the key.
- Texture pages are reused through the frame. Each draw is matched to the last upload into its base.

## Findings

The plant draw: TBP 0x3aa2, PSMT8 512x256, nat03eco palette, 2109 vertices, screen box 93,106 to 604,235 (the bushes).

- a) Mip levels. TEX1 MXL 0 (MMAG linear, MMIN 4, LCM 0, K -6.25). MIPTBP1 0. The original reads level 0 only, bilinear. This confirms B150's claim, which came from the `.psm` having no mip words.
- b) Alpha test. TEST is ATE 1, ATST 6 (greater), AREF 64, AFAIL 0 (keep: a failing texel draws nothing), ZTE 1, ZTST 2 (greater or equal). ALPHA 0x44 with ABE 1 (normal blend). ZMSK 0, so it writes depth.
  - This contradicts R97. R97 read the default material as test OFF and filed B153 to turn it off.
  - The original tests alpha against 64 of 128, which is half.
  - The port reads the `.psm`'s `alphaReferenceValue` 120. Its cutoff is 242 of 255 (`crates/game-render/src/world.rs`, `Surface::of`: greater gives 2r+2).
  - AREF 64 on that scale is a cutoff of 130. So the port drops leaf texels with GS alpha 65 to 120 that the original draws. That is the main part of the speckle.
  - Port shot to check it: `hill-bushes-ref120-ref64-3x.jpg`. Left: the original (software renderer, `~/repos/openmx-mods/out/accuracy/nat03-r92-sw/centre-e.original.png`). Middle: the port as it is (reference 120). Right: the port with a scratch `nat03eco.psm` set to `alphaReferenceValue = 64`. Same 3x crop as R97 (200x130+260+180).
  - Right: the bushes are filled olive blobs like the original's. Middle: holed, stippled leaves. A little stipple stays at the outer edge on the right.
  - Recipe: copy `~/repos/openmx-mods/out/mods/tracks/mxvatv_nat03` into `target/t58/m64/tracks/`, change the line, then `./kit display target/release/openmx --mods target/t58/m64 --track mxvatv_nat03 --headless --no-sound --frames 2 --size 640x480 --overlay none --graphics original --renderer gpu --foliage original --shot out.png --shot-pose 2880,459.7345,2880,-90,-8,85`.
  - Where the 64 comes from, and not the `.psm`'s 120, is not traced in the ELF.
- c) Plant vertex light. Vertex colour runs 0 to 128, where 128 is 1.0.
  - Minimum is 68,70,85. That is Nat03 ambient 137,141,170 times 0.5, so ambient at the 1.0 scale.
  - Maximum is 137,141,171. That is 2 times that: ambient plus ambient times lambert 1.
  - Median is 68,70,85. 1218 of 2109 vertices sit at ambient only.
  - 95th percentile is 122,126,153.
  - Every colour is a multiple of the ambient colour. This confirms R93's main claim: no sun colour, and diffuse equals the ambient colour.
  - Blue reaches 171, which is above 128. So there is no clamp at 128 (1.0). R93 read it as `min(128, ...)`, and that is wrong.
  - The port's `plant_light` (B149) clamps each colour at 1.0. So sun-facing plant parts are dimmer and less blue in the port. At lambert 1 the port gives 1,1,1 and the original gives 1.07, 1.10, 1.34.
  - This may be the remaining .005 to .02 red-share gap that B149a left.
  - GS modulate (TFX 0) takes vertex colours up to 2 times, so the original's unclamped value reaches the screen.

## Follow-ups

- B153 plan note: the test is on at AREF 64, not off.
- T64 plan note: this dump answers T64's check.
- The plant light clamp: filed as B155.

## Not verified

- One frame and one pose only: the hill, not centre-e.
- The code that picks AREF 64 is not found.
- Whether every plant species and pose uses the same TEST. One plant draw setting (nat03eco's palette) drew in this frame. The other draws on page 0x3aa2 with AREF 0 have another palette and sit in the rider's box (289,196 to 354,286), so they are the rider and bike, not plants.
- That the `.backup` state is Glamis rests on `dump-frame.png` (Glamis' hill and Bell billboard) and the nat03eco palette upload.
- Cutoff 130 was shot only through a scratch `.psm`, not a code fix, and against R97's "test off" picture by eye only (both look filled). No shot with the light clamp lifted. T58 changes only `journal/**`.
- The stipple left at the outer leaf edge with reference 64 is not traced (plant fade dither or filtering are leads).
- Whether the original clamps vertex colour at 255. The maximum seen is 171.
