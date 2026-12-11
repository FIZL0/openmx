# F118: sun flare gain of 1.64 (Glamis, nat03)

The port's sun flare now draws at the strength of the original on PCSX2's software renderer. R92 measured it 1.64 times too dim.

## What I did

- `crates/game-render/src/sun_flare.rs`: new `FLARE_GAIN = 1.64`. `glow()` scales the tint alpha by it, so flareAlpha 50 draws as 82. Size is left as it was (within 6 %, per R92).
- The unit test `drawn_only_looking_its_way` now expects the gained alpha.
- `crates/game-render/tests/sun_flares.rs`: new test `glamis_flare_draws_at_the_originals_strength`. It pins the gain at 1.64 and checks that Glamis' own toy settings give a tint alpha of 82/128. It needs no disc.

## Check: nat03 start, flare minus no flare

- Release build, R92's `shoot.sh` command for the start pose, run under `./kit display` (GPU renderer, 640x480, `--graphics original`).
- "Without" is a copy of the nat03 track with `NumberOfSunFlares=0` (under the worktree's ignored `tmp/f118/`).
- `python3 -I journal/2026-12-10-R92-flare-port-vs-software-original/flare_diff.py WITH WITHOUT 250`.

| r (px) | original (R92) | port now | diff |
|---|---|---|---|
| 48 | 81.6 | 78.6 | -3.7 % |
| 64 | 62.6 | 60.8 | -2.9 % |
| 80 | 47.5 | 47.2 | -0.6 % |
| 100 | 32.4 | 33.4 | +3.1 % |
| total (k) | 2905 | 3068 | +5.6 % |

- All within 10 %. The numbers are the same as R92's `FlareAlpha=82` check, as expected.
- Picture (original on the software renderer, left; port now, right): `start-orig-sw_port-gain.jpg`.

## Not verified

- Only the start pose was shot again. sun-edge and sun-low were not; R92 found them at the same ratio as start.
- Only nat03 was compared with the original. The gain applies to every track's flare; other tracks might need another gain (R92 did not find why the original is brighter).
- The tail is still a little strong (R92: r 130 +12 %, r 160 +26 % at alpha 82); the task said to leave the size.
