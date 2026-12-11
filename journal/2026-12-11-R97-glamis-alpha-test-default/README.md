# R97: what the original does with a Glamis leaf texel that fails the alpha test

Result: fixed (found). The original's alpha test is OFF for `nat03eco.psm`, so no texel ever fails. The port turns it ON, and that is the leaf-edge speckle. Follow-up: B153.

## Answer

- `nat03eco.psm` names `alphaBlendingOnOff = 1` and `alphaReferenceValue = 120`, and no `alphaTestOnOff`.
- MX vs. ATV's default material for a missing `alphaTestOnOff` is test OFF. Its fail mode is KEEP (0) and never comes into play.
- The port took MX Unleashed's default (test ON, greater than, reference 0, from V54/V60). With the reference 120 it makes cutoff 242, and every leaf texel under it is dropped. That is the speckle, in both foliage modes, with or without the plant fade dither.
- So the fail mode was not the lead. The test itself does not run.

## Where it is (MX vs. ATV Unleashed PS2 ELF, `context/mxvatv-ps2/atv_game.elf`)

- Default material descriptor, filled at `0x16c7f0` (called from `0x124e30` and `0x124e5c`, which allocate two 0xe8-byte descriptors):
  - `+0xb4` = 0 (ATE, test off)
  - `+0xb8` = 6 (ATST, greater)
  - `+0xbc` = 0x78 = 120 (AREF)
  - `+0xc0` = 0 (AFAIL, keep)
  - `+0xc8` = 1 (DATM), `+0xcc` = 2 (ZTST, greater or equal)
- The `.psm` reader at `0x16c8d0` reads each key straight into those fields (visitor `0x144cb0(ctx, key, &field)`), so a missing key leaves the default. The bare keys `alphaTestOnOff` (`0x168774`, `0x16cc54`) land in `+0xb4`, `alphaReferenceValue` in `+0xbc`, `processingMethodWhenFailedInAlphaTest` in `+0xc0`. The `_1` forms (two-texture passes) are read the same way.
- The TEST packers (`0x1697xx`, GS register 0x47, `TEST_1`) pack `+0xb4..+0xcc` as ATE, ATST<<1, AREF<<4, AFAIL<<12, DATE<<14, DATM<<15, ZTE=1, ZTST<<17. That confirms which field is which.
- MX Unleashed's default (V60 journal): ATE 1, ATST 6, AREF 0, AFAIL 0. The two builds differ in ATE, which is why V54's "test on" default was right for MX Unleashed and is wrong here.
- What `processingMethodWhenFailedInAlphaTest` means (1 and 3 keep colour) is the port's existing reading, and it agrees with AFAIL being a raw GS field (1 FB_ONLY, 3 RGB_ONLY). No ATV material needed it here.

## Proof by a port shot

- `hill-bushes-3x.jpg`: centre-e (pose 2880, 459.7345, 2880, -90, -8, 85; 640x480; GPU; `--graphics original --foliage original`), crop x 260-460, y 180-310 at 3x. Left: the original (T42's shot). Middle: the port as it is. Right: the port with a scratch copy of `nat03eco.psm` that adds `alphaTestOnOff = 0`.
- Middle: hard, holed leaf edges. Right: filled, soft olive blobs like the original's. Only the `.psm` changed; no code.
- Recipe: copy `~/repos/openmx-mods/out/mods/tracks/mxvatv_nat03` into a scratch mods folder, add the line, run `target/release/openmx --mods <folder> --track mxvatv_nat03 --headless --no-sound --frames 2 --size 640x480 --overlay none --graphics original --renderer gpu --foliage original --shot out.png --shot-pose 2880,459.7345,2880,-90,-8,85`.

## What was done

- Read the ATV ELF with `llvm-objdump` (mipsel, mips3). `./kit dis` reads the configured MX Unleashed program, not this ELF.
- Found the key strings, their readers, the descriptor defaults and the TEST packers.
- Shot the port with and without the test.
- Filed B153: give the missing-key default per game.

## Not verified

- The port's right panel is a hand-edited `.psm`, not the code fix. B153 has to match it in code and re-shoot.
- That `0x124e30`'s descriptor is the one a `.psm` pass starts from: the reader takes its descriptor from a caller I did not trace. The picture agrees, but no GS dump of the original's TEST register was taken (no PCSX2 run).
- Other ATV tracks with no `alphaTestOnOff` in their `.psm` will change with B153 (cut-outs become soft blends). Not shot; B153's check says to look.
- Soft-edge look for the original's depth writes of transparent texels (ATE 0 writes depth for them) is not shot beyond centre-e.
