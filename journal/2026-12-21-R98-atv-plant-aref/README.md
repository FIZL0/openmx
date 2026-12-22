# R98: where MX vs. ATV sets the plant draw's alpha reference 64

## Result

PARTIAL. The ELF address that writes AREF 64 was not found.

- The dump shows what it is not, and where in the frame it happens.
- B153's hard-coded 64 (`eco::MXVATV_PLANT_REFERENCE` in `crates/game-render/src/eco.rs`) is still unexplained by code.
- Its doc comment "Where SLUS-21104 sets the 64 is not traced" is still true.

## What was done

- Read T58's Glamis dump: `context/mxvatv-ps2/t58/glamis-bushes.gs.zst`.
- Ran T58's `plants.py` variants over it.
- Disassembled `context/mxvatv-ps2/atv_game.elf` to find the writer.

## What failed

- No ELF address found that writes the 64.
- No constant for 0x40d, 0x840d, 0x5040d or 0x400 exists in the ELF.
- The value is built by shifts at run time, or copied from data.
- No run-time watch was done.

## Findings

GS TEST layout: ATE bit 0, ATST bits 1-3, AREF bits 4-11, AFAIL bits 12-13, DATE bit 14, DATM bit 15, ZTE bit 16, ZTST bits 17-18.

Values seen:

- `0x5840d` = ATE 1, ATST 6 (greater), AREF 64, DATM 1, ZTE 1, ZTST 2.
- `0x5878d` = AREF 120.
- `0x5810d` = AREF 16.
- `0x5801d` = AREF 1.
- `0x5800d` = ATE 1, AREF 0.
- `0x5800c` = ATE 0.

Frame order in the dump:

- Every TEST write comes through path 3 (EE DMA). None come from VU1.
- Per frame, in order: `0x5801d`, `0x5810d`, `0x5878d`, then `0x5840d` once per plant batch (19 times), then `0x5800d` and the rest.
- The 120 write is the shader pass packet from the `.psm`, written once per frame.
- The dump holds two frames: 38 writes of `0x5840d` and 2 of `0x5878d`.
- No vertices are drawn with AREF 120.

Register order before the plant draw:

- Uploads, TEXFLUSH, TEXA, PRMODECONT, PRMODE, ALPHA_1, CLAMP.
- TEST `0x5878d` (the pass packet, `.psm` alphaReferenceValue 120 passed through unchanged).
- ZBUF, FBA, TEX0, TEX1, MIPTBP1 and MIPTBP2.
- TEST `0x5840d` once per plant batch.
- So the 64 is a second TEST written after the shader pass packet. It is not the `.psm` 120, and not the default descriptor's value.

Draws by TEST value in the dump:

- ATE 0 (`0x5800c`): terrain and small ABE 1 particle quads.
- ATE 1, AREF 0 (`0x5800d`): poles, billboards, rider, bike.
- `0x5950b` (ATE 1, ATST 5, AREF 80, AFAIL 1): 46 vertices.
- AREF 1: 845 vertices (shadow receiver, TBP `0x3480`).
- AREF 16: 1062 vertices (`Nat03BB.psm` says 16).
- AREF 64: 2109 vertices (plants, TBP `0x3aa2`).

ELF facts (vaddr = 0x100000 + file offset - 0x100):

- Default descriptor filled at `0x16c7f0`: +0xb4 ATE=0, +0xb8 ATST=6, +0xbc AREF=0x78, +0xc0 AFAIL=0, +0xc8 DATM=1, +0xcc ZTST=2.
- `.psm` reader at `0x16c8d0`. Its visitor at `0x144cb0` passes alphaReferenceValue unchanged.
- Pass packet builder at `0x168a50`, called from `0x167988` in the shader loader `0x167720`. It packs TEST_1 at +0x80 and TEST_2 at +0xd0 of a 0x190-byte packet.
- Sibling builder `0x168070` is chosen by bit 0 of byte 0x36 in the shader object.
- Generic "add GS register to packet" function: `0x17aae0` (ctx, reg, value).
- Its reg-0x47 callers (`0x17b9a4` through `0x17ed6c`) mostly pass the constant 0x7000d. None of those checked passed 0x5840d.
- Other TEST-register code looked at, none matching: `0x1b4abc`, `0x15db10`, `0x15dd00`, `0x1db450`, `0x163a74`, `0x16fcb0`, `0x24d8a0`, `0x24deb4`.
- Descriptors live on the loader's stack, so a RAM scan finds none.

Saved state (Glamis `.p2s` eeMemory):

- Holds pass packets with TEST at +0x80 of values 0x5800d (102 of them), 0x5801d, 0x5800c and 0x5950b.
- None with 0x5840d, 0x5878d or 0x5810d.
- So those values are written after the load, during the frame.

## Follow-up

Filed separately by the caller. Not run here.

- Trace in the interpreter, or a PCSX2 watch on the TEST_1 store for the plant batch, to find the writing pc.
- Make a new GS dump with BellStretch in view. This also answers the question below.

Open question for the other ATV materials:

- `nat03eco.psm` and `BellStretch.psm` (in `~/repos/openmx-mods/out/mods/tracks/mxvatv_nat03/Tex/`) both have alphaBlendingOnOff=1, alphaReferenceValue=120, and no alphaTestOnOff.
- R97 says ATE 0 for materials with no alphaTestOnOff. Not checked here.
- No BellStretch draw was found in T58's Glamis frame, so there is no TEST row for it. The prop may be out of view.
- The only evidence: the frame writes the 120 pass packet but nothing draws with it. The plants (`nat03eco`) are overridden to 64.

## Cautions

- The dump's 0x5878d has ATE 1, while R97's default descriptor has ATE 0. If that 0x5878d packet is a no-alphaTestOnOff material, it already weighs against R97's ATE 0. It is not proven that it is one.
- The saved state has no 0x5878d, 0x5810d or 0x5840d, though the loader builds pass packets at load. So the 120 packet may be built at load into a buffer the RAM scan did not match, or per frame. Not resolved.
- The ELF search for 0x40d, 0x840d, 0x5040d and 0x400 immediates was by grep on single instructions. The full value 0x5840d was not searched ELF-wide, so "no constant" is weak.

## Not verified

- The ELF address and formula of the 64 (not found).
- Whether 64 is a constant, `min(ref, 64)`, or scaled from 120. Only one reference value, 120, was seen mapped to 64. Values 16 and 1 mapped to themselves.
- The TEST row of a `BellStretch.psm` draw. (Since read by T77: `0x5878d`, ATE 1, greater, AREF 120; see `journal/2026-12-22-T77-bellstretch-test-row/`.)
- Whether other ref-120 materials with no alphaTestOnOff draw with ATE 0.
- All findings come from one Glamis frame pair and static disassembly. No run-time watch was done.
