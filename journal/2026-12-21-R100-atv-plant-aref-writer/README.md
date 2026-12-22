# R100: the pc that writes TEST_1 0x5840d (AREF 64) for Glamis plants

## Result

PARTIAL. The writing pc is known. The BellStretch TEST row is not.

## The writing pc

- The store is `sd $4, 160($7)` at **pc 0x004735cc**, inside the plant model draw 0x004730a0 (game overlay GAME_REL).
- T67 (journal/2026-12-11-T67-plant-alpha-ref) found this on 12-11. R98 missed it, so no run-time watch was needed.
- Re-checked here with `./kit dis 0x473560 0x4735e0 --program atv`:
  - 0x00473588/0x00473590: `lui $2,5` and `ori $4,$2,0x800d` give $4 = 0x5800d.
  - 0x004735ac..0x004735c4: `k*0.5` (k in $f1 after `mul.s` by 0.5, 0x3f000000), `cvt.w.s`, `<< 4`.
  - 0x004735c8: `or $4,$11,$4`, so TEST = ((int)(k*0.5) << 4) | 0x5800d.
  - 0x004735cc: `sd $4,160($7)` stores it into the packet.
- k = 128 - 4/3*(f-32), capped at 128 (f = fade byte at plant instance +0x13). For f <= 32, k = 128, so AREF = 64 and TEST = 0x5840d. That is the value in T58's dump.
- So 64 is not a constant and not the `.psm`'s 120. It is the top of a per-plant fade (AREF = k/2, falling to 0 at f = 128). R98's "no constant for 0x5840d in the ELF" fits this: the value is built from 0x800d plus a shifted field.
- R98's question "constant, min(ref,64) or scaled from 120" is answered: none of them; it ignores the `.psm` value.

## BellStretch.psm TEST row

Not obtained.

- BellStretch is an ordinary prop material (generic path, builder 0x168070), not the plant draw 0x4730a0, so the formula above does not apply to it.
- T58's Glamis dump has no BellStretch draw.
- A new GS dump needs a running PCSX2 on a display with the camera placed at the prop. I did not start one in this run (no way chosen to place the camera at the prop; the dump is a manual capture).
- Static only: the default descriptor (0x16c7f0) has ATE 0, which agrees with R97 for a material with no alphaTestOnOff. The 0x5878d (ATE 1, AREF 120) pass packet in the dump is still unexplained and draws nothing.

## Not verified

- The TEST row of a BellStretch draw (needs a new GS dump with the prop in view).
- Whether the 0x5878d pass packet is a no-alphaTestOnOff material.
- No run-time write watch was run; the pc rests on static disassembly plus T67's formula matching the dump's 0x5840d.
