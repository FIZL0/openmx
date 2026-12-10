# T42: Glamis, the original shot again in PCSX2 today

Result: done. Today's shots of the original match the 2026-10-22 ones T35 used. T35's verdict on the detail map stands.

## What I did

- Booted MX vs. ATV Unleashed in kit copy 9 (PCSX2 v2.9.192), with `WAYLAND_DISPLAY=wayland-1`.
- Drove the menus by pad to a Free Ride on Glamis (Nat03, UI place 21).
- Shot all 11 poses of `out/accuracy/nat03/poses.txt` with the accuracy harness's `shoot`.
  - Output: `~/repos/openmx-mods/out/accuracy/nat03-2026-12-10/*.original.png` (not in git; `out/` is ignored).
  - The ride camera's viewport was at `0x1271ac0` this time (October: `0x1001a20`). Found with `accuracy pose` on a RAM image from slot 8.
- Stopped the copy afterwards.

## Snags on the way (for the next one)

- Copy 9's old states (slot 5, the unlocked track list) were saved by PCSX2 v2.9.127. v2.9.192 refuses them. So no shortcut.
- Copy 9's ini points its folders at `~/repos/ps2-decomp-kit-slots/pcsx2/s9/PCSX2/` (savestates, snaps, memcards). That folder did not exist. The old files are in `~/runs/ps2-decomp-kit/pcsx2/s9/PCSX2/`.
  - I made the folder and copied the memory cards in. The game still started on a fresh profile.
  - So I typed the cheat `PITPASS` (Options > Cheat Codes) to open every track.
  - Then saved slot 5 again: the unlocked Free Ride track list, cursor on St. Paul FMX, for v2.9.192.
- The heap words the notes name for the list's cursor (`0x124cea4`, `0x124cee4`) read 0 on this profile, so a driver that reads them cannot find the place. I counted 20 Downs, 1.3 s apart, with a picture after each 10. Glamis is the 21st entry.
- `k.sh` in this folder runs the kit on copy 9 with the right config and display: `k.sh shot FILE`, `k.sh pad send "press cross 80"`.
- `accuracy shoot` without `--viewport`, and `accuracy capture`, look for states under the config folder `kit pcsx2 status` prints (`~/runs/...`). PCSX2 writes them to the ini's folder (`~/repos/ps2-decomp-kit-slots/...`). They fail with "no new state ... after the save". Workaround: `kit pine save 8`, `kit state ram 8`, `accuracy pose`, then `shoot --viewport`.
- `kit shot` right after a `pad send` often fails ("PCSX2 wrote no screenshot"). A second try works.
- `shoot` lost 2 of 11 shots to a half-written file (overview, lm-bleacher_long). `--name` shot them again fine.
- October's shots are 1284x963; today's are 593x445 (the window's size). The comparison resizes both to 640x480.

## Today against October

`compare.sh` in this folder. Whole-picture RMSE (0..1), every pose:

| pose | RMSE |
|---|---|
| centre-n | 0.022 |
| centre-e | 0.020 |
| centre-s | 0.018 |
| centre-w | 0.019 |
| overview | 0.019 |
| ridge | 0.021 |
| lm-bleacher_small | 0.019 |
| lm-bleacher_long | 0.023 |
| lm-billboard_fullbore_05 | 0.025 |
| start | 0.036 |
| live | 0.034 |

- start and live show the rider, who is not posed, so they differ most.
- The fine pattern: T35's `align.py` (high-passed, normalised correlation) on the dune face, above the HUD. Crops are x y w h in a 640x480 picture; the left and right ones split at the leaf edge (x 320).

| crop | no shift | shifted 12 px or more (mean) |
|---|---|---|
| centre-s 160 150 320 140 | 0.993 | -0.009 |
| centre-s left 160 150 160 140 | 0.992 | -0.015 |
| centre-s right 320 150 160 140 | 0.994 | -0.005 |
| centre-w 160 150 320 140 | 0.990 | -0.005 |
| centre-w left 160 150 160 140 | 0.991 | 0.004 |
| centre-w right 320 150 160 140 | 0.988 | -0.018 |

- Best shift is 0 everywhere. The original draws the same ground today as in October.
- Pictures: `centre-s-october-vs-today.jpg`, `centre-w-october-vs-today.jpg` (October left, today right).

## Today's original against the port

- openmx built from this worktree (main, B124 and T35 merged), `cargo build --release`.
- Shot centre-s and centre-w the way T35's `shoot.sh` does (GPU renderer, 640x480, `--overlay none --graphics original`), with `--mods ~/repos/openmx-mods/out/mods` (the 10-29 import of nat03; T35 imported afresh).
- Same crops, today's original against the port:

| crop | no shift | best (shift) | shifted 12 px or more (mean) | port scaled 1.78x |
|---|---|---|---|---|
| centre-s 160 150 320 140 | 0.818 | 0.866 (1 px) | -0.012 | 0.002 |
| centre-s left | 0.847 | 0.847 (0) | -0.014 | 0.014 |
| centre-s right | 0.799 | 0.886 (1 px) | -0.010 | -0.005 |
| centre-w 160 150 320 140 | 0.842 | 0.938 (1 px) | -0.006 | 0.007 |
| centre-w left | 0.886 | 0.928 (1 px) | 0.003 | -0.017 |
| centre-w right | 0.782 | 0.952 (1 px) | -0.017 | -0.002 |

- These are T35's numbers again, within a few hundredths. Same repeat (48 ft), same phase on both sides of the leaf edge.
- Picture: `centre-w-today-original-vs-port.jpg` (today's original left, the port right). The original has its HUD; the port's shot has none.
- A first try with crops at y 300 took in the HUD and the plants and read 0.4 against the port. Not a finding: the crops were wrong.

## Not verified

- Only centre-s and centre-w were paired with the port. The other 9 poses were shot of the original and compared with October only. The detail map is judged from the centre poses (T35).
- The port was shot from the 10-29 import of nat03, not a fresh import. Its `.scn` multiplier is what matters, and the numbers match T35's fresh-import ones.
- Multiplier 16 (SX04) and the CPU renderer: still not compared, as in T35.
- The harness snags above (state folder, cursor words) are openmx-mods and ps2-decomp-kit matters. Not filed in this repo's plan.
