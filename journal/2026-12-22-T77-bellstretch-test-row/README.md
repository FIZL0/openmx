# T77: the TEST row of a BellStretch.psm draw

**Answer.** In MX vs. ATV, the Bell stretch banner (`BellStretch.psm`) draws with **TEST `0x5878d`**:

```
TBP 0x3d51 PSM 0x13 256x256 upload 40 n 106 box 55,-31-722,292 | TEX1 LCM 0 MXL 5 MMAG 1 MMIN 5 MTBA 0 L 0 K -6.250 | TEST ATE 1 ATST 6 AREF 120 AFAIL 0 DATE 0 DATM 1 ZTE 1 ZTST 2 | ALPHA 0x8000000044 ABE 1 ZMSK 0
```

- ATE 1 (alpha test on), ATST 6 (greater), AREF 120, AFAIL 0 (keep nothing), ZTE 1, ZTST 2 (greater-or-equal).
- So this is the pass packet R98 saw written once per frame with nothing drawn by it. Here it has 106 vertices.
- The `.psm` has alphaReferenceValue 120 and **no** alphaTestOnOff. The game still turns the alpha test on.
  This weighs against R97's reading that a material with no alphaTestOnOff gets ATE 0.
- The 120 reaches the GS unchanged. Only the plants (`nat03eco`) are cut to 64 (R100/T67's fade formula).
- Full output: `bellstretch.out.txt`. The dumped frame: `dump-frame.jpg` (the banner pair at the top).

## The dump

- `~/repos/openmx/context/mxvatv-ps2/t77/glamis-bellstretch.gs.zst`: one frame, PCSX2 v2.9.192 kit copy 3.
- `~/repos/openmx/context/mxvatv-ps2/t77/glamis-freeride.p2s`: the free-ride state it came from (Glamis, dusk).
- How the draw was matched: `run_plants.py` (a glob wrapper around T58's `plants.py`) looks for the `.pst` bytes
  in the frame's uploads. BellStretch's palette (1024 bytes) was uploaded to CBP 0x3ffc, and 64 texel bytes
  matched as well. Its palette differs from BellBanner's in 924 of 1024 bytes, so this is not the other banner.

## Other TEST rows in Glamis frames (side finds)

From the same dump and from a first dump with the big Bell billboard in view:

| Texture | TEST |
| --- | --- |
| BellStretch (banner over the track) | ATE 1, greater, AREF 120 |
| BellBanner, BellNat (billboards) | ATE 1, greater-or-equal, AREF 80, AFAIL 1 |
| BaleBell (hay bale wrap) | ATE 1, greater, AREF 0 |
| nat03eco (plants) | ATE 1, greater, AREF 64 |

## How

1. `hold.py` boots kit copy 3 under `./kit display` (the desktop is locked) and keeps it up.
   It adds ShowAdvancedSettings to the ini, for the GS dump menu item.
2. The s9 `.08` "Glamis" state named by T58 is now Nat10 (re-saved 12-21, as T76 found). So I loaded s9's
   slot 5 (the Free Ride track list), picked GLAMIS (21st entry), then Player 1 Options and Start Event.
   Pad presses need ~150 ms: `kit pad send "press cross 150"` (the time is in ms; 8–12 ms is lost).
3. `find_viewports.py` found the ride camera at **0x1271ac0** in a RAM image.
   `accuracy pose` had pointed at 0x1885a30. Writing a pose there does nothing on screen.
4. `place.py 0x1271ac0 --aim TX TY TZ EX EY EZ` holds the camera (stub 0x001288a0 at 0x3cc730) and aims it.
   I aimed it at Billboard_Bell_Stretch Model153 (2819.9, 425, 2434.4) from (2870, 470, 2445).
5. `dumpnow.py` presses Screenshot and Save Single Frame GS Dump over AT-SPI and moves the files out of snaps.

Env for manual commands from the worktree: `KIT_PCSX2_LOCKED=1 KIT_PCSX2=3 KIT_CONFIG=target/t77/kit-mxvatv.toml`.
Without `KIT_PCSX2_LOCKED=1`, `kit pine` waits on the lock `kit pcsx2 with` holds.

## What failed

- `dump.py` (the first, all-in-one driver) failed: `accuracy shoot` timed out on `kit pine save`
  (the lock above). It also needs a terrain tree match, and that failed for Nat03.
- Poses written from the old s9 state landed in Nat10's hills.
- `accuracy pose` says the free-ride RAM matches neither the Nat03 nor the Nat11 terrain tree. Many RAM strings read
  "Tracks\Nat11". The palettes in the dump match Nat03's `.pst` files, though, and the banners sit where Nat03.scn puts them.

## Not verified

- Only one BellStretch draw was read (Model153, one frame). Models 197 and 223 were not dumped.
- Other ref-120 materials with no alphaTestOnOff were not checked. Only BellStretch was.
- Why `accuracy pose` misses the terrain tree and the ride camera in this state was not looked into.
- The sm02 (stadium) BellStretch was not checked.
