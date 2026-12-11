# T67: where MX vs. ATV picks alpha reference 64 for plants

Result: the plant draw builds its alpha test word itself, every frame, for each plant. The `.psm`'s `alphaReferenceValue` = 120 is not used. The code is at 0x004730a0 in the game overlay.

## Answer

- The plant model draw computes its GS TEST word from the plant's distance fade, per plant, per frame.
- It does not use the `.psm`'s value.
- Function: 0x004730a0 in the game overlay (GAME_REL). Run `./kit fn 0x4730a0 -o atv`. The store is at 0x004735cc.
- Formula:
  - k = 128 - 4/3 * (f - 32), capped at 128. There is no lower cap in the code.
  - f is the plant's fade byte, read at instance +0x13.
  - TEST = ((int)(k * 0.5)) << 4 | 0x5800d.
- 0x5800d means:
  - ATE 1 (alpha test on).
  - ATST 6 (greater).
  - AFAIL 0 (KEEP: a failing texel writes nothing, so it is cut away).
  - DATE 0.
  - DATM 1.
  - ZTE 1.
  - ZTST 2 (greater or equal).
- So AREF = k/2. It is 64 for f <= 32. It falls in a line to 0 at f = 128.
- The same k sets the w of the colour quadword copied from the eco object's +0x1d40 (the ambient colour). w = k/128.
  - So the model's alpha and its alpha reference fade together.
  - The leaf shape stays the same while the plant turns see-through.
- Correction to T58: T58's README gives TEST without DATM. `plants.out.txt` shows DATM 1. The word is 0x5840d, not 0x5040d.

### The fade byte

- Computed per frame in 0x004702a0 (the eco update). Stored by `sb $18, 19($20)` at 0x00470fe8.
- f = (int)(128 / (far - near) * (sqrt(d2) - near)).
  - d2 is the squared distance, in the eco's integer units.
  - near = eco +0xa4 * scale.
  - far = eco +0xa0 * scale.
  - scale = eco +200.
  - Plants nearer than near get f = 0.
- Species whose record byte +0x40 is 4 take a fixed fade from the species float at +0x30 instead. This branch is not followed further.
- Lists:
  - f = 0: model list only.
  - f = 0x80: picture (billboard) list only.
  - f 1..0x60: model list and a faded-picture list.
  - f 0x61..0x7f: model list and the solid picture list.
- FUN 0x00471860 draws the model list through 0x004730a0.
- So the model fades out from f 32 to 128 as (128 - f)/96.
- The port's picture fades in as f/97. That is in crates/game-render/src/eco.rs (fade_alpha), set by eye. The two are near complements.

## How it was found

- `alphaReferenceValue` is read by:
  - the material builder 0x00168070. It packs the value into TEST at << 4 and forces ZTE on.
  - the defaults reader 0x0016c8d0. It reads [DefaultShaderParams] from AppStart\DfltMT.psm.
- The disc's PS2 DfltMT.psm sets alphaReferenceValue = 0 and alphaTestOnOff = 1.
- The disc's nat03eco.psm (inside MXVSATV.PSR) says 120. The mod's copy says the same.
- Glamis state RAM: `SLUS-21104 (95BB1901).08.p2s.backup`, unpacked with `./kit state ram`.
  - It holds TEST writes with AREF 0, 1, 80, and one with 120 (at 0x1b05cb0, a material with ATST 5, AFAIL 1).
  - It has none with 64, and none in VU1 memory or the scratchpad.
  - So 64 is built at draw time.
- No immediate 0x40d, 0x5040d or 0x5840d in the code.
- Searching the overlay disassembly (`./kit dis 0x45c580 0x540000 --program atv`) for `ori ..., 0x800d` found the store in 0x004730a0.

## Check against T58's dump

- Every plant vertex in T58's dump has alpha 128 (w = 1.0).
- Every plant draw has AREF 64.
- That fits k = 128 (f <= 32) for all bushes in that frame.

## Port state

- B153 set a fixed `MXVATV_PLANT_REFERENCE = 64` in crates/game-render/src/eco.rs.
- Its doc comment still says "Where SLUS-21104 sets the 64 is not traced".
- In Lod::Original the port draws the model at full alpha and AREF 64 all the way to far.

## Files

- `phdr.py`: prints an ELF's program headers and maps file offsets to addresses.
- `strings.py`: prints the printable strings near a file offset in an ELF, with addresses.
- `funcof.py`: maps addresses on stdin to their function in atv.funcs.tsv.
- `find_word.py`: finds a 32-bit little-endian word at any 4-byte step in files.
- `qwords.py`: prints quadwords of a RAM image as two 64-bit halves.
- `tests_in_ram.py`: lists every GS TEST write in an EE RAM image, with a tally and the addresses for chosen AREF values.

## Follow-ups

- B158 (low): MX vs. ATV plant models fade out as the original's. It scales the model's alpha and alpha reference by k from fade byte 32 to 128. It also fixes eco.rs's comment that the 64 is not traced.

## Not verified

- The fade part (AREF below 64, w below 1) is read from code only.
  - No GS dump of plants in the fade band (f > 32) was taken. T58's frame had none.
  - A second dump at a pose with distant bushes would check it.
- The species +0x40 == 4 branch was not followed.
- The exact integer units of d2 were not followed.
- Whether MX Unleashed (the other game) does the same. Only SLUS-21104 was read.
- Negative k (f > 128) cannot happen through the paths read, since f is at most 128. This was not proved for the type-4 branch.
