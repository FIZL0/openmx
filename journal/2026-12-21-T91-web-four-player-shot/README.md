# T91: web software split screen, four players: the seam blend matches WebGL2

Result: PASS. No code changed.

## Answer

- The four-player check T90 skipped now runs: the web software shot against WebGL2.
- The seam pixels match on both, in both directions.
- Four views, quarters, with a seam across the middle.

## Task

- Check: a four-player (quarters) web software shot. Its seam pixels should match WebGL2's.
- B165 moved the software display blend across the seams between views.
- T90 checked two and three players on the web. Four was left out.

## How

- Rebuilt the web module: `tools/web.sh --check` (output in `target/web/pkg`).
- Shot with T90's script (`web-shot.sh`):
  - `./kit display bash journal/2026-12-21-T90-web-software-split-shot/web-shot.sh OUT.png software|webgl2 target/web/pkg --players 4`
- Track: Glamis (`mxvatv_nat03`), B165's pose.
- Size 640x448. Original graphics, plants and foliage. No overlay. 20 s wait.
- Both shots showed four views.
- Measured with `quad.py` (in this folder): `python3 -I quad.py SW.png GPU.png`.
  - Upright seam (column 320): top half and bottom half, measured apart.
  - Level seam (row 224): left half and right half, measured apart.
  - Prints mean red on each shot, and mean |sw - gpu| (RGB summed) for each line, 3 before the seam to 2 after.

## Findings

Mean |software - WebGL2| per line, RGB summed. Seam lines marked.

Upright seam, top half:

- Columns 317-319: 4.39, 4.65, 4.17.
- Seam, column 320: 38.17.
- Columns 321-322: 60.10, 66.65.
- The high numbers on the right view are rider shadows. WebGL2 draws them; software does not. Same as T90.

Upright seam, bottom half:

- Columns 317-319: 30.77, 26.82, 29.10.
- Seam, column 320: 20.12.
- Columns 321-322: 2.65, 3.55.

Level seam, left half:

- Rows 221-223: 1.36, 1.30, 1.30.
- Seam, row 224: 2.34.
- Rows 225-226: 2.90, 2.77.
- Red, software vs WebGL2:
  - Row 223: 45.0 vs 45.2.
  - Row 224: 74.9 vs 74.8.
  - Row 225: 105.2 vs 104.9.
- Row 224 is the half-blend on both. This is the clearest evidence.

Level seam, right half:

- Rows 221-223: 21.66, 21.26, 19.81.
- Seam, row 224: 11.63.
- Rows 225-226: 2.54, 2.32.
- Red at the seam: 86.0 software vs 82.1 WebGL2. Between its neighbours on both.

No spike on any seam line. Each sits between its two neighbours.

Why that is a match, not just "in between":

- The blend makes each seam line half its own view and half the view before it.
- So on each renderer, the seam line's red should be the mean of its two neighbours.
- It is, within one level, on all four seam halves and on both renderers:

| Seam half | Software: neighbours' mean / seam | WebGL2: neighbours' mean / seam |
|---|---|---|
| Upright, top | 83.8 / 83.1 | 80.6 / 81.3 |
| Upright, bottom | 75.8 / 75.0 | 73.1 / 72.9 |
| Level, left | 75.1 / 74.9 | 75.1 / 74.8 |
| Level, right | 86.6 / 86.0 | 82.6 / 82.1 |

- The large software-vs-WebGL2 gaps beside some seams are in whole views, not at the seam.
  - Top-right and bottom-left views: rider shadows on the ground. WebGL2 draws long ones, software short or none (see the two pictures).
  - The seam line then carries half of that gap, as expected.
- An unblended (clamped) seam, as before B165, would not be its neighbours' mean on software.

For comparison: before B165, natively, the side-by-side seam spiked to 50.09 against neighbours of 2.5 and 8.7.

## Files

- `quad.py`: the measure (new, for quarters).
- `software.jpg`, `webgl2.jpg`: the two shots, as JPEG (about 40 KB each). The numbers come from the PNGs, which are not kept (about 300 KB each).
- `quad.py` reads the image header token by token, so pixel bytes that look like whitespace are kept (B165's `seam.py` splits them off).

## Not verified

- A web run of code before B165, to see this check go red there. That needs a second web build of old main. B165's native before-shot showed the spike.
- Real browsers other than headless chromium. Phones not tried. The software path is only the fallback where neither WebGPU nor WebGL2 exists.
- Eighths (more than four views) not shot. The web shot here went to four players only. B165's unit test covers the layout logic.
