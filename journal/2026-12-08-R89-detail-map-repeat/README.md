# R89: MX vs. ATV's detail map repeat

Result: answered. No code changed. Fix filed: B124.

## Answer

- MX vs. ATV uses neither of the task's two rules.
- The original draws `DetailMapTilingMultiplier` repeats per 64 samples.
- Repeat in feet = `TerrainWidthScale` x 64 / multiplier.
- `Pages::with_detail` (`crates/game-render/src/terrain.rs`) agrees only at multiplier 8.
- MXU's free09 (multiplier in feet, B117b) is another game's renderer. It says nothing about these maps.

## Rule check

| Map | Multiplier | Sample spacing | Repeat in feet | Pages draws |
|---|---|---|---|---|
| Lago (Nat05) | 8 | 4.5 ft | 36 | 36 |
| Glamis (Nat03) | 6 | 4.5 ft | 48 | 27 |
| SX04 | 16 | 3.5 ft | 14 (by the rule, not dumped) | 56 |

- Lago and Glamis were measured from PCSX2 single-frame GS dumps.
- Lago: 8.000 samples a repeat, 20124 and 26582 detail vertices (two dumps).
- Glamis: 10.667 samples a repeat, 24272 detail vertices. Its detail texture differs from Lago's.
- The figure is the same on u and on v.
- The 5th and 95th percentiles equal the median.

## Phase

- "Offset" is the detail u less (sample in the page / samples a repeat), mod 1.
- Lago: the offset is 0 on every vertex.
- Glamis: u and v start again at 0 on every 16-sample block.
  - Samples 0-16 and 32-48 of a page have offset 0.
  - Samples 16-32 and 48-64 have offset 0.5.
  - So u = (sample mod 16) x multiplier / 64.
  - A half-repeat step shows at multiplier 6.

## Multipliers on the disc

- 8: most maps.
- 6: MC01, MC04, MC05, MC10, Nat03, Nat07, Nat09, Nat12, Nat13, Nat15, Nat16.
- 16: SX04.

## What was done

- Dumps, from kit copy 1, folder `/home/rycs/runs/openmx/pcsx2/s1/PCSX2/snaps/`. Game data, so not committed.
  - `MX vs. ATV Unleashed_SLUS-21104_20261208132117.gs.zst`: Quick Race, Nationals, Lago.
  - `MX vs. ATV Unleashed_SLUS-21104_20261208133153.gs.zst`: Lago again. The first swap did not take.
  - `MX vs. ATV Unleashed_SLUS-21104_20261208133609.gs.zst`: Glamis.
- Method.
  - The ground is drawn twice on the same screen points.
  - First, an opaque 256x256 T8 page, u = 1/32 + 15/16 x samples/64.
  - Then the blended 512x512 T4 detail map.
  - For two points drawn by both, the samples between them over the detail u between them is the samples a repeat.
  - No camera is needed.
- Reaching Glamis.
  - A fresh profile unlocks only multiplier-8 maps.
  - Every "nat05" in the emulator's memory from 0x400000 up was rewritten to "nat03" on the Quick Race screen.
  - Lago Short Track then loaded Glamis, under the name Lago.
  - Rewriting only the menu's track table did not take.
- Did not work.
  - The old MX vs. ATV save states do not load. They were made by an older PCSX2.
  - So the menus were driven from boot.
- Scripts in `research/r89/`:
  - `drive.py`: start and stop the copy, press menu items.
  - `step.py`: pad, then screenshot.
  - `swap.py`: the rewrite.
  - `repeat.py`: the measurement. Run `PYTHONPATH=research/r89 python3 -B research/r89/repeat.py DUMP`.
  - `gs.py`: dump reader.
  - `textures.py`, `scene.py` (scene numbers per map), `ram.py` (menu track table).
  - `dump.py`: the save-state try. It also writes the `kit-mxvatv.toml` that `drive.py` and `step.py` use.

## Not verified

- Multiplier 16 (SX04) was not dumped. Its 14 ft follows from the rule.
- The page's u = 1/32 + 15/16 x samples/64 is taken from the port's `terrain.rs`, not measured again here. Every figure rests on it.
- Glamis's multiplier 6 is from its scene file on the disc, not read from the running game. That Glamis loaded is from the picture (dunes, another track) and the different detail texture.
- MXU's free09 (24 ft, B117b) is another game's renderer. It was not measured again.
- No picture compare of the port against the original.
